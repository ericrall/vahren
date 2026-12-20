//! Encrypted Multi-Turn Private Chat Codec (`VHRNCHAT1`) for Vahren.
//!
//! Stores each multi-turn private LLM conversation as a structured `VHRNCHAT1` payload inside
//! Vahren's existing 512-byte padded `XChaCha20-Poly1305` `records` table (`CHAMBER_INNER_HEARTH`,
//! tag `__vahren_chat__`). By construction this preserves:
//! - 100% forensic uniformity (`vahren-cli inspect` sees identical 512B padded rows),
//! - Zero-migration Mac <-> iPhone E2EE sync over existing `.vframe` iCloud Drive & Home Box streams,
//! - Travel Decoy isolation, Assume-Spyware 1-thread-in-RAM protection, Re-Key crypto-shredding,
//!   and selective `.vahren-counsel` attorney/clinician handoffs.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::crypto::{format_iso_utc, new_record_id};
use crate::store::{JournalRecord, unix_timestamp_secs};

/// Magic prefix distinguishing an encrypted `VHRNCHAT1` chat thread body from a plain note body.
pub const CHAT_THREAD_PREFIX: &str = "<!--VHRNCHAT1-->";

/// Internal tag marking a `JournalRecord` as a multi-turn private chat thread.
pub const CHAT_THREAD_TAG: &str = "__vahren_chat__";

/// Record ID prefix for native encrypted chat threads.
pub const CHAT_RECORD_ID_PREFIX: &str = "chat-";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatRole {
    User,
    Assistant,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatInferenceTier {
    OnDeviceSilicon,
    AppleFoundation,
    HomeBoxLan,
    ConfidentialBurst,
    Imported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatCitation {
    pub record_id: String,
    pub title: String,
    pub snippet: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: String,
    pub role: ChatRole,
    pub content: String,
    pub created_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<ChatInferenceTier>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub citations: Vec<ChatCitation>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatThreadPayload {
    pub format: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_hint: Option<String>,
    #[serde(default)]
    pub use_vault_memory: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pinned_record_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_external_id: Option<String>,
    #[serde(default)]
    pub messages: Vec<ChatMessage>,
}

impl Default for ChatThreadPayload {
    fn default() -> Self {
        Self {
            format: "VHRNCHAT1".to_string(),
            model_hint: None,
            use_vault_memory: false,
            pinned_record_ids: Vec::new(),
            source_external_id: None,
            messages: Vec::new(),
        }
    }
}

/// Lightweight metadata list item returned to UI (bodies omitted in High-Isolation mode).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatThreadSummary {
    pub id: String,
    pub title: String,
    pub created_at: u64,
    pub updated_at: u64,
    pub message_count: usize,
    pub preview: String,
    pub last_model: Option<String>,
    pub last_tier: Option<ChatInferenceTier>,
    pub use_vault_memory: bool,
    pub pinned_count: usize,
    pub tags: Vec<String>,
    pub trashed_at: Option<u64>,
    #[serde(default)]
    pub pbee_sealed: bool,
}

/// Complete decrypted thread returned when the user opens a single conversation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatThreadView {
    pub id: String,
    pub title: String,
    pub created_at: u64,
    pub updated_at: u64,
    pub tags: Vec<String>,
    pub trashed_at: Option<u64>,
    #[serde(default)]
    pub pbee_sealed: bool,
    pub payload: ChatThreadPayload,
}

/// Result returned after completing a streamed private AI chat turn.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatTurnResult {
    pub thread: ChatThreadView,
    pub assistant_message: ChatMessage,
    pub cancelled: bool,
    pub engine: String,
}

pub fn new_chat_thread_id() -> String {
    format!("{CHAT_RECORD_ID_PREFIX}{}", new_record_id())
}

pub fn new_chat_message_id() -> String {
    format!("msg-{}", new_record_id())
}

pub fn is_chat_record(rec: &JournalRecord) -> bool {
    rec.id.starts_with(CHAT_RECORD_ID_PREFIX)
        || rec.tags.iter().any(|t| t == CHAT_THREAD_TAG)
        || rec.body.starts_with(CHAT_THREAD_PREFIX)
}

pub fn is_chat_body(body: &str) -> bool {
    body.starts_with(CHAT_THREAD_PREFIX)
}

pub fn encode_chat_thread_body(payload: &ChatThreadPayload) -> Result<String, String> {
    let json = serde_json::to_string(payload)
        .map_err(|e| format!("Failed encoding chat thread payload: {e}"))?;
    Ok(format!("{CHAT_THREAD_PREFIX}{json}"))
}

pub fn decode_chat_thread_body(body: &str) -> Option<ChatThreadPayload> {
    let rest = body.strip_prefix(CHAT_THREAD_PREFIX)?;
    let parsed: ChatThreadPayload = serde_json::from_str(rest).ok()?;
    if parsed.format != "VHRNCHAT1" {
        return None;
    }
    Some(parsed)
}

