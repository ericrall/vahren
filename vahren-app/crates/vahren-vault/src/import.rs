//! 100% Offline Migration Importers & Guided `Family & Life` Starter Templates.
//!
//! Supports:
//! - Vahren Sovereign JSON round-trip re-import (`vahren-sovereign-export-v1`)
//! - Obsidian / Apple Notes / Markdown folder import (`.md`, `.txt`)
//! - ChatGPT `conversations.json` export import into `Inner Hearth`
//! - Guided `Family & Life` starter cards so new vaults never open to a blank void

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::crypto::{CHAMBER_FAMILY_ESTATE, CHAMBER_INNER_HEARTH, UnlockedKeys, VaultMode};
use crate::export::JsonExportBundle;
use crate::store::{EncryptedStore, JournalRecord, RecordDraft};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportSummary {
    pub source: String,
    pub imported: usize,
    pub skipped_duplicates: usize,
}

/// Re-imports a `vahren-sovereign-export-v1` JSON file cleanly with duplicate-ID skipping.
pub fn import_vahren_json(
    store: &EncryptedStore,
    keys: &UnlockedKeys,
    json_path: &Path,
) -> Result<ImportSummary, String> {
    let raw = fs::read_to_string(json_path)
        .map_err(|e| format!("Failed reading JSON export {}: {e}", json_path.display()))?;
    let bundle: JsonExportBundle =
        serde_json::from_str(&raw).map_err(|e| format!("Invalid Vahren JSON format: {e}"))?;
    if bundle.format != "vahren-sovereign-export-v1" {
        return Err(format!("Unsupported export format: {}", bundle.format));
    }

    let mut existing_ids = HashSet::new();
    let chambers: &[&str] = match keys.mode {
        VaultMode::Real => &[CHAMBER_INNER_HEARTH, CHAMBER_FAMILY_ESTATE],
        VaultMode::Decoy => &["decoy-notes", "decoy-packing", "decoy-recipes"],
    };
    for &ch in chambers {
        let listed = store.list_records(keys, ch)?;
        for r in listed.records.into_iter().chain(listed.trashed_records) {
            existing_ids.insert(r.id);
        }
    }

    let mut imported = 0usize;
    let mut skipped_duplicates = 0usize;

    for rec in bundle.records {
        if !chambers.contains(&rec.chamber.as_str()) {
            continue;
        }
        if existing_ids.contains(&rec.id) {
            skipped_duplicates += 1;
            continue;
        }
        store.upsert_record(
            keys,
            RecordDraft {
                chamber: &rec.chamber,
                existing_id: Some(&rec.id),
                title: rec.title,
                body: rec.body,
                use_pbee: false,
                reflections: rec.reflections,
                tags: rec.tags,
                created_at_override: Some(rec.created_at),
                trashed_at: None,
            },
        )?;
        existing_ids.insert(rec.id);
        imported += 1;
    }

    Ok(ImportSummary {
        source: "Vahren JSON".into(),
        imported,
        skipped_duplicates,
    })
}

/// Imports `.md` and `.txt` files from a local folder (Obsidian vault, Apple Notes export, etc.).
pub fn import_markdown_folder(
    store: &EncryptedStore,
    keys: &UnlockedKeys,
    chamber: &str,
    folder: &Path,
) -> Result<ImportSummary, String> {
    if !folder.exists() || !folder.is_dir() {
        return Err("Selected path is not a folder".into());
    }

    let entries = fs::read_dir(folder)
        .map_err(|e| format!("Failed reading folder {}: {e}", folder.display()))?;
    let mut imported = 0usize;

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        if ext != "md" && ext != "txt" {
            continue;
        }
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        if content.trim().is_empty() {
            continue;
        }

        let fallback_title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Imported Note")
            .to_string();
        let (title, body) = extract_markdown_heading(&content, fallback_title);

        let created_override = entry
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs());

        store.upsert_record(
            keys,
            RecordDraft {
                chamber,
                existing_id: None,
                title,
                body,
                use_pbee: false,
                reflections: Vec::new(),
                tags: vec!["imported".into()],
                created_at_override: created_override,
                trashed_at: None,
            },
        )?;
        imported += 1;
    }

    Ok(ImportSummary {
        source: "Markdown / Obsidian Folder".into(),
        imported,
        skipped_duplicates: 0,
    })
}

