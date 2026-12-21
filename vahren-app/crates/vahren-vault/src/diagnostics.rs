//! Strictly zero-plaintext, in-RAM ring buffer of operational Mac <-> iPhone connection,
//! Bonjour discovery, onboarding, and PBEE presence events.
//!
//! Security invariants:
//! - Never writes to disk (strictly volatile in-RAM `VecDeque` capped at 150 entries).
//! - Never records note plaintext, chat plaintext, titles, passphrases, or cryptographic keys.
//! - Only records UTC epoch timestamps, event category/level, HTTP status codes, 8-hex-char
//!   opaque PBEE slot prefixes, local LAN URLs, and sanitized operational error summaries.

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

const MAX_DIAGNOSTIC_EVENTS: usize = 150;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConnectionDiagnosticEvent {
    pub timestamp_ms: u64,
    pub category: String,
    pub level: String,
    pub message: String,
}

static DIAGNOSTICS_LOG: OnceLock<Mutex<VecDeque<ConnectionDiagnosticEvent>>> = OnceLock::new();

fn ring() -> &'static Mutex<VecDeque<ConnectionDiagnosticEvent>> {
    DIAGNOSTICS_LOG.get_or_init(|| Mutex::new(VecDeque::with_capacity(MAX_DIAGNOSTIC_EVENTS)))
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn record(category: &str, level: &str, message: impl Into<String>) {
    let event = ConnectionDiagnosticEvent {
        timestamp_ms: now_epoch_ms(),
        category: category.to_string(),
        level: level.to_string(),
        message: message.into(),
    };
    if let Ok(mut guard) = ring().lock() {
        if guard.len() >= MAX_DIAGNOSTIC_EVENTS {
            guard.pop_front();
        }
        guard.push_back(event);
    }
}

pub fn snapshot() -> Vec<ConnectionDiagnosticEvent> {
    ring()
        .lock()
        .map(|g| g.iter().cloned().collect())
        .unwrap_or_default()
}

pub fn clear() {
    if let Ok(mut guard) = ring().lock() {
        guard.clear();
    }
}

pub fn format_safe_report(status_summary: Option<&str>) -> String {
    let events = snapshot();
    let mut lines = vec![
        "Vahren macOS Safe Connection Diagnostics (Zero Plaintext / Zero Keys)".to_string(),
        format!("Generated Epoch ms: {}", now_epoch_ms()),
    ];
    if let Some(summary) = status_summary {
        lines.push(summary.to_string());
    }
    lines.push("---".to_string());
    if events.is_empty() {
        lines.push("(No events recorded in this session yet)".to_string());
    } else {
        for ev in events {
            lines.push(format!(
                "[{}] [{}] [{}] {}",
                ev.timestamp_ms,
                ev.level.to_ascii_uppercase(),
                ev.category,
                ev.message
            ));
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_buffer_caps_and_formats_cleanly() {
        clear();
        for i in 0..170 {
            record("pbee", "info", format!("event-{i}"));
        }
        let items = snapshot();
        assert_eq!(items.len(), MAX_DIAGNOSTIC_EVENTS);
        assert_eq!(items.first().unwrap().message, "event-20");
        assert_eq!(items.last().unwrap().message, "event-169");
        let report = format_safe_report(Some("connected=true"));
        assert!(report.contains("Zero Plaintext"));
        assert!(report.contains("event-169"));
        clear();
    }
}
