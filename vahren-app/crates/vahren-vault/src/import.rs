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

/// Imports a ChatGPT `conversations.json` export 100% offline into `Inner Hearth`.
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

    let mut imported = 0usize;
    for conv in arr.iter().take(200) {
        let title = conv
            .get("title")
            .and_then(|t| t.as_str())
            .unwrap_or("Imported Conversation")
            .to_string();
        let created_at = conv
            .get("create_time")
            .and_then(|v| v.as_f64())
            .map(|f| f.max(0.0) as u64);

        let mut messages: Vec<(f64, String, String)> = Vec::new();
        if let Some(mapping) = conv.get("mapping").and_then(|m| m.as_object()) {
            for node in mapping.values() {
                if let Some(msg) = node.get("message") {
                    let role = msg
                        .pointer("/author/role")
                        .and_then(|r| r.as_str())
                        .unwrap_or("");
                    if role != "user" && role != "assistant" {
                        continue;
                    }
                    let ts = msg
                        .get("create_time")
                        .and_then(|t| t.as_f64())
                        .unwrap_or(0.0);
                    let parts_text: String = msg
                        .pointer("/content/parts")
                        .and_then(|p| p.as_array())
                        .map(|parts| {
                            parts
                                .iter()
                                .filter_map(|p| p.as_str())
                                .collect::<Vec<_>>()
                                .join("\n")
                        })
                        .unwrap_or_default();
                    if !parts_text.trim().is_empty() {
                        let label = if role == "user" { "Me" } else { "Assistant" };
                        messages.push((ts, label.to_string(), parts_text));
                    }
                }
            }
        }
        if messages.is_empty() {
            continue;
        }
        messages.sort_by(|a, b| a.0.total_cmp(&b.0));

        let body = messages
            .into_iter()
            .map(|(_, role, text)| format!("**{role}:**\n{text}"))
            .collect::<Vec<_>>()
            .join("\n\n---\n\n");

        store.upsert_record(
            keys,
            RecordDraft {
                chamber: CHAMBER_INNER_HEARTH,
                existing_id: None,
                title: format!("[ChatGPT] {title}"),
                body,
                use_pbee: false,
                reflections: Vec::new(),
                tags: vec!["chatgpt".into(), "imported".into()],
                created_at_override: created_at,
                trashed_at: None,
            },
        )?;
        imported += 1;
    }

    Ok(ImportSummary {
        source: "ChatGPT Export".into(),
        imported,
        skipped_duplicates: 0,
    })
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