/// Deterministically merges two concurrent revisions of the same `VHRNCHAT1` chat thread by
/// unioning messages keyed by `message.id` and sorting by `(created_at, id)`. Guarantees zero
/// lost turns when Mac and iPhone append messages while offline.
pub fn merge_chat_threads(a: &ChatThreadPayload, b: &ChatThreadPayload) -> ChatThreadPayload {
    let mut by_id: BTreeMap<String, ChatMessage> = BTreeMap::new();
    for msg in a.messages.iter().chain(b.messages.iter()) {
        by_id
            .entry(msg.id.clone())
            .and_modify(|existing| {
                // Keep the longer/richer version if the same message ID was partially written
                if msg.content.len() > existing.content.len()
                    || (msg.content.len() == existing.content.len()
                        && msg.created_at > existing.created_at)
                {
                    *existing = msg.clone();
                }
            })
            .or_insert_with(|| msg.clone());
    }
    let mut messages: Vec<ChatMessage> = by_id.into_values().collect();
    messages.sort_by(|x, y| x.created_at.cmp(&y.created_at).then_with(|| x.id.cmp(&y.id)));

    let mut pinned: BTreeSet<String> = BTreeSet::new();
    for id in a.pinned_record_ids.iter().chain(b.pinned_record_ids.iter()) {
        pinned.insert(id.clone());
    }

    ChatThreadPayload {
        format: "VHRNCHAT1".to_string(),
        model_hint: b.model_hint.clone().or_else(|| a.model_hint.clone()),
        use_vault_memory: a.use_vault_memory || b.use_vault_memory,
        pinned_record_ids: pinned.into_iter().collect(),
        source_external_id: a
            .source_external_id
            .clone()
            .or_else(|| b.source_external_id.clone()),
        messages,
    }
}

/// Attempts to merge two serialized `VHRNCHAT1` bodies; returns `None` if either is not a chat body.
pub fn try_merge_chat_bodies(body_a: &str, body_b: &str) -> Option<String> {
    let pa = decode_chat_thread_body(body_a)?;
    let pb = decode_chat_thread_body(body_b)?;
    let merged = merge_chat_threads(&pa, &pb);
    encode_chat_thread_body(&merged).ok()
}

/// Converts a `JournalRecord` containing a `VHRNCHAT1` body into a UI summary.
pub fn summarize_chat_record(rec: &JournalRecord, redact_preview: bool) -> ChatThreadSummary {
    let payload = decode_chat_thread_body(&rec.body).unwrap_or_default();
    let last_msg = payload.messages.last();
    let preview = if redact_preview {
        String::new()
    } else {
        last_msg
            .map(|m| {
                let single_line = m.content.replace('\n', " ");
                let trimmed = single_line.trim();
                let mut s: String = trimmed.chars().take(120).collect();
                if trimmed.chars().count() > 120 {
                    s.push_str("...");
                }
                s
            })
            .unwrap_or_else(|| "Empty conversation".to_string())
    };
    let last_assistant = payload
        .messages
        .iter()
        .rev()
        .find(|m| m.role == ChatRole::Assistant);
    let visible_tags: Vec<String> = rec
        .tags
        .iter()
        .filter(|t| t.as_str() != CHAT_THREAD_TAG)
        .cloned()
        .collect();

    ChatThreadSummary {
        id: rec.id.clone(),
        title: rec.title.clone(),
        created_at: rec.created_at,
        updated_at: rec.updated_at,
        message_count: payload.messages.len(),
        preview,
        last_model: last_assistant
            .and_then(|m| m.model.clone())
            .or(payload.model_hint),
        last_tier: last_assistant.and_then(|m| m.tier),
        use_vault_memory: payload.use_vault_memory,
        pinned_count: payload.pinned_record_ids.len(),
        tags: visible_tags,
        trashed_at: rec.trashed_at,
        pbee_sealed: rec.pbee_sealed,
    }
}

/// Converts a `JournalRecord` into a full `ChatThreadView`.
pub fn view_chat_record(rec: &JournalRecord) -> ChatThreadView {
    let payload = decode_chat_thread_body(&rec.body).unwrap_or_default();
    let visible_tags: Vec<String> = rec
        .tags
        .iter()
        .filter(|t| t.as_str() != CHAT_THREAD_TAG)
        .cloned()
        .collect();
    ChatThreadView {
        id: rec.id.clone(),
        title: rec.title.clone(),
        created_at: rec.created_at,
        updated_at: rec.updated_at,
        tags: visible_tags,
        trashed_at: rec.trashed_at,
        pbee_sealed: rec.pbee_sealed,
        payload,
    }
}

