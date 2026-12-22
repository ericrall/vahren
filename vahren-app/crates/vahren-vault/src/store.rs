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

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rand::RngCore;
use rand_core::OsRng;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use vahren_core::pbee::NodeShare;

use crate::crypto::{
    CHAMBER_DECOY_NOTES, CHAMBER_DECOY_PACKING, CHAMBER_DECOY_RECIPES, CHAMBER_FAMILY_ESTATE,
    CHAMBER_INNER_HEARTH, CHAMBER_REAL_CONFIG, HEADER_BUNDLE_LEN, KdfParams, MAX_ATTACHMENT_BYTES,
    SEALED_HEADER_LEN, SealedHeaderSlot, UnlockedKeys, VaultMode, decrypt_attachment_aead,
    decrypt_record_aead, encrypt_attachment_aead, encrypt_record_aead, new_record_id,
    random_32_bytes, random_chaff_header_slot, seal_header_slot, try_unseal_header_slot,
};
use crate::pbee_remote::PresenceTarget;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use zeroize::Zeroize;

const LEGACY_REAL_CONFIG_RECORD_ID: &str = "cfg-0000000000000000000000000001";
const INITIAL_CHAFF_ROWS: usize = 8;

/// Derives an opaque 32-hex-char record ID for `RealVaultConfig` indistinguishable from
/// ordinary journal entry IDs and chaff row IDs on disk.
fn opaque_real_config_record_id(keys: &UnlockedKeys) -> String {
    let hash = blake3::keyed_hash(&keys.primary_root, b"VAHREN-CONFIG-ID-v1");
    hex::encode(&hash.as_bytes()[..16])
}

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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReKeySummary {
    pub rotated_records: usize,
    pub rotated_attachments: usize,
    pub invalidated_recovery_kit: bool,
}

fn default_true() -> bool {
    true
}

/// Protection mode for the visible `Vahren-Backup-Key.vahren-key` file inside `iCloud Drive / Vahren/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CloudBackupKeyMode {
    /// Random 256-bit wrapping key stored strictly in Apple E2EE iCloud Keychain (`kSecAttrSynchronizable`).
    #[serde(rename = "icloud_keychain_e2ee")]
    IcloudKeychainE2ee,
    /// Zero-Apple-Keychain 2-of-2 Split: 256-bit Cloud Half in iCloud Drive + 160-bit Personal Half (`VHRN-K2-...`).
    #[serde(rename = "split_2_of_2_zero_apple", alias = "split2_of2_zero_apple")]
    Split2Of2ZeroApple,
}

/// Per-peer monotonic anti-rollback cursor persisted inside encrypted `RealVaultConfig`
/// (keyed per local machine `device_id` so restoring a snapshot on a second Mac never triggers
/// false rollback errors while each Mac enforces strict chain monotonicity).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderPeerCursor {
    pub seq: u64,
    pub head_hex: String,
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
    #[serde(default)]
    pub has_recovery_kit: bool,
    /// Whether Header Slot 0 has been sealed with a user passphrase (`false` on Touch-ID-first vaults
    /// until the owner optionally adds a Backup Password; defaults to `true` for legacy vaults).
    #[serde(default = "default_true")]
    pub has_passphrase: bool,
    /// Optional user-configured blind relay or Home Sanctuary Box URL (e.g. `http://127.0.0.1:18770`).
    /// Strictly opt-in (`None` by default so Vahren makes zero outbound connections).
    #[serde(default)]
    pub sync_relay_url: Option<String>,
    /// Stable per-device sync label (e.g. `mac-a1b2c3d4`).
    #[serde(default)]
    pub sync_device_id: Option<String>,
    #[serde(default)]
    pub sync_inner_seq: u64,
    #[serde(default)]
    pub sync_inner_head_hex: Option<String>,
    #[serde(default)]
    pub sync_family_seq: u64,
    #[serde(default)]
    pub sync_family_head_hex: Option<String>,
    #[serde(default)]
    pub last_backup_utc: Option<String>,
    /// Optional folder sync & atomic backup target (strictly opt-in; `"icloud://Vahren"` for the
    /// default macOS iCloud Drive `Vahren/` folder or an explicit path to another synced folder).
    #[serde(default)]
    pub icloud_folder_path: Option<String>,
    #[serde(default)]
    pub icloud_last_sync_utc: Option<String>,
    #[serde(default)]
    pub icloud_device_cursors: BTreeMap<String, BTreeMap<String, FolderPeerCursor>>,
    /// Active protection mode for `Vahren-Backup-Key.vahren-key` in the sync folder (strictly Real-only).
    #[serde(default)]
    pub cloud_backup_key_mode: Option<CloudBackupKeyMode>,
    /// 16-hex-char identifier binding `Vahren-Backup-Key.vahren-key` to its iCloud Keychain slot.
    #[serde(default)]
    pub cloud_backup_key_id: Option<String>,
    /// 12-hex-char display fingerprint for the visible `Vahren-Backup-Key.html` Trust Card.
    #[serde(default)]
    pub cloud_backup_key_fingerprint: Option<String>,
    /// Assume-Spyware High-Isolation Mode: keeps at most 1 decrypted note body in UI RAM at a time,
    /// defers all PBEE second-half fetches until a user explicitly clicks 1 note, and disables bulk indexing.
    #[serde(default)]
    pub high_isolation_mode: bool,
    /// Encrypted tombstones (`record_id -> unix_secs`) for permanently deleted Real records so
    /// iCloud Drive & Home Box sync propagate `SoftDelete` and never resurrect shredded notes or chats.
    #[serde(default)]
    pub shredded_record_ids: BTreeMap<String, u64>,
    /// Optional non-cloud local folder or external drive path for automatic rolling encrypted vault
    /// snapshots (`Vahren-AutoBackup-*.vahren-vault` + `Vahren-Latest.vahren-vault`). Real mode only.
    #[serde(default)]
    pub local_backup_dir: Option<String>,
    #[serde(default)]
    pub local_backup_last_utc: Option<String>,
    /// When true (set automatically by Max Security Phone+Mac onboarding), new notes and saved
    /// private AI chat threads default to 2-of-2 presence splitting with the paired companion.
    #[serde(default)]
    pub default_pbee_split: bool,
    /// Stable identifier for the paired iPhone companion (persists across Wi-Fi DHCP IP changes).
    #[serde(default)]
    pub paired_companion_id: Option<String>,
    /// Advertised Bonjour service name (`Vahren-<shortId>`) used for automatic DHCP reconnection.
    #[serde(default)]
    pub paired_companion_name: Option<String>,
    /// 32-byte hex-encoded keyed-BLAKE3 shared secret authenticating `/v1/health` and `/v1/pbee/*`.
    #[serde(default)]
    pub pairing_auth_key_hex: Option<String>,
    /// Record IDs saved locally while the paired iPhone was temporarily away, queued for 1-click
    /// upgrade to 2-of-2 split when the iPhone reconnects.
    #[serde(default)]
    pub pending_pbee_upgrade_ids: std::collections::BTreeSet<String>,
    /// Vault-encrypted `X-Wing` (`ML-KEM-1024 + X25519`) private key bytes (base64) for receiving
    /// passphrase-free `VHRNCNS2` post-quantum public-key Counsel handoff packets.
    #[serde(default)]
    pub counsel_pq_secret_b64: Option<String>,
}

