//! Real 3-of-5 `GF(256)` Shamir Heirloom shard file generator, Heir Recovery Verifier,
//! and 1-Click Recovered Family Pack Exporter.
//!
//! Directly delegates polynomial splitting and Lagrange interpolation to `vahren_core::heirloom`,
//! proving cryptographically that:
//! - Any 3 of 5 `.vahren-shard` files reconstruct `estate_root` and decrypt EVERY `BEQUEATH`
//!   (`family-estate`) record AND encrypted attachment (PDF wills, home deeds, photos) from `vault.db`.
//! - Any <= 2 shards fail with `InsufficientShards`.
//! - EVERY `INCINERATE` (`inner-hearth`) record and attachment remains mathematically unreadable
//!   because `inner_hearth_root` is never included in the Shamir split.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use vahren_core::heirloom::{
    HeirloomKeyHierarchy, PosthumousFate, RecoveryShard, shamir_reconstruct, shamir_split,
};
use zeroize::Zeroize;

use crate::crypto::{
    CHAMBER_FAMILY_ESTATE, decrypt_attachment_aead, decrypt_record_aead, derive_bucket_tag,
    format_iso_utc,
};
use crate::store::{
    AttachmentMeta, EncryptedAttachmentPayload, EncryptedStore, JournalRecord, unix_timestamp_secs,
};

