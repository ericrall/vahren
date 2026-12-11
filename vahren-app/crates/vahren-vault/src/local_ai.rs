//! Strictly loopback-only (`127.0.0.1`) Local AI reflection client for Vahren `v0.1`.
//!
//! Security guarantee by construction:
//! - Uses `std::net::TcpStream` bound directly to IPv4 loopback `[127, 0, 0, 1]`.
//! - Performs ZERO DNS lookups, ZERO TLS handshakes, and has ZERO external network capability.
//! - Auto-detects local Ollama (`127.0.0.1:11434`) or OpenAI-compatible local servers
//!   (`llama-server` on `8080`, LM Studio / MLX on `1234`), automatically filtering out
//!   non-chat embedding models (`*embed*`, `bge-*`, `minilm`).
//! - When no local model daemon is running, returns a transient offline reflection guide
//!   (`is_real_llm = false`) so instructional text NEVER pollutes the user's encrypted journal.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::store::{AiReflection, unix_timestamp_secs};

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
            openai_compat_ports: vec![8080, 1234],
            preferred_model: None,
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
    pub reflection: AiReflection,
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
    // 1. Check Ollama on 127.0.0.1:<ollama_port>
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

    // 2. Check OpenAI-compatible local servers (llama.cpp / LM Studio / MLX) on 127.0.0.1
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

            let active_model = choose_model(&models, config.preferred_model.as_deref())
                .or_else(|| Some("local-model".to_string()));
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
        guidance: "No local chat model detected on 127.0.0.1 (ports 11434, 8080, 1234). Vahren never calls cloud APIs; run `ollama serve && ollama pull llama3.2` for local neural reflections, or view offline reflective prompts.".into(),
    }
}

/// Generates a quiet, private reflection on a journal entry strictly via `127.0.0.1` loopback.
/// When no local model is running, returns `is_real_llm: false` so the UI displays a clean
/// transient guide without polluting the saved journal record.
pub fn generate_quiet_reflection(
    title: &str,
    body: &str,
    config: &LocalAiConfig,
) -> Result<GeneratedReflection, String> {
    let status = probe_local_ai(config);
    let system_prompt = "You are a calm, respectful, strictly offline private reflection companion inside Vahren Inner Hearth. Offer 2–3 brief, grounded observations and 1 gentle open-ended question to help the writer think clearly. Never be preachy, never mention being an AI, and keep the response under 110 words.";
    let user_prompt = format!("Entry title: {title}\n\nJournal entry:\n{body}");

    match status.kind {
        LocalAiKind::Ollama => {
            let model = status
                .active_model
                .unwrap_or_else(|| "llama3.2".to_string());
            let req_json = serde_json::json!({
                "model": model,
                "system": system_prompt,
                "prompt": user_prompt,
                "stream": false,
                "options": { "temperature": 0.4 }
            });
            let resp_body = loopback_http_request(
                config.ollama_port,
                "POST",
                "/api/generate",
                Some(&req_json.to_string()),
                Duration::from_secs(2),
                Duration::from_secs(45),
            )?;
            let parsed: Value = serde_json::from_str(&resp_body)
                .map_err(|e| format!("Invalid Ollama JSON response: {e}"))?;
            let text = parsed
                .get("response")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "Ollama returned an empty reflection".to_string())?;

            Ok(GeneratedReflection {
                is_real_llm: true,
                reflection: AiReflection {
                    created_at: unix_timestamp_secs(),
                    engine: "ollama (127.0.0.1 loopback)".into(),
                    model,
                    prompt_summary: "Quiet local reflection".into(),
                    response: text,
                },
            })
        }
        LocalAiKind::OpenAiCompat => {
            let port = parse_loopback_port(&status.endpoint).unwrap_or(8080);
            let model = status
                .active_model
                .unwrap_or_else(|| "local-model".to_string());
            let req_json = serde_json::json!({
                "model": model,
                "temperature": 0.4,
                "messages": [
                    { "role": "system", "content": system_prompt },
                    { "role": "user", "content": user_prompt }
                ]
            });
            let resp_body = loopback_http_request(
                port,
                "POST",
                "/v1/chat/completions",
                Some(&req_json.to_string()),
                Duration::from_secs(2),
                Duration::from_secs(45),
            )?;
            let parsed: Value = serde_json::from_str(&resp_body)
                .map_err(|e| format!("Invalid local OpenAI-compatible JSON response: {e}"))?;
            let text = parsed
                .pointer("/choices/0/message/content")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "Local server returned an empty completion".to_string())?;

            Ok(GeneratedReflection {
                is_real_llm: true,
                reflection: AiReflection {
                    created_at: unix_timestamp_secs(),
                    engine: format!("local-llm (127.0.0.1:{port})"),
                    model,
                    prompt_summary: "Quiet local reflection".into(),
                    response: text,
                },
            })
        }
        LocalAiKind::OfflinePrompts => Ok(GeneratedReflection {
            is_real_llm: false,
            reflection: build_transparent_offline_reflection(title, body),
        }),
    }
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

fn build_transparent_offline_reflection(title: &str, body: &str) -> AiReflection {
    let words: Vec<&str> = body.split_whitespace().collect();
    let word_count = words.len();
    let lower = body.to_lowercase();

    let mut prompts = Vec::new();
    if lower.contains('?') {
        prompts.push("You raised an open question here — if you didn't have to decide today, what single small experiment would clarify it?");
    }
    if lower.contains("worry")
        || lower.contains("anxious")
        || lower.contains("stress")
        || lower.contains("afraid")
        || lower.contains("overwhelm")
    {
        prompts.push("Which part of what feels heavy right now is genuinely within your control this week, and which part can be set down for tonight?");
    }
    if lower.contains("family")
        || lower.contains("friend")
        || lower.contains("partner")
        || lower.contains("kids")
        || lower.contains("mom")
        || lower.contains("dad")
    {
        prompts.push("Is there something unsaid here that would be worth sharing directly — or is keeping it quietly for yourself right now what serves you best?");
    }
    if prompts.is_empty() {
        prompts.push("What feels most true in this entry when you re-read the first and last sentences side by side?");
    }

    let response = format!(
        "Offline Reflective Prompt ({word_count} words under \"{title}\" — no local LLM running on 127.0.0.1):\n\n• {}",
        prompts.join("\n• ")
    );

    AiReflection {
        created_at: unix_timestamp_secs(),
        engine: "offline-guide (transient)".into(),
        model: "deterministic-prompts".into(),
        prompt_summary: "Offline reflective prompt".into(),
        response,
    }
}

/// Minimal HTTP/1.1 client strictly restricted to IPv4 loopback `127.0.0.1:<port>`.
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
