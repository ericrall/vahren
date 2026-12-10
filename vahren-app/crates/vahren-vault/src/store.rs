//! Zero-plaintext SQLite storage layer for `vahren-vault`.
//!
//! Security invariants enforced at the schema level:
//! 1. `vault_header` always contains two identical-size slots (`slot_id` 0 and 1) so
//!    an adversary cannot tell whether a Travel Decoy vault exists or Slot 1 is TRNG chaff.
//! 2. `records` contains ZERO plaintext titles, timestamps, chamber names, or body text:
//!    only opaque `record_id`, keyed BLAKE3 `bucket_tag`, `nonce`, and padded AEAD `blob`
//!    (or `S_node` XOR share + fresh-pad MAC when Tier-0 PBEE is enabled).

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use vahren_core::pbee::NodeShare;

use crate::crypto::{
    CHAMBER_DECOY_NOTES, CHAMBER_DECOY_PACKING, CHAMBER_DECOY_RECIPES, CHAMBER_FAMILY_ESTATE,
    CHAMBER_INNER_HEARTH, KdfParams, SealedHeaderSlot, UnlockedKeys, VaultMode, decrypt_record_aead,
    encrypt_record_aead, new_record_id, pbee_materialize_from_token_dir, pbee_seal_to_token_dir,
    random_chaff_header_slot, seal_header_slot, shred_token_share_file, token_share_path,
    try_unseal_header_slot,
};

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

/// Input bundle for creating or updating an encrypted vault record.
pub struct RecordDraft<'a> {
    pub chamber: &'a str,
    pub existing_id: Option<&'a str>,
    pub title: String,
    pub body: String,
    pub use_pbee: bool,
    pub reflections: Vec<AiReflection>,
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
}

/// Summary returned for a Tier-0 PBEE record when the paired USB/token folder is detached.
/// Contains zero plaintext — only opaque proof metadata from `S_node`.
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
    pub pbee_sealed: bool,
    pub pbee_auth_tag: Option<[u8; 32]>,
}

pub struct EncryptedStore {
    conn: Connection,
    db_path: PathBuf,
}