pub const SHARD_FORMAT_VERSION: &str = "vahren-heirloom-shard-v1";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShardFilePayload {
    pub format: String,
    pub index: u8,
    pub threshold: u8,
    pub total_shares: u8,
    pub label: String,
    pub created_at: u64,
    pub shard_hex: String,
    pub checksum_blake3: String,
    pub notice: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportedShardSummary {
    pub index: u8,
    pub label: String,
    pub path: String,
    pub checksum_short: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeirRecoveryReport {
    pub shards_used: Vec<String>,
    pub estate_root_fingerprint: String,
    pub recovered_bequeath_records: Vec<JournalRecord>,
    pub recovered_attachments: Vec<AttachmentMeta>,
    pub unreadable_private_records_count: usize,
    pub unreadable_private_attachments_count: usize,
    pub incineration_proof_summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeirPackExportSummary {
    pub output_dir: String,
    pub markdown_path: String,
    pub records_written: usize,
    pub attachments_written: usize,
}

const DEFAULT_SHARD_LABELS: [(&str, &str); 5] = [
    (
        "shard-1-personal-key.vahren-shard",
        "Shard 1: Personal Backup Drive / Key",
    ),
    ("shard-2-home-box.vahren-shard", "Shard 2: Home Copy"),
    (
        "shard-3-guardian-a.vahren-shard",
        "Shard 3: Trusted Guardian A (Blind)",
    ),
    (
        "shard-4-guardian-b.vahren-shard",
        "Shard 4: Trusted Guardian B (Blind)",
    ),
    (
        "shard-5-offsite-safe.vahren-shard",
        "Shard 5: Offsite Safe / Future Swiss Liveness Vault",
    ),
];

/// Splits `estate_root` via `vahren_core::heirloom::shamir_split` (3-of-5 `GF(256)`)
/// and writes 5 checksummed `.vahren-shard` files into `output_dir`.
///
/// Crucially, `inner_hearth_root` is NEVER passed to this function — enforcing cryptographic
/// `INCINERATE` isolation by construction.
pub fn generate_heirloom_shard_files(
    estate_root: &[u8; 32],
    output_dir: &Path,
) -> Result<Vec<ExportedShardSummary>, String> {
    fs::create_dir_all(output_dir)
        .map_err(|e| format!("Failed creating shard output directory: {e}"))?;

    let labels: Vec<&str> = DEFAULT_SHARD_LABELS.iter().map(|(_, l)| *l).collect();
    let shards = shamir_split(estate_root, 3, 5, &labels)
        .map_err(|e| format!("GF(256) Shamir split failed: {e:?}"))?;

    let created_at = unix_timestamp_secs();
    let mut summaries = Vec::with_capacity(5);

    for (shard, (filename, _)) in shards.iter().zip(DEFAULT_SHARD_LABELS.iter()) {
        let shard_hex = hex::encode(&shard.bytes);
        let checksum_blake3 = compute_shard_checksum(shard.index, &shard.bytes);

        let payload = ShardFilePayload {
            format: SHARD_FORMAT_VERSION.to_string(),
            index: shard.index,
            threshold: 3,
            total_shares: 5,
            label: shard.label.clone(),
            created_at,
            shard_hex,
            checksum_blake3: checksum_blake3.clone(),
            notice: "Vahren 3-of-5 Heirloom Recovery Shard. Alone this file reveals zero bits of information. Store each shard in a SEPARATE physical location or with a separate guardian. Any 3 distinct shards unlock ONLY 'Pass to Family' (BEQUEATH) records and attachments — private Inner Hearth journals remain mathematically unreadable forever.".to_string(),
        };

        let path = output_dir.join(filename);
        let serialized = serde_json::to_string_pretty(&payload)
            .map_err(|e| format!("Failed serializing shard: {e}"))?;
        fs::write(&path, serialized)
            .map_err(|e| format!("Failed writing shard {}: {e}", path.display()))?;

        summaries.push(ExportedShardSummary {
            index: shard.index,
            label: shard.label.clone(),
            path: path.display().to_string(),
            checksum_short: checksum_blake3[..12].to_string(),
        });
    }

    Ok(summaries)
}

struct ReconstructedEstate {
    shards_used: Vec<String>,
    estate_root_fingerprint: String,
    records: Vec<JournalRecord>,
    attachments: Vec<EncryptedAttachmentPayload>,
    unreadable_records: usize,
    unreadable_attachments: usize,
}

fn reconstruct_estate_from_shards(
    store: &EncryptedStore,
    shard_paths: &[PathBuf],
) -> Result<ReconstructedEstate, String> {
    if shard_paths.len() < 3 {
        return Err(format!(
            "At least 3 distinct recovery shards are required (received {}). 2 shards leak 0 bits.",
            shard_paths.len()
        ));
    }

    let mut recovery_shards = Vec::with_capacity(shard_paths.len());
    let mut shards_used = Vec::with_capacity(shard_paths.len());

    for path in shard_paths {
        let raw = fs::read_to_string(path)
            .map_err(|e| format!("Failed reading shard {}: {e}", path.display()))?;
        let parsed: ShardFilePayload = serde_json::from_str(&raw)
            .map_err(|e| format!("Invalid shard JSON in {}: {e}", path.display()))?;
        if parsed.format != SHARD_FORMAT_VERSION {
            return Err(format!("Unsupported shard format in {}", path.display()));
        }
        let bytes = hex::decode(&parsed.shard_hex)
            .map_err(|_| format!("Corrupt hex payload in {}", path.display()))?;
        let expected_checksum = compute_shard_checksum(parsed.index, &bytes);
        if expected_checksum != parsed.checksum_blake3 {
            return Err(format!(
                "Checksum mismatch in {} (file may be tampered or damaged)",
                path.display()
            ));
        }

        shards_used.push(parsed.label.clone());
        recovery_shards.push(RecoveryShard {
            index: parsed.index,
            label: parsed.label,
            bytes,
        });
    }

    let mut reconstructed = shamir_reconstruct(&recovery_shards, 3)
        .map_err(|e| format!("Shamir GF(256) reconstruction failed: {e:?}"))?;
    let mut estate_root: [u8; 32] = reconstructed
        .clone()
        .try_into()
        .map_err(|_| "Reconstructed estate root had unexpected length".to_string())?;
    reconstructed.zeroize();

    let estate_root_fingerprint = hex::encode(&blake3::hash(&estate_root).as_bytes()[..8]);

    let today_epoch_day = unix_timestamp_secs() / 86_400;
    let mut heir_estate_key = HeirloomKeyHierarchy::derive_heir_chamber_key(
        &estate_root,
        CHAMBER_FAMILY_ESTATE,
        PosthumousFate::Bequeath,
        today_epoch_day,
    )
    .map_err(|e| format!("Heirloom key derivation failed: {e:?}"))?;
    let estate_bucket_tag = derive_bucket_tag(&estate_root, CHAMBER_FAMILY_ESTATE);

    let all_rows = store.list_all_raw_rows()?;
    let mut records = Vec::new();
    let mut unreadable_records = 0usize;

    for row in &all_rows {
        if row.bucket_tag == estate_bucket_tag {
            match decrypt_record_aead(
                &heir_estate_key,
                &row.id,
                &row.bucket_tag,
                &row.nonce,
                &row.blob,
            ) {
                Ok(plain) => {
                    let rec: JournalRecord = serde_json::from_slice(&plain)
                        .map_err(|e| format!("Corrupt recovered JSON: {e}"))?;
                    if rec.trashed_at.is_none() {
                        records.push(rec);
                    }
                }
                Err(_) => unreadable_records += 1,
            }
        } else {
            let attempt = decrypt_record_aead(
                &heir_estate_key,
                &row.id,
                &row.bucket_tag,
                &row.nonce,
                &row.blob,
            );
            debug_assert!(attempt.is_err());
            unreadable_records += 1;
        }
    }

    let all_atts = store.list_all_raw_attachments()?;
    let mut attachments = Vec::new();
    let mut unreadable_attachments = 0usize;

    for att in &all_atts {
        if att.bucket_tag == estate_bucket_tag {
            match decrypt_attachment_aead(
                &heir_estate_key,
                &att.id,
                &att.bucket_tag,
                &att.nonce,
                &att.blob,
            ) {
                Ok(plain) => {
                    let payload: EncryptedAttachmentPayload = serde_json::from_slice(&plain)
                        .map_err(|e| format!("Corrupt recovered attachment JSON: {e}"))?;
                    attachments.push(payload);
                }
                Err(_) => unreadable_attachments += 1,
            }
        } else {
            let attempt = decrypt_attachment_aead(
                &heir_estate_key,
                &att.id,
                &att.bucket_tag,
                &att.nonce,
                &att.blob,
            );
            debug_assert!(attempt.is_err());
            unreadable_attachments += 1;
        }
    }

    estate_root.zeroize();
    heir_estate_key.zeroize();

    records.sort_by_key(|a| std::cmp::Reverse(a.updated_at));

    Ok(ReconstructedEstate {
        shards_used,
        estate_root_fingerprint,
        records,
        attachments,
        unreadable_records,
        unreadable_attachments,
    })
}

/// Verifies heir recovery directly from >= 3 `.vahren-shard` files on disk.
pub fn verify_heir_recovery_from_files(
    store: &EncryptedStore,
    shard_paths: &[PathBuf],
) -> Result<HeirRecoveryReport, String> {
    let rec = reconstruct_estate_from_shards(store, shard_paths)?;
    let recovered_attachments: Vec<AttachmentMeta> =
        rec.attachments.iter().map(|a| a.meta.clone()).collect();

    let incineration_proof_summary = format!(
        "Reconstructed Estate Root (fp: {}) via GF(256) Lagrange interpolation from 3 shards. Unlocked {} BEQUEATH entry/entries and {} family attachment(s); {} non-estate vault row(s) and {} private attachment(s) remained cryptographically unreadable.",
        rec.estate_root_fingerprint,
        rec.records.len(),
        recovered_attachments.len(),
        rec.unreadable_records,
        rec.unreadable_attachments
    );

    Ok(HeirRecoveryReport {
        shards_used: rec.shards_used,
        estate_root_fingerprint: rec.estate_root_fingerprint,
        recovered_bequeath_records: rec.records,
        recovered_attachments,
        unreadable_private_records_count: rec.unreadable_records,
        unreadable_private_attachments_count: rec.unreadable_attachments,
        incineration_proof_summary,
    })
}

/// Exports the full recovered Family & Life estate pack (human-readable Markdown + all decrypted
/// PDF wills, home deeds, and family photos) into `dest_dir` so an heir can read and print cleanly.
pub fn export_heir_recovery_pack(
    store: &EncryptedStore,
    shard_paths: &[PathBuf],
    dest_dir: &Path,
) -> Result<HeirPackExportSummary, String> {
    let rec = reconstruct_estate_from_shards(store, shard_paths)?;
    fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Failed creating recovery pack directory: {e}"))?;

    let mut md = String::new();
    writeln!(md, "# Vahren Family Handoff — Recovered Estate Pack\n").ok();
    writeln!(
        md,
        "- **Recovered At (UTC):** `{}`\n- **Estate Root Fingerprint:** `{}`\n- **Shards Used:** {}\n- **Entries Recovered:** {}\n- **Attachments Recovered:** {}\n",
        format_iso_utc(unix_timestamp_secs()),
        rec.estate_root_fingerprint,
        rec.shards_used.join(" · "),
        rec.records.len(),
        rec.attachments.len()
    )
    .ok();
    writeln!(md, "---\n").ok();

    let att_dir = dest_dir.join("attachments");
    if !rec.attachments.is_empty() {
        fs::create_dir_all(&att_dir)
            .map_err(|e| format!("Failed creating attachments output folder: {e}"))?;
    }

    for entry in &rec.records {
        writeln!(md, "## {}", entry.title).ok();
        writeln!(
            md,
            "- **Created:** `{}`\n- **Updated:** `{}`",
            format_iso_utc(entry.created_at),
            format_iso_utc(entry.updated_at)
        )
        .ok();

        let entry_atts: Vec<&EncryptedAttachmentPayload> = rec
            .attachments
            .iter()
            .filter(|a| a.meta.record_id == entry.id)
            .collect();
        if !entry_atts.is_empty() {
            writeln!(md, "- **Attached Files:**").ok();
            for a in &entry_atts {
                let safe_name = sanitize_filename(&a.meta.filename);
                let out_name = format!("{}_{}", &a.meta.id[..8], safe_name);
                writeln!(md, "  - `attachments/{out_name}` ({} bytes)", a.meta.size_bytes).ok();
            }
        }
        writeln!(md, "\n{}\n\n---\n", entry.body).ok();
    }

    let mut attachments_written = 0usize;
    for a in &rec.attachments {
        let safe_name = sanitize_filename(&a.meta.filename);
        let out_name = format!("{}_{}", &a.meta.id[..8], safe_name);
        let dest = att_dir.join(out_name);
        fs::write(&dest, &a.data)
            .map_err(|e| format!("Failed writing recovered attachment {}: {e}", dest.display()))?;
        attachments_written += 1;
    }

    let markdown_path = dest_dir.join("recovered-family-pack.md");
    fs::write(&markdown_path, md.as_bytes())
        .map_err(|e| format!("Failed writing recovered Markdown pack: {e}"))?;

    Ok(HeirPackExportSummary {
        output_dir: dest_dir.display().to_string(),
        markdown_path: markdown_path.display().to_string(),
        records_written: rec.records.len(),
        attachments_written,
    })
}

fn sanitize_filename(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn compute_shard_checksum(index: u8, bytes: &[u8]) -> String {
    let mut h = blake3::Hasher::new();
    h.update(b"VAHREN-SHARD-CHECKSUM-v1|");
    h.update(&[index]);
    h.update(bytes);
    hex::encode(h.finalize().as_bytes())
}
