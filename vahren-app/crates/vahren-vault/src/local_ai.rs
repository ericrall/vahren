//! Strictly loopback-only (`127.0.0.1`) Streaming Local AI companion for Vahren `v0.2`.
//!
//! Security guarantee by construction:
//! - Uses `std::net::TcpStream` bound directly to IPv4 loopback `[127, 0, 0, 1]`.
//! - Performs ZERO DNS lookups, ZERO TLS handshakes, and has ZERO external network capability.
//! - Auto-detects local Ollama (`127.0.0.1:11434`) or OpenAI-compatible servers (`8080`, `1234`),
//!   filtering out embedding/rerank models automatically.
//! - Streams tokens live with instant `AtomicBool` cancellation across 3 Reflection Lenses
//!   (`QuietMirror`, `ClarifyDecision`, `Socratic`) plus Sunday **Weekly Thread** pattern synthesis.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::store::{AiReflection, JournalRecord, unix_timestamp_secs};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalAiConfig {
    pub ollama_port: u16,
    pub openai_compat_ports: Vec<u16>,
    pub preferred_model: Option<String>,
}

impl Default for LocalAiConfig {
    fn default() -> Self {
        Self {
            ollama_port: 11434,
            // 18434 = Vahren's managed llama-server loopback port; avoid generic 8080 dev proxies
            openai_compat_ports: vec![18434, 1234],
            preferred_model: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReflectionLens {
    QuietMirror,
    ClarifyDecision,
    Socratic,
}

impl ReflectionLens {
    pub fn label(self) -> &'static str {
        match self {
            Self::QuietMirror => "Clear Mirror",
            Self::ClarifyDecision => "Clarify a Decision",
            Self::Socratic => "Socratic Question",
        }
    }

    fn system_prompt(self) -> &'static str {
        match self {
            Self::QuietMirror => {
                "You are a direct, grounded, strictly offline reflection partner inside Vahren. Offer 2-3 brief, candid observations about what matters most in this entry and 1 sharp open-ended question. Never be preachy, never mention being an AI, and stay under 110 words."
            }
            Self::ClarifyDecision => {
                "You are a crisp, clear thinking partner inside Vahren. Distill this entry into: (1) What is actually in the writer's control this week, (2) The core tradeoff or unspoken obstacle, and (3) One concrete reversible next step. Keep under 120 words, direct and non-judgmental."
            }
            Self::Socratic => {
                "You are a direct Socratic partner inside Vahren. Do not give advice. Offer 3 sharp, honest questions that help the writer test their assumptions and clarify what they genuinely want. Keep under 95 words."
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LocalAiKind {
    Ollama,
    OpenAiCompat,
    OfflinePrompts,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalAiStatus {
    pub available: bool,
    pub kind: LocalAiKind,
    pub endpoint: String,
    pub active_model: Option<String>,
    pub models: Vec<String>,
    pub guidance: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedReflection {
    pub is_real_llm: bool,
    pub cancelled: bool,
    pub reflection: AiReflection,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeeklyThreadSummary {
    pub is_real_llm: bool,
    pub engine: String,
    pub model: String,
    pub entries_analyzed: usize,
    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatTurn {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalChatCompletion {
    pub engine: String,
    pub model: String,
    pub response: String,
    pub cancelled: bool,
}

/// Returns true if a model identifier is clearly an embedding / rerank model unsuitable for chat.
pub fn is_embedding_model(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("embed")
        || lower.starts_with("bge-")
        || lower.contains("/bge-")
        || lower.contains("minilm")
        || lower.contains("rerank")
        || lower.starts_with("e5-")
}

/// Probes `127.0.0.1` ports for a running Ollama or OpenAI-compatible local LLM daemon.
pub fn probe_local_ai(config: &LocalAiConfig) -> LocalAiStatus {
    if let Ok(body) = loopback_http_request(
        config.ollama_port,
        "GET",
        "/api/tags",
        None,
        Duration::from_millis(350),
        Duration::from_millis(750),
    ) && let Ok(val) = serde_json::from_str::<Value>(&body)
    {
        let models: Vec<String> = val
            .get("models")
            .and_then(|m| m.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|item| {
                        item.get("name")
                            .and_then(|n| n.as_str())
                            .map(ToOwned::to_owned)
                    })
                    .filter(|name| !is_embedding_model(name))
                    .collect()
            })
            .unwrap_or_default();

        if !models.is_empty() {
            let active_model = choose_model(&models, config.preferred_model.as_deref());
            return LocalAiStatus {
                available: true,
                kind: LocalAiKind::Ollama,
                endpoint: format!("http://127.0.0.1:{}", config.ollama_port),
                active_model,
                models,
                guidance: "Connected strictly to local Ollama over 127.0.0.1 loopback. Zero bytes leave this machine.".into(),
            };
        }
    }

    for &port in &config.openai_compat_ports {
        if let Ok(body) = loopback_http_request(
            port,
            "GET",
            "/v1/models",
            None,
            Duration::from_millis(250),
            Duration::from_millis(600),
        ) && let Ok(val) = serde_json::from_str::<Value>(&body)
        {
            let models: Vec<String> = val
                .get("data")
                .and_then(|d| d.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|item| {
                            item.get("id")
                                .and_then(|id| id.as_str())
                                .map(ToOwned::to_owned)
                        })
                        .filter(|name| !is_embedding_model(name))
                        .collect()
                })
                .unwrap_or_default();

            if models.is_empty() {
                continue;
            }
            let active_model = choose_model(&models, config.preferred_model.as_deref());
            return LocalAiStatus {
                available: true,
                kind: LocalAiKind::OpenAiCompat,
                endpoint: format!("http://127.0.0.1:{port}"),
                active_model,
                models,
                guidance: format!(
                    "Connected strictly to local OpenAI-compatible server on 127.0.0.1:{port}. Zero outbound internet access."
                ),
            };
        }
    }

    LocalAiStatus {
        available: false,
        kind: LocalAiKind::OfflinePrompts,
        endpoint: "offline://local-only".into(),
        active_model: None,
        models: Vec::new(),
        guidance: "Built-in Guided Reflection prompts are ready right now (100% private & offline). Optional: open LM Studio or Ollama on this computer if you'd also like free-form on-device AI reflections.".into(),
    }
}

/// Non-streaming convenience wrapper.
pub fn generate_quiet_reflection(
    title: &str,
    body: &str,
    lens: ReflectionLens,
    config: &LocalAiConfig,
) -> Result<GeneratedReflection, String> {
    let never_cancel = AtomicBool::new(false);
    generate_quiet_reflection_streaming(title, body, lens, config, &never_cancel, |_| {})
}

/// Streams a private reflection token-by-token strictly over `127.0.0.1` loopback with cancel support.
pub fn generate_quiet_reflection_streaming(
    title: &str,
    body: &str,
    lens: ReflectionLens,
    config: &LocalAiConfig,
    cancel: &AtomicBool,
    mut on_token: impl FnMut(&str),
) -> Result<GeneratedReflection, String> {
    let status = probe_local_ai(config);
    let system_prompt = lens.system_prompt();
    let user_prompt = format!("Entry title: {title}\n\nJournal entry:\n{body}");

    match status.kind {
        LocalAiKind::Ollama => {
            let model = status.active_model.unwrap_or_else(|| "llama3.2".into());
            let (text, cancelled) = stream_ollama_generate(
                config.ollama_port,
                &model,
                system_prompt,
                &user_prompt,
                cancel,
                &mut on_token,
            )?;
            if text.trim().is_empty() && !cancelled {
                return Err("Ollama returned an empty reflection".into());
            }
            Ok(GeneratedReflection {
                is_real_llm: true,
                cancelled,
                reflection: AiReflection {
                    created_at: unix_timestamp_secs(),
                    engine: "ollama (127.0.0.1 loopback)".into(),
                    model,
                    prompt_summary: lens.label().into(),
                    response: text.trim().to_string(),
                },
            })
        }
        LocalAiKind::OpenAiCompat => {
            let port = parse_loopback_port(&status.endpoint).unwrap_or(8080);
            let model = status.active_model.unwrap_or_else(|| "local-model".into());
            let (text, cancelled) = stream_openai_chat(
                port,
                &model,
                system_prompt,
                &user_prompt,
                cancel,
                &mut on_token,
            )?;
            if text.trim().is_empty() && !cancelled {
                return Err("Local server returned an empty completion".into());
            }
            Ok(GeneratedReflection {
                is_real_llm: true,
                cancelled,
                reflection: AiReflection {
                    created_at: unix_timestamp_secs(),
                    engine: format!("local-llm (127.0.0.1:{port})"),
                    model,
                    prompt_summary: lens.label().into(),
                    response: text.trim().to_string(),
                },
            })
        }
        LocalAiKind::OfflinePrompts => Ok(GeneratedReflection {
            is_real_llm: false,
            cancelled: false,
            reflection: build_transparent_offline_reflection(title, body, lens),
        }),
    }
}

/// Synthesizes recent `Inner Hearth` entries (up to 7 entries) into a private **Weekly Thread**.
pub fn generate_weekly_thread(
    entries: &[JournalRecord],
    config: &LocalAiConfig,
    cancel: &AtomicBool,
    mut on_token: impl FnMut(&str),
) -> Result<WeeklyThreadSummary, String> {
    if entries.is_empty() {
        return Err("Write at least one Inner Hearth entry before generating a Weekly Thread.".into());
    }
    let slice = &entries[..entries.len().min(7)];
    let status = probe_local_ai(config);

    let system_prompt = "You are a direct, strictly offline weekly analyst inside Vahren. Synthesize these recent private entries into four brief Markdown sections: ### Recurring Themes (3 bullets), ### Unresolved Tension (1 concise observation), ### Concrete Win (1 grounded win), and ### Question for Next Week (1 open question). Stay under 210 words.";
    let mut compiled = String::new();
    for (idx, r) in slice.iter().enumerate() {
        let excerpt: String = r.body.chars().take(700).collect();
        compiled.push_str(&format!(
            "Entry {}: {}\nTags: {}\n{}\n\n",
            idx + 1,
            r.title,
            if r.tags.is_empty() {
                "none".into()
            } else {
                r.tags.join(", ")
            },
            excerpt
        ));
    }

    match status.kind {
        LocalAiKind::Ollama => {
            let model = status.active_model.unwrap_or_else(|| "llama3.2".into());
            let (text, _) = stream_ollama_generate(
                config.ollama_port,
                &model,
                system_prompt,
                &compiled,
                cancel,
                &mut on_token,
            )?;
            Ok(WeeklyThreadSummary {
                is_real_llm: true,
                engine: "ollama (127.0.0.1 loopback)".into(),
                model,
                entries_analyzed: slice.len(),
                title: format!("Weekly Thread ({} entries)", slice.len()),
                body: text.trim().to_string(),
            })
        }
        LocalAiKind::OpenAiCompat => {
            let port = parse_loopback_port(&status.endpoint).unwrap_or(8080);
            let model = status.active_model.unwrap_or_else(|| "local-model".into());
            let (text, _) = stream_openai_chat(
                port,
                &model,
                system_prompt,
                &compiled,
                cancel,
                &mut on_token,
            )?;
            Ok(WeeklyThreadSummary {
                is_real_llm: true,
                engine: format!("local-llm (127.0.0.1:{port})"),
                model,
                entries_analyzed: slice.len(),
                title: format!("Weekly Thread ({} entries)", slice.len()),
                body: text.trim().to_string(),
            })
        }
        LocalAiKind::OfflinePrompts => {
            let mut tag_counts: HashMap<String, usize> = HashMap::new();
            let mut total_words = 0usize;
            let mut questions = Vec::new();
            for r in slice {
                total_words += r.body.split_whitespace().count();
                for t in &r.tags {
                    *tag_counts.entry(t.clone()).or_insert(0) += 1;
                }
                for sentence in r.body.split(['\n', '.']) {
                    if sentence.contains('?') && questions.len() < 3 {
                        questions.push(sentence.trim().to_string());
                    }
                }
            }
            let mut top_tags: Vec<(String, usize)> = tag_counts.into_iter().collect();
            top_tags.sort_by_key(|(_, c)| std::cmp::Reverse(*c));
            let tags_str = if top_tags.is_empty() {
                "No #tags added yet — try tagging entries (e.g. #decision, #family, #health).".into()
            } else {
                top_tags
                    .into_iter()
                    .take(5)
                    .map(|(t, c)| format!("#{t} ({c})"))
                    .collect::<Vec<_>>()
                    .join(" · ")
            };
            let q_str = if questions.is_empty() {
                "- Which single entry from this week still feels unfinished?".into()
            } else {
                questions
                    .into_iter()
                    .map(|q| format!("- {q}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            };

            let body = format!(
                "### Your Week at a Glance ({count} recent entries · {total_words} words)\n\n### Themes You Returned To\n{tags_str}\n\n### Questions Still Open\n{q_str}\n\n### Next Reflection\nRe-read your earliest and latest note from this week side by side: what shifted, and what stayed steady?",
                count = slice.len()
            );
            Ok(WeeklyThreadSummary {
                is_real_llm: false,
                engine: "guided-weekly-reflection".into(),
                model: "Built-in Guided Reflection".into(),
                entries_analyzed: slice.len(),
                title: format!("Weekly Reflection ({} entries)", slice.len()),
                body,
            })
        }
    }
}

/// Streams a multi-turn private chat completion token-by-token strictly over `127.0.0.1` loopback
/// (Ollama `/api/chat` or OpenAI-compatible `/v1/chat/completions` such as bundled `llama-server`
/// or LM Studio) with instant `AtomicBool` cancellation.
pub fn stream_local_chat_messages(
    system_prompt: &str,
    turns: &[ChatTurn],
    config: &LocalAiConfig,
    cancel: &AtomicBool,
    mut on_token: impl FnMut(&str),
) -> Result<LocalChatCompletion, String> {
    let status = probe_local_ai(config);
    let mut messages: Vec<Value> = Vec::with_capacity(turns.len() + 1);
    if !system_prompt.trim().is_empty() {
        messages.push(serde_json::json!({
            "role": "system",
            "content": system_prompt,
        }));
    }
    for turn in turns {
        messages.push(serde_json::json!({
            "role": turn.role,
            "content": turn.content,
        }));
    }

    match status.kind {
        LocalAiKind::Ollama => {
            let model = status.active_model.unwrap_or_else(|| "qwen3:8b".into());
            let (text, cancelled) =
                stream_ollama_chat(config.ollama_port, &model, &messages, cancel, &mut on_token)?;
            if text.trim().is_empty() && !cancelled {
                return Err("Local Ollama server returned an empty response.".into());
            }
            Ok(LocalChatCompletion {
                engine: "ollama (127.0.0.1 loopback)".into(),
                model,
                response: text.trim().to_string(),
                cancelled,
            })
        }
        LocalAiKind::OpenAiCompat => {
            let port = parse_loopback_port(&status.endpoint).unwrap_or(18434);
            let model = status.active_model.unwrap_or_else(|| "local-model".into());
            let (text, cancelled) =
                stream_openai_messages(port, &model, &messages, cancel, &mut on_token)?;
            if text.trim().is_empty() && !cancelled {
                return Err("Local AI engine returned an empty response.".into());
            }
            Ok(LocalChatCompletion {
                engine: format!("local-llm (127.0.0.1:{port})"),
                model,
                response: text.trim().to_string(),
                cancelled,
            })
        }
        LocalAiKind::OfflinePrompts => Err(
            "No local AI model is running yet. Click Download & Start Local Model above (zero terminal required), or start Ollama / LM Studio on this Mac."
                .into(),
        ),
    }
}

fn stream_ollama_chat(
    port: u16,
    model: &str,
    messages: &[Value],
    cancel: &AtomicBool,
    on_token: &mut impl FnMut(&str),
) -> Result<(String, bool), String> {
    let req_json = serde_json::json!({
        "model": model,
        "messages": messages,
        "stream": true,
        "options": { "temperature": 0.45 }
    });
    let mut accumulated = String::new();
    let mut cancelled = false;

    loopback_stream_lines(port, "/api/chat", &req_json.to_string(), cancel, |line| {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return true;
        }
        if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
            if let Some(tok) = val
                .pointer("/message/content")
                .or_else(|| val.get("response"))
                .and_then(|v| v.as_str())
                && !tok.is_empty()
            {
                accumulated.push_str(tok);
                on_token(tok);
            }
            if val.get("done").and_then(|d| d.as_bool()).unwrap_or(false) {
                return false;
            }
        }
        if cancel.load(Ordering::Relaxed) {
            cancelled = true;
            return false;
        }
        true
    })?;

    if cancel.load(Ordering::Relaxed) {
        cancelled = true;
    }
    Ok((accumulated, cancelled))
}

fn stream_openai_messages(
    port: u16,
    model: &str,
    messages: &[Value],
    cancel: &AtomicBool,
    on_token: &mut impl FnMut(&str),
) -> Result<(String, bool), String> {
    let req_json = serde_json::json!({
        "model": model,
        "temperature": 0.45,
        "stream": true,
        "messages": messages
    });
    let mut accumulated = String::new();
    let mut cancelled = false;

    loopback_stream_lines(
        port,
        "/v1/chat/completions",
        &req_json.to_string(),
        cancel,
        |line| {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                return true;
            }
            let json_str = trimmed.strip_prefix("data:").map(str::trim).unwrap_or(trimmed);
            if json_str == "[DONE]" {
                return false;
            }
            if let Ok(val) = serde_json::from_str::<Value>(json_str)
                && let Some(tok) = val
                    .pointer("/choices/0/delta/content")
                    .or_else(|| val.pointer("/choices/0/message/content"))
                    .and_then(|v| v.as_str())
                && !tok.is_empty()
            {
                accumulated.push_str(tok);
                on_token(tok);
            }
            if cancel.load(Ordering::Relaxed) {
                cancelled = true;
                return false;
            }
            true
        },
    )?;

    if cancel.load(Ordering::Relaxed) {
        cancelled = true;
    }
    Ok((accumulated, cancelled))
}

/// Parses an explicit user-configured Home Box HTTP URL (`http://host:port`) into `(host, port)`.
fn parse_home_box_host_port(base_url: &str) -> Result<(String, u16), String> {
    let trimmed = base_url.trim().trim_end_matches('/');
    let rest = trimmed
        .strip_prefix("http://")
        .ok_or_else(|| "Home Box URL must start with http:// (LAN or Tailscale address).".to_string())?;
    let authority = rest.split('/').next().unwrap_or("").trim();
    if authority.is_empty() {
        return Err("Home Box URL is missing a hostname or IP address.".into());
    }
    if let Some((h, p_str)) = authority.rsplit_once(':')
        && !h.is_empty()
        && let Ok(port) = p_str.parse::<u16>()
    {
        return Ok((h.to_string(), port));
    }
    Ok((authority.to_string(), 80))
}

/// Probes a user-configured Home Box (`vahren-node`) for available LAN GPU models (`GET /v1/ai/models`).
pub fn probe_home_box_ai(base_url: &str) -> Result<LocalAiStatus, String> {
    let (host, port) = parse_home_box_host_port(base_url)?;
    let mut stream = TcpStream::connect((host.as_str(), port))
        .map_err(|e| format!("Could not reach Home Box at {host}:{port}: {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(4)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(4)));
    let req = format!(
        "GET /v1/ai/models HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n\r\n"
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("Home Box AI probe write failed: {e}"))?;
    let mut raw = Vec::new();
    let _ = stream.read_to_end(&mut raw);
    let text = String::from_utf8_lossy(&raw);
    let (_, body) = text
        .split_once("\r\n\r\n")
        .ok_or_else(|| "Malformed HTTP response from Home Box AI probe.".to_string())?;
    serde_json::from_str::<LocalAiStatus>(body)
        .map_err(|e| format!("Invalid Home Box AI status JSON: {e}"))
}

/// Streams a multi-turn private chat completion from the user's own Home Box (`vahren-node`)
/// over LAN / Tailscale (`POST /v1/ai/chat`, NDJSON streaming) with zero cloud dependency.
pub fn stream_home_box_chat_messages(
    base_url: &str,
    system_prompt: &str,
    turns: &[ChatTurn],
    preferred_model: Option<&str>,
    cancel: &AtomicBool,
    mut on_token: impl FnMut(&str),
) -> Result<LocalChatCompletion, String> {
    let (host, port) = parse_home_box_host_port(base_url)?;
    let mut stream = TcpStream::connect((host.as_str(), port))
        .map_err(|e| format!("Could not reach Home Box GPU at {host}:{port}: {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(180)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));

    let req_body = serde_json::json!({
        "system_prompt": system_prompt,
        "model": preferred_model,
        "messages": turns,
    })
    .to_string();
    let body_bytes = req_body.as_bytes();
    let mut wire = format!(
        "POST /v1/ai/chat HTTP/1.1\r\nHost: {host}:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body_bytes.len()
    )
    .into_bytes();
    wire.extend_from_slice(body_bytes);
    stream
        .write_all(&wire)
        .map_err(|e| format!("Home Box AI request write failed: {e}"))?;
    let _ = stream.flush();

    let mut reader = BufReader::new(stream);
    let mut status_line = String::new();
    reader
        .read_line(&mut status_line)
        .map_err(|e| format!("Home Box AI header read failed: {e}"))?;
    let status_code: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    if !(200..300).contains(&status_code) {
        return Err(format!("Home Box AI returned HTTP {status_code}."));
    }
    loop {
        let mut hdr = String::new();
        let n = reader.read_line(&mut hdr).unwrap_or(0);
        if n == 0 || hdr == "\r\n" || hdr == "\n" {
            break;
        }
    }

    let mut accumulated = String::new();
    let mut model = preferred_model.unwrap_or("home-box-llm").to_string();
    let mut engine = format!("home-box ({host}:{port})");
    let mut cancelled = false;

    let mut line = String::new();
    while !cancel.load(Ordering::Relaxed) {
        line.clear();
        let n = reader.read_line(&mut line).unwrap_or(0);
        if n == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
            if let Some(err) = val.get("error").and_then(|e| e.as_str()) {
                return Err(format!("Home Box AI error: {err}"));
            }
            if let Some(tok) = val.get("token").and_then(|t| t.as_str())
                && !tok.is_empty()
            {
                accumulated.push_str(tok);
                on_token(tok);
            }
            if val.get("done").and_then(|d| d.as_bool()).unwrap_or(false) {
                if let Some(m) = val.get("model").and_then(|m| m.as_str()) {
                    model = m.to_string();
                }
                if let Some(e) = val.get("engine").and_then(|e| e.as_str()) {
                    engine = e.to_string();
                }
                break;
            }
        }
    }
    if cancel.load(Ordering::Relaxed) {
        cancelled = true;
    }
    if accumulated.trim().is_empty() && !cancelled {
        return Err("Home Box GPU returned an empty response.".into());
    }
    Ok(LocalChatCompletion {
        engine,
        model,
        response: accumulated.trim().to_string(),
        cancelled,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppleFoundationStatus {
    pub available: bool,
    pub detail: String,
}

/// Probes the bundled `vahren-apple-ai` helper for native macOS 26+ Apple On-Device Foundation Models
/// (strictly `SystemLanguageModel.default`, zero cloud, zero bytes downloaded).
pub fn probe_macos_apple_foundation() -> AppleFoundationStatus {
    let Some(bin) = crate::local_models::find_helper_binary("vahren-apple-ai") else {
        return AppleFoundationStatus {
            available: false,
            detail: "Apple On-Device Model helper is available in the bundled macOS app on macOS 26+."
                .into(),
        };
    };
    let output = std::process::Command::new(bin)
        .arg("status")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .output();
    match output {
        Ok(out) if out.status.success() => {
            serde_json::from_slice::<AppleFoundationStatus>(&out.stdout).unwrap_or(
                AppleFoundationStatus {
                    available: false,
                    detail: "Could not read Apple On-Device Model status.".into(),
                },
            )
        }
        _ => AppleFoundationStatus {
            available: false,
            detail: "Apple On-Device Model is unavailable on this macOS version.".into(),
        },
    }
}

/// Streams a private multi-turn chat reply directly from macOS 26+ Apple On-Device Foundation Models
/// via the bundled `vahren-apple-ai` helper over stdin/stdout (zero network, instant startup).
pub fn stream_macos_apple_foundation_chat(
    system_prompt: &str,
    turns: &[ChatTurn],
    cancel: &AtomicBool,
    mut on_token: impl FnMut(&str),
) -> Result<LocalChatCompletion, String> {
    let bin = crate::local_models::find_helper_binary("vahren-apple-ai").ok_or_else(|| {
        "Apple On-Device Model helper is not bundled in this build. Use a downloaded Qwen 3 model or custom .gguf instead.".to_string()
    })?;
    let mut child = std::process::Command::new(bin)
        .arg("chat")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed starting Apple On-Device Model helper: {e}"))?;

    let req_json = serde_json::json!({
        "system_prompt": system_prompt,
        "messages": turns,
    })
    .to_string();

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(req_json.as_bytes())
            .map_err(|e| format!("Failed writing request to Apple On-Device Model: {e}"))?;
    }

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Apple On-Device Model helper stdout unavailable.".to_string())?;
    let mut reader = BufReader::new(stdout);
    let mut accumulated = String::new();
    let mut model = "Apple On-Device Model".to_string();
    let mut engine = "apple-foundation-models (macOS offline)".to_string();
    let mut cancelled = false;
    let mut line = String::new();

    loop {
        if cancel.load(Ordering::Relaxed) {
            cancelled = true;
            let _ = child.kill();
            break;
        }
        line.clear();
        let n = reader.read_line(&mut line).unwrap_or(0);
        if n == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
            if let Some(err) = val.get("error").and_then(|e| e.as_str())
                && !err.is_empty()
            {
                let _ = child.wait();
                return Err(err.to_string());
            }
            if let Some(tok) = val.get("token").and_then(|t| t.as_str())
                && !tok.is_empty()
            {
                accumulated.push_str(tok);
                on_token(tok);
            }
            if val.get("done").and_then(|d| d.as_bool()).unwrap_or(false) {
                if let Some(m) = val.get("model").and_then(|m| m.as_str()) {
                    model = m.to_string();
                }
                if let Some(e) = val.get("engine").and_then(|e| e.as_str()) {
                    engine = e.to_string();
                }
                break;
            }
        }
    }
    let _ = child.wait();

    if cancel.load(Ordering::Relaxed) {
        cancelled = true;
    }
    if accumulated.trim().is_empty() && !cancelled {
        return Err("Apple On-Device Model returned an empty reply.".into());
    }
    Ok(LocalChatCompletion {
        engine,
        model,
        response: accumulated.trim().to_string(),
        cancelled,
    })
}

fn stream_ollama_generate(
    port: u16,
    model: &str,
    system_prompt: &str,
    user_prompt: &str,
    cancel: &AtomicBool,
    on_token: &mut impl FnMut(&str),
) -> Result<(String, bool), String> {
    let req_json = serde_json::json!({
        "model": model,
        "system": system_prompt,
        "prompt": user_prompt,
        "stream": true,
        "options": { "temperature": 0.4 }
    });
    let mut accumulated = String::new();
    let mut cancelled = false;

    loopback_stream_lines(port, "/api/generate", &req_json.to_string(), cancel, |line| {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return true;
        }
        if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
            if let Some(tok) = val.get("response").and_then(|v| v.as_str())
                && !tok.is_empty()
            {
                accumulated.push_str(tok);
                on_token(tok);
            }
            if val.get("done").and_then(|d| d.as_bool()).unwrap_or(false) {
                return false;
            }
        }
        if cancel.load(Ordering::Relaxed) {
            cancelled = true;
            return false;
        }
        true
    })?;

    if cancel.load(Ordering::Relaxed) {
        cancelled = true;
    }
    Ok((accumulated, cancelled))
}

fn stream_openai_chat(
    port: u16,
    model: &str,
    system_prompt: &str,
    user_prompt: &str,
    cancel: &AtomicBool,
    on_token: &mut impl FnMut(&str),
) -> Result<(String, bool), String> {
    let req_json = serde_json::json!({
        "model": model,
        "temperature": 0.4,
        "stream": true,
        "messages": [
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": user_prompt }
        ]
    });
    let mut accumulated = String::new();
    let mut cancelled = false;

    loopback_stream_lines(
        port,
        "/v1/chat/completions",
        &req_json.to_string(),
        cancel,
        |line| {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                return true;
            }
            // Handle both SSE (`data: {...}`) and direct single-JSON non-streaming fallback
            let json_str = trimmed.strip_prefix("data:").map(str::trim).unwrap_or(trimmed);
            if json_str == "[DONE]" {
                return false;
            }
            if let Ok(val) = serde_json::from_str::<Value>(json_str)
                && let Some(tok) = val
                    .pointer("/choices/0/delta/content")
                    .or_else(|| val.pointer("/choices/0/message/content"))
                    .and_then(|v| v.as_str())
                && !tok.is_empty()
            {
                accumulated.push_str(tok);
                on_token(tok);
            }
            if cancel.load(Ordering::Relaxed) {
                cancelled = true;
                return false;
            }
            true
        },
    )?;

    if cancel.load(Ordering::Relaxed) {
        cancelled = true;
    }
    Ok((accumulated, cancelled))
}

/// Streams HTTP/1.1 response lines strictly over IPv4 `127.0.0.1:<port>`,
/// handling both `Transfer-Encoding: chunked` and plain streaming bodies.
fn loopback_stream_lines(
    port: u16,
    path: &str,
    json_body: &str,
    cancel: &AtomicBool,
    mut on_line: impl FnMut(&str) -> bool,
) -> Result<(), String> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(2))
        .map_err(|e| format!("Loopback 127.0.0.1:{port} unreachable: {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(180)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));

    let body_bytes = json_body.as_bytes();
    let mut wire = format!(
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body_bytes.len()
    )
    .into_bytes();
    wire.extend_from_slice(body_bytes);

    stream
        .write_all(&wire)
        .map_err(|e| format!("Loopback write failed: {e}"))?;
    stream
        .flush()
        .map_err(|e| format!("Loopback flush failed: {e}"))?;

    let mut reader = BufReader::new(stream);
    let mut status_line = String::new();
    reader
        .read_line(&mut status_line)
        .map_err(|e| format!("Loopback header read failed: {e}"))?;
    let status_code: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    if !(200..300).contains(&status_code) {
        return Err(format!("Loopback AI server returned HTTP {status_code}"));
    }

    let mut is_chunked = false;
    loop {
        let mut hdr = String::new();
        let n = reader
            .read_line(&mut hdr)
            .map_err(|e| format!("Header read error: {e}"))?;
        if n == 0 || hdr == "\r\n" || hdr == "\n" {
            break;
        }
        let lower = hdr.to_ascii_lowercase();
        if lower.starts_with("transfer-encoding:") && lower.contains("chunked") {
            is_chunked = true;
        }
    }

    const MAX_CHUNK_BYTES: usize = 256 * 1024;
    const MAX_STREAM_BYTES: usize = 2 * 1024 * 1024;

    if !is_chunked {
        let mut line = String::new();
        let mut total = 0usize;
        while !cancel.load(Ordering::Relaxed) {
            line.clear();
            let n = reader.read_line(&mut line).unwrap_or(0);
            if n == 0 {
                break;
            }
            total = total.saturating_add(n);
            if total > MAX_STREAM_BYTES {
                return Err("Loopback AI stream exceeded maximum response size".into());
            }
            if !on_line(&line) {
                break;
            }
        }
        return Ok(());
    }

    // Chunked transfer streaming decoder emitting complete lines as chunks arrive
    let mut line_buf = String::new();
    let mut total = 0usize;
    while !cancel.load(Ordering::Relaxed) {
        let mut size_line = String::new();
        let n = reader.read_line(&mut size_line).unwrap_or(0);
        if n == 0 {
            break;
        }
        let size_hex = size_line.split(';').next().unwrap_or("").trim();
        let Ok(chunk_size) = usize::from_str_radix(size_hex, 16) else {
            break;
        };
        if chunk_size == 0 {
            break;
        }
        if chunk_size > MAX_CHUNK_BYTES {
            return Err("Loopback AI chunk exceeded safe size cap".into());
        }
        total = total.saturating_add(chunk_size);
        if total > MAX_STREAM_BYTES {
            return Err("Loopback AI stream exceeded maximum response size".into());
        }
        let mut chunk = vec![0u8; chunk_size];
        if reader.read_exact(&mut chunk).is_err() {
            break;
        }
        // Consume trailing CRLF after chunk payload
        let mut crlf = [0u8; 2];
        let _ = reader.read_exact(&mut crlf);

        line_buf.push_str(&String::from_utf8_lossy(&chunk));
        while let Some(pos) = line_buf.find('\n') {
            let line: String = line_buf.drain(..=pos).collect();
            if !on_line(&line) {
                return Ok(());
            }
        }
    }
    if !line_buf.trim().is_empty() {
        let _ = on_line(&line_buf);
    }
    Ok(())
}

fn choose_model(models: &[String], preferred: Option<&str>) -> Option<String> {
    if let Some(pref) = preferred
        && let Some(found) = models.iter().find(|m| m.as_str() == pref)
    {
        return Some(found.clone());
    }
    models.first().cloned()
}

fn parse_loopback_port(endpoint: &str) -> Option<u16> {
    endpoint.rsplit(':').next()?.parse().ok()
}

fn build_transparent_offline_reflection(
    _title: &str,
    body: &str,
    lens: ReflectionLens,
) -> AiReflection {
    let lower = body.to_lowercase();

    let mut prompts = Vec::new();
    match lens {
        ReflectionLens::ClarifyDecision => {
            prompts.push("What is the smallest low-stakes step you could try this week to learn more without locking yourself in?");
            prompts.push("If you knew you wouldn't disappoint anyone, which direction would feel most honest?");
            if lower.contains("money") || lower.contains("job") || lower.contains("work") || lower.contains("time") {
                prompts.push("Which constraint here is truly fixed, and which one is an assumption you haven't tested yet?");
            }
        }
        ReflectionLens::Socratic => {
            prompts.push("If someone you trusted deeply wrote these exact words to you, what honest question would you ask them first?");
            prompts.push("What part of this situation are you carrying alone that doesn't actually belong solely on your shoulders?");
        }
        ReflectionLens::QuietMirror => {
            if lower.contains("grief") || lower.contains("miss") || lower.contains("loss") || lower.contains("sad") || lower.contains("cry") {
                prompts.push("What concrete support do you need most tonight, without trying to solve everything at once?");
            }
            if lower.contains("worry") || lower.contains("anxious") || lower.contains("stress") || lower.contains("overwhelm") || lower.contains("tired") {
                prompts.push("Which piece of this is actually within your control this week, and what can you set aside until tomorrow?");
            }
            if lower.contains("grateful") || lower.contains("thankful") || lower.contains("happy") || lower.contains("relief") {
                prompts.push("What specific detail from today do you want your future self to remember?");
            }
            if lower.contains('?') {
                prompts.push("You asked an open question here: what becomes clearer if you defer solving it until tomorrow?");
            }
            if prompts.is_empty() {
                prompts.push("Re-read the first and last sentence of what you just wrote: which part feels truest right now?");
                prompts.push("If you could drop one non-essential task before tomorrow, what would it be?");
            }
        }
    }

    let response = prompts
        .iter()
        .map(|p| format!("• {p}"))
        .collect::<Vec<_>>()
        .join("\n\n");

    AiReflection {
        created_at: unix_timestamp_secs(),
        engine: "guided-reflection".into(),
        model: "Built-in Guided Prompts".into(),
        prompt_summary: lens.label().into(),
        response,
    }
}

fn loopback_http_request(
    port: u16,
    method: &str,
    path: &str,
    json_body: Option<&str>,
    connect_timeout: Duration,
    io_timeout: Duration,
) -> Result<String, String> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&addr, connect_timeout)
        .map_err(|e| format!("Loopback 127.0.0.1:{port} unreachable: {e}"))?;
    let _ = stream.set_read_timeout(Some(io_timeout));
    let _ = stream.set_write_timeout(Some(io_timeout));

    let body_bytes = json_body.unwrap_or("").as_bytes();
    let mut wire = if json_body.is_some() {
        format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body_bytes.len()
        )
        .into_bytes()
    } else {
        format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
        )
        .into_bytes()
    };
    wire.extend_from_slice(body_bytes);

    stream
        .write_all(&wire)
        .map_err(|e| format!("Loopback write failed: {e}"))?;
    stream
        .flush()
        .map_err(|e| format!("Loopback flush failed: {e}"))?;

    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .map_err(|e| format!("Loopback read failed: {e}"))?;

    parse_http_response(&raw)
}

fn parse_http_response(raw: &[u8]) -> Result<String, String> {
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| "Malformed HTTP response from loopback server".to_string())?;

    let header_str = String::from_utf8_lossy(&raw[..split]);
    let status_line = header_str.lines().next().unwrap_or_default();
    let status_code: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    if !(200..300).contains(&status_code) {
        return Err(format!("Loopback AI server returned HTTP {status_code}"));
    }

    let is_chunked = header_str.lines().any(|line| {
        let lower = line.to_ascii_lowercase();
        lower.starts_with("transfer-encoding:") && lower.contains("chunked")
    });

    let body_slice = &raw[split + 4..];
    let decoded_bytes = if is_chunked {
        decode_chunked_body(body_slice)?
    } else {
        body_slice.to_vec()
    };

    String::from_utf8(decoded_bytes)
        .map_err(|e| format!("Non-UTF-8 body from local AI server: {e}"))
}

fn decode_chunked_body(mut data: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    while let Some(crlf) = data.windows(2).position(|w| w == b"\r\n") {
        let size_str = std::str::from_utf8(&data[..crlf])
            .map_err(|_| "Invalid chunk size encoding".to_string())?
            .split(';')
            .next()
            .unwrap_or("")
            .trim();
        let size = usize::from_str_radix(size_str, 16)
            .map_err(|_| format!("Invalid chunk hex size: {size_str}"))?;
        data = &data[crlf + 2..];
        if size == 0 {
            break;
        }
        if data.len() < size {
            return Err("Truncated chunked HTTP response".into());
        }
        out.extend_from_slice(&data[..size]);
        data = &data[size..];
        if data.starts_with(b"\r\n") {
            data = &data[2..];
        }
    }
    Ok(out)
}
