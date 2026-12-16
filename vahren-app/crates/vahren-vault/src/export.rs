//! 1-Click Sovereign Exporter (Markdown & JSON) for Vahren `v0.1`.
//!
//! Guarantees zero lock-in from Day 1, formats human-readable ISO-8601 UTC dates,
//! excludes trashed entries, and preserves Travel Decoy plausible deniability.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::crypto::{
    CHAMBER_DECOY_NOTES, CHAMBER_DECOY_PACKING, CHAMBER_DECOY_RECIPES, CHAMBER_FAMILY_ESTATE,
    CHAMBER_INNER_HEARTH, UnlockedKeys, VaultMode, format_iso_utc,
};
use crate::store::{EncryptedStore, JournalRecord, SealedPbeeStub, unix_timestamp_secs};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SovereignExportSummary {
    pub path: String,
    pub format: String,
    pub records_exported: usize,
    pub detached_pbee_skipped: usize,
    pub bytes_written: usize,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct JsonExportBundle {
    pub format: String,
    pub exported_at: u64,
    pub records: Vec<JournalRecord>,
    pub detached_pbee_count: usize,
}

pub fn render_markdown_export(
    store: &EncryptedStore,
    keys: &UnlockedKeys,
) -> Result<(String, usize, usize), String> {
    let (records, detached) = collect_active_mode_records(store, keys)?;
    let mut md = String::new();
    let exported_iso = format_iso_utc(unix_timestamp_secs());

    match keys.mode {
        VaultMode::Real => {
            writeln!(md, "# Vahren Sanctuary — Sovereign Export\n").ok();
            writeln!(
                md,
                "_Exported cleanly in open Markdown (`{exported_iso}`). Zero lock-in._\n"
            )
            .ok();
        }
        VaultMode::Decoy => {
            writeln!(md, "# Personal Notes — Export\n").ok();
            writeln!(md, "_Exported at `{exported_iso}`._\n").ok();
        }
    }

    if !detached.is_empty() {
        writeln!(
            md,
            "> **Note:** {} entry/entries sealed with a USB Safety Key (Tier-0 PBEE) were skipped because the paired token folder is currently disconnected.\n",
            detached.len()
        )
        .ok();
    }

    for rec in &records {
        let section_label = match rec.chamber.as_str() {
            CHAMBER_INNER_HEARTH => "Inner Hearth (Keep Private Forever)",
            CHAMBER_FAMILY_ESTATE => "Family & Life (Pass to Family)",
            CHAMBER_DECOY_NOTES => "Notes",
            CHAMBER_DECOY_PACKING => "Packing",
            CHAMBER_DECOY_RECIPES => "Recipes",
            other => other,
        };
        writeln!(md, "## {}", rec.title).ok();
        let tags_line = if rec.tags.is_empty() {
            String::new()
        } else {
            format!(
                "\n- **Tags:** {}",
                rec.tags
                    .iter()
                    .map(|t| format!("#{t}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            )
        };
        writeln!(
            md,
            "- **Folder:** {section_label}\n- **ID:** `{}`\n- **Created:** `{}`\n- **Updated:** `{}`{}{}",
            rec.id,
            format_iso_utc(rec.created_at),
            format_iso_utc(rec.updated_at),
            tags_line,
            if rec.pbee_sealed {
                "\n- **Protection:** Tier-0 PBEE (USB Safety Key Split)"
            } else {
                ""
            }
        )
        .ok();
        let body_md = crate::chat::decode_chat_thread_body(&rec.body)
            .map(|p| crate::chat::render_chat_thread_markdown(&rec.title, &p))
            .unwrap_or_else(|| rec.body.clone());
        writeln!(md, "\n{body_md}\n").ok();

        for refl in &rec.reflections {
            writeln!(
                md,
                "### Quiet Reflection ({} · {} · `{}`)\n\n{}\n",
                refl.engine,
                refl.model,
                format_iso_utc(refl.created_at),
                refl.response
            )
            .ok();
        }
        writeln!(md, "---\n").ok();
    }

    Ok((md, records.len(), detached.len()))
}

pub fn export_markdown_to_path(
    store: &EncryptedStore,
    keys: &UnlockedKeys,
    dest: &Path,
) -> Result<SovereignExportSummary, String> {
    let (md, count, skipped) = render_markdown_export(store, keys)?;
    fs::write(dest, md.as_bytes())
        .map_err(|e| format!("Failed writing Markdown export to {}: {e}", dest.display()))?;
    Ok(SovereignExportSummary {
        path: dest.display().to_string(),
        format: "markdown".into(),
        records_exported: count,
        detached_pbee_skipped: skipped,
        bytes_written: md.len(),
    })
}

pub fn export_json_to_path(
    store: &EncryptedStore,
    keys: &UnlockedKeys,
    dest: &Path,
) -> Result<SovereignExportSummary, String> {
    let (records, detached) = collect_active_mode_records(store, keys)?;
    let count = records.len();
    let skipped = detached.len();
    let bundle = JsonExportBundle {
        format: "vahren-sovereign-export-v1".into(),
        exported_at: unix_timestamp_secs(),
        records,
        detached_pbee_count: skipped,
    };
    let json = serde_json::to_string_pretty(&bundle)
        .map_err(|e| format!("Failed serializing JSON export: {e}"))?;
    fs::write(dest, json.as_bytes())
        .map_err(|e| format!("Failed writing JSON export to {}: {e}", dest.display()))?;
    Ok(SovereignExportSummary {
        path: dest.display().to_string(),
        format: "json".into(),
        records_exported: count,
        detached_pbee_skipped: skipped,
        bytes_written: json.len(),
    })
}

fn collect_active_mode_records(
    store: &EncryptedStore,
    keys: &UnlockedKeys,
) -> Result<(Vec<JournalRecord>, Vec<SealedPbeeStub>), String> {
    let chambers: &[&str] = match keys.mode {
        VaultMode::Real => &[CHAMBER_INNER_HEARTH, CHAMBER_FAMILY_ESTATE],
        VaultMode::Decoy => &[
            CHAMBER_DECOY_NOTES,
            CHAMBER_DECOY_PACKING,
            CHAMBER_DECOY_RECIPES,
        ],
    };

    let mut all_records = Vec::new();
    let mut all_detached = Vec::new();

    for &ch in chambers {
        let listed = store.list_records(keys, ch)?;
        all_records.extend(listed.records);
        all_detached.extend(listed.detached_pbee_records);
    }

    all_records.sort_by_key(|a| std::cmp::Reverse(a.updated_at));
    Ok((all_records, all_detached))
}
