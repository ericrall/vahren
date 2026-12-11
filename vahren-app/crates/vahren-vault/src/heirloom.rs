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
    pub instructions_path: String,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShardVerificationReport {
    pub path: String,
    pub format: String,
    pub index: u8,
    pub threshold: u8,
    pub total_shares: u8,
    pub label: String,
    pub created_utc: String,
    pub checksum_blake3: String,
    pub shard_bytes: usize,
    pub checksum_valid: bool,
}

/// Independently verifies a single `.vahren-shard` file offline (JSON schema, format version,
/// hex payload length, and BLAKE3 integrity checksum).
pub fn verify_shard_file(path: &Path) -> Result<ShardVerificationReport, String> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("Failed reading shard {}: {e}", path.display()))?;
    let parsed: ShardFilePayload = serde_json::from_str(&raw)
        .map_err(|e| format!("Invalid shard JSON in {}: {e}", path.display()))?;
    if parsed.format != SHARD_FORMAT_VERSION {
        return Err(format!(
            "Unsupported shard format '{}' in {}",
            parsed.format,
            path.display()
        ));
    }
    let bytes = hex::decode(&parsed.shard_hex)
        .map_err(|_| format!("Corrupt hex payload in {}", path.display()))?;
    let expected = compute_shard_checksum(parsed.index, &bytes);
    let checksum_valid = expected == parsed.checksum_blake3;
    if !checksum_valid {
        return Err(format!(
            "Checksum mismatch in {} (expected {}, got {})",
            path.display(),
            expected,
            parsed.checksum_blake3
        ));
    }
    Ok(ShardVerificationReport {
        path: path.display().to_string(),
        format: parsed.format,
        index: parsed.index,
        threshold: parsed.threshold,
        total_shares: parsed.total_shares,
        label: parsed.label,
        created_utc: format_iso_utc(parsed.created_at),
        checksum_blake3: parsed.checksum_blake3,
        shard_bytes: bytes.len(),
        checksum_valid,
    })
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
    generate_heirloom_shard_files_custom(estate_root, output_dir, None)
}

/// Splits `estate_root` via `vahren_core::heirloom::shamir_split` (3-of-5 `GF(256)`)
/// and writes 5 separate guardian packet folders — each containing one checksummed
/// `.vahren-shard` file and a warm, 1-page printable `INSTRUCTIONS-FOR-GUARDIAN.html` sheet.
///
/// Crucially, `inner_hearth_root` is NEVER passed to this function — enforcing cryptographic
/// `INCINERATE` isolation by construction.
pub fn generate_heirloom_shard_files_custom(
    estate_root: &[u8; 32],
    output_dir: &Path,
    guardian_names: Option<[String; 5]>,
) -> Result<Vec<ExportedShardSummary>, String> {
    fs::create_dir_all(output_dir)
        .map_err(|e| format!("Failed creating shard output directory: {e}"))?;

    let resolved_labels: Vec<String> = match guardian_names {
        Some(names) => names
            .into_iter()
            .enumerate()
            .map(|(i, n)| {
                let clean = n.trim();
                if clean.is_empty() {
                    DEFAULT_SHARD_LABELS[i].1.to_string()
                } else {
                    format!("Shard {}: {clean}", i + 1)
                }
            })
            .collect(),
        None => DEFAULT_SHARD_LABELS
            .iter()
            .map(|(_, l)| (*l).to_string())
            .collect(),
    };
    let label_refs: Vec<&str> = resolved_labels.iter().map(String::as_str).collect();
    let shards = shamir_split(estate_root, 3, 5, &label_refs)
        .map_err(|e| format!("GF(256) Shamir split failed: {e:?}"))?;

    let created_at = unix_timestamp_secs();
    let created_iso = format_iso_utc(created_at);
    let mut summaries = Vec::with_capacity(5);

    for (i, (shard, (default_filename, _))) in
        shards.iter().zip(DEFAULT_SHARD_LABELS.iter()).enumerate()
    {
        let slug = sanitize_filename(&resolved_labels[i].to_ascii_lowercase().replace(' ', "-"));
        let folder_name = format!("packet-{}-{}", i + 1, slug.trim_matches('-'));
        let packet_dir = output_dir.join(folder_name);
        fs::create_dir_all(&packet_dir)
            .map_err(|e| format!("Failed creating guardian packet dir: {e}"))?;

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

        let path = packet_dir.join(default_filename);
        let serialized = serde_json::to_string_pretty(&payload)
            .map_err(|e| format!("Failed serializing shard: {e}"))?;
        fs::write(&path, serialized)
            .map_err(|e| format!("Failed writing shard {}: {e}", path.display()))?;

        let instructions_path = packet_dir.join("INSTRUCTIONS-FOR-GUARDIAN.html");
        let instructions_html = render_guardian_instruction_html(
            shard.index,
            &shard.label,
            default_filename,
            &checksum_blake3[..16],
            &created_iso,
        );
        fs::write(&instructions_path, instructions_html.as_bytes())
            .map_err(|e| format!("Failed writing guardian instructions: {e}"))?;

        summaries.push(ExportedShardSummary {
            index: shard.index,
            label: shard.label.clone(),
            path: path.display().to_string(),
            instructions_path: instructions_path.display().to_string(),
            checksum_short: checksum_blake3[..12].to_string(),
        });
    }

    Ok(summaries)
}