impl RealVaultConfig {
    pub fn pairing_auth_key(&self) -> Option<[u8; 32]> {
        self.pairing_auth_key_hex
            .as_deref()
            .and_then(crate::pbee_remote::parse_pairing_auth_key_hex)
    }

    pub fn presence_target(&self) -> Option<PresenceTarget<'_>> {
        let raw = self.pbee_token_dir.as_deref()?;
        PresenceTarget::parse_with_auth(raw, self.pairing_auth_key()).ok()
    }
}

impl Default for RealVaultConfig {
    fn default() -> Self {
        Self {
            pbee_token_dir: None,
            idle_lock_minutes: 15,
            preferred_ai_model: None,
            pbee_record_ids: HashSet::new(),
            has_recovery_kit: false,
            has_passphrase: true,
            sync_relay_url: None,
            sync_device_id: None,
            sync_inner_seq: 0,
            sync_inner_head_hex: None,
            sync_family_seq: 0,
            sync_family_head_hex: None,
            last_backup_utc: None,
            icloud_folder_path: None,
            icloud_last_sync_utc: None,
            icloud_device_cursors: BTreeMap::new(),
            cloud_backup_key_mode: None,
            cloud_backup_key_id: None,
            cloud_backup_key_fingerprint: None,
            high_isolation_mode: false,
            shredded_record_ids: BTreeMap::new(),
            local_backup_dir: None,
            local_backup_last_utc: None,
            default_pbee_split: false,
            paired_companion_id: None,
            paired_companion_name: None,
            pairing_auth_key_hex: None,
            pending_pbee_upgrade_ids: std::collections::BTreeSet::new(),
            counsel_pq_secret_b64: None,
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
pub struct EncryptedAttachmentPayload {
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

/// Per-slot header metadata reported by non-destructive forensic inspection (`vahren-cli inspect`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForensicSlotAudit {
    pub slot_id: i64,
    pub salt_bytes: usize,
    pub nonce_bytes: usize,
    pub wrapped_root_bytes: usize,
    pub kdf_m_kib: u32,
    pub kdf_t_cost: u32,
    pub kdf_p_cost: u32,
}

/// Complete passphrase-free forensic audit report of a `vault.db` container.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForensicVaultAudit {
    pub db_path: String,
    pub file_bytes: u64,
    pub tables: Vec<String>,
    pub has_legacy_plaintext_settings: bool,
    pub has_plaintext_pbee_column: bool,
    pub header_slots: Vec<ForensicSlotAudit>,
    pub all_header_slots_uniform: bool,
    pub total_record_rows: usize,
    pub all_record_blobs_512b_aligned: bool,
    pub all_record_aux_tags_32b: bool,
    pub total_attachment_rows: usize,
    pub all_attachment_blobs_4k_aligned: bool,
    pub passed_all_forensic_checks: bool,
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
             PRAGMA temp_store = MEMORY;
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

    /// Opens an existing `vault.db` strictly read-only (never mutates file, creates tables,
    /// or touches WAL) — ideal for independent forensic inspection and heir/emergency recovery.
    pub fn open_readonly(db_path: impl AsRef<Path>) -> Result<Self, String> {
        let db_path = db_path.as_ref().to_path_buf();
        if !db_path.exists() {
            return Err(format!("Vault database not found: {}", db_path.display()));
        }
        let conn = Connection::open_with_flags(
            &db_path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(|e| format!("Failed opening SQLite vault read-only: {e}"))?;
        Ok(Self { conn, db_path })
    }

    /// Runs a non-destructive cryptographic & schema forensic audit without needing any passphrase.
    pub fn forensic_audit(&self) -> Result<ForensicVaultAudit, String> {
        let file_bytes = fs::metadata(&self.db_path).map(|m| m.len()).unwrap_or(0);

        let mut tables = Vec::new();
        {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
                )
                .map_err(|e| format!("Failed querying sqlite_master: {e}"))?;
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(|e| format!("Failed reading tables: {e}"))?;
            for row in rows {
                tables.push(row.map_err(|e| format!("Table row error: {e}"))?);
            }
        }

        let has_legacy_plaintext_settings = tables.iter().any(|t| t == "settings");

        let mut has_plaintext_pbee_column = false;
        if tables.iter().any(|t| t == "records") {
            let mut stmt = self
                .conn
                .prepare("PRAGMA table_info(records)")
                .map_err(|e| format!("Failed reading records schema: {e}"))?;
            let cols = stmt
                .query_map([], |r| r.get::<_, String>(1))
                .map_err(|e| format!("Records pragma failed: {e}"))?;
            for col in cols {
                let name = col.map_err(|e| format!("Column error: {e}"))?;
                if name == "pbee_sealed" || name == "pbee_auth_tag" {
                    has_plaintext_pbee_column = true;
                }
            }
        }

        let mut header_slots = Vec::new();
        if tables.iter().any(|t| t == "vault_header") {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT slot_id, length(salt), length(nonce), length(wrapped_root), kdf_m_kib, kdf_t_cost, kdf_p_cost
                     FROM vault_header ORDER BY slot_id",
                )
                .map_err(|e| format!("Failed inspecting vault_header: {e}"))?;
            let rows = stmt
                .query_map([], |r| {
                    Ok(ForensicSlotAudit {
                        slot_id: r.get(0)?,
                        salt_bytes: r.get::<_, i64>(1)? as usize,
                        nonce_bytes: r.get::<_, i64>(2)? as usize,
                        wrapped_root_bytes: r.get::<_, i64>(3)? as usize,
                        kdf_m_kib: r.get::<_, i64>(4)? as u32,
                        kdf_t_cost: r.get::<_, i64>(5)? as u32,
                        kdf_p_cost: r.get::<_, i64>(6)? as u32,
                    })
                })
                .map_err(|e| format!("Header slot map failed: {e}"))?;
            for s in rows {
                header_slots.push(s.map_err(|e| format!("Slot row error: {e}"))?);
            }
        }

        let slot_ids: Vec<i64> = header_slots.iter().map(|s| s.slot_id).collect();
        let all_header_slots_uniform = slot_ids == vec![0, 1, 2]
            && header_slots.iter().all(|s| {
                s.salt_bytes == 16
                    && s.nonce_bytes == 24
                    && s.wrapped_root_bytes == SEALED_HEADER_LEN
            });

        let mut total_record_rows = 0usize;
        let mut all_record_blobs_512b_aligned = true;
        let mut all_record_aux_tags_32b = true;
        if tables.iter().any(|t| t == "records") {
            let mut stmt = self
                .conn
                .prepare("SELECT length(blob), length(aux_tag) FROM records")
                .map_err(|e| format!("Failed inspecting records blobs: {e}"))?;
            let rows = stmt
                .query_map([], |r| Ok((r.get::<_, i64>(0)? as usize, r.get::<_, i64>(1)? as usize)))
                .map_err(|e| format!("Records map failed: {e}"))?;
            for row in rows {
                let (blob_len, aux_len) = row.map_err(|e| format!("Record length error: {e}"))?;
                total_record_rows += 1;
                if blob_len < 512 + 16 || blob_len % 512 != 16 {
                    all_record_blobs_512b_aligned = false;
                }
                if aux_len != 32 {
                    all_record_aux_tags_32b = false;
                }
            }
        }

        let mut total_attachment_rows = 0usize;
        let mut all_attachment_blobs_4k_aligned = true;
        if tables.iter().any(|t| t == "attachments") {
            let mut stmt = self
                .conn
                .prepare("SELECT length(blob) FROM attachments")
                .map_err(|e| format!("Failed inspecting attachments blobs: {e}"))?;
            let rows = stmt
                .query_map([], |r| Ok(r.get::<_, i64>(0)? as usize))
                .map_err(|e| format!("Attachments map failed: {e}"))?;
            for row in rows {
                let blob_len = row.map_err(|e| format!("Attachment length error: {e}"))?;
                total_attachment_rows += 1;
                if blob_len < 4096 + 16 || blob_len % 4096 != 16 {
                    all_attachment_blobs_4k_aligned = false;
                }
            }
        }

        let passed_all_forensic_checks = !has_legacy_plaintext_settings
            && !has_plaintext_pbee_column
            && all_header_slots_uniform
            && all_record_blobs_512b_aligned
            && all_record_aux_tags_32b
            && all_attachment_blobs_4k_aligned;

        Ok(ForensicVaultAudit {
            db_path: self.db_path.display().to_string(),
            file_bytes,
            tables,
            has_legacy_plaintext_settings,
            has_plaintext_pbee_column,
            header_slots,
            all_header_slots_uniform,
            total_record_rows,
            all_record_blobs_512b_aligned,
            all_record_aux_tags_32b,
            total_attachment_rows,
            all_attachment_blobs_4k_aligned,
            passed_all_forensic_checks,
        })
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

    /// Permanently crypto-shreds and erases the vault file at `self.db_path`:
    /// 1. Overwrites all 3 header slots with random noise (destroying every wrapped root key),
    ///    deletes all encrypted record & attachment rows, and compacts SQLite + WAL.
    /// 2. Closes the SQLite handle, best-effort zero-overwrites and deletes `.db`, `-wal`, `-shm`
    ///    (note: copy-on-write filesystems like APFS do not guarantee physical flash erasure, so
    ///    header key destruction is the primary cryptographic guarantee).
    /// 3. Re-initializes a fresh, empty, uninitialized SQLite file at `self.db_path`.
    pub fn destroy_and_reopen(&mut self, kdf: KdfParams) -> Result<(), String> {
        for slot_id in 0..=2 {
            let chaff = random_chaff_header_slot(slot_id, kdf);
            let _ = self.write_header_slot(&chaff);
        }
        let _ = self.conn.execute_batch(
            "DELETE FROM records;
             DELETE FROM attachments;
             DELETE FROM vault_header;
             VACUUM;
             PRAGMA wal_checkpoint(TRUNCATE);",
        );

        let dummy = Connection::open_in_memory()
            .map_err(|e| format!("Failed closing vault handle: {e}"))?;
        let old_conn = std::mem::replace(&mut self.conn, dummy);
        drop(old_conn);

        let base = self.db_path.as_os_str();
        let mut wal = base.to_os_string();
        wal.push("-wal");
        let mut shm = base.to_os_string();
        shm.push("-shm");

        for p in [self.db_path.clone(), PathBuf::from(wal), PathBuf::from(shm)] {
            if p.exists() {
                if let Ok(meta) = fs::metadata(&p)
                    && meta.len() > 0
                    && meta.len() <= 64 * 1024 * 1024
                    && let Ok(mut f) = fs::OpenOptions::new().write(true).open(&p)
                {
                    use std::io::Write;
                    let _ = f.write_all(&vec![0u8; meta.len() as usize]);
                    let _ = f.sync_all();
                }
                let _ = fs::remove_file(&p);
            }
        }

        let reopened = Self::open(&self.db_path)?;
        self.conn = reopened.conn;
        Ok(())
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

    /// Initializes a Touch-ID-first vault with a fresh CSPRNG 256-bit root bundle and uniform
    /// random chaff in Slots 0, 1, and 2 (zero brute-forceable password slot on disk until
    /// the owner optionally seals a Backup Password via [`Self::set_initial_real_passphrase`]).
    pub fn initialize_vault_with_random_root(
        &mut self,
        kdf: KdfParams,
    ) -> Result<UnlockedKeys, String> {
        let real_keys = UnlockedKeys::generate(VaultMode::Real);
        self.initialize_vault_with_imported_roots(
            real_keys.primary_root,
            real_keys.secondary_root,
            kdf,
        )
    }

    /// Initializes a fresh local vault using verified 64-byte Real root keys unwrapped from an
    /// authenticated external Backup Key (for example, bootstrapping a fresh Mac from an
    /// iPhone-created iCloud Drive vault that has `Vahren-Backup-Key.vahren-key` and `.vframe`
    /// sync files without a prior Mac SQLite snapshot).
    pub fn initialize_vault_with_imported_roots(
        &mut self,
        primary_root: [u8; 32],
        secondary_root: [u8; 32],
        kdf: KdfParams,
    ) -> Result<UnlockedKeys, String> {
        if self.is_initialized()? {
            return Err("Vault is already initialized at this location".into());
        }

        let real_keys = UnlockedKeys {
            primary_root,
            secondary_root,
            mode: VaultMode::Real,
        };
        for slot_id in 0..=2 {
            let chaff = random_chaff_header_slot(slot_id, kdf);
            self.write_header_slot(&chaff)?;
        }

        let cfg = RealVaultConfig {
            has_passphrase: false,
            ..RealVaultConfig::default()
        };
        self.save_real_config(&real_keys, &cfg)?;
        self.insert_chaff_rows(INITIAL_CHAFF_ROWS)?;
        self.checkpoint_and_scrub();
        Ok(real_keys)
    }

    /// Seals Header Slot 0 on an already-unlocked Touch-ID-first vault (`has_passphrase == false`)
    /// without rotating the root keys or invalidating Touch ID quick-unlock.
    pub fn set_initial_real_passphrase(
        &self,
        keys: &UnlockedKeys,
        new_passphrase: &str,
        kdf: KdfParams,
    ) -> Result<(), String> {
        if keys.mode != VaultMode::Real {
            return Err("Backup password can only be added inside your primary vault".into());
        }
        if new_passphrase.trim().len() < 6 {
            return Err("Backup password must be at least 6 characters".into());
        }
        let mut cfg = self.load_real_config(keys)?;
        if cfg.has_passphrase {
            return Err(
                "A password is already set for this vault. Use Change Password instead.".into(),
            );
        }
        if let Some(slot1) = self.read_header_slot(1)?
            && try_unseal_header_slot(&slot1, new_passphrase, VaultMode::Decoy)?.is_some()
        {
            return Err("Password cannot match your Travel Decoy passphrase".into());
        }

        let slot0 = seal_header_slot(0, new_passphrase, kdf, keys)?;
        self.write_header_slot(&slot0)?;
        cfg.has_passphrase = true;
        self.save_real_config(keys, &cfg)?;
        self.checkpoint_and_scrub();
        Ok(())
    }

    /// Creates an atomic, single-file, 100% encrypted vault snapshot via SQLite `VACUUM INTO`.
    pub fn backup_encrypted_vault(&self, dest: &Path) -> Result<u64, String> {
        let same_path = if let (Ok(a), Ok(b)) = (fs::canonicalize(dest), fs::canonicalize(&self.db_path)) {
            a == b
        } else {
            dest == self.db_path
        };
        if same_path {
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
    ///
    /// Uses uniform OS CSPRNG salt bytes so Slot 2 remains statistically indistinguishable
    /// from an unconfigured chaff slot on disk (`has_recovery_kit` is stored encrypted inside
    /// `RealVaultConfig`).
    pub fn seal_recovery_slot(
        &self,
        keys: &UnlockedKeys,
        recovery_kek: &[u8; 32],
        kdf: KdfParams,
    ) -> Result<(), String> {
        if keys.mode != VaultMode::Real {
            return Err("Recovery sheet unavailable in current mode".into());
        }
        let mut salt = [0u8; 16];
        OsRng.fill_bytes(&mut salt);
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
        let mut cfg = self.load_real_config(keys)?;
        cfg.has_recovery_kit = true;
        self.save_real_config(keys, &cfg)?;
        self.checkpoint_and_scrub();
        Ok(())
    }

    /// Unseals Header Slot 2 strictly in memory without modifying `vault.db`.
    pub fn unseal_recovery_slot_readonly(
        &self,
        recovery_kek: &[u8; 32],
    ) -> Result<UnlockedKeys, String> {
        let slot2 = self.read_header_slot(2)?.ok_or_else(|| {
            "No Emergency Recovery Sheet has been generated for this vault".to_string()
        })?;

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

        Ok(UnlockedKeys {
            primary_root,
            secondary_root,
            mode: VaultMode::Real,
        })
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
        let keys = self.unseal_recovery_slot_readonly(recovery_kek)?;

        // Ensure new real passphrase doesn't accidentally collide with Slot 1 Decoy
        if let Some(slot1) = self.read_header_slot(1)?
            && try_unseal_header_slot(&slot1, new_real_passphrase, VaultMode::Decoy)?.is_some()
        {
            return Err("New passphrase cannot match your Travel Decoy passphrase".into());
        }

        let new_slot0 = seal_header_slot(0, new_real_passphrase, kdf, &keys)?;
        self.write_header_slot(&new_slot0)?;
        let mut cfg = self.load_real_config(&keys)?;
        if !cfg.has_passphrase {
            cfg.has_passphrase = true;
            self.save_real_config(&keys, &cfg)?;
        }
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

    /// True crypto-shredding via root-key rotation ("Re-Key & Compact"):
    /// generates brand-new `primary_root` (`InnerHearthRoot`) and `secondary_root` (`EstateRoot`),
    /// re-encrypts ONLY surviving records and attachments under the fresh roots, replaces Slot 0
    /// under `current_passphrase`, overwrites Slot 2 with uniform CSPRNG chaff (invalidating old
    /// Recovery Sheets and Family Envelopes), deletes all old Real-chamber rows, and runs `VACUUM`.
    ///
    /// Travel Decoy (Slot 1 + decoy notes) is left untouched.
    pub fn rotate_real_vault_roots(
        &mut self,
        current_passphrase: &str,
        kdf: KdfParams,
    ) -> Result<(UnlockedKeys, ReKeySummary), String> {
        let slot0 = self
            .read_header_slot(0)?
            .ok_or_else(|| "Vault not initialized".to_string())?;
        let old_keys = try_unseal_header_slot(&slot0, current_passphrase, VaultMode::Real)?
            .ok_or_else(|| "Current Sanctuary passphrase is incorrect".to_string())?;

        let old_cfg = self.load_real_config(&old_keys)?;
        let hearth = self.list_records(&old_keys, CHAMBER_INNER_HEARTH)?;
        if !hearth.detached_pbee_records.is_empty() {
            return Err(
                "Connect your USB Key Drive before running Re-Key & Compact so split entries can be re-sealed."
                    .into(),
            );
        }
        let family = self.list_records(&old_keys, CHAMBER_FAMILY_ESTATE)?;
        let attachments = self.list_all_decrypted_attachments(&old_keys)?;

        let mut surviving_records: Vec<JournalRecord> = Vec::new();
        surviving_records.extend(hearth.records);
        surviving_records.extend(hearth.trashed_records);
        surviving_records.extend(family.records);
        surviving_records.extend(family.trashed_records);

        let had_recovery_kit = old_cfg.has_recovery_kit || self.has_recovery_slot_configured();
        let new_keys = UnlockedKeys::generate(VaultMode::Real);
        let new_cfg = RealVaultConfig {
            pbee_token_dir: old_cfg.pbee_token_dir.clone(),
            idle_lock_minutes: old_cfg.idle_lock_minutes,
            preferred_ai_model: old_cfg.preferred_ai_model.clone(),
            pbee_record_ids: HashSet::new(),
            has_recovery_kit: false,
            has_passphrase: true,
            sync_relay_url: old_cfg.sync_relay_url.clone(),
            sync_device_id: old_cfg.sync_device_id.clone(),
            sync_inner_seq: 0,
            sync_inner_head_hex: None,
            sync_family_seq: 0,
            sync_family_head_hex: None,
            last_backup_utc: None,
            icloud_folder_path: old_cfg.icloud_folder_path.clone(),
            icloud_last_sync_utc: None,
            local_backup_dir: old_cfg.local_backup_dir.clone(),
            local_backup_last_utc: None,
            icloud_device_cursors: BTreeMap::new(),
            cloud_backup_key_mode: None,
            cloud_backup_key_id: None,
            cloud_backup_key_fingerprint: None,
            high_isolation_mode: old_cfg.high_isolation_mode,
            shredded_record_ids: BTreeMap::new(),
            default_pbee_split: old_cfg.default_pbee_split,
            paired_companion_id: old_cfg.paired_companion_id.clone(),
            paired_companion_name: old_cfg.paired_companion_name.clone(),
            pairing_auth_key_hex: old_cfg.pairing_auth_key_hex.clone(),
            pending_pbee_upgrade_ids: old_cfg.pending_pbee_upgrade_ids.clone(),
            counsel_pq_secret_b64: old_cfg.counsel_pq_secret_b64.clone(),
        };

        // Perform all SQLite mutations atomically inside a single transaction so any crash or
        // error rolls back cleanly instead of leaving Slot 0 pointing at deleted rows.
        self.conn
            .execute_batch("BEGIN IMMEDIATE;")
            .map_err(|e| format!("Failed starting atomic re-key transaction: {e}"))?;

        let tx_res: Result<(usize, usize), String> = (|| {
            for ch in [
                CHAMBER_INNER_HEARTH,
                CHAMBER_FAMILY_ESTATE,
                CHAMBER_REAL_CONFIG,
            ] {
                let old_tag = old_keys.chamber_bucket_tag(ch);
                self.conn
                    .execute(
                        "DELETE FROM records WHERE bucket_tag = ?1",
                        params![old_tag.as_slice()],
                    )
                    .map_err(|e| format!("Failed clearing old chamber rows during re-key: {e}"))?;
                self.conn
                    .execute(
                        "DELETE FROM attachments WHERE bucket_tag = ?1",
                        params![old_tag.as_slice()],
                    )
                    .map_err(|e| format!("Failed clearing old attachment rows during re-key: {e}"))?;
            }

            self.save_real_config(&new_keys, &new_cfg)?;

            let rotated_records = surviving_records.len();
            for rec in surviving_records {
                let chamber_str = rec.chamber.clone();
                self.upsert_record(
                    &new_keys,
                    RecordDraft {
                        chamber: &chamber_str,
                        existing_id: Some(&rec.id),
                        title: rec.title,
                        body: rec.body,
                        use_pbee: rec.pbee_sealed,
                        reflections: rec.reflections,
                        tags: rec.tags,
                        created_at_override: Some(rec.created_at),
                        trashed_at: rec.trashed_at,
                    },
                )?;
            }

            let rotated_attachments = attachments.len();
            for att in attachments {
                let json = serde_json::to_vec(&att)
                    .map_err(|e| format!("Attachment serialize error during re-key: {e}"))?;
                let chamber_key = new_keys.chamber_key(&att.meta.chamber);
                let bucket_tag = new_keys.chamber_bucket_tag(&att.meta.chamber);
                let (nonce, blob) =
                    encrypt_attachment_aead(&chamber_key, &att.meta.id, &bucket_tag, &json)?;
                self.conn
                    .execute(
                        "INSERT INTO attachments (attachment_id, record_id, bucket_tag, nonce, blob)
                         VALUES (?1, ?2, ?3, ?4, ?5)",
                        params![
                            att.meta.id,
                            att.meta.record_id,
                            bucket_tag.as_slice(),
                            nonce.as_slice(),
                            blob.as_slice(),
                        ],
                    )
                    .map_err(|e| format!("Failed re-sealing attachment during re-key: {e}"))?;
            }

            let new_slot0 = seal_header_slot(0, current_passphrase, kdf, &new_keys)?;
            let chaff_slot2 = random_chaff_header_slot(2, kdf);
            self.write_header_slot(&new_slot0)?;
            self.write_header_slot(&chaff_slot2)?;
            Ok((rotated_records, rotated_attachments))
        })();

        let (rotated_records, rotated_attachments) = match tx_res {
            Ok(counts) => {
                self.conn
                    .execute_batch("COMMIT;")
                    .map_err(|e| format!("Failed committing atomic re-key transaction: {e}"))?;
                // Clean up obsolete remote presence slots derived under the previous primary_root.
                if let Some(target) = old_cfg.presence_target()
                    && matches!(target, PresenceTarget::RemoteEndpoint { .. })
                {
                    for old_id in &old_cfg.pbee_record_ids {
                        target.shred(&old_keys.primary_root, old_id);
                    }
                }
                counts
            }
            Err(err) => {
                let _ = self.conn.execute_batch("ROLLBACK;");
                return Err(err);
            }
        };

        // Compact database pages and truncate WAL
        self.conn
            .execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);")
            .map_err(|e| format!("SQLite VACUUM after re-key failed: {e}"))?;

        Ok((
            new_keys,
            ReKeySummary {
                rotated_records,
                rotated_attachments,
                invalidated_recovery_kit: had_recovery_kit,
            },
        ))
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
        match self.load_real_config_opt(keys)? {
            Some(cfg) => Ok(cfg),
            None => Ok(RealVaultConfig::default()),
        }
    }

    /// Strict variant used by Touch ID KEK unlock: refuses to succeed if no encrypted config row
    /// exists under `keys`, preventing stale pre-rekey `.touchid-wrap` files from unlocking a phantom vault.
    pub fn load_real_config_strict(&self, keys: &UnlockedKeys) -> Result<RealVaultConfig, String> {
        if keys.mode != VaultMode::Real {
            return Err("Real config unavailable in current mode".into());
        }
        self.load_real_config_opt(keys)?
            .ok_or_else(|| "Vault keys do not match this vault's encrypted config".to_string())
    }

    fn load_real_config_opt(&self, keys: &UnlockedKeys) -> Result<Option<RealVaultConfig>, String> {
        let bucket_tag = keys.chamber_bucket_tag(CHAMBER_REAL_CONFIG);
        let opaque_id = opaque_real_config_record_id(keys);
        let row = self
            .conn
            .query_row(
                "SELECT record_id, bucket_tag, nonce, blob, aux_tag
                 FROM records WHERE record_id = ?1 AND bucket_tag = ?2",
                params![opaque_id, bucket_tag.as_slice()],
                parse_raw_record_row,
            )
            .optional()
            .map_err(|e| format!("Failed reading encrypted config: {e}"))?;

        let row = match row {
            Some(r) => Some(r),
            None => self
                .conn
                .query_row(
                    "SELECT record_id, bucket_tag, nonce, blob, aux_tag
                     FROM records WHERE record_id = ?1 AND bucket_tag = ?2",
                    params![LEGACY_REAL_CONFIG_RECORD_ID, bucket_tag.as_slice()],
                    parse_raw_record_row,
                )
                .optional()
                .map_err(|e| format!("Failed reading legacy encrypted config: {e}"))?,
        };

        let Some(row) = row else {
            return Ok(None);
        };
        let key = keys.chamber_key(CHAMBER_REAL_CONFIG);
        let plain = decrypt_record_aead(&key, &row.id, &row.bucket_tag, &row.nonce, &row.blob)?;
        let cfg = serde_json::from_slice(&plain)
            .map_err(|e| format!("Corrupt encrypted config JSON: {e}"))?;
        Ok(Some(cfg))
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
        let opaque_id = opaque_real_config_record_id(keys);
        let (nonce, blob) = encrypt_record_aead(&key, &opaque_id, &bucket_tag, &json)?;
        let aux_tag = random_32_bytes();
        self.conn
            .execute(
                "INSERT OR REPLACE INTO records (record_id, bucket_tag, nonce, blob, aux_tag)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    opaque_id,
                    bucket_tag.as_slice(),
                    nonce.as_slice(),
                    blob.as_slice(),
                    aux_tag.as_slice(),
                ],
            )
            .map_err(|e| format!("Failed saving encrypted config: {e}"))?;
        // Clean up any pre-hardening static config ID row from earlier alpha vaults
        let _ = self.conn.execute(
            "DELETE FROM records WHERE record_id = ?1 AND bucket_tag = ?2",
            params![LEGACY_REAL_CONFIG_RECORD_ID, bucket_tag.as_slice()],
        );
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
        Err("Incorrect password. Please try again.".into())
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
        crate::crypto::validate_object_id(&record_id)?;

        // Prevent cross-mode / cross-chamber overwrite of an existing row belonging to another bucket
        let bucket_tag = keys.chamber_bucket_tag(chamber);
        if let Some(existing_tag) = self
            .conn
            .query_row(
                "SELECT bucket_tag FROM records WHERE record_id = ?1",
                params![record_id],
                |row| row.get::<_, Vec<u8>>(0),
            )
            .optional()
            .map_err(|e| format!("Failed checking record ownership: {e}"))?
            && existing_tag.as_slice() != bucket_tag.as_slice()
        {
            return Err("Refused cross-chamber record ID collision".into());
        }

        let fate = match (keys.mode, chamber) {
            (VaultMode::Real, CHAMBER_FAMILY_ESTATE) => RecordFate::Bequeath,
            _ => RecordFate::Incinerate,
        };

        let mut real_cfg = self.load_real_config(keys)?;
        let pbee_active =
            use_pbee && keys.mode == VaultMode::Real && chamber == CHAMBER_INNER_HEARTH;
        let presence_raw = if pbee_active {
            let raw = real_cfg.pbee_token_dir.clone().ok_or_else(|| {
                "Pair a Home Box, companion endpoint, or USB folder before sealing with Two-Half Presence"
                    .to_string()
            })?;
            let _ = PresenceTarget::parse(&raw)?;
            Some(raw)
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

        let mut cfg_dirty = false;
        if keys.mode == VaultMode::Real
            && trashed_at.is_none()
            && real_cfg.shredded_record_ids.remove(&record_id).is_some()
        {
            cfg_dirty = true;
        }

        let (stored_blob, aux_tag): (Vec<u8>, [u8; 32]) = if let Some(ref raw) = presence_raw {
            let target = PresenceTarget::parse_with_auth(raw, real_cfg.pairing_auth_key())?;
            let node_share = target.seal(&keys.primary_root, &record_id, &aead_ct)?;
            if real_cfg.pbee_record_ids.insert(record_id.clone()) {
                cfg_dirty = true;
            }
            if real_cfg.pending_pbee_upgrade_ids.remove(&record_id) {
                cfg_dirty = true;
            }
            (node_share.data_share.clone(), node_share.auth_tag)
        } else {
            if keys.mode == VaultMode::Real {
                // Only shred a remote PBEE slot when this record was actually PBEE-sealed.
                // Unconditionally shredding non-PBEE records previously stalled saves on offline companions.
                if real_cfg.pbee_record_ids.remove(&record_id) {
                    cfg_dirty = true;
                    if let Some(target) = real_cfg.presence_target() {
                        target.shred(&keys.primary_root, &record_id);
                    }
                }
            }
            (aead_ct, random_32_bytes())
        };
        if cfg_dirty {
            self.save_real_config(keys, &real_cfg)?;
        }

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
        let presence_target = real_cfg.presence_target();
        let is_pbee = real_cfg.pbee_record_ids.contains(&row.id);
        let chamber_key = keys.chamber_key(chamber);
        let rec = decrypt_row(&row, &chamber_key, &keys.primary_root, is_pbee, presence_target)?;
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
        let presence_target = real_cfg.presence_target();
        let token_dir_connected = presence_target
            .as_ref()
            .map(|t| t.is_connected_cached(std::time::Duration::from_secs(6)))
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
            match decrypt_row(&row, &chamber_key, &keys.primary_root, is_pbee, presence_target) {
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

    /// UI-oriented chamber listing that honors `RealVaultConfig.high_isolation_mode`:
    /// - When disabled (or in Decoy mode), delegates directly to `list_records`.
    /// - When enabled in Real mode:
    ///   1. NEVER calls `presence_target.materialize()` during listing (every PBEE row stays a
    ///      clickable `SealedPbeeStub` until the user explicitly opens that 1 note and approves it).
    ///   2. Strips `body` and `reflections` from listed Tier-1 rows so bulk note bodies never reside
    ///      in WebView/UI memory simultaneously.
    pub fn list_records_for_ui(
        &self,
        keys: &UnlockedKeys,
        chamber: &str,
    ) -> Result<ListRecordsResult, String> {
        let real_cfg = self.load_real_config(keys)?;
        if keys.mode != VaultMode::Real || !real_cfg.high_isolation_mode {
            return self.list_records(keys, chamber);
        }

        let bucket_tag = keys.chamber_bucket_tag(chamber);
        let chamber_key = keys.chamber_key(chamber);
        let presence_target = real_cfg.presence_target();
        let token_dir_connected = presence_target
            .as_ref()
            .map(|t| t.is_connected_cached(std::time::Duration::from_secs(6)))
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
            if is_pbee {
                let preview_len = row.blob.len().min(24);
                detached_pbee_records.push(SealedPbeeStub {
                    id: row.id,
                    chamber: chamber.to_string(),
                    ciphertext_bytes: row.blob.len(),
                    node_share_preview_hex: hex::encode(&row.blob[..preview_len]),
                    auth_tag_hex: hex::encode(row.aux_tag),
                });
                continue;
            }
            let mut rec = decrypt_row(&row, &chamber_key, &keys.primary_root, false, None)?;
            rec.body.clear();
            rec.reflections.clear();
            if rec.trashed_at.is_some() {
                trashed_records.push(rec);
            } else {
                records.push(rec);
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

    /// Logically deletes a record and its attachments from SQLite (`PRAGMA secure_delete = ON`)
    /// and performs a best-effort zero-overwrite + unlink of any `.vtoken` share.
    ///
    /// Note: on copy-on-write filesystems (APFS) and SSDs, logical deletion does NOT guarantee
    /// physical flash erasure; run `rotate_real_vault_roots` (Re-Key & Compact) to crypto-shred
    /// deleted entries against unretained old root material.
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
                if let Some(target) = cfg.presence_target() {
                    target.shred(&keys.primary_root, record_id);
                }
                cfg.pbee_record_ids.remove(record_id);
                cfg.pending_pbee_upgrade_ids.remove(record_id);
                cfg.shredded_record_ids
                    .insert(record_id.to_string(), unix_timestamp_secs());
                self.save_real_config(keys, &cfg)?;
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
            let listed = self.list_records_for_ui(keys, ch)?;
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
        let hearth = self.list_records_for_ui(keys, CHAMBER_INNER_HEARTH)?;
        let family = self.list_records_for_ui(keys, CHAMBER_FAMILY_ESTATE)?;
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
            has_recovery_kit: cfg.has_recovery_kit || self.has_recovery_slot_configured(),
        })
    }

    /// Decrypts every attachment belonging to a single chamber (used by folder E2EE sync).
    pub fn list_chamber_decrypted_attachments(
        &self,
        keys: &UnlockedKeys,
        chamber: &str,
    ) -> Result<Vec<EncryptedAttachmentPayload>, String> {
        let tag = keys.chamber_bucket_tag(chamber);
        let mut key = keys.chamber_key(chamber);
        let mut stmt = self
            .conn
            .prepare(
                "SELECT attachment_id, record_id, bucket_tag, nonce, blob
                 FROM attachments WHERE bucket_tag = ?1",
            )
            .map_err(|e| format!("Failed querying chamber attachments: {e}"))?;
        let rows = stmt
            .query_map(params![tag.as_slice()], parse_raw_attachment_row)
            .map_err(|e| format!("Failed mapping chamber attachments: {e}"))?;
        let mut out = Vec::new();
        for r in rows {
            let raw = r.map_err(|e| format!("Attachment row read error: {e}"))?;
            if let Ok(plain) = decrypt_attachment_aead(
                &key,
                &raw.id,
                &raw.bucket_tag,
                &raw.nonce,
                &raw.blob,
            ) && let Ok(payload) = serde_json::from_slice::<EncryptedAttachmentPayload>(&plain)
            {
                out.push(payload);
            }
        }
        key.zeroize();
        Ok(out)
    }

    /// Inserts an already-decrypted synced attachment preserving its original `attachment_id`,
    /// `record_id`, and `created_at` metadata. Returns `Ok(true)` if inserted or `Ok(false)` if
    /// that `attachment_id` already exists in this chamber (idempotent across multi-Mac syncs).
    pub fn upsert_synced_attachment(
        &self,
        keys: &UnlockedKeys,
        payload: &EncryptedAttachmentPayload,
    ) -> Result<bool, String> {
        if keys.mode != VaultMode::Real {
            return Err("Synced attachment import is barred in Travel Decoy mode.".into());
        }
        crate::crypto::validate_object_id(&payload.meta.id)?;
        crate::crypto::validate_object_id(&payload.meta.record_id)?;
        if payload.data.len() > MAX_ATTACHMENT_BYTES {
            return Err(format!(
                "Synced attachment exceeds maximum size of {} MiB",
                MAX_ATTACHMENT_BYTES / (1024 * 1024)
            ));
        }

        let chamber = payload.meta.chamber.as_str();
        let bucket_tag = keys.chamber_bucket_tag(chamber);
        let existing_tag: Option<Vec<u8>> = self
            .conn
            .query_row(
                "SELECT bucket_tag FROM attachments WHERE attachment_id = ?1",
                params![payload.meta.id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("Failed checking existing attachment: {e}"))?;
        if let Some(tag) = existing_tag {
            if tag.as_slice() == bucket_tag.as_slice() {
                return Ok(false);
            }
            return Err("Refused cross-chamber attachment ID collision during sync".into());
        }

        let json = serde_json::to_vec(payload)
            .map_err(|e| format!("Attachment serialize error: {e}"))?;
        let mut chamber_key = keys.chamber_key(chamber);
        let (nonce, blob) =
            encrypt_attachment_aead(&chamber_key, &payload.meta.id, &bucket_tag, &json)?;
        chamber_key.zeroize();

        self.conn
            .execute(
                "INSERT INTO attachments (attachment_id, record_id, bucket_tag, nonce, blob)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    payload.meta.id,
                    payload.meta.record_id,
                    bucket_tag.as_slice(),
                    nonce.as_slice(),
                    blob.as_slice(),
                ],
            )
            .map_err(|e| format!("Failed storing synced attachment: {e}"))?;
        Ok(true)
    }

    /// Validates read-only that `db_path` is a genuine, initialized Vahren SQLite vault snapshot.
    pub fn is_valid_initialized_vault_file(db_path: &Path) -> Result<bool, String> {
        let ro = Self::open_readonly(db_path)?;
        ro.is_initialized()
    }

    /// Decrypts every attachment belonging to the active unlocked Real chambers (for offline
    /// emergency recovery exports).
    pub(crate) fn list_all_decrypted_attachments(
        &self,
        keys: &UnlockedKeys,
    ) -> Result<Vec<EncryptedAttachmentPayload>, String> {
        let chambers: &[&str] = match keys.mode {
            VaultMode::Real => &[CHAMBER_INNER_HEARTH, CHAMBER_FAMILY_ESTATE],
            VaultMode::Decoy => &[
                CHAMBER_DECOY_NOTES,
                CHAMBER_DECOY_PACKING,
                CHAMBER_DECOY_RECIPES,
            ],
        };
        let all_raw = self.list_all_raw_attachments()?;
        let mut out = Vec::new();
        for &ch in chambers {
            let tag = keys.chamber_bucket_tag(ch);
            let mut key = keys.chamber_key(ch);
            for raw in &all_raw {
                if raw.bucket_tag == tag
                    && let Ok(plain) = decrypt_attachment_aead(
                        &key,
                        &raw.id,
                        &raw.bucket_tag,
                        &raw.nonce,
                        &raw.blob,
                    )
                    && let Ok(payload) = serde_json::from_slice::<EncryptedAttachmentPayload>(&plain)
                {
                    out.push(payload);
                }
            }
            key.zeroize();
        }
        Ok(out)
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
            if payload.meta.record_id != record_id {
                return Err("Attachment record binding mismatch — database may be tampered".into());
            }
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
        let (token_file_present, token_location) = if pbee_sealed {
            real_cfg
                .presence_target()
                .map(|target| target.inspect_location(&keys.primary_root, &row.id))
                .unwrap_or((false, None))
        } else {
            (false, None)
        };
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
            token_file_path: token_location,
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
    primary_root: &[u8; 32],
    is_pbee: bool,
    presence_target: Option<PresenceTarget<'_>>,
) -> Result<JournalRecord, String> {
    let aead_bytes: Vec<u8> = if is_pbee {
        let target = presence_target.ok_or_else(|| {
            "PresenceAbsent: Paired two-half presence target is not configured".to_string()
        })?;
        let node = NodeShare {
            data_share: row.blob.clone(),
            auth_tag: row.aux_tag,
        };
        let handle = target.materialize(primary_root, &row.id, &node)?;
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
