//! Forensically hardened zero-plaintext SQLite storage layer for `vahren-vault`.
//!
//! Security invariants enforced at the schema level:
//! 1. `vault_header` ALWAYS contains two identical-size slots (`slot_id` 0 and 1) so
//!    an adversary cannot tell whether a Travel Decoy vault exists or Slot 1 is CSPRNG chaff.
//! 2. **Zero plaintext `settings` table:** Real-only configuration (`pbee_token_dir`,
//!    `idle_lock_minutes`, `preferred_ai_model`, `pbee_record_ids`) lives inside an AEAD-encrypted
//!    row under `CHAMBER_REAL_CONFIG` — invisible when locked, in Decoy mode, or under forensic scan.
//! 3. **Zero plaintext PBEE tells:** `records` contains NO `pbee_sealed` flag column and NO
//!    nullable `pbee_auth_tag` column. Every row carries an identical-length 32-byte `aux_tag`
//!    (either real fresh-pad BLAKE3 MAC for PBEE rows or uniform 32B random noise for Tier-1 rows)
//!    plus 8 uniform random chaff rows seeded at vault initialization.
//! 4. **Encrypted binary attachments (`attachments` table):** 4 KiB-padded `XChaCha20-Poly1305`
//!    blobs keyed identically to their parent chamber (`EstateRoot` for `family-estate` so heirs
//!    recover PDF wills/deeds cleanly; `InnerHearthRoot` for `inner-hearth` so private files die
//!    cleanly with the owner).

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rand::RngCore;
use rand_core::OsRng;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use vahren_core::pbee::NodeShare;

use crate::crypto::{
    CHAMBER_DECOY_NOTES, CHAMBER_DECOY_PACKING, CHAMBER_DECOY_RECIPES, CHAMBER_FAMILY_ESTATE,
    CHAMBER_INNER_HEARTH, CHAMBER_REAL_CONFIG, HEADER_BUNDLE_LEN, KdfParams, MAX_ATTACHMENT_BYTES,
    SEALED_HEADER_LEN, SealedHeaderSlot, UnlockedKeys, VaultMode, decrypt_attachment_aead,
    decrypt_record_aead, encrypt_attachment_aead, encrypt_record_aead, new_record_id,
    pbee_materialize_from_token_dir, pbee_seal_to_token_dir, random_32_bytes,
    random_chaff_header_slot, seal_header_slot, shred_token_share_file, token_share_path,
    try_unseal_header_slot,
};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use zeroize::Zeroize;

const REAL_CONFIG_RECORD_ID: &str = "cfg-0000000000000000000000000001";
const INITIAL_CHAFF_ROWS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordFate {
    Incinerate,
    Bequeath,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiReflection {
    pub created_at: u64,
    pub engine: String,
    pub model: String,
    pub prompt_summary: String,
    pub response: String,
}

/// Real-only sanctuary configuration stored strictly encrypted inside `records`
/// under `CHAMBER_REAL_CONFIG` (never in plaintext SQLite columns).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RealVaultConfig {
    pub pbee_token_dir: Option<String>,
    pub idle_lock_minutes: u32,
    pub preferred_ai_model: Option<String>,
    #[serde(default)]
    pub pbee_record_ids: HashSet<String>,
}

impl Default for RealVaultConfig {
    fn default() -> Self {
        Self {
            pbee_token_dir: None,
            idle_lock_minutes: 15,
            preferred_ai_model: None,
            pbee_record_ids: HashSet::new(),
        }
    }
}

/// Input bundle for creating or updating an encrypted vault record.
pub struct RecordDraft<'a> {
    pub chamber: &'a str,
    pub existing_id: Option<&'a str>,
    pub title: String,
    pub body: String,
    pub use_pbee: bool,
    pub reflections: Vec<AiReflection>,
    pub tags: Vec<String>,
    pub created_at_override: Option<u64>,
    pub trashed_at: Option<u64>,
}

/// Decrypted record payload held strictly in RAM and encrypted inside a 512-byte bucket on disk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JournalRecord {
    pub id: String,
    pub chamber: String,
    pub title: String,
    pub body: String,
    pub fate: RecordFate,
    pub created_at: u64,
    pub updated_at: u64,
    pub pbee_sealed: bool,
    pub reflections: Vec<AiReflection>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub trashed_at: Option<u64>,
}

/// Local-only aggregate statistics computed strictly in RAM (zero network, zero entry text).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SanctuaryPulse {
    pub hearth_entries: usize,
    pub family_entries: usize,
    pub total_attachments: usize,
    pub distinct_active_days_30d: usize,
    pub pbee_sealed_count: usize,
    pub has_recovery_kit: bool,
}

/// Unified search match returned by Global `⌘K` Command Palette across active unlocked chambers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHit {
    pub id: String,
    pub chamber: String,
    pub title: String,
    pub snippet: String,
    pub tags: Vec<String>,
    pub updated_at: u64,
}

/// Metadata for an encrypted binary attachment (PDF, photo, document) returned to UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttachmentMeta {
    pub id: String,
    pub record_id: String,
    pub chamber: String,
    pub filename: String,
    pub mime_type: String,
    pub size_bytes: usize,
    pub created_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct EncryptedAttachmentPayload {
    pub meta: AttachmentMeta,
    pub data: Vec<u8>,
}

/// Summary returned for a Tier-0 PBEE record when the paired USB/token folder is detached.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SealedPbeeStub {
    pub id: String,
    pub chamber: String,
    pub ciphertext_bytes: usize,
    pub node_share_preview_hex: String,
    pub auth_tag_hex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListRecordsResult {
    pub records: Vec<JournalRecord>,
    pub trashed_records: Vec<JournalRecord>,
    pub detached_pbee_records: Vec<SealedPbeeStub>,
    pub token_dir_connected: bool,
}

/// Raw on-disk ciphertext proof exposed to the user in `Proof Mode (⌘I)`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RawDiskProof {
    pub record_id: String,
    pub bucket_tag_hex: String,
    pub nonce_hex: String,
    pub blob_bytes: usize,
    pub blob_preview_hex: String,
    pub pbee_sealed: bool,
    pub pbee_auth_tag_hex: Option<String>,
    pub token_file_present: bool,
    pub token_file_path: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct RawRecordRow {
    pub id: String,
    pub bucket_tag: [u8; 32],
    pub nonce: [u8; 24],
    pub blob: Vec<u8>,
    pub aux_tag: [u8; 32],
}

#[derive(Debug, Clone)]
pub(crate) struct RawAttachmentRow {
    pub id: String,
    pub bucket_tag: [u8; 32],
    pub nonce: [u8; 24],
    pub blob: Vec<u8>,
}

pub struct EncryptedStore {
    conn: Connection,
    db_path: PathBuf,
}