/// Renders a `VHRNCHAT1` thread as clean, human-readable Markdown for Sovereign exports and
/// `.vahren-counsel` sealed attorney/clinician handoff packets.
pub fn render_chat_thread_markdown(title: &str, payload: &ChatThreadPayload) -> String {
    let mut out = String::new();
    out.push_str(&format!("# {title}\n\n"));
    for msg in &payload.messages {
        let speaker = match msg.role {
            ChatRole::User => "You",
            ChatRole::Assistant => "Vahren Private AI",
            ChatRole::System => "System",
        };
        let ts = format_iso_utc(msg.created_at);
        let model_tag = msg
            .model
            .as_deref()
            .map(|m| format!(" ({m})"))
            .unwrap_or_default();
        out.push_str(&format!("### {speaker}{model_tag} · {ts}\n\n"));
        out.push_str(msg.content.trim());
        out.push_str("\n\n");
        if !msg.citations.is_empty() {
            let cites: Vec<String> = msg.citations.iter().map(|c| c.title.clone()).collect();
            out.push_str(&format!("*Private Vault Sources: {}*\n\n", cites.join(", ")));
        }
        out.push_str("---\n\n");
    }
    out
}

/// Builds a concise default thread title from the first user prompt when the thread is untitled.
pub fn derive_thread_title_from_prompt(prompt: &str) -> String {
    let clean = prompt.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = clean.trim();
    if trimmed.is_empty() {
        return "Private Chat".to_string();
    }
    let mut title: String = trimmed.chars().take(54).collect();
    if trimmed.chars().count() > 54 {
        title.push_str("...");
    }
    title
}

/// Helper for constructing a new user or assistant `ChatMessage`.
pub fn make_chat_message(
    role: ChatRole,
    content: String,
    model: Option<String>,
    tier: Option<ChatInferenceTier>,
    citations: Vec<ChatCitation>,
) -> ChatMessage {
    ChatMessage {
        id: new_chat_message_id(),
        role,
        content,
        created_at: unix_timestamp_secs(),
        model,
        tier,
        citations,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vhrnchat1_roundtrip_and_deterministic_concurrent_merge() {
        let m1 = ChatMessage {
            id: "msg-1".into(),
            role: ChatRole::User,
            content: "Review my employment agreement non-compete clause.".into(),
            created_at: 1_760_000_000,
            model: None,
            tier: None,
            citations: Vec::new(),
        };
        let m2_mac = ChatMessage {
            id: "msg-2-mac".into(),
            role: ChatRole::Assistant,
            content: "Clause 7.2 appears overbroad under California law.".into(),
            created_at: 1_760_000_010,
            model: Some("Qwen3-8B-Q4_K_M".into()),
            tier: Some(ChatInferenceTier::OnDeviceSilicon),
            citations: vec![ChatCitation {
                record_id: "rec-1".into(),
                title: "Offer Letter".into(),
                snippet: "Non-compete duration 24 months".into(),
            }],
        };
        let m3_ios = ChatMessage {
            id: "msg-3-ios".into(),
            role: ChatRole::User,
            content: "Draft 3 questions for my employment attorney.".into(),
            created_at: 1_760_000_025,
            model: None,
            tier: None,
            citations: Vec::new(),
        };

        let mac_payload = ChatThreadPayload {
            format: "VHRNCHAT1".into(),
            model_hint: Some("Qwen3-8B-Q4_K_M".into()),
            use_vault_memory: true,
            pinned_record_ids: vec!["rec-1".into()],
            source_external_id: None,
            messages: vec![m1.clone(), m2_mac.clone()],
        };
        let ios_payload = ChatThreadPayload {
            format: "VHRNCHAT1".into(),
            model_hint: None,
            use_vault_memory: false,
            pinned_record_ids: vec!["rec-2".into()],
            source_external_id: None,
            messages: vec![m1.clone(), m3_ios.clone()],
        };

        let encoded_mac = encode_chat_thread_body(&mac_payload).unwrap();
        let encoded_ios = encode_chat_thread_body(&ios_payload).unwrap();
        assert!(is_chat_body(&encoded_mac));
        assert_eq!(decode_chat_thread_body(&encoded_mac), Some(mac_payload.clone()));

        let merged_ab = merge_chat_threads(&mac_payload, &ios_payload);
        let merged_ba = merge_chat_threads(&ios_payload, &mac_payload);
        assert_eq!(merged_ab.messages, merged_ba.messages);
        assert_eq!(merged_ab.messages.len(), 3);
        assert_eq!(merged_ab.messages[0].id, "msg-1");
        assert_eq!(merged_ab.messages[1].id, "msg-2-mac");
        assert_eq!(merged_ab.messages[2].id, "msg-3-ios");
        assert_eq!(merged_ab.pinned_record_ids, vec!["rec-1", "rec-2"]);
        assert!(merged_ab.use_vault_memory);

        let merged_body = try_merge_chat_bodies(&encoded_mac, &encoded_ios).unwrap();
        let decoded = decode_chat_thread_body(&merged_body).unwrap();
        assert_eq!(decoded.messages.len(), 3);

        let md = render_chat_thread_markdown("Employment Review", &decoded);
        assert!(md.contains("Clause 7.2 appears overbroad"));
        assert!(md.contains("Private Vault Sources: Offer Letter"));
    }
}