fn render_guardian_instruction_html(
    index: u8,
    label: &str,
    filename: &str,
    checksum_prefix: &str,
    created_iso: &str,
) -> String {
    let esc = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    };
    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8" />
<title>Vahren Family Handoff — {label}</title>
<style>
  body {{ font-family: -apple-system, BlinkMacSystemFont, Georgia, sans-serif; color: #111; max-width: 680px; margin: 36px auto; padding: 0 24px; line-height: 1.6; }}
  h1 {{ font-family: Georgia, serif; border-bottom: 2px solid #111; padding-bottom: 10px; }}
  .box {{ background: #f8fafc; border: 1px solid #cbd5e1; border-radius: 10px; padding: 14px 18px; margin: 16px 0; }}
  code {{ font-family: ui-monospace, monospace; background: #e2e8f0; padding: 2px 6px; border-radius: 4px; font-size: 13px; }}
</style>
</head>
<body>
  <h1>Vahren Family Handoff Packet (#{index} of 5)</h1>
  <p><strong>Assigned To:</strong> {label}</p>
  <div class="box">
    <strong>What You Are Holding:</strong><br/>
    You have been entrusted with <strong>1 of 5 blind recovery keys</strong> (<code>{filename}</code>).
    By itself, this file contains mathematically zero readable information — you cannot open anything alone, and losing it does not compromise anyone's privacy.
  </div>
  <h3>How Family Recovery Works (When Needed)</h3>
  <ol>
    <li>Bring together <strong>any 3 of the 5</strong> <code>.vahren-shard</code> files from the trusted guardians / locations.</li>
    <li>Open <strong>Vahren</strong> on the computer holding <code>vault.db</code> (you do <em>not</em> need a passphrase).</li>
    <li>Click <strong>Recover with 3 Shards…</strong> on the lock screen and select the 3 shard files.</li>
    <li>Click <strong>Save Recovered Family Pack to Folder…</strong> to export every <em>Family &amp; Life</em> note, deed, PDF, and farewell letter cleanly to disk.</li>
  </ol>
  <p style="font-size:13px;color:#475569;">
    <em>Privacy Boundary:</em> Private <strong>Inner Hearth</strong> journal entries are cryptographically excluded from these shards and remain private forever.
  </p>
  <p style="font-family:ui-monospace,monospace;font-size:11.5px;color:#64748b;margin-top:24px;">
    Created (UTC): {created_iso} · Shard Checksum (BLAKE3): {checksum_prefix}… · GF(256) 3-of-5 Shamir
  </p>
</body>
</html>
"#,
        index = index,
        label = esc(label),
        filename = esc(filename),
        checksum_prefix = esc(checksum_prefix),
        created_iso = esc(created_iso),
    )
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