impl EncryptedStore {
    pub fn open(db_path: impl AsRef<Path>) -> Result<Self, String> {
        let db_path = db_path.as_ref().to_path_buf();
        if let Some(parent) = db_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed creating vault directory: {e}"))?;
        }
        let conn =
            Connection::open(&db_path).map_err(|e| format!("Failed opening SQLite vault: {e}"))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA secure_delete = ON;
             PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS vault_header (
                 slot_id INTEGER PRIMARY KEY,
                 salt BLOB NOT NULL,
                 kdf_m_kib INTEGER NOT NULL,
                 kdf_t_cost INTEGER NOT NULL,
                 kdf_p_cost INTEGER NOT NULL,
                 nonce BLOB NOT NULL,
                 wrapped_root BLOB NOT NULL
             );
             CREATE TABLE IF NOT EXISTS records (
                 record_id TEXT PRIMARY KEY,
                 bucket_tag BLOB NOT NULL,
                 nonce BLOB NOT NULL,
                 blob BLOB NOT NULL,
                 aux_tag BLOB NOT NULL
             );
             CREATE TABLE IF NOT EXISTS attachments (
                 attachment_id TEXT PRIMARY KEY,
                 record_id TEXT NOT NULL,
                 bucket_tag BLOB NOT NULL,
                 nonce BLOB NOT NULL,
                 blob BLOB NOT NULL
             );",
        )
        .map_err(|e| format!("Failed initializing vault schema: {e}"))?;

        let store = Self { conn, db_path };
        store.migrate_legacy_v010_if_needed()?;
        Ok(store)
    }

    /// Cleanly upgrades an early `v0.1.0` vault schema (which had `pbee_sealed` / `settings`)
    /// to the forensically hardened `v0.1.1` layout without breaking existing databases.
    fn migrate_legacy_v010_if_needed(&self) -> Result<(), String> {
        let mut has_aux_tag = false;
        {
            let mut stmt = self
                .conn
                .prepare("PRAGMA table_info(records)")
                .map_err(|e| format!("Schema inspect failed: {e}"))?;
            let cols = stmt
                .query_map([], |r| r.get::<_, String>(1))
                .map_err(|e| format!("Schema read failed: {e}"))?;
            for c in cols.flatten() {
                if c == "aux_tag" {
                    has_aux_tag = true;
                }
            }
        }
        if !has_aux_tag {
            self.conn
                .execute_batch(
                    "CREATE TABLE records_v2 (
                         record_id TEXT PRIMARY KEY,
                         bucket_tag BLOB NOT NULL,
                         nonce BLOB NOT NULL,
                         blob BLOB NOT NULL,
                         aux_tag BLOB NOT NULL
                     );
                     INSERT INTO records_v2 (record_id, bucket_tag, nonce, blob, aux_tag)
                     SELECT record_id, bucket_tag, nonce, blob, COALESCE(pbee_auth_tag, randomblob(32))
                     FROM records;
                     DROP TABLE records;
                     ALTER TABLE records_v2 RENAME TO records;
                     DROP TABLE IF EXISTS settings;",
                )
                .map_err(|e| format!("Legacy v0.1.0 vault migration failed: {e}"))?;
        } else {
            let _ = self.conn.execute("DROP TABLE IF EXISTS settings", []);
        }
        Ok(())
    }

    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    /// Truncates the SQLite WAL file on lock so deleted/overwritten pages do not linger in `-wal`.
    pub fn checkpoint_and_scrub(&self) {
        let _ = self
            .conn
            .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
    }

    pub fn is_initialized(&self) -> Result<bool, String> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM vault_header", [], |r| r.get(0))
            .map_err(|e| format!("Header check failed: {e}"))?;
        Ok(count >= 2)
    }

    pub fn initialize_vault(
        &mut self,
        real_passphrase: &str,
        decoy_passphrase: Option<&str>,
        kdf: KdfParams,
    ) -> Result<UnlockedKeys, String> {
        if real_passphrase.trim().len() < 6 {
            return Err("Passphrase must be at least 6 characters".into());
        }
        if let Some(decoy) = decoy_passphrase {
            if decoy.trim().len() < 6 {
                return Err("Travel Decoy passphrase must be at least 6 characters".into());
            }
            if decoy == real_passphrase {
                return Err(
                    "Travel Decoy passphrase must differ from your Sanctuary passphrase".into(),
                );
            }
        }
        if self.is_initialized()? {
            return Err("Vault is already initialized at this location".into());
        }

        let real_keys = UnlockedKeys::generate(VaultMode::Real);
        let slot0 = seal_header_slot(0, real_passphrase, kdf, &real_keys)?;

        let (slot1, decoy_keys_opt) = match decoy_passphrase {
            Some(decoy_pw) => {
                let decoy_keys = UnlockedKeys::generate(VaultMode::Decoy);
                let sealed = seal_header_slot(1, decoy_pw, kdf, &decoy_keys)?;
                (sealed, Some(decoy_keys))
            }
            None => (random_chaff_header_slot(1, kdf), None),
        };

        self.write_header_slot(&slot0)?;
        self.write_header_slot(&slot1)?;
        // Always write identical-size Slot 2 (Personal Emergency Recovery Kit chaff until generated)
        let slot2 = random_chaff_header_slot(2, kdf);
        self.write_header_slot(&slot2)?;

        // Write default encrypted RealVaultConfig (invisible outside Slot 0)
        self.save_real_config(&real_keys, &RealVaultConfig::default())?;

        // Insert constant-distribution uniform random chaff rows so SQLite row count never
        // proves whether Slot 0 contains real entries when Slot 1 (Decoy) is coerced.
        self.insert_chaff_rows(INITIAL_CHAFF_ROWS)?;

        if let Some(decoy_keys) = decoy_keys_opt {
            self.seed_benign_decoy_records(&decoy_keys)?;
        }

        Ok(real_keys)
    }

    /// Creates an atomic, single-file, 100% encrypted vault snapshot via SQLite `VACUUM INTO`.
    pub fn backup_encrypted_vault(&self, dest: &Path) -> Result<u64, String> {
        if dest == self.db_path {
            return Err("Backup destination cannot overwrite the active vault file".into());
        }
        if dest.exists() {
            fs::remove_file(dest)
                .map_err(|e| format!("Failed replacing existing backup file: {e}"))?;
        }
        self.checkpoint_and_scrub();
        let dest_str = dest
            .to_str()
            .ok_or_else(|| "Invalid UTF-8 backup path".to_string())?;
        self.conn
            .execute("VACUUM INTO ?1", params![dest_str])
            .map_err(|e| format!("Encrypted vault backup failed: {e}"))?;
        let meta = fs::metadata(dest).map_err(|e| format!("Backup stat failed: {e}"))?;
        Ok(meta.len())
    }

    /// Seals the living owner's Real keys into Header Slot 2 under a 24-word Recovery Kit KEK.
    pub fn seal_recovery_slot(
        &self,
        keys: &UnlockedKeys,
        recovery_kek: &[u8; 32],
        kdf: KdfParams,
    ) -> Result<(), String> {
        if keys.mode != VaultMode::Real {
            return Err("Recovery sheet unavailable in current mode".into());
        }
        let salt = [0u8; 16];
        let mut nonce_bytes = [0u8; 24];
        OsRng.fill_bytes(&mut nonce_bytes);

        let mut plaintext = [0u8; HEADER_BUNDLE_LEN];
        plaintext[..32].copy_from_slice(&keys.primary_root);
        plaintext[32..].copy_from_slice(&keys.secondary_root);

        let cipher = XChaCha20Poly1305::new(recovery_kek.into());
        let wrapped_root = cipher
            .encrypt(
                XNonce::from_slice(&nonce_bytes),
                Payload {
                    msg: &plaintext,
                    aad: b"vahren-header-slot-v1|2",
                },
            )
            .map_err(|_| "Recovery slot sealing failed".to_string())?;
        plaintext.zeroize();
        debug_assert_eq!(wrapped_root.len(), SEALED_HEADER_LEN);

        let slot2 = SealedHeaderSlot {
            slot_id: 2,
            salt,
            kdf,
            nonce: nonce_bytes,
            wrapped_root,
        };
        self.write_header_slot(&slot2)?;
        self.checkpoint_and_scrub();
        Ok(())
    }

    /// Recovers Real keys from Header Slot 2 using a validated 24-word Recovery Kit KEK
    /// and re-seals Slot 0 under `new_real_passphrase`.
    pub fn recover_slot0_with_recovery_kek(
        &self,
        recovery_kek: &[u8; 32],
        new_real_passphrase: &str,
        kdf: KdfParams,
    ) -> Result<UnlockedKeys, String> {
        if new_real_passphrase.trim().len() < 6 {
            return Err("New passphrase must be at least 6 characters".into());
        }
        let slot2 = self
            .read_header_slot(2)?
            .ok_or_else(|| "No Emergency Recovery Sheet has been generated for this vault".to_string())?;

        let cipher = XChaCha20Poly1305::new(recovery_kek.into());
        let mut plain = cipher
            .decrypt(
                XNonce::from_slice(&slot2.nonce),
                Payload {
                    msg: &slot2.wrapped_root,
                    aad: b"vahren-header-slot-v1|2",
                },
            )
            .map_err(|_| "Recovery phrase did not match this vault".to_string())?;

        if plain.len() != HEADER_BUNDLE_LEN {
            plain.zeroize();
            return Err("Corrupt recovery slot bundle".into());
        }
        let mut primary_root = [0u8; 32];
        let mut secondary_root = [0u8; 32];
        primary_root.copy_from_slice(&plain[..32]);
        secondary_root.copy_from_slice(&plain[32..]);
        plain.zeroize();

        let keys = UnlockedKeys {
            primary_root,
            secondary_root,
            mode: VaultMode::Real,
        };

        // Ensure new real passphrase doesn't accidentally collide with Slot 1 Decoy
        if let Some(slot1) = self.read_header_slot(1)?
            && try_unseal_header_slot(&slot1, new_real_passphrase, VaultMode::Decoy)?.is_some()
        {
            return Err("New passphrase cannot match your Travel Decoy passphrase".into());
        }

        let new_slot0 = seal_header_slot(0, new_real_passphrase, kdf, &keys)?;
        self.write_header_slot(&new_slot0)?;
        self.checkpoint_and_scrub();
        Ok(keys)
    }

    pub fn has_recovery_slot_configured(&self) -> bool {
        self.read_header_slot(2)
            .ok()
            .flatten()
            .map(|s| s.salt == [0u8; 16])
            .unwrap_or(false)
    }

    /// Re-wraps Slot 0 header with a brand-new passphrase while preserving `InnerHearthRoot`
    /// and `EstateRoot` (and all existing records, attachments, and Heirloom shards) intact.
    pub fn change_real_passphrase(
        &mut self,
        current_passphrase: &str,
        new_passphrase: &str,
        kdf: KdfParams,
    ) -> Result<(), String> {
        if new_passphrase.trim().len() < 6 {
            return Err("New passphrase must be at least 6 characters".into());
        }
        let slot0 = self
            .read_header_slot(0)?
            .ok_or_else(|| "Vault not initialized".to_string())?;
        let keys = try_unseal_header_slot(&slot0, current_passphrase, VaultMode::Real)?
            .ok_or_else(|| "Current Sanctuary passphrase is incorrect".to_string())?;

        // Ensure new passphrase doesn't accidentally collide with Slot 1 Decoy
        if let Some(slot1) = self.read_header_slot(1)?
            && try_unseal_header_slot(&slot1, new_passphrase, VaultMode::Decoy)?.is_some()
        {
            return Err("New passphrase cannot match your Travel Decoy passphrase".into());
        }

        let resealed = seal_header_slot(0, new_passphrase, kdf, &keys)?;
        self.write_header_slot(&resealed)?;
        self.checkpoint_and_scrub();
        Ok(())
    }

    /// Configures or rotates the Travel Decoy passphrase (Slot 1) while unlocked in Real mode.
    ///
    /// If `current_decoy_passphrase` unlocks Slot 1, re-wraps the existing Decoy root so
    /// all prior user-edited Decoy notes are preserved cleanly without orphaning rows.
    /// Otherwise creates a fresh Decoy root and seeds benign starter entries.
    pub fn configure_decoy_passphrase(
        &mut self,
        current_real_passphrase: &str,
        current_decoy_passphrase: Option<&str>,
        new_decoy_passphrase: &str,
        kdf: KdfParams,
    ) -> Result<bool, String> {
        if new_decoy_passphrase.trim().len() < 6 {
            return Err("Travel Decoy passphrase must be at least 6 characters".into());
        }
        if new_decoy_passphrase == current_real_passphrase {
            return Err(
                "Travel Decoy passphrase must differ from your Sanctuary passphrase".into(),
            );
        }

        let slot0 = self
            .read_header_slot(0)?
            .ok_or_else(|| "Vault not initialized".to_string())?;
        if try_unseal_header_slot(&slot0, current_real_passphrase, VaultMode::Real)?.is_none() {
            return Err("Current Sanctuary passphrase is incorrect".into());
        }

        // If caller supplied existing decoy passphrase and it unlocks Slot 1, preserve existing Decoy notes!
        if let Some(old_decoy_pw) = current_decoy_passphrase.filter(|s| !s.trim().is_empty())
            && let Some(slot1) = self.read_header_slot(1)?
            && let Some(existing_decoy_keys) =
                try_unseal_header_slot(&slot1, old_decoy_pw, VaultMode::Decoy)?
        {
            let resealed = seal_header_slot(1, new_decoy_passphrase, kdf, &existing_decoy_keys)?;
            self.write_header_slot(&resealed)?;
            return Ok(true); // preserved existing decoy notes
        }

        let decoy_keys = UnlockedKeys::generate(VaultMode::Decoy);
        let slot1 = seal_header_slot(1, new_decoy_passphrase, kdf, &decoy_keys)?;
        self.write_header_slot(&slot1)?;
        self.seed_benign_decoy_records(&decoy_keys)?;
        Ok(false)
    }

    pub fn load_real_config(&self, keys: &UnlockedKeys) -> Result<RealVaultConfig, String> {
        if keys.mode != VaultMode::Real {
            return Ok(RealVaultConfig::default());
        }
        let bucket_tag = keys.chamber_bucket_tag(CHAMBER_REAL_CONFIG);
        let row = self
            .conn
            .query_row(
                "SELECT record_id, bucket_tag, nonce, blob, aux_tag
                 FROM records WHERE record_id = ?1 AND bucket_tag = ?2",
                params![REAL_CONFIG_RECORD_ID, bucket_tag.as_slice()],
                parse_raw_record_row,
            )
            .optional()
            .map_err(|e| format!("Failed reading encrypted config: {e}"))?;

        let Some(row) = row else {
            return Ok(RealVaultConfig::default());
        };
        let key = keys.chamber_key(CHAMBER_REAL_CONFIG);
        let plain = decrypt_record_aead(&key, &row.id, &row.bucket_tag, &row.nonce, &row.blob)?;
        serde_json::from_slice(&plain).map_err(|e| format!("Corrupt encrypted config JSON: {e}"))
    }

    pub fn save_real_config(
        &self,
        keys: &UnlockedKeys,
        cfg: &RealVaultConfig,
    ) -> Result<(), String> {
        if keys.mode != VaultMode::Real {
            return Err("Real config unavailable in current mode".into());
        }
        let json = serde_json::to_vec(cfg).map_err(|e| format!("Config encode error: {e}"))?;
        let key = keys.chamber_key(CHAMBER_REAL_CONFIG);
        let bucket_tag = keys.chamber_bucket_tag(CHAMBER_REAL_CONFIG);
        let (nonce, blob) = encrypt_record_aead(&key, REAL_CONFIG_RECORD_ID, &bucket_tag, &json)?;
        let aux_tag = random_32_bytes();
        self.conn
            .execute(
                "INSERT OR REPLACE INTO records (record_id, bucket_tag, nonce, blob, aux_tag)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    REAL_CONFIG_RECORD_ID,
                    bucket_tag.as_slice(),
                    nonce.as_slice(),
                    blob.as_slice(),
                    aux_tag.as_slice(),
                ],
            )
            .map_err(|e| format!("Failed saving encrypted config: {e}"))?;
        Ok(())
    }

    fn insert_chaff_rows(&self, count: usize) -> Result<(), String> {
        for _ in 0..count {
            let id = new_record_id();
            let bucket = random_32_bytes();
            let mut nonce = [0u8; 24];
            OsRng.fill_bytes(&mut nonce);
            let mut blob = vec![0u8; 512 + 16]; // Identical size to 1-bucket AEAD ciphertext!
            OsRng.fill_bytes(&mut blob);
            let aux_tag = random_32_bytes();
            self.conn
                .execute(
                    "INSERT INTO records (record_id, bucket_tag, nonce, blob, aux_tag)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        id,
                        bucket.as_slice(),
                        nonce.as_slice(),
                        blob.as_slice(),
                        aux_tag.as_slice(),
                    ],
                )
                .map_err(|e| format!("Failed inserting chaff row: {e}"))?;
        }
        Ok(())
    }

    fn write_header_slot(&self, slot: &SealedHeaderSlot) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO vault_header
                 (slot_id, salt, kdf_m_kib, kdf_t_cost, kdf_p_cost, nonce, wrapped_root)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    slot.slot_id,
                    slot.salt.as_slice(),
                    slot.kdf.m_cost_kib,
                    slot.kdf.t_cost,
                    slot.kdf.p_cost,
                    slot.nonce.as_slice(),
                    slot.wrapped_root.as_slice(),
                ],
            )
            .map_err(|e| format!("Failed writing header slot {}: {e}", slot.slot_id))?;
        Ok(())
    }

    pub(crate) fn read_header_slot(&self, slot_id: i64) -> Result<Option<SealedHeaderSlot>, String> {
        self.conn
            .query_row(
                "SELECT slot_id, salt, kdf_m_kib, kdf_t_cost, kdf_p_cost, nonce, wrapped_root
                 FROM vault_header WHERE slot_id = ?1",
                params![slot_id],
                |row| {
                    let salt_vec: Vec<u8> = row.get(1)?;
                    let nonce_vec: Vec<u8> = row.get(5)?;
                    let wrapped_root: Vec<u8> = row.get(6)?;
                    Ok((
                        row.get::<_, i64>(0)?,
                        salt_vec,
                        row.get::<_, u32>(2)?,
                        row.get::<_, u32>(3)?,
                        row.get::<_, u32>(4)?,
                        nonce_vec,
                        wrapped_root,
                    ))
                },
            )
            .optional()
            .map_err(|e| format!("Failed reading header slot: {e}"))?
            .map(|(id, salt_vec, m, t, p, nonce_vec, wrapped_root)| {
                let salt: [u8; 16] = salt_vec
                    .try_into()
                    .map_err(|_| "Corrupt header salt length".to_string())?;
                let nonce: [u8; 24] = nonce_vec
                    .try_into()
                    .map_err(|_| "Corrupt header nonce length".to_string())?;
                Ok(SealedHeaderSlot {
                    slot_id: id,
                    salt,
                    kdf: KdfParams {
                        m_cost_kib: m,
                        t_cost: t,
                        p_cost: p,
                    },
                    nonce,
                    wrapped_root,
                })
            })
            .transpose()
    }

    pub fn unlock(&self, passphrase: &str) -> Result<UnlockedKeys, String> {
        let slot0 = self
            .read_header_slot(0)?
            .ok_or_else(|| "Vault is not initialized yet".to_string())?;
        let slot1 = self
            .read_header_slot(1)?
            .ok_or_else(|| "Vault header incomplete".to_string())?;

        let real_try = try_unseal_header_slot(&slot0, passphrase, VaultMode::Real)?;
        let decoy_try = try_unseal_header_slot(&slot1, passphrase, VaultMode::Decoy)?;

        if let Some(keys) = real_try {
            return Ok(keys);
        }
        if let Some(keys) = decoy_try {
            return Ok(keys);
        }
        Err("Incorrect passphrase".into())
    }

    pub fn upsert_record(
        &self,
        keys: &UnlockedKeys,
        draft: RecordDraft<'_>,
    ) -> Result<JournalRecord, String> {
        let RecordDraft {
            chamber,
            existing_id,
            title,
            body,
            use_pbee,
            reflections,
            tags,
            created_at_override,
            trashed_at,
        } = draft;
        let now = unix_timestamp_secs();
        let record_id = existing_id
            .map(ToOwned::to_owned)
            .unwrap_or_else(new_record_id);

        let fate = match (keys.mode, chamber) {
            (VaultMode::Real, CHAMBER_FAMILY_ESTATE) => RecordFate::Bequeath,
            _ => RecordFate::Incinerate,
        };

        let mut real_cfg = self.load_real_config(keys)?;
        let pbee_active =
            use_pbee && keys.mode == VaultMode::Real && chamber == CHAMBER_INNER_HEARTH;
        let token_dir = if pbee_active {
            let dir_str = real_cfg.pbee_token_dir.clone().ok_or_else(|| {
                "Connect a USB Safety Key folder before sealing with Tier-0 PBEE".to_string()
            })?;
            Some(PathBuf::from(dir_str))
        } else {
            None
        };

        let created_at = if let Some(ov) = created_at_override {
            ov
        } else if let Some(id) = existing_id {
            self.load_single_record(keys, chamber, id)
                .ok()
                .flatten()
                .map(|r| r.created_at)
                .unwrap_or(now)
        } else {
            now
        };

        let clean_tags: Vec<String> = tags
            .into_iter()
            .map(|t| t.trim().trim_start_matches('#').to_ascii_lowercase())
            .filter(|t| !t.is_empty())
            .collect();

        let record = JournalRecord {
            id: record_id.clone(),
            chamber: chamber.to_string(),
            title: if title.trim().is_empty() {
                "Untitled entry".to_string()
            } else {
                title.trim().to_string()
            },
            body,
            fate,
            created_at,
            updated_at: now,
            pbee_sealed: pbee_active,
            reflections,
            tags: clean_tags,
            trashed_at,
        };

        let json = serde_json::to_vec(&record)
            .map_err(|e| format!("Failed serializing record: {e}"))?;
        let chamber_key = keys.chamber_key(chamber);
        let bucket_tag = keys.chamber_bucket_tag(chamber);
        let (nonce, aead_ct) = encrypt_record_aead(&chamber_key, &record_id, &bucket_tag, &json)?;

        let (stored_blob, aux_tag): (Vec<u8>, [u8; 32]) = if let Some(dir) = token_dir {
            let node_share = pbee_seal_to_token_dir(&record_id, &aead_ct, &dir)?;
            if real_cfg.pbee_record_ids.insert(record_id.clone()) {
                self.save_real_config(keys, &real_cfg)?;
            }
            (node_share.data_share.clone(), node_share.auth_tag)
        } else {
            if keys.mode == VaultMode::Real {
                if let Some(dir_str) = &real_cfg.pbee_token_dir {
                    shred_token_share_file(Path::new(dir_str), &record_id);
                }
                if real_cfg.pbee_record_ids.remove(&record_id) {
                    self.save_real_config(keys, &real_cfg)?;
                }
            }
            (aead_ct, random_32_bytes())
        };

        self.conn
            .execute(
                "INSERT OR REPLACE INTO records (record_id, bucket_tag, nonce, blob, aux_tag)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    record_id,
                    bucket_tag.as_slice(),
                    nonce.as_slice(),
                    stored_blob.as_slice(),
                    aux_tag.as_slice(),
                ],
            )
            .map_err(|e| format!("Failed saving encrypted record: {e}"))?;

        Ok(record)
    }

    pub fn load_single_record(
        &self,
        keys: &UnlockedKeys,
        chamber: &str,
        record_id: &str,
    ) -> Result<Option<JournalRecord>, String> {
        let bucket_tag = keys.chamber_bucket_tag(chamber);
        let row = self
            .conn
            .query_row(
                "SELECT record_id, bucket_tag, nonce, blob, aux_tag
                 FROM records WHERE record_id = ?1 AND bucket_tag = ?2",
                params![record_id, bucket_tag.as_slice()],
                parse_raw_record_row,
            )
            .optional()
            .map_err(|e| format!("Failed loading record: {e}"))?;

        let Some(row) = row else {
            return Ok(None);
        };

        let real_cfg = self.load_real_config(keys)?;
        let token_dir = real_cfg.pbee_token_dir.as_deref().map(Path::new);
        let is_pbee = real_cfg.pbee_record_ids.contains(&row.id);
        let chamber_key = keys.chamber_key(chamber);
        let rec = decrypt_row(&row, &chamber_key, is_pbee, token_dir)?;
        Ok(Some(rec))
    }

    pub fn list_records(
        &self,
        keys: &UnlockedKeys,
        chamber: &str,
    ) -> Result<ListRecordsResult, String> {
        let bucket_tag = keys.chamber_bucket_tag(chamber);
        let chamber_key = keys.chamber_key(chamber);
        let real_cfg = self.load_real_config(keys)?;
        let token_dir = real_cfg.pbee_token_dir.as_deref().map(PathBuf::from);
        let token_dir_connected = token_dir
            .as_ref()
            .map(|d| d.exists() && d.is_dir())
            .unwrap_or(false);

        let mut stmt = self
            .conn
            .prepare(
                "SELECT record_id, bucket_tag, nonce, blob, aux_tag
                 FROM records WHERE bucket_tag = ?1",
            )
            .map_err(|e| format!("Failed preparing record query: {e}"))?;

        let rows = stmt
            .query_map(params![bucket_tag.as_slice()], parse_raw_record_row)
            .map_err(|e| format!("Failed querying records: {e}"))?;

        let mut records = Vec::new();
        let mut trashed_records = Vec::new();
        let mut detached_pbee_records = Vec::new();

        for row_res in rows {
            let row = row_res.map_err(|e| format!("Row read error: {e}"))?;
            let is_pbee = real_cfg.pbee_record_ids.contains(&row.id);
            match decrypt_row(&row, &chamber_key, is_pbee, token_dir.as_deref()) {
                Ok(rec) => {
                    if rec.trashed_at.is_some() {
                        trashed_records.push(rec);
                    } else {
                        records.push(rec);
                    }
                }
                Err(_) if is_pbee => {
                    let preview_len = row.blob.len().min(24);
                    detached_pbee_records.push(SealedPbeeStub {
                        id: row.id,
                        chamber: chamber.to_string(),
                        ciphertext_bytes: row.blob.len(),
                        node_share_preview_hex: hex::encode(&row.blob[..preview_len]),
                        auth_tag_hex: hex::encode(row.aux_tag),
                    });
                }
                Err(e) => return Err(e),
            }
        }

        records.sort_by_key(|a| std::cmp::Reverse(a.updated_at));
        trashed_records.sort_by_key(|a| std::cmp::Reverse(a.trashed_at.unwrap_or(a.updated_at)));

        Ok(ListRecordsResult {
            records,
            trashed_records,
            detached_pbee_records,
            token_dir_connected,
        })
    }

    /// Soft-deletes a record by setting `trashed_at` inside its encrypted payload.
    pub fn trash_record(
        &self,
        keys: &UnlockedKeys,
        chamber: &str,
        record_id: &str,
    ) -> Result<JournalRecord, String> {
        let rec = self
            .load_single_record(keys, chamber, record_id)?
            .ok_or_else(|| "Entry not found or USB Safety Key disconnected".to_string())?;
        self.upsert_record(
            keys,
            RecordDraft {
                chamber,
                existing_id: Some(&rec.id),
                title: rec.title,
                body: rec.body,
                use_pbee: rec.pbee_sealed,
                reflections: rec.reflections,
                tags: rec.tags,
                created_at_override: Some(rec.created_at),
                trashed_at: Some(unix_timestamp_secs()),
            },
        )
    }

    /// Restores a previously trashed record cleanly back to its active chamber.
    pub fn restore_record(
        &self,
        keys: &UnlockedKeys,
        chamber: &str,
        record_id: &str,
    ) -> Result<JournalRecord, String> {
        let rec = self
            .load_single_record(keys, chamber, record_id)?
            .ok_or_else(|| "Entry not found".to_string())?;
        self.upsert_record(
            keys,
            RecordDraft {
                chamber,
                existing_id: Some(&rec.id),
                title: rec.title,
                body: rec.body,
                use_pbee: rec.pbee_sealed,
                reflections: rec.reflections,
                tags: rec.tags,
                created_at_override: Some(rec.created_at),
                trashed_at: None,
            },
        )
    }

    /// Permanently removes a record, all its attachments, and shreds any `.vtoken` PBEE share.
    pub fn permanently_shred_record(
        &self,
        keys: &UnlockedKeys,
        chamber: &str,
        record_id: &str,
    ) -> Result<bool, String> {
        let bucket_tag = keys.chamber_bucket_tag(chamber);
        let affected = self
            .conn
            .execute(
                "DELETE FROM records WHERE record_id = ?1 AND bucket_tag = ?2",
                params![record_id, bucket_tag.as_slice()],
            )
            .map_err(|e| format!("Failed shredding record: {e}"))?;

        if affected > 0 {
            let _ = self.conn.execute(
                "DELETE FROM attachments WHERE record_id = ?1 AND bucket_tag = ?2",
                params![record_id, bucket_tag.as_slice()],
            );
            if keys.mode == VaultMode::Real {
                let mut cfg = self.load_real_config(keys)?;
                if let Some(dir_str) = &cfg.pbee_token_dir {
                    shred_token_share_file(Path::new(dir_str), record_id);
                }
                if cfg.pbee_record_ids.remove(record_id) {
                    self.save_real_config(keys, &cfg)?;
                }
            }
        }
        Ok(affected > 0)
    }

    /// Removes one saved AI reflection by index without touching the user's journal text.
    pub fn delete_reflection(
        &self,
        keys: &UnlockedKeys,
        chamber: &str,
        record_id: &str,
        index: usize,
    ) -> Result<JournalRecord, String> {
        let mut rec = self
            .load_single_record(keys, chamber, record_id)?
            .ok_or_else(|| "Entry not found".to_string())?;
        if index >= rec.reflections.len() {
            return Err("Reflection index out of bounds".into());
        }
        rec.reflections.remove(index);
        self.upsert_record(
            keys,
            RecordDraft {
                chamber,
                existing_id: Some(&rec.id),
                title: rec.title,
                body: rec.body,
                use_pbee: rec.pbee_sealed,
                reflections: rec.reflections,
                tags: rec.tags,
                created_at_override: Some(rec.created_at),
                trashed_at: rec.trashed_at,
            },
        )
    }

    /// Converts all connected PBEE-sealed entries back to standard Tier-1 AEAD encryption
    /// before safely unpairing a USB Safety Key folder.
    pub fn convert_all_pbee_to_tier1(&self, keys: &UnlockedKeys) -> Result<usize, String> {
        if keys.mode != VaultMode::Real {
            return Ok(0);
        }
        let cfg = self.load_real_config(keys)?;
        let ids: Vec<String> = cfg.pbee_record_ids.iter().cloned().collect();
        let mut converted = 0usize;
        for id in ids {
            if let Some(rec) = self.load_single_record(keys, CHAMBER_INNER_HEARTH, &id)? {
                self.upsert_record(
                    keys,
                    RecordDraft {
                        chamber: CHAMBER_INNER_HEARTH,
                        existing_id: Some(&rec.id),
                        title: rec.title,
                        body: rec.body,
                        use_pbee: false,
                        reflections: rec.reflections,
                        tags: rec.tags,
                        created_at_override: Some(rec.created_at),
                        trashed_at: rec.trashed_at,
                    },
                )?;
                converted += 1;
            }
        }
        Ok(converted)
    }

    /// Searches across ALL active chambers in the currently unlocked mode (`⌘K` Command Palette).
    pub fn search_all_chambers(
        &self,
        keys: &UnlockedKeys,
        query: &str,
    ) -> Result<Vec<SearchHit>, String> {
        let q = query.trim().to_ascii_lowercase();
        let chambers: &[&str] = match keys.mode {
            VaultMode::Real => &[CHAMBER_INNER_HEARTH, CHAMBER_FAMILY_ESTATE],
            VaultMode::Decoy => &[
                CHAMBER_DECOY_NOTES,
                CHAMBER_DECOY_PACKING,
                CHAMBER_DECOY_RECIPES,
            ],
        };
        let mut hits = Vec::new();
        for &ch in chambers {
            let listed = self.list_records(keys, ch)?;
            for rec in listed.records {
                let matched = q.is_empty()
                    || rec.title.to_ascii_lowercase().contains(&q)
                    || rec.body.to_ascii_lowercase().contains(&q)
                    || rec.tags.iter().any(|t| t.contains(q.trim_start_matches('#')));
                if matched {
                    let snippet: String = rec.body.chars().take(110).collect();
                    hits.push(SearchHit {
                        id: rec.id,
                        chamber: rec.chamber,
                        title: rec.title,
                        snippet,
                        tags: rec.tags,
                        updated_at: rec.updated_at,
                    });
                }
            }
        }
        hits.sort_by_key(|h| std::cmp::Reverse(h.updated_at));
        hits.truncate(40);
        Ok(hits)
    }

    /// Computes zero-network local-only aggregate stats for Design Partner interviews.
    pub fn compute_sanctuary_pulse(&self, keys: &UnlockedKeys) -> Result<SanctuaryPulse, String> {
        if keys.mode != VaultMode::Real {
            return Err("Pulse unavailable in current mode".into());
        }
        let hearth = self.list_records(keys, CHAMBER_INNER_HEARTH)?;
        let family = self.list_records(keys, CHAMBER_FAMILY_ESTATE)?;
        let cfg = self.load_real_config(keys)?;
        let cutoff = unix_timestamp_secs().saturating_sub(30 * 86_400);

        let mut days = HashSet::new();
        let mut total_attachments = 0usize;
        for r in &hearth.records {
            if r.created_at >= cutoff {
                days.insert(r.created_at / 86_400);
            }
            if let Ok(atts) = self.list_attachments(keys, CHAMBER_INNER_HEARTH, &r.id) {
                total_attachments += atts.len();
            }
        }
        for r in &family.records {
            if let Ok(atts) = self.list_attachments(keys, CHAMBER_FAMILY_ESTATE, &r.id) {
                total_attachments += atts.len();
            }
        }

        Ok(SanctuaryPulse {
            hearth_entries: hearth.records.len() + hearth.detached_pbee_records.len(),
            family_entries: family.records.len(),
            total_attachments,
            distinct_active_days_30d: days.len(),
            pbee_sealed_count: cfg.pbee_record_ids.len(),
            has_recovery_kit: self.has_recovery_slot_configured(),
        })
    }

    // -------------------------------------------------------------------------
    // Encrypted Binary Attachments (PDF wills, home deeds, family photos)
    // -------------------------------------------------------------------------

    pub fn add_attachment_from_path(
        &self,
        keys: &UnlockedKeys,
        chamber: &str,
        record_id: &str,
        file_path: &Path,
    ) -> Result<AttachmentMeta, String> {
        let data = fs::read(file_path)
            .map_err(|e| format!("Failed reading attachment {}: {e}", file_path.display()))?;
        let filename = file_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("attachment.bin")
            .to_string();
        let mime_type = guess_mime_type(&filename).to_string();
        self.add_attachment_bytes(keys, chamber, record_id, filename, mime_type, data)
    }

    /// Stores raw in-RAM bytes (e.g., offline voice memo or file) directly as a 4 KiB-padded
    /// `XChaCha20-Poly1305` encrypted attachment without writing plaintext to disk.
    pub fn add_attachment_bytes(
        &self,
        keys: &UnlockedKeys,
        chamber: &str,
        record_id: &str,
        filename: String,
        mime_type: String,
        data: Vec<u8>,
    ) -> Result<AttachmentMeta, String> {
        if data.len() > MAX_ATTACHMENT_BYTES {
            return Err(format!(
                "Attachment exceeds maximum size of {} MiB",
                MAX_ATTACHMENT_BYTES / (1024 * 1024)
            ));
        }

        let meta = AttachmentMeta {
            id: new_record_id(),
            record_id: record_id.to_string(),
            chamber: chamber.to_string(),
            filename,
            mime_type,
            size_bytes: data.len(),
            created_at: unix_timestamp_secs(),
        };

        let payload = EncryptedAttachmentPayload {
            meta: meta.clone(),
            data,
        };
        let json = serde_json::to_vec(&payload)
            .map_err(|e| format!("Attachment serialize error: {e}"))?;
        let chamber_key = keys.chamber_key(chamber);
        let bucket_tag = keys.chamber_bucket_tag(chamber);
        let (nonce, blob) = encrypt_attachment_aead(&chamber_key, &meta.id, &bucket_tag, &json)?;

        self.conn
            .execute(
                "INSERT INTO attachments (attachment_id, record_id, bucket_tag, nonce, blob)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    meta.id,
                    record_id,
                    bucket_tag.as_slice(),
                    nonce.as_slice(),
                    blob.as_slice(),
                ],
            )
            .map_err(|e| format!("Failed storing encrypted attachment: {e}"))?;

        Ok(meta)
    }

    /// Decrypts an encrypted attachment strictly into RAM (for offline audio playback / previews).
    pub fn read_attachment_bytes(
        &self,
        keys: &UnlockedKeys,
        chamber: &str,
        attachment_id: &str,
    ) -> Result<(AttachmentMeta, Vec<u8>), String> {
        let bucket_tag = keys.chamber_bucket_tag(chamber);
        let chamber_key = keys.chamber_key(chamber);
        let row = self
            .conn
            .query_row(
                "SELECT attachment_id, record_id, bucket_tag, nonce, blob
                 FROM attachments WHERE attachment_id = ?1 AND bucket_tag = ?2",
                params![attachment_id, bucket_tag.as_slice()],
                parse_raw_attachment_row,
            )
            .optional()
            .map_err(|e| format!("Failed loading attachment: {e}"))?
            .ok_or_else(|| "Attachment not found".to_string())?;

        let plain = decrypt_attachment_aead(
            &chamber_key,
            &row.id,
            &row.bucket_tag,
            &row.nonce,
            &row.blob,
        )?;
        let payload: EncryptedAttachmentPayload =
            serde_json::from_slice(&plain).map_err(|e| format!("Attachment decode error: {e}"))?;
        Ok((payload.meta, payload.data))
    }

    pub fn list_attachments(
        &self,
        keys: &UnlockedKeys,
        chamber: &str,
        record_id: &str,
    ) -> Result<Vec<AttachmentMeta>, String> {
        let bucket_tag = keys.chamber_bucket_tag(chamber);
        let chamber_key = keys.chamber_key(chamber);
        let mut stmt = self
            .conn
            .prepare(
                "SELECT attachment_id, record_id, bucket_tag, nonce, blob
                 FROM attachments WHERE record_id = ?1 AND bucket_tag = ?2",
            )
            .map_err(|e| format!("Failed querying attachments: {e}"))?;
        let rows = stmt
            .query_map(
                params![record_id, bucket_tag.as_slice()],
                parse_raw_attachment_row,
            )
            .map_err(|e| format!("Failed mapping attachments: {e}"))?;

        let mut out = Vec::new();
        for r in rows {
            let row = r.map_err(|e| format!("Attachment row error: {e}"))?;
            let plain = decrypt_attachment_aead(
                &chamber_key,
                &row.id,
                &row.bucket_tag,
                &row.nonce,
                &row.blob,
            )?;
            let payload: EncryptedAttachmentPayload = serde_json::from_slice(&plain)
                .map_err(|e| format!("Attachment decode error: {e}"))?;
            out.push(payload.meta);
        }
        out.sort_by_key(|m| std::cmp::Reverse(m.created_at));
        Ok(out)
    }

    pub fn export_attachment_to_path(
        &self,
        keys: &UnlockedKeys,
        chamber: &str,
        attachment_id: &str,
        dest: &Path,
    ) -> Result<AttachmentMeta, String> {
        let bucket_tag = keys.chamber_bucket_tag(chamber);
        let chamber_key = keys.chamber_key(chamber);
        let row = self
            .conn
            .query_row(
                "SELECT attachment_id, record_id, bucket_tag, nonce, blob
                 FROM attachments WHERE attachment_id = ?1 AND bucket_tag = ?2",
                params![attachment_id, bucket_tag.as_slice()],
                parse_raw_attachment_row,
            )
            .optional()
            .map_err(|e| format!("Failed loading attachment: {e}"))?
            .ok_or_else(|| "Attachment not found".to_string())?;

        let plain = decrypt_attachment_aead(
            &chamber_key,
            &row.id,
            &row.bucket_tag,
            &row.nonce,
            &row.blob,
        )?;
        let payload: EncryptedAttachmentPayload =
            serde_json::from_slice(&plain).map_err(|e| format!("Attachment decode error: {e}"))?;
        fs::write(dest, &payload.data)
            .map_err(|e| format!("Failed saving decrypted attachment: {e}"))?;
        Ok(payload.meta)
    }

    pub fn delete_attachment(
        &self,
        keys: &UnlockedKeys,
        chamber: &str,
        attachment_id: &str,
    ) -> Result<bool, String> {
        let bucket_tag = keys.chamber_bucket_tag(chamber);
        let affected = self
            .conn
            .execute(
                "DELETE FROM attachments WHERE attachment_id = ?1 AND bucket_tag = ?2",
                params![attachment_id, bucket_tag.as_slice()],
            )
            .map_err(|e| format!("Failed deleting attachment: {e}"))?;
        Ok(affected > 0)
    }

    /// Inspects actual raw ciphertext bytes inside `vault.db` for a record in Proof Mode.
    pub fn inspect_raw_disk_proof(
        &self,
        keys: &UnlockedKeys,
        chamber: &str,
        record_id: &str,
    ) -> Result<RawDiskProof, String> {
        let bucket_tag = keys.chamber_bucket_tag(chamber);
        let row = self
            .conn
            .query_row(
                "SELECT record_id, bucket_tag, nonce, blob, aux_tag
                 FROM records WHERE record_id = ?1 AND bucket_tag = ?2",
                params![record_id, bucket_tag.as_slice()],
                parse_raw_record_row,
            )
            .optional()
            .map_err(|e| format!("Failed reading raw record row: {e}"))?
            .ok_or_else(|| "Record not found".to_string())?;

        let real_cfg = self.load_real_config(keys)?;
        let pbee_sealed = real_cfg.pbee_record_ids.contains(&row.id);
        let token_path = real_cfg
            .pbee_token_dir
            .as_deref()
            .map(|d| token_share_path(Path::new(d), &row.id));
        let token_file_present = token_path.as_ref().map(|p| p.exists()).unwrap_or(false);
        let preview_len = row.blob.len().min(32);

        Ok(RawDiskProof {
            record_id: row.id,
            bucket_tag_hex: hex::encode(row.bucket_tag),
            nonce_hex: hex::encode(row.nonce),
            blob_bytes: row.blob.len(),
            blob_preview_hex: hex::encode(&row.blob[..preview_len]),
            pbee_sealed,
            pbee_auth_tag_hex: if pbee_sealed {
                Some(hex::encode(row.aux_tag))
            } else {
                None
            },
            token_file_present,
            token_file_path: if pbee_sealed {
                token_path.map(|p| p.display().to_string())
            } else {
                None
            },
        })
    }

    pub(crate) fn list_all_raw_rows(&self) -> Result<Vec<RawRecordRow>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT record_id, bucket_tag, nonce, blob, aux_tag FROM records")
            .map_err(|e| format!("Failed querying raw rows: {e}"))?;
        let rows = stmt
            .query_map([], parse_raw_record_row)
            .map_err(|e| format!("Failed reading raw rows: {e}"))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("Raw row parse error: {e}"))?);
        }
        Ok(out)
    }

    pub(crate) fn list_all_raw_attachments(&self) -> Result<Vec<RawAttachmentRow>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT attachment_id, record_id, bucket_tag, nonce, blob FROM attachments")
            .map_err(|e| format!("Failed querying raw attachments: {e}"))?;
        let rows = stmt
            .query_map([], parse_raw_attachment_row)
            .map_err(|e| format!("Failed reading raw attachments: {e}"))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("Raw attachment parse error: {e}"))?);
        }
        Ok(out)
    }

    fn seed_benign_decoy_records(&self, decoy_keys: &UnlockedKeys) -> Result<(), String> {
        self.upsert_record(
            decoy_keys,
            RecordDraft {
                chamber: CHAMBER_DECOY_NOTES,
                existing_id: None,
                title: "Weekend Errands & Hardware Store".into(),
                body: "- Pick up 3/8\" drywall anchors and painter's tape\n- Drop off winter coats at dry cleaner before 5pm\n- Return library books on Sunday".into(),
                use_pbee: false,
                reflections: Vec::new(),
                tags: vec!["errands".into()],
                created_at_override: None,
                trashed_at: None,
            },
        )?;
        self.upsert_record(
            decoy_keys,
            RecordDraft {
                chamber: CHAMBER_DECOY_PACKING,
                existing_id: None,
                title: "Carry-On Packing List".into(),
                body: "- Passport + boarding pass\n- USB-C charger + travel adapter\n- Light rain shell, running shoes, extra socks\n- Noise-canceling headphones & paperback".into(),
                use_pbee: false,
                reflections: Vec::new(),
                tags: vec!["travel".into()],
                created_at_override: None,
                trashed_at: None,
            },
        )?;
        self.upsert_record(
            decoy_keys,
            RecordDraft {
                chamber: CHAMBER_DECOY_RECIPES,
                existing_id: None,
                title: "Simple Weeknight Roast Chicken".into(),
                body: "Pat dry, rub with olive oil, kosher salt, cracked pepper, lemon zest, and thyme. Roast at 425°F (220°C) for 48–55 minutes until golden. Rest 15 minutes before carving.".into(),
                use_pbee: false,
                reflections: Vec::new(),
                tags: vec!["dinner".into()],
                created_at_override: None,
                trashed_at: None,
            },
        )?;
        Ok(())
    }
}