/// Imports a ChatGPT `conversations.json` export 100% offline as native resumable `VHRNCHAT1`
/// encrypted chat threads inside `Inner Hearth` (no 200-conversation cap, deduplicated by external ID).
pub fn import_chatgpt_export(
    store: &EncryptedStore,
    keys: &UnlockedKeys,
    json_path: &Path,
) -> Result<ImportSummary, String> {
    if keys.mode != VaultMode::Real {
        return Err("ChatGPT import is unavailable in current mode".into());
    }
    let raw = fs::read_to_string(json_path)
        .map_err(|e| format!("Failed reading ChatGPT export {}: {e}", json_path.display()))?;
    let val: Value =
        serde_json::from_str(&raw).map_err(|e| format!("Invalid ChatGPT JSON: {e}"))?;
    let arr = val
        .as_array()
        .ok_or_else(|| "Expected ChatGPT conversations.json top-level JSON array".to_string())?;

    let mut existing_ext_ids: HashSet<String> = HashSet::new();
    if let Ok(listed) = store.list_records(keys, CHAMBER_INNER_HEARTH) {
        for rec in listed.records.iter().chain(listed.trashed_records.iter()) {
            if let Some(payload) = crate::chat::decode_chat_thread_body(&rec.body)
                && let Some(ext) = payload.source_external_id
            {
                existing_ext_ids.insert(ext);
            }
        }
    }

    let mut imported = 0usize;
    let mut skipped_duplicates = 0usize;
    for conv in arr.iter().take(10_000) {
        let ext_id = conv
            .get("id")
            .or_else(|| conv.get("conversation_id"))
            .and_then(|v| v.as_str())
            .map(|s| format!("chatgpt:{s}"));
        if let Some(ref ext) = ext_id
            && existing_ext_ids.contains(ext)
        {
            skipped_duplicates += 1;
            continue;
        }

        let title = conv
            .get("title")
            .and_then(|t| t.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Imported ChatGPT Thread")
            .to_string();
        let created_at = conv
            .get("create_time")
            .and_then(|v| v.as_f64())
            .map(|f| f.max(0.0) as u64);

        let mut raw_messages: Vec<(f64, String, crate::chat::ChatRole, String, Option<String>)> =
            Vec::new();
        if let Some(mapping) = conv.get("mapping").and_then(|m| m.as_object()) {
            // Walk active branch via `current_node` -> `parent` when present for clean branch ordering
            let mut ordered_node_ids: Vec<String> = Vec::new();
            if let Some(mut cur) = conv.get("current_node").and_then(|v| v.as_str()) {
                let mut guard = HashSet::new();
                while guard.insert(cur.to_string()) {
                    ordered_node_ids.push(cur.to_string());
                    let Some(parent) = mapping
                        .get(cur)
                        .and_then(|n| n.get("parent"))
                        .and_then(|p| p.as_str())
                    else {
                        break;
                    };
                    cur = parent;
                }
                ordered_node_ids.reverse();
            } else {
                ordered_node_ids.extend(mapping.keys().cloned());
            }

            for (idx, node_id) in ordered_node_ids.iter().enumerate() {
                let Some(node) = mapping.get(node_id) else {
                    continue;
                };
                if let Some(msg) = node.get("message") {
                    let role = match msg.pointer("/author/role").and_then(|r| r.as_str()) {
                        Some("user") => crate::chat::ChatRole::User,
                        Some("assistant") => crate::chat::ChatRole::Assistant,
                        _ => continue,
                    };
                    let ts = msg
                        .get("create_time")
                        .and_then(|t| t.as_f64())
                        .unwrap_or(created_at.unwrap_or(0) as f64 + idx as f64);
                    let model = msg
                        .pointer("/metadata/model_slug")
                        .and_then(|m| m.as_str())
                        .map(ToOwned::to_owned);
                    let msg_id = msg
                        .get("id")
                        .and_then(|v| v.as_str())
                        .map(|s| format!("cgpt-{s}"))
                        .unwrap_or_else(crate::chat::new_chat_message_id);
                    let parts_text: String = msg
                        .pointer("/content/parts")
                        .and_then(|p| p.as_array())
                        .map(|parts| {
                            parts
                                .iter()
                                .filter_map(|p| {
                                    p.as_str().or_else(|| p.get("text").and_then(|t| t.as_str()))
                                })
                                .collect::<Vec<_>>()
                                .join("\n")
                        })
                        .unwrap_or_default();
                    if !parts_text.trim().is_empty() {
                        raw_messages.push((ts, msg_id, role, parts_text, model));
                    }
                }
            }
        }
        if raw_messages.is_empty() {
            continue;
        }
        if conv.get("current_node").is_none() {
            raw_messages.sort_by(|a, b| a.0.total_cmp(&b.0));
        }

        let messages: Vec<crate::chat::ChatMessage> = raw_messages
            .into_iter()
            .map(|(ts, id, role, content, model)| crate::chat::ChatMessage {
                id,
                role,
                content,
                created_at: ts.max(0.0) as u64,
                model: if role == crate::chat::ChatRole::Assistant {
                    model.or_else(|| Some("ChatGPT".into()))
                } else {
                    None
                },
                tier: if role == crate::chat::ChatRole::Assistant {
                    Some(crate::chat::ChatInferenceTier::Imported)
                } else {
                    None
                },
                citations: Vec::new(),
            })
            .collect();

        let payload = crate::chat::ChatThreadPayload {
            format: "VHRNCHAT1".into(),
            model_hint: None,
            use_vault_memory: false,
            pinned_record_ids: Vec::new(),
            source_external_id: ext_id.clone(),
            messages,
        };
        let body = crate::chat::encode_chat_thread_body(&payload)?;
        let thread_id = crate::chat::new_chat_thread_id();
        store.upsert_record(
            keys,
            RecordDraft {
                chamber: CHAMBER_INNER_HEARTH,
                existing_id: Some(&thread_id),
                title,
                body,
                use_pbee: false,
                reflections: Vec::new(),
                tags: vec![
                    crate::chat::CHAT_THREAD_TAG.into(),
                    "chatgpt".into(),
                    "imported".into(),
                ],
                created_at_override: created_at,
                trashed_at: None,
            },
        )?;
        if let Some(ext) = ext_id {
            existing_ext_ids.insert(ext);
        }
        imported += 1;
    }

    Ok(ImportSummary {
        source: "ChatGPT Export (Resumable Private Chats)".into(),
        imported,
        skipped_duplicates,
    })
}

/// Imports an Anthropic Claude `conversations.json` export 100% offline as native resumable
/// `VHRNCHAT1` encrypted chat threads inside `Inner Hearth` (deduplicated by Claude UUID).
pub fn import_claude_export(
    store: &EncryptedStore,
    keys: &UnlockedKeys,
    json_path: &Path,
) -> Result<ImportSummary, String> {
    if keys.mode != VaultMode::Real {
        return Err("Claude import is unavailable in current mode".into());
    }
    let raw = fs::read_to_string(json_path)
        .map_err(|e| format!("Failed reading Claude export {}: {e}", json_path.display()))?;
    let val: Value =
        serde_json::from_str(&raw).map_err(|e| format!("Invalid Claude JSON: {e}"))?;
    let arr = val
        .as_array()
        .ok_or_else(|| "Expected Claude conversations.json top-level JSON array".to_string())?;

    let mut existing_ext_ids: HashSet<String> = HashSet::new();
    if let Ok(listed) = store.list_records(keys, CHAMBER_INNER_HEARTH) {
        for rec in listed.records.iter().chain(listed.trashed_records.iter()) {
            if let Some(payload) = crate::chat::decode_chat_thread_body(&rec.body)
                && let Some(ext) = payload.source_external_id
            {
                existing_ext_ids.insert(ext);
            }
        }
    }

    let mut imported = 0usize;
    let mut skipped_duplicates = 0usize;
    for conv in arr.iter().take(10_000) {
        let ext_id = conv
            .get("uuid")
            .and_then(|v| v.as_str())
            .map(|s| format!("claude:{s}"));
        if let Some(ref ext) = ext_id
            && existing_ext_ids.contains(ext)
        {
            skipped_duplicates += 1;
            continue;
        }

        let title = conv
            .get("name")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Imported Claude Thread")
            .to_string();
        let created_at = conv
            .get("created_at")
            .and_then(|v| v.as_str())
            .and_then(parse_iso_unix_secs);

        let Some(raw_msgs) = conv.get("chat_messages").and_then(|m| m.as_array()) else {
            continue;
        };
        let mut messages: Vec<crate::chat::ChatMessage> = Vec::new();
        for (idx, m) in raw_msgs.iter().enumerate() {
            let role = match m.get("sender").and_then(|s| s.as_str()) {
                Some("human") | Some("user") => crate::chat::ChatRole::User,
                Some("assistant") => crate::chat::ChatRole::Assistant,
                _ => continue,
            };
            let text = m
                .get("text")
                .and_then(|t| t.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
                .or_else(|| {
                    m.get("content")
                        .and_then(|c| c.as_array())
                        .map(|blocks| {
                            blocks
                                .iter()
                                .filter_map(|b| b.get("text").and_then(|t| t.as_str()))
                                .collect::<Vec<_>>()
                                .join("\n")
                        })
                        .filter(|s| !s.trim().is_empty())
                })
                .unwrap_or_default();
            if text.trim().is_empty() {
                continue;
            }
            let ts = m
                .get("created_at")
                .and_then(|v| v.as_str())
                .and_then(parse_iso_unix_secs)
                .unwrap_or_else(|| created_at.unwrap_or(0) + idx as u64);
            let msg_id = m
                .get("uuid")
                .and_then(|v| v.as_str())
                .map(|s| format!("claude-{s}"))
                .unwrap_or_else(crate::chat::new_chat_message_id);
            messages.push(crate::chat::ChatMessage {
                id: msg_id,
                role,
                content: text,
                created_at: ts,
                model: if role == crate::chat::ChatRole::Assistant {
                    Some("Claude".into())
                } else {
                    None
                },
                tier: if role == crate::chat::ChatRole::Assistant {
                    Some(crate::chat::ChatInferenceTier::Imported)
                } else {
                    None
                },
                citations: Vec::new(),
            });
        }
        if messages.is_empty() {
            continue;
        }

        let payload = crate::chat::ChatThreadPayload {
            format: "VHRNCHAT1".into(),
            model_hint: None,
            use_vault_memory: false,
            pinned_record_ids: Vec::new(),
            source_external_id: ext_id.clone(),
            messages,
        };
        let body = crate::chat::encode_chat_thread_body(&payload)?;
        let thread_id = crate::chat::new_chat_thread_id();
        store.upsert_record(
            keys,
            RecordDraft {
                chamber: CHAMBER_INNER_HEARTH,
                existing_id: Some(&thread_id),
                title,
                body,
                use_pbee: false,
                reflections: Vec::new(),
                tags: vec![
                    crate::chat::CHAT_THREAD_TAG.into(),
                    "claude".into(),
                    "imported".into(),
                ],
                created_at_override: created_at,
                trashed_at: None,
            },
        )?;
        if let Some(ext) = ext_id {
            existing_ext_ids.insert(ext);
        }
        imported += 1;
    }

    Ok(ImportSummary {
        source: "Claude Export (Resumable Private Chats)".into(),
        imported,
        skipped_duplicates,
    })
}

fn parse_iso_unix_secs(s: &str) -> Option<u64> {
    // Minimal RFC 3339 parser (`YYYY-MM-DDTHH:MM:SS...`) with zero extra crate dependencies
    let b = s.as_bytes();
    if b.len() < 19 {
        return None;
    }
    let y: i64 = s.get(0..4)?.parse().ok()?;
    let m: i64 = s.get(5..7)?.parse().ok()?;
    let d: i64 = s.get(8..10)?.parse().ok()?;
    let hh: i64 = s.get(11..13)?.parse().ok()?;
    let mm: i64 = s.get(14..16)?.parse().ok()?;
    let ss: i64 = s.get(17..19)?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Howard Hinnant's civil_from_days inverse (days since 1970-01-01)
    let y_adj = if m <= 2 { y - 1 } else { y };
    let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
    let yoe = (y_adj - era * 400) as u64;
    let mp = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + (d as u64) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + (doe as i64) - 719_468;
    let secs = days * 86_400 + hh * 3600 + mm * 60 + ss;
    u64::try_from(secs).ok()
}

/// Creates a guided starter card in `Family & Life` (`BEQUEATH`) so users never face a blank void.
pub fn create_estate_starter_template(
    store: &EncryptedStore,
    keys: &UnlockedKeys,
    template_id: &str,
) -> Result<JournalRecord, String> {
    if keys.mode != VaultMode::Real {
        return Err("Estate templates unavailable in current session".into());
    }
    let (title, body) = match template_id {
        "financial-map" => (
            "Household Financial Map",
            "## Primary Accounts\n- Checking / Savings Bank:\n- Mortgage / Rent Portal:\n- Brokerage / Retirement:\n\n## Monthly Auto-Pay Bills\n- Utilities / Internet:\n- Credit Cards:\n\n## Key Advisors\n- CPA / Tax Preparer:\n- Financial Advisor:\n\n*(Tip: Attach bank statements or account PDFs below.)*",
        ),
        "will-legal" => (
            "Will, Deeds & Legal Directives",
            "## Original Signed Documents Location\n- Will & Trust Binder:\n- Home Deed / Title:\n- Healthcare Proxy & Power of Attorney:\n\n## Estate Attorney\n- Name & Firm:\n- Phone / Email:\n\n*(Tip: Attach signed PDF scans directly to this entry — they unlock cleanly for your heir via 3-of-5 shards.)*",
        ),
        "emergency-contacts" => (
            "Insurance & Emergency Contacts",
            "## Life & Health Insurance\n- Life Insurance Carrier & Policy #:\n- Health / Auto / Home Insurance:\n\n## People to Call First\n- Family Contact:\n- Employer HR / Benefits:\n- Trusted Friend / Guardian:\n",
        ),
        "farewell-letter" => (
            "Letter to My Family",
            "If you are reading this, the people we trusted came together with three recovery keys so you would have everything you need cleanly and calmly.\n\nHere is what I want you to know...\n",
        ),
        _ => return Err(format!("Unknown estate template: {template_id}")),
    };

    store.upsert_record(
        keys,
        RecordDraft {
            chamber: CHAMBER_FAMILY_ESTATE,
            existing_id: None,
            title: title.to_string(),
            body: body.to_string(),
            use_pbee: false,
            reflections: Vec::new(),
            tags: vec!["estate".into()],
            created_at_override: None,
            trashed_at: None,
        },
    )
}

fn extract_markdown_heading(content: &str, fallback: String) -> (String, String) {
    let mut lines = content.lines();
    if let Some(first) = lines.next()
        && let Some(h1) = first.trim().strip_prefix("# ")
    {
        let rest = lines.collect::<Vec<_>>().join("\n").trim_start().to_string();
        return (h1.trim().to_string(), rest);
    }
    (fallback, content.to_string())
}
