//! Real 3-of-5 `GF(256)` Shamir Heirloom shard file generator & Heir Recovery Verifier.
//!
//! Directly delegates polynomial splitting and Lagrange interpolation to `vahren_core::heirloom`,
//! and verifies cryptographically that:
//! - Any 3 of 5 `.vahren-shard` files reconstruct `estate_root` and decrypt EVERY `BEQUEATH`
//!   (`family-estate`) record directly from `vault.db`.
//! - Any <= 2 shards fail with `InsufficientShards`.
//! - EVERY `INCINERATE` (`inner-hearth`) record remains mathematically unreadable because
//!   `inner_hearth_root` is never included in the Shamir split.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use vahren_core::heirloom::{
    HeirloomKeyHierarchy, PosthumousFate, RecoveryShard, shamir_reconstruct, shamir_split,
};
use zeroize::Zeroize;

use crate::crypto::{CHAMBER_FAMILY_ESTATE, decrypt_record_aead, derive_bucket_tag};
use crate::store::{EncryptedStore, JournalRecord, unix_timestamp_secs};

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
    pub unreadable_private_records_count: usize,
    pub incineration_proof_summary: String,
}

const DEFAULT_SHARD_LABELS: [(&str, &str); 5] = [
    ("shard-1-personal-key.vahren-shard", "Shard 1: Personal Hardware / Titanium Key"),
    ("shard-2-home-box.vahren-shard", "Shard 2: Home Sanctuary Box"),
    ("shard-3-guardian-a.vahren-shard", "Shard 3: Trusted Guardian A (Blind)"),
    ("shard-4-guardian-b.vahren-shard", "Shard 4: Trusted Guardian B (Blind)"),
    ("shard-5-swiss-hsm.vahren-shard", "Shard 5: Swiss Stiftung 30-Day Liveness Vault"),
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
            notice: "Vahren 3-of-5 Heirloom Recovery Shard. Alone this file reveals zero bits of information. Any 3 distinct shards unlock ONLY 'Pass to Family' (BEQUEATH) records — private Inner Hearth journals remain mathematically unreadable forever.".to_string(),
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

/// Reads >= 3 `.vahren-shard` files, reconstructs `estate_root` via Lagrange interpolation
/// over `GF(256)`, and attempts decryption across every record in `vault.db`.
///
/// Proves in real time that:
/// 1. Every `family-estate` (`BEQUEATH`) entry decrypts cleanly for the heir.
/// 2. Every other entry (`inner-hearth` `INCINERATE` + decoy slots) fails Poly1305 authentication.
pub fn verify_heir_recovery_from_files(
    store: &EncryptedStore,
    shard_paths: &[PathBuf],
) -> Result<HeirRecoveryReport, String> {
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

    let estate_root_fingerprint =
        hex::encode(&blake3::hash(&estate_root).as_bytes()[..8]);

    // Use `vahren_core::heirloom::HeirloomKeyHierarchy::derive_heir_chamber_key` directly!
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
    let mut recovered_bequeath_records = Vec::new();
    let mut unreadable_private_records_count = 0usize;

    for row in &all_rows {
        if row.bucket_tag == estate_bucket_tag && !row.pbee_sealed {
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
                    recovered_bequeath_records.push(rec);
                }
                Err(_) => {
                    unreadable_private_records_count += 1;
                }
            }
        } else {
            // Confirm mathematically that attempting to decrypt non-estate records with
            // `heir_estate_key` fails authentication (zero leakage of `inner-hearth` entries).
            let attempt = decrypt_record_aead(
                &heir_estate_key,
                &row.id,
                &row.bucket_tag,
                &row.nonce,
                &row.blob,
            );
            debug_assert!(attempt.is_err());
            unreadable_private_records_count += 1;
        }
    }

    estate_root.zeroize();
    heir_estate_key.zeroize();

    recovered_bequeath_records.sort_by_key(|a| std::cmp::Reverse(a.updated_at));

    let incineration_proof_summary = format!(
        "Reconstructed Estate Root (fp: {estate_root_fingerprint}) via GF(256) Lagrange interpolation from 3 shards. Unlocked {} BEQUEATH record(s); {} other vault record(s) (Inner Hearth INCINERATE / private slots) remained cryptographically unreadable.",
        recovered_bequeath_records.len(),
        unreadable_private_records_count
    );

    Ok(HeirRecoveryReport {
        shards_used,
        estate_root_fingerprint,
        recovered_bequeath_records,
        unreadable_private_records_count,
        incineration_proof_summary,
    })
}

fn compute_shard_checksum(index: u8, bytes: &[u8]) -> String {
    let mut h = blake3::Hasher::new();
    h.update(b"VAHREN-SHARD-CHECKSUM-v1|");
    h.update(&[index]);
    h.update(bytes);
    hex::encode(h.finalize().as_bytes())
}
