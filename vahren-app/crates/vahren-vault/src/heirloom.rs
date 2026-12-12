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
    pub paper_code: String,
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
    pub html_binder_path: String,
    pub records_written: usize,
    pub attachments_written: usize,
}

/// Flexible input for Family Envelope recovery: either a `.vahren-shard` file on disk
/// OR a human-typed/pasted `VHRN-...` Paper Envelope Code printed on the guardian letter.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ShardInput {
    FilePath { path: PathBuf },
    PaperCode { code: String },
}

const CROCKFORD_ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Encodes a Shamir shard into a human-typable Crockford Base32 Paper Envelope Code
/// (`VHRN-<index>-XXXX-XXXX-...`) with an embedded BLAKE3 integrity byte so fireproof safes
/// and printed envelopes work 100% on paper with zero USB drives required.
pub fn encode_shard_paper_code(index: u8, bytes: &[u8]) -> String {
    let mut payload = Vec::with_capacity(bytes.len() + 1);
    payload.extend_from_slice(bytes);
    payload.push(compute_paper_checksum(index, bytes));

    let mut encoded = String::with_capacity((payload.len() * 8).div_ceil(5));
    let mut bit_buf: u32 = 0;
    let mut bits_in_buf: u8 = 0;
    for &b in &payload {
        bit_buf = (bit_buf << 8) | (b as u32);
        bits_in_buf += 8;
        while bits_in_buf >= 5 {
            bits_in_buf -= 5;
            let sym = ((bit_buf >> bits_in_buf) & 0x1F) as usize;
            encoded.push(CROCKFORD_ALPHABET[sym] as char);
        }
    }
    if bits_in_buf > 0 {
        let sym = ((bit_buf << (5 - bits_in_buf)) & 0x1F) as usize;
        encoded.push(CROCKFORD_ALPHABET[sym] as char);
    }
    payload.zeroize();

    let grouped: Vec<String> = encoded
        .as_bytes()
        .chunks(4)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect();
    format!("VHRN-{index}-{}", grouped.join("-"))
}

/// Decodes and validates a printable `VHRN-<index>-XXXX-...` Paper Envelope Code.
/// Tolerates whitespace, lowercase, hyphens, and common human look-alikes (`O->0`, `I/L->1`).
pub fn decode_shard_paper_code(input: &str) -> Result<RecoveryShard, String> {
    let cleaned: String = input
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| c.to_ascii_uppercase())
        .collect();

    let rest = cleaned
        .strip_prefix("VHRN-")
        .ok_or_else(|| "Paper envelope code should start with VHRN- (for example, VHRN-2-...).".to_string())?;
    let (idx_str, body_str) = rest
        .split_once('-')
        .ok_or_else(|| "Invalid paper envelope code format.".to_string())?;
    let index: u8 = idx_str
        .parse()
        .ok()
        .filter(|&n| n >= 1)
        .ok_or_else(|| "Invalid envelope number in paper code.".to_string())?;

    let mut bit_buf: u32 = 0;
    let mut bits_in_buf: u8 = 0;
    let mut decoded = Vec::new();
    for ch in body_str.chars() {
        if ch == '-' {
            continue;
        }
        let norm = match ch {
            'O' => '0',
            'I' | 'L' => '1',
            other => other,
        };
        let val = CROCKFORD_ALPHABET
            .iter()
            .position(|&b| b as char == norm)
            .ok_or_else(|| format!("Unrecognized character '{ch}' in paper envelope code."))?
            as u32;
        bit_buf = (bit_buf << 5) | val;
        bits_in_buf += 5;
        while bits_in_buf >= 8 {
            bits_in_buf -= 8;
            decoded.push(((bit_buf >> bits_in_buf) & 0xFF) as u8);
        }
    }

    if bits_in_buf > 0 && (bit_buf & ((1u32 << bits_in_buf) - 1)) != 0 {
        decoded.zeroize();
        return Err(
            "Paper envelope code checksum mismatch — please double-check the final character."
                .into(),
        );
    }

    if decoded.len() != 33 {
        decoded.zeroize();
        return Err(
            "Paper envelope code looks incomplete — please double-check all characters.".into(),
        );
    }

    let expected_chk = compute_paper_checksum(index, &decoded[..32]);
    if decoded[32] != expected_chk {
        decoded.zeroize();
        return Err(
            "Paper envelope code checksum mismatch — please double-check for a typo.".into(),
        );
    }

    let bytes = decoded[..32].to_vec();
    decoded.zeroize();
    Ok(RecoveryShard {
        index,
        label: format!("Envelope #{index} (Paper Code)"),
        bytes,
    })
}