fn parse_raw_record_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<RawRecordRow> {
    let id: String = row.get(0)?;
    let bucket_vec: Vec<u8> = row.get(1)?;
    let nonce_vec: Vec<u8> = row.get(2)?;
    let blob: Vec<u8> = row.get(3)?;
    let aux_vec: Vec<u8> = row.get(4)?;

    let bucket_tag: [u8; 32] = bucket_vec.try_into().map_err(|_| {
        rusqlite::Error::InvalidColumnType(1, "bucket_tag".into(), rusqlite::types::Type::Blob)
    })?;
    let nonce: [u8; 24] = nonce_vec.try_into().map_err(|_| {
        rusqlite::Error::InvalidColumnType(2, "nonce".into(), rusqlite::types::Type::Blob)
    })?;
    let aux_tag: [u8; 32] = aux_vec.try_into().map_err(|_| {
        rusqlite::Error::InvalidColumnType(4, "aux_tag".into(), rusqlite::types::Type::Blob)
    })?;

    Ok(RawRecordRow {
        id,
        bucket_tag,
        nonce,
        blob,
        aux_tag,
    })
}

fn parse_raw_attachment_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<RawAttachmentRow> {
    let id: String = row.get(0)?;
    let bucket_vec: Vec<u8> = row.get(2)?;
    let nonce_vec: Vec<u8> = row.get(3)?;
    let blob: Vec<u8> = row.get(4)?;

    let bucket_tag: [u8; 32] = bucket_vec.try_into().map_err(|_| {
        rusqlite::Error::InvalidColumnType(2, "bucket_tag".into(), rusqlite::types::Type::Blob)
    })?;
    let nonce: [u8; 24] = nonce_vec.try_into().map_err(|_| {
        rusqlite::Error::InvalidColumnType(3, "nonce".into(), rusqlite::types::Type::Blob)
    })?;

    Ok(RawAttachmentRow {
        id,
        bucket_tag,
        nonce,
        blob,
    })
}