impl EncryptedStore {
    pub fn open(db_path: impl AsRef<Path>) -> Result<Self, String> {
        let db_path = db_path.as_ref().to_path_buf();
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)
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
                 pbee_sealed INTEGER NOT NULL DEFAULT 0,
                 pbee_auth_tag BLOB
             );
             CREATE TABLE IF NOT EXISTS settings (
                 key TEXT PRIMARY KEY,
                 value TEXT NOT NULL
             );",
        )
        .map_err(|e| format!("Failed initializing vault schema: {e}"))?;

        Ok(Self { conn, db_path })
    }

    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    pub fn is_initialized(&self) -> Result<bool, String> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM vault_header", [], |r| r.get(0))
            .map_err(|e| format!("Header check failed: {e}"))?;
        Ok(count >= 2)
    }

    /// Initializes a brand-new sanctuary with a Real passphrase and optional Travel Decoy passphrase.
    ///
    /// Both `slot_id = 0` and `slot_id = 1` are always written with identical byte lengths.
    /// When `decoy_passphrase` is `Some`, Slot 1 holds a real independent Decoy root and is
    /// seeded with benign everyday decoy entries (`Notes`, `Packing`, `Recipes`) so it passes
    /// casual inspection under coercion.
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
                return Err("Travel Decoy passphrase must differ from your Sanctuary passphrase".into());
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

        if let Some(decoy_keys) = decoy_keys_opt {
            self.seed_benign_decoy_records(&decoy_keys)?;
        }

        Ok(real_keys)
    }

    /// Configures or updates the Travel Decoy passphrase (Slot 1) while unlocked in Real mode.
    pub fn configure_decoy_passphrase(
        &mut self,
        current_real_passphrase: &str,
        decoy_passphrase: &str,
        kdf: KdfParams,
    ) -> Result<(), String> {
        if decoy_passphrase.trim().len() < 6 {
            return Err("Travel Decoy passphrase must be at least 6 characters".into());
        }
        if decoy_passphrase == current_real_passphrase {
            return Err("Travel Decoy passphrase must differ from your Sanctuary passphrase".into());
        }

        // Verify caller actually knows real passphrase before touching Slot 1.
        let slot0 = self
            .read_header_slot(0)?
            .ok_or_else(|| "Vault not initialized".to_string())?;
        if try_unseal_header_slot(&slot0, current_real_passphrase, VaultMode::Real)?.is_none() {
            return Err("Current Sanctuary passphrase is incorrect".into());
        }

        let decoy_keys = UnlockedKeys::generate(VaultMode::Decoy);
        let slot1 = seal_header_slot(1, decoy_passphrase, kdf, &decoy_keys)?;
        self.write_header_slot(&slot1)?;
        self.seed_benign_decoy_records(&decoy_keys)?;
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

    /// Attempts to unlock Slot 0 (Real) or Slot 1 (Decoy) with the entered passphrase.
    /// Always checks both slots so timing does not leak which slot unlocked.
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

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)",
                params![key, value],
            )
            .map_err(|e| format!("Failed saving setting {key}: {e}"))?;
        Ok(())
    }

    pub fn delete_setting(&self, key: &str) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM settings WHERE key = ?1", params![key])
            .map_err(|e| format!("Failed clearing setting {key}: {e}"))?;
        Ok(())
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>, String> {
        self.conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| format!("Failed reading setting {key}: {e}"))
    }

    pub fn paired_token_dir(&self) -> Result<Option<PathBuf>, String> {
        Ok(self.get_setting("pbee_token_dir")?.map(PathBuf::from))
    }

    /// Saves (inserts or updates) an encrypted record.
    ///
    /// - If `use_pbee` is true (allowed for `Real` + `Inner Hearth` when a physical token dir is paired),
    ///   splits the AEAD ciphertext via `vahren_core::pbee::pbee_split`, persisting `S_node` in SQLite
    ///   and `S_token` onto the external/physical token directory.
    /// - Otherwise stores the bucket-padded `XChaCha20-Poly1305` ciphertext in SQLite.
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
        } = draft;
        let now = unix_timestamp_secs();
        let record_id = existing_id
            .map(ToOwned::to_owned)
            .unwrap_or_else(new_record_id);

        let fate = match (keys.mode, chamber) {
            (VaultMode::Real, CHAMBER_FAMILY_ESTATE) => RecordFate::Bequeath,
            _ => RecordFate::Incinerate,
        };

        let pbee_active = use_pbee && keys.mode == VaultMode::Real && chamber == CHAMBER_INNER_HEARTH;
        let token_dir = if pbee_active {
            let dir = self.paired_token_dir()?.ok_or_else(|| {
                "Connect a Home Box / USB Token folder before sealing with Tier-0 PBEE".to_string()
            })?;
            Some(dir)
        } else {
            None
        };

        // Preserve created_at when editing an existing record.
        let created_at = if let Some(id) = existing_id {
            self.load_single_record(keys, chamber, id)
                .ok()
                .flatten()
                .map(|r| r.created_at)
                .unwrap_or(now)
        } else {
            now
        };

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
        };

        let json = serde_json::to_vec(&record)
            .map_err(|e| format!("Failed serializing record: {e}"))?;
        let chamber_key = keys.chamber_key(chamber);
        let bucket_tag = keys.chamber_bucket_tag(chamber);
        let (nonce, aead_ct) = encrypt_record_aead(&chamber_key, &record_id, &bucket_tag, &json)?;

        let (stored_blob, pbee_flag, pbee_tag): (Vec<u8>, i64, Option<[u8; 32]>) =
            if let Some(dir) = token_dir {
                let node_share = pbee_seal_to_token_dir(&record_id, &aead_ct, &dir)?;
                (node_share.data_share.clone(), 1, Some(node_share.auth_tag))
            } else {
                // If an entry was previously PBEE-sealed and re-saved standard, clean up any old token file.
                if let Some(dir) = self.paired_token_dir()? {
                    shred_token_share_file(&dir, &record_id);
                }
                (aead_ct, 0, None)
            };

        self.conn
            .execute(
                "INSERT OR REPLACE INTO records
                 (record_id, bucket_tag, nonce, blob, pbee_sealed, pbee_auth_tag)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    record_id,
                    bucket_tag.as_slice(),
                    nonce.as_slice(),
                    stored_blob.as_slice(),
                    pbee_flag,
                    pbee_tag.as_ref().map(|t| t.as_slice()),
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
                "SELECT record_id, bucket_tag, nonce, blob, pbee_sealed, pbee_auth_tag
                 FROM records WHERE record_id = ?1 AND bucket_tag = ?2",
                params![record_id, bucket_tag.as_slice()],
                parse_raw_record_row,
            )
            .optional()
            .map_err(|e| format!("Failed loading record: {e}"))?;

        let Some(row) = row else {
            return Ok(None);
        };

        let token_dir = self.paired_token_dir()?;
        let chamber_key = keys.chamber_key(chamber);
        let rec = decrypt_row(&row, &chamber_key, token_dir.as_deref())?;
        Ok(Some(rec))
    }

    pub fn list_records(
        &self,
        keys: &UnlockedKeys,
        chamber: &str,
    ) -> Result<ListRecordsResult, String> {
        let bucket_tag = keys.chamber_bucket_tag(chamber);
        let chamber_key = keys.chamber_key(chamber);
        let token_dir = self.paired_token_dir()?;
        let token_dir_connected = token_dir
            .as_ref()
            .map(|d| d.exists() && d.is_dir())
            .unwrap_or(false);

        let mut stmt = self
            .conn
            .prepare(
                "SELECT record_id, bucket_tag, nonce, blob, pbee_sealed, pbee_auth_tag
                 FROM records WHERE bucket_tag = ?1",
            )
            .map_err(|e| format!("Failed preparing record query: {e}"))?;

        let rows = stmt
            .query_map(params![bucket_tag.as_slice()], parse_raw_record_row)
            .map_err(|e| format!("Failed querying records: {e}"))?;

        let mut records = Vec::new();
        let mut detached_pbee_records = Vec::new();

        for row_res in rows {
            let row = row_res.map_err(|e| format!("Row read error: {e}"))?;
            if row.pbee_sealed {
                match decrypt_row(&row, &chamber_key, token_dir.as_deref()) {
                    Ok(rec) => records.push(rec),
                    Err(_) => {
                        let preview_len = row.blob.len().min(24);
                        detached_pbee_records.push(SealedPbeeStub {
                            id: row.id,
                            chamber: chamber.to_string(),
                            ciphertext_bytes: row.blob.len(),
                            node_share_preview_hex: hex::encode(&row.blob[..preview_len]),
                            auth_tag_hex: row
                                .pbee_auth_tag
                                .map(hex::encode)
                                .unwrap_or_default(),
                        });
                    }
                }
            } else {
                records.push(decrypt_row(&row, &chamber_key, None)?);
            }
        }

        // Sort newest-first purely in RAM after decryption (SQLite never stores timestamps!).
        records.sort_by_key(|a| std::cmp::Reverse(a.updated_at));

        Ok(ListRecordsResult {
            records,
            detached_pbee_records,
            token_dir_connected,
        })
    }

    pub fn delete_record(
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
            .map_err(|e| format!("Failed deleting record: {e}"))?;

        if affected > 0
            && let Some(dir) = self.paired_token_dir()?
        {
            shred_token_share_file(&dir, record_id);
        }
        Ok(affected > 0)
    }

    /// Inspects the actual raw ciphertext bytes inside `vault.db` for a record in Proof Mode.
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
                "SELECT record_id, bucket_tag, nonce, blob, pbee_sealed, pbee_auth_tag
                 FROM records WHERE record_id = ?1 AND bucket_tag = ?2",
                params![record_id, bucket_tag.as_slice()],
                parse_raw_record_row,
            )
            .optional()
            .map_err(|e| format!("Failed reading raw record row: {e}"))?
            .ok_or_else(|| "Record not found".to_string())?;

        let token_dir = self.paired_token_dir()?;
        let token_path = token_dir
            .as_ref()
            .map(|d| token_share_path(d, &row.id));
        let token_file_present = token_path
            .as_ref()
            .map(|p| p.exists())
            .unwrap_or(false);

        let preview_len = row.blob.len().min(32);

        Ok(RawDiskProof {
            record_id: row.id,
            bucket_tag_hex: hex::encode(row.bucket_tag),
            nonce_hex: hex::encode(row.nonce),
            blob_bytes: row.blob.len(),
            blob_preview_hex: hex::encode(&row.blob[..preview_len]),
            pbee_sealed: row.pbee_sealed,
            pbee_auth_tag_hex: row.pbee_auth_tag.map(hex::encode),
            token_file_present,
            token_file_path: if row.pbee_sealed {
                token_path.map(|p| p.display().to_string())
            } else {
                None
            },
        })
    }

    /// Lists every raw encrypted row in `vault.db` (used exclusively by the Heirloom recovery verifier).
    pub(crate) fn list_all_raw_rows(&self) -> Result<Vec<RawRecordRow>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT record_id, bucket_tag, nonce, blob, pbee_sealed, pbee_auth_tag FROM records",
            )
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
    let pbee_int: i64 = row.get(4)?;
    let tag_vec: Option<Vec<u8>> = row.get(5)?;

    let bucket_tag: [u8; 32] = bucket_vec.try_into().map_err(|_| {
        rusqlite::Error::InvalidColumnType(1, "bucket_tag".into(), rusqlite::types::Type::Blob)
    })?;
    let nonce: [u8; 24] = nonce_vec.try_into().map_err(|_| {
        rusqlite::Error::InvalidColumnType(2, "nonce".into(), rusqlite::types::Type::Blob)
    })?;
    let pbee_auth_tag = match tag_vec {
        Some(v) => {
            let arr: [u8; 32] = v.try_into().map_err(|_| {
                rusqlite::Error::InvalidColumnType(
                    5,
                    "pbee_auth_tag".into(),
                    rusqlite::types::Type::Blob,
                )
            })?;
            Some(arr)
        }
        None => None,
    };

    Ok(RawRecordRow {
        id,
        bucket_tag,
        nonce,
        blob,
        pbee_sealed: pbee_int != 0,
        pbee_auth_tag,
    })
}

fn decrypt_row(
    row: &RawRecordRow,
    chamber_key: &[u8; 32],
    token_dir: Option<&Path>,
) -> Result<JournalRecord, String> {
    let aead_bytes: Vec<u8> = if row.pbee_sealed {
        let dir = token_dir.ok_or_else(|| {
            "PresenceAbsent: Paired physical token folder is not configured".to_string()
        })?;
        let auth_tag = row
            .pbee_auth_tag
            .ok_or_else(|| "Corrupt PBEE row (missing auth_tag)".to_string())?;
        let node = NodeShare {
            data_share: row.blob.clone(),
            auth_tag,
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

pub fn unix_timestamp_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