/// Validates a printable `VHRN-...` Paper Envelope Code and returns its `(index, label, checksum_short)`.
pub fn verify_paper_envelope_code(input: &str) -> Result<(u8, String, String), String> {
    let shard = decode_shard_paper_code(input)?;
    let checksum = compute_shard_checksum(shard.index, &shard.bytes);
    Ok((shard.index, shard.label.clone(), checksum[..12].to_string()))
}

fn compute_paper_checksum(index: u8, bytes: &[u8]) -> u8 {
    let mut h = blake3::Hasher::new();
    h.update(b"VAHREN-PAPER-ENVELOPE-v1|");
    h.update(&[index]);
    h.update(bytes);
    h.finalize().as_bytes()[0]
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
        let paper_code = encode_shard_paper_code(shard.index, &shard.bytes);

        let payload = ShardFilePayload {
            format: SHARD_FORMAT_VERSION.to_string(),
            index: shard.index,
            threshold: 3,
            total_shares: 5,
            label: shard.label.clone(),
            created_at,
            shard_hex,
            checksum_blake3: checksum_blake3.clone(),
            notice: "Vahren Family Envelope Key (1 of 5). Alone this file reveals zero readable information. Give each envelope to a separate trusted person or safe place. Any 3 envelopes together unlock ONLY the Family Folder — private Journal entries remain permanently unreadable.".to_string(),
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
            &paper_code,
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
            paper_code,
        });
    }

    Ok(summaries)
}