fn decrypt_row(
    row: &RawRecordRow,
    chamber_key: &[u8; 32],
    is_pbee: bool,
    token_dir: Option<&Path>,
) -> Result<JournalRecord, String> {
    let aead_bytes: Vec<u8> = if is_pbee {
        let dir = token_dir.ok_or_else(|| {
            "PresenceAbsent: Paired physical token folder is not configured".to_string()
        })?;
        let node = NodeShare {
            data_share: row.blob.clone(),
            auth_tag: row.aux_tag,
        };
        let handle = pbee_materialize_from_token_dir(&row.id, &node, dir)?;
        handle.as_bytes().to_vec()
    } else {
        row.blob.clone()
    };

    let plain = decrypt_record_aead(
        chamber_key,
        &row.id,
        &row.bucket_tag,
        &row.nonce,
        &aead_bytes,
    )?;
    serde_json::from_slice(&plain).map_err(|e| format!("Failed decoding record JSON: {e}"))
}

fn guess_mime_type(filename: &str) -> &'static str {
    let lower = filename.to_ascii_lowercase();
    if lower.ends_with(".pdf") {
        "application/pdf"
    } else if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".webp") {
        "image/webp"
    } else if lower.ends_with(".webm") {
        "audio/webm"
    } else if lower.ends_with(".m4a") || lower.ends_with(".mp4") {
        "audio/mp4"
    } else if lower.ends_with(".wav") {
        "audio/wav"
    } else if lower.ends_with(".txt") || lower.ends_with(".md") {
        "text/plain"
    } else {
        "application/octet-stream"
    }
}

pub fn unix_timestamp_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