fn render_guardian_instruction_html(
    index: u8,
    label: &str,
    filename: &str,
    paper_code: &str,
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
<title>Vahren Family Envelope — {label}</title>
<style>
  body {{ font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", Georgia, sans-serif; color: #1f1c18; background: #fff; max-width: 700px; margin: 32px auto; padding: 0 24px; line-height: 1.6; }}
  h1 {{ font-family: Georgia, serif; border-bottom: 2px solid #1f1c18; padding-bottom: 10px; margin-bottom: 10px; font-size: 26px; }}
  .box {{ background: #faf7f2; border: 1px solid #d6cdc0; border-radius: 10px; padding: 14px 18px; margin: 16px 0; }}
  .code-card {{ background: #f8fafc; border: 2px dashed #1f1c18; border-radius: 12px; padding: 16px 18px; margin: 18px 0; }}
  .code-title {{ font-size: 12px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.08em; color: #5c544b; margin-bottom: 8px; }}
  .paper-code {{ font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 16px; font-weight: 700; letter-spacing: 0.06em; word-break: break-word; line-height: 1.7; color: #0f172a; }}
  .reminder {{ background: #fffbeb; border: 1px solid #d97706; border-radius: 10px; padding: 12px 16px; margin: 16px 0; font-size: 13px; color: #78350f; }}
  code {{ font-family: ui-monospace, monospace; background: #efeae2; padding: 2px 6px; border-radius: 4px; font-size: 12.5px; }}
  @media print {{ body {{ margin: 10mm; }} }}
</style>
</head>
<body>
  <h1>Vahren Family Envelope (#{index} of 5)</h1>
  <p><strong>Prepared For:</strong> {label}</p>
  <div class="box">
    <strong>What You Are Holding:</strong><br/>
    Someone who cares about you has trusted you with <strong>1 of 5 sealed Family Envelopes</strong>.
    By itself, this sheet cannot open anything — and if it is ever lost, nobody's privacy is exposed.
    Only when <strong>any 3 of the 5 envelopes</strong> are brought together will their <strong>Family Folder</strong> (wills, contacts, home documents, and farewell letters) unlock cleanly.
  </div>

  <div class="code-card">
    <div class="code-title">Printable Paper Envelope Code (Works Without Any USB Drive)</div>
    <div class="paper-code">{paper_code}</div>
    <p style="font-size:12px;color:#5c544b;margin:8px 0 0;">
      You can store this printed page in a safe — OR keep the companion digital file <code>{filename}</code>. Either one works identically.
    </p>
  </div>

  <h3>How to Open the Family Folder (When Needed)</h3>
  <ol>
    <li>Gather <strong>any 3 of the 5</strong> printed Family Envelopes (or their <code>.vahren-shard</code> files).</li>
    <li>Open <strong>Vahren</strong> on the computer holding the vault file <code>vault.db</code> (no password is needed).</li>
    <li>On the lock screen, click <strong>Family member opening a Family Folder?</strong></li>
    <li>Add all 3 envelopes (choose each file <em>or</em> type/paste the Paper Envelope Code above), then click <strong>Save Readable Family Binder…</strong> to open <code>Open-Family-Folder.html</code> and every saved PDF, deed, or letter.</li>
  </ol>

  <div class="reminder">
    <strong>Important Note for the Vault Owner:</strong> Keep an encrypted backup copy of your <code>vault.db</code> file (from <em>Settings &rarr; Back Up Everything</em>) in a safe place or backup drive so your family can still open the Family Folder even if your computer is lost or damaged.
  </div>

  <p style="font-size:13px;color:#5c544b;">
    <em>Privacy Boundary:</em> Private <strong>My Journal</strong> entries are permanently excluded from these envelopes and stay private forever.
  </p>
  <p style="font-family:ui-monospace,monospace;font-size:11px;color:#64748b;margin-top:20px;">
    Created (UTC): {created_iso} · Integrity Check: {checksum_prefix}… · 3-of-5 Offline Recovery
  </p>
</body>
</html>
"#,
        index = index,
        label = esc(label),
        filename = esc(filename),
        paper_code = esc(paper_code),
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

fn reconstruct_estate_from_inputs(
    store: &EncryptedStore,
    inputs: &[ShardInput],
) -> Result<ReconstructedEstate, String> {
    if inputs.len() < 3 {
        return Err(format!(
            "Please add at least 3 distinct Family Envelopes (currently have {}). Any 2 envelopes alone cannot unlock anything.",
            inputs.len()
        ));
    }

    let mut recovery_shards = Vec::with_capacity(inputs.len());
    let mut shards_used = Vec::with_capacity(inputs.len());

    for input in inputs {
        match input {
            ShardInput::FilePath { path } => {
                let meta = fs::metadata(path)
                    .map_err(|e| format!("Failed reading envelope file {}: {e}", path.display()))?;
                if !meta.is_file() || meta.len() > 64 * 1024 {
                    return Err(format!(
                        "Envelope file {} is not a valid regular shard file (max 64 KiB)",
                        path.display()
                    ));
                }
                let raw = fs::read_to_string(path)
                    .map_err(|e| format!("Failed reading envelope file {}: {e}", path.display()))?;
                let parsed: ShardFilePayload = serde_json::from_str(&raw)
                    .map_err(|e| format!("Invalid envelope file {}: {e}", path.display()))?;
                if parsed.format != SHARD_FORMAT_VERSION {
                    return Err(format!("Unsupported envelope format in {}", path.display()));
                }
                let bytes = hex::decode(&parsed.shard_hex)
                    .map_err(|_| format!("Corrupt envelope data in {}", path.display()))?;
                let expected_checksum = compute_shard_checksum(parsed.index, &bytes);
                if expected_checksum != parsed.checksum_blake3 {
                    return Err(format!(
                        "Integrity check failed for {} (file may be damaged)",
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
            ShardInput::PaperCode { code } => {
                let shard = decode_shard_paper_code(code)?;
                shards_used.push(shard.label.clone());
                recovery_shards.push(shard);
            }
        }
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
    let inputs: Vec<ShardInput> = shard_paths
        .iter()
        .cloned()
        .map(|path| ShardInput::FilePath { path })
        .collect();
    verify_heir_recovery_from_inputs(store, &inputs)
}

/// Verifies heir recovery from any combination of >= 3 `.vahren-shard` files or printed `VHRN-...` Paper Envelope Codes.
pub fn verify_heir_recovery_from_inputs(
    store: &EncryptedStore,
    inputs: &[ShardInput],
) -> Result<HeirRecoveryReport, String> {
    let rec = reconstruct_estate_from_inputs(store, inputs)?;
    let recovered_attachments: Vec<AttachmentMeta> =
        rec.attachments.iter().map(|a| a.meta.clone()).collect();

    let incineration_proof_summary = format!(
        "Unlocked {} Family Folder note(s) and {} attached document(s) using 3 envelopes (Estate key fp: {}). {} private/other vault row(s) and {} private attachment(s) remained permanently unreadable.",
        rec.records.len(),
        recovered_attachments.len(),
        rec.estate_root_fingerprint,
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

/// Exports the full recovered Family Folder binder (`Open-Family-Folder.html` + `recovered-family-pack.md`
/// + all decrypted PDF wills, home deeds, and family photos) into `dest_dir`.
pub fn export_heir_recovery_pack(
    store: &EncryptedStore,
    shard_paths: &[PathBuf],
    dest_dir: &Path,
) -> Result<HeirPackExportSummary, String> {
    let inputs: Vec<ShardInput> = shard_paths
        .iter()
        .cloned()
        .map(|path| ShardInput::FilePath { path })
        .collect();
    export_heir_recovery_pack_from_inputs(store, &inputs, dest_dir)
}

/// Exports the full recovered Family Folder binder from any mix of files or printed Paper Envelope Codes.
pub fn export_heir_recovery_pack_from_inputs(
    store: &EncryptedStore,
    inputs: &[ShardInput],
    dest_dir: &Path,
) -> Result<HeirPackExportSummary, String> {
    let rec = reconstruct_estate_from_inputs(store, inputs)?;
    fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Failed creating recovery pack directory: {e}"))?;

    let recovered_iso = format_iso_utc(unix_timestamp_secs());
    let mut md = String::new();
    writeln!(md, "# Vahren Family Folder — Recovered Binder\n").ok();
    writeln!(
        md,
        "- **Opened (UTC):** `{recovered_iso}`\n- **Estate Root Fingerprint:** `{}`\n- **Envelopes Used:** {}\n- **Notes Recovered:** {}\n- **Documents Recovered:** {}\n",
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

    let esc = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    };
    let mut html_cards = String::new();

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
        let mut att_links_html = String::new();
        if !entry_atts.is_empty() {
            writeln!(md, "- **Attached Files:**").ok();
            att_links_html.push_str("<div class=\"atts\"><strong>Attached Documents:</strong><ul>");
            for a in &entry_atts {
                let safe_name = sanitize_filename(&a.meta.filename);
                let safe_prefix: String = a
                    .meta
                    .id
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric())
                    .take(8)
                    .collect();
                let safe_prefix = if safe_prefix.is_empty() {
                    "att".to_string()
                } else {
                    safe_prefix
                };
                let out_name = format!("{safe_prefix}_{safe_name}");
                writeln!(md, "  - `attachments/{out_name}` ({} bytes)", a.meta.size_bytes).ok();
                att_links_html.push_str(&format!(
                    "<li><a href=\"attachments/{href}\" download>{name}</a> <span class=\"meta\">({kb} KB)</span></li>",
                    href = esc(&out_name),
                    name = esc(&a.meta.filename),
                    kb = a.meta.size_bytes.div_ceil(1024),
                ));
            }
            att_links_html.push_str("</ul></div>");
        }
        writeln!(md, "\n{}\n\n---\n", entry.body).ok();

        let body_html = esc(&entry.body).replace('\n', "<br/>");
        html_cards.push_str(&format!(
            "<article class=\"card\"><h2>{title}</h2><div class=\"dates\">Updated {updated}</div><div class=\"body\">{body}</div>{atts}</article>\n",
            title = esc(&entry.title),
            updated = esc(&format_iso_utc(entry.updated_at)),
            body = body_html,
            atts = att_links_html,
        ));
    }

    let mut attachments_written = 0usize;
    for a in &rec.attachments {
        let safe_name = sanitize_filename(&a.meta.filename);
        let safe_prefix: String = a
            .meta
            .id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(8)
            .collect();
        let safe_prefix = if safe_prefix.is_empty() {
            "att".to_string()
        } else {
            safe_prefix
        };
        let out_name = format!("{safe_prefix}_{safe_name}");
        let dest = att_dir.join(&out_name);
        if dest.parent() != Some(att_dir.as_path()) {
            return Err("Refused unsafe attachment extraction path".into());
        }
        crate::crypto::write_private_file(&dest, &a.data)?;
        attachments_written += 1;
    }

    let markdown_path = dest_dir.join("recovered-family-pack.md");
    fs::write(&markdown_path, md.as_bytes())
        .map_err(|e| format!("Failed writing recovered Markdown pack: {e}"))?;

    let html_binder_path = dest_dir.join("Open-Family-Folder.html");
    let binder_html = format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8" />
<title>Family Folder — Vahren Binder</title>
<style>
  body {{ font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", Georgia, sans-serif; background: #faf7f2; color: #1f1c18; max-width: 820px; margin: 36px auto; padding: 0 24px 60px; line-height: 1.65; }}
  header {{ border-bottom: 2px solid #d6cdc0; padding-bottom: 16px; margin-bottom: 24px; display: flex; justify-content: space-between; align-items: flex-end; flex-wrap: wrap; gap: 12px; }}
  h1 {{ font-family: Georgia, serif; margin: 0; font-size: 30px; }}
  .sub {{ color: #5c544b; font-size: 14px; margin: 6px 0 0; }}
  .print-btn {{ background: #1f1c18; color: #faf7f2; border: none; border-radius: 10px; padding: 10px 18px; font-size: 14px; font-weight: 600; cursor: pointer; }}
  .card {{ background: #fff; border: 1px solid #e6dfd5; border-radius: 14px; padding: 22px 26px; margin-bottom: 18px; box-shadow: 0 2px 10px rgba(31,28,24,0.04); }}
  .card h2 {{ font-family: Georgia, serif; margin: 0 0 6px; font-size: 21px; }}
  .dates {{ font-size: 12.5px; color: #786f65; margin-bottom: 14px; }}
  .body {{ font-size: 15px; white-space: pre-wrap; }}
  .atts {{ margin-top: 16px; padding-top: 12px; border-top: 1px solid #efeae2; font-size: 14px; }}
  .atts a {{ color: #9a6312; font-weight: 600; }}
  .meta {{ color: #786f65; font-size: 12.5px; }}
  footer {{ margin-top: 28px; font-size: 12.5px; color: #786f65; }}
  @media print {{ body {{ background: #fff; margin: 8mm; }} .print-btn {{ display: none; }} .card {{ box-shadow: none; page-break-inside: avoid; }} }}
</style>
</head>
<body>
  <header>
    <div>
      <h1>Family Folder</h1>
      <p class="sub">{rec_count} note(s) &amp; {att_count} attached document(s) · Opened {opened}</p>
    </div>
    <button class="print-btn" onclick="window.print()">Print Binder</button>
  </header>
  {cards}
  <footer>
    Envelopes used: {envelopes}<br/>
    Private personal journal entries were permanently excluded and remain unreadable.
  </footer>
</body>
</html>
"#,
        rec_count = rec.records.len(),
        att_count = attachments_written,
        opened = esc(&recovered_iso),
        cards = if html_cards.is_empty() {
            "<div class=\"card\"><p>No notes were saved inside the Family Folder yet.</p></div>".to_string()
        } else {
            html_cards
        },
        envelopes = esc(&rec.shards_used.join(" · ")),
    );
    fs::write(&html_binder_path, binder_html.as_bytes())
        .map_err(|e| format!("Failed writing HTML family binder: {e}"))?;

    Ok(HeirPackExportSummary {
        output_dir: dest_dir.display().to_string(),
        markdown_path: markdown_path.display().to_string(),
        html_binder_path: html_binder_path.display().to_string(),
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
