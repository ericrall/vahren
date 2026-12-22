//! `vahren-vault` — Deep, forensically hardened local-first sanctuary engine for Vahren `v0.2`.
//!
//! Exposes a single cohesive interface [`SanctuaryVault`] consumed by both the native Tauri v2
//! desktop shell and automated cryptographic/persistence integration tests.

#![forbid(unsafe_code)]

pub mod burst_ai;
pub mod chat;
pub mod counsel;
pub mod crypto;
pub mod diagnostics;
pub mod export;
pub mod heirloom;
pub mod import;
pub mod local_ai;
pub mod local_models;
pub mod memory;
pub mod pbee_remote;
pub mod recovery_kit;
pub mod store;
pub mod transfer;
pub mod ur_qr;

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, Zeroizing};

use crate::chat::{
    CHAT_THREAD_TAG, ChatCitation, ChatInferenceTier, ChatRole, ChatThreadPayload,
    ChatThreadSummary, ChatThreadView, ChatTurnResult, decode_chat_thread_body,
    derive_thread_title_from_prompt, encode_chat_thread_body, is_chat_record, make_chat_message,
    new_chat_thread_id, summarize_chat_record, view_chat_record,
};
use crate::counsel::{
    CounselExportSummary, CounselOpenReport, CounselPqIdentity, CounselPqIdentityCard,
    CounselRecipientRole, open_counsel_pq_packet_file_to_dir, seal_counsel_handoff,
    seal_counsel_handoff_to_public_key,
};
use crate::crypto::{
    CHAMBER_DECOY_NOTES, CHAMBER_DECOY_PACKING, CHAMBER_DECOY_RECIPES, CHAMBER_FAMILY_ESTATE,
    CHAMBER_INNER_HEARTH, KdfParams, UnlockedKeys, VaultMode, open_touchid_root_wrap,
    seal_touchid_root_wrap, seal_touchid_root_wrap_with_kek,
};
use crate::memory::{
    MemoryMatch, MemoryOverview, PrivateContextWindow, build_chat_rag_context,
    build_memory_overview, build_private_context_window, extract_attachment_text_in_ram,
    find_related_memories,
};
use crate::export::{SovereignExportSummary, export_json_to_path, export_markdown_to_path};
use crate::heirloom::{
    ExportedShardSummary, HeirPackExportSummary, HeirRecoveryReport, ShardInput,
    export_heir_recovery_pack, export_heir_recovery_pack_from_inputs,
    generate_heirloom_shard_files_custom, verify_heir_recovery_from_files,
    verify_heir_recovery_from_inputs,
};
use crate::import::{
    ImportSummary, create_estate_starter_template, import_chatgpt_export, import_markdown_folder,
    import_vahren_json,
};
use crate::local_ai::{
    LocalAiConfig, LocalAiStatus, ReflectionLens, WeeklyThreadSummary,
    generate_quiet_reflection_streaming, generate_weekly_thread, probe_local_ai,
};
use crate::recovery_kit::{
    GeneratedRecoveryKit, generate_recovery_mnemonic, parse_recovery_mnemonic,
    write_printable_recovery_sheet,
};
use crate::store::{
    AiReflection, AttachmentMeta, CloudBackupKeyMode, EncryptedAttachmentPayload, EncryptedStore,
    ForensicVaultAudit, JournalRecord, ListRecordsResult, RawDiskProof, ReKeySummary, RecordDraft,
    SanctuaryPulse, SearchHit,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultStatus {
    pub db_path: String,
    pub initialized: bool,
    pub unlocked: bool,
    pub mode: Option<VaultMode>,
    pub paired_token_dir: Option<String>,
    pub presence_kind: Option<String>,
    pub token_dir_connected: bool,
    pub pbee_record_count: usize,
    pub idle_lock_minutes: u32,
    pub preferred_ai_model: Option<String>,
    pub has_recovery_kit: bool,
    pub has_passphrase: bool,
    pub high_isolation_mode: bool,
    #[serde(default)]
    pub default_pbee_split: bool,
    #[serde(default)]
    pub paired_companion_name: Option<String>,
    #[serde(default)]
    pub pairing_authenticated: bool,
    #[serde(default)]
    pub pending_pbee_upgrade_count: usize,
    pub icloud_folder_path: Option<String>,
    pub icloud_last_sync_utc: Option<String>,
    pub cloud_backup_key_mode: Option<CloudBackupKeyMode>,
    pub cloud_backup_key_id: Option<String>,
    pub cloud_backup_key_fingerprint: Option<String>,
    pub local_backup_dir: Option<String>,
    pub local_backup_last_utc: Option<String>,
    pub kdf_summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pq_transport_summary: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalAutoBackupReport {
    pub folder_path: String,
    pub latest_path: String,
    pub bytes: u64,
    pub kept_snapshots: usize,
    pub timestamp_utc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EphemeralChatTurnResult {
    pub reply: String,
    pub model: String,
    pub citations: Vec<ChatCitation>,
    pub cancelled: bool,
    pub engine: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReflectResult {
    pub persisted: bool,
    pub cancelled: bool,
    pub updated_record: Option<JournalRecord>,
    pub transient_guide: Option<AiReflection>,
}

/// Deep module orchestrating encrypted storage, volatile key lifecycle, two-location Tier-0 PBEE,
/// 24-word Emergency Recovery Sheet, 3-of-5 `GF(256)` Shamir Heirloom packets, encrypted binary
/// attachments & voice memos, streaming loopback-only local AI, and sovereign import/export.
pub struct SanctuaryVault {
    store: EncryptedStore,
    keys: Option<UnlockedKeys>,
    kdf: KdfParams,
    ai_config: LocalAiConfig,
    /// Volatile per-thread RAM leases for already-approved PBEE chat threads so streaming turns
    /// inside an open thread do not nag the paired iPhone repeatedly. Scrubbed on lock/blur.
    active_chat_leases: std::sync::Mutex<std::collections::HashMap<String, JournalRecord>>,
}

/// Snapshot of a paired remote presence endpoint read briefly under the vault mutex so callers
/// can execute network probes or Bonjour discovery strictly outside the vault lock.
#[derive(Debug, Clone)]
pub struct RemotePresenceProbeTarget {
    pub url: String,
    pub companion_name: Option<String>,
    pub auth_key: Option<[u8; 32]>,
}

impl SanctuaryVault {
    pub fn open(db_path: impl AsRef<Path>) -> Result<Self, String> {
        Self::open_with_kdf(db_path, KdfParams::production())
    }

    pub fn open_with_kdf(db_path: impl AsRef<Path>, kdf: KdfParams) -> Result<Self, String> {
        let store = EncryptedStore::open(db_path)?;
        Ok(Self {
            store,
            keys: None,
            kdf,
            ai_config: LocalAiConfig::default(),
            active_chat_leases: std::sync::Mutex::new(std::collections::HashMap::new()),
        })
    }

    /// Scrubs all volatile in-RAM PBEE chat thread leases (called on lock, blur, or thread close).
    pub fn clear_chat_leases(&self) {
        if let Ok(mut leases) = self.active_chat_leases.lock() {
            leases.clear();
        }
    }

    /// Runs a read-only forensic schema & padding audit on any `vault.db` without a passphrase.
    pub fn forensic_audit_path(db_path: impl AsRef<Path>) -> Result<ForensicVaultAudit, String> {
        let store = EncryptedStore::open_readonly(db_path)?;
        store.forensic_audit()
    }

    pub fn set_ai_config(&mut self, config: LocalAiConfig) {
        self.ai_config = config;
    }

    pub fn verify_vault_snapshot_file(path: impl AsRef<Path>) -> Result<bool, String> {
        EncryptedStore::is_valid_initialized_vault_file(path.as_ref())
    }

    pub fn db_path_hash(&self) -> String {
        hex::encode(&blake3::hash(self.store.db_path().to_string_lossy().as_bytes()).as_bytes()[..12])
    }

    pub fn status(&self) -> Result<VaultStatus, String> {
        self.status_inner(None)
    }

    /// Fast vault status that reuses the cached remote presence probe (0 ms under vault lock).
    pub fn status_cached(&self) -> Result<VaultStatus, String> {
        self.status_inner(Some(std::time::Duration::from_secs(15)))
    }

    /// Reads the paired remote companion endpoint + auth key in <0.1 ms so callers can perform
    /// network presence probes or Bonjour discovery strictly outside the vault mutex.
    pub fn peek_remote_presence_target(&self) -> Result<Option<RemotePresenceProbeTarget>, String> {
        let Some(keys) = self.keys.as_ref() else {
            return Ok(None);
        };
        if keys.mode != VaultMode::Real {
            return Ok(None);
        }
        let cfg = self.store.load_real_config(keys)?;
        let Some(url) = cfg.pbee_token_dir.clone() else {
            return Ok(None);
        };
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return Ok(None);
        }
        Ok(Some(RemotePresenceProbeTarget {
            url,
            companion_name: cfg.paired_companion_name.clone(),
            auth_key: cfg.pairing_auth_key(),
        }))
    }

    /// Persists a freshly resolved remote companion URL (e.g., after Bonjour reconnect ran
    /// outside the vault mutex) and returns cached status without blocking on extra network I/O.
    pub fn apply_reconnected_remote_url(&mut self, resolved_url: String) -> Result<VaultStatus, String> {
        let keys = self.require_real_keys()?;
        let mut cfg = self.store.load_real_config(keys)?;
        if cfg.pbee_token_dir.as_deref() != Some(resolved_url.as_str()) {
            cfg.pbee_token_dir = Some(resolved_url);
            self.store.save_real_config(keys, &cfg)?;
        }
        self.status_cached()
    }

    fn status_inner(&self, cache_max_age: Option<std::time::Duration>) -> Result<VaultStatus, String> {
        let initialized = self.store.is_initialized()?;

        let kdf_summary = if let Some(slot0) = self.store.read_header_slot(0)? {
            format!(
                "Argon2id ({} MiB, t={}, p={}) + XChaCha20-Poly1305",
                slot0.kdf.m_cost_kib / 1024,
                slot0.kdf.t_cost,
                slot0.kdf.p_cost
            )
        } else {
            format!(
                "Argon2id ({} MiB, t={}, p={}) + XChaCha20-Poly1305",
                self.kdf.m_cost_kib / 1024,
                self.kdf.t_cost,
                self.kdf.p_cost
            )
        };

        let (
            paired_token_dir,
            presence_kind,
            token_dir_connected,
            pbee_record_count,
            idle_lock_minutes,
            preferred_ai_model,
            has_recovery_kit,
            has_passphrase,
            high_isolation_mode,
            default_pbee_split,
            paired_companion_name,
            pairing_authenticated,
            pending_pbee_upgrade_count,
            icloud_folder_path,
            icloud_last_sync_utc,
            cloud_backup_key_mode,
            cloud_backup_key_id,
            cloud_backup_key_fingerprint,
            local_backup_dir,
            local_backup_last_utc,
        ) = if let Some(keys) = self.keys.as_ref()
            && keys.mode == VaultMode::Real
        {
            let cfg = self.store.load_real_config(keys)?;
            let pairing_auth = cfg.pairing_auth_key().is_some();
            let (kind, connected) = cfg
                .presence_target()
                .map(|target| {
                    let ok = match cache_max_age {
                        Some(age) => target.is_connected_cached(age),
                        None => target.is_connected(),
                    };
                    (Some(target.kind().to_string()), ok)
                })
                .unwrap_or((None, false));
            (
                cfg.pbee_token_dir,
                kind,
                connected,
                cfg.pbee_record_ids.len(),
                cfg.idle_lock_minutes,
                cfg.preferred_ai_model,
                cfg.has_recovery_kit || self.store.has_recovery_slot_configured(),
                cfg.has_passphrase,
                cfg.high_isolation_mode,
                cfg.default_pbee_split,
                cfg.paired_companion_name,
                pairing_auth,
                cfg.pending_pbee_upgrade_ids.len(),
                cfg.icloud_folder_path,
                cfg.icloud_last_sync_utc,
                cfg.cloud_backup_key_mode,
                cfg.cloud_backup_key_id,
                cfg.cloud_backup_key_fingerprint,
                cfg.local_backup_dir,
                cfg.local_backup_last_utc,
            )
        } else {
            (
                None, None, false, 0, 15, None, false, true, false, false, None, false, 0, None,
                None, None, None, None, None, None,
            )
        };

        Ok(VaultStatus {
            db_path: self.store.db_path().display().to_string(),
            initialized,
            unlocked: self.keys.is_some(),
            mode: self.keys.as_ref().map(|k| k.mode),
            paired_token_dir,
            presence_kind,
            token_dir_connected,
            pbee_record_count,
            idle_lock_minutes,
            preferred_ai_model,
            has_recovery_kit,
            has_passphrase,
            high_isolation_mode,
            default_pbee_split,
            paired_companion_name,
            pairing_authenticated,
            pending_pbee_upgrade_count,
            icloud_folder_path,
            icloud_last_sync_utc,
            cloud_backup_key_mode,
            cloud_backup_key_id,
            cloud_backup_key_fingerprint,
            local_backup_dir,
            local_backup_last_utc,
            kdf_summary,
            pq_transport_summary: crate::pbee_remote::last_negotiated_pq_transport_summary(),
        })
    }

    pub fn create_sanctuary(
        &mut self,
        real_passphrase: &str,
        decoy_passphrase: Option<&str>,
    ) -> Result<VaultStatus, String> {
        let keys = self
            .store
            .initialize_vault(real_passphrase, decoy_passphrase, self.kdf)?;
        self.keys = Some(keys);
        self.sync_ai_model_from_config();
        self.status()
    }

    /// Initializes a Touch-ID-first sanctuary with a CSPRNG 256-bit root wrapped under a
    /// pre-enrolled 32-byte Data Protection Keychain KEK (`has_passphrase = false`).
    pub fn create_sanctuary_with_touchid_kek(
        &mut self,
        kek: &[u8; 32],
    ) -> Result<VaultStatus, String> {
        let keys = self.store.initialize_vault_with_random_root(self.kdf)?;
        let vault_id = self.db_path_hash();
        let blob = seal_touchid_root_wrap_with_kek(&keys, &vault_id, kek)?;
        let wrap_path = self.touchid_wrap_path();
        crate::crypto::write_private_file(&wrap_path, &blob)?;
        self.keys = Some(keys);
        self.sync_ai_model_from_config();
        self.status()
    }

    /// Adds an optional Backup Password (seals Slot 0) on an unlocked Touch-ID-first sanctuary
    /// without rotating the vault roots or disturbing Touch ID quick-unlock.
    pub fn set_initial_passphrase(&mut self, new_passphrase: &str) -> Result<VaultStatus, String> {
        let keys = self.require_real_keys()?;
        self.store
            .set_initial_real_passphrase(keys, new_passphrase, self.kdf)?;
        self.status()
    }

    pub fn unlock(&mut self, passphrase: &str) -> Result<VaultStatus, String> {
        let keys = self.store.unlock(passphrase)?;
        self.keys = Some(keys);
        self.sync_ai_model_from_config();
        self.status()
    }

    /// Drops and zeroizes (`ZeroizeOnDrop`) all in-RAM root keys and truncates SQLite WAL.
    pub fn lock(&mut self) -> Result<VaultStatus, String> {
        self.clear_chat_leases();
        crate::pbee_remote::clear_pq_session_cache();
        self.keys = None;
        self.store.checkpoint_and_scrub();
        self.status()
    }

    /// Permanently destroys the vault at the current path by crypto-shredding all wrapped header
    /// keys, deleting `.touchid-wrap`, erasing `.db`/`-wal`/`-shm`, and resetting to uninitialized.
    pub fn destroy_vault_permanently(&mut self) -> Result<VaultStatus, String> {
        self.clear_chat_leases();
        crate::pbee_remote::clear_pq_session_cache();
        self.keys = None;
        let _ = self.delete_touchid_wrap();
        self.store.destroy_and_reopen(self.kdf)?;
        self.status()
    }

    pub fn change_passphrase(
        &mut self,
        current_passphrase: &str,
        new_passphrase: &str,
    ) -> Result<(), String> {
        self.require_real_keys()?;
        self.store
            .change_real_passphrase(current_passphrase, new_passphrase, self.kdf)?;
        self.delete_touchid_wrap()?;
        Ok(())
    }

    /// True crypto-shredding via root-key rotation ("Re-Key & Compact"): rotates `InnerHearthRoot`
    /// and `EstateRoot`, re-encrypts only surviving notes and attachments, runs `VACUUM`, and
    /// removes any stale Touch ID root wrap.
    pub fn rotate_vault_roots(&mut self, current_passphrase: &str) -> Result<ReKeySummary, String> {
        self.require_real_keys()?;
        let (new_keys, summary) = self
            .store
            .rotate_real_vault_roots(current_passphrase, self.kdf)?;
        self.keys = Some(new_keys);
        self.delete_touchid_wrap()?;
        self.sync_ai_model_from_config();
        Ok(summary)
    }

    /// Sidecar path storing the AEAD-wrapped 64-byte Real root bundle (`VHRNTID1`) for Touch ID.
    /// Only the random 32-byte KEK lives in macOS Data Protection Keychain behind `.biometryCurrentSet`.
    pub fn touchid_wrap_path(&self) -> PathBuf {
        let mut p = self.store.db_path().as_os_str().to_os_string();
        p.push(".touchid-wrap");
        PathBuf::from(p)
    }

    pub fn has_touchid_wrap(&self) -> bool {
        self.touchid_wrap_path().exists()
    }

    pub fn delete_touchid_wrap(&self) -> Result<(), String> {
        let path = self.touchid_wrap_path();
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!(
                "Failed deleting Touch ID wrap {}: {e}",
                path.display()
            )),
        }
    }

    /// Verifies `passphrase` unlocks Slot 0 (`VaultMode::Real`), wraps the 64-byte root key bundle
    /// under a freshly generated 32-byte random KEK, persists `<vault>.touchid-wrap` with `0o600`
    /// permissions, and returns ONLY the random KEK for storage in macOS Data Protection Keychain.
    pub fn prepare_touchid_kek_wrap(&self, passphrase: &str) -> Result<Zeroizing<[u8; 32]>, String> {
        let verified_keys = self.store.unlock(passphrase)?;
        if verified_keys.mode != VaultMode::Real {
            return Err("Touch ID can only be enabled for your Sanctuary passphrase.".into());
        }
        let vault_id = self.db_path_hash();
        let (kek, blob) = seal_touchid_root_wrap(&verified_keys, &vault_id)?;
        let wrap_path = self.touchid_wrap_path();
        crate::crypto::write_private_file(&wrap_path, &blob)?;
        Ok(kek)
    }

    /// Unlocks the sanctuary using verified 64-byte Real root keys unwrapped from an authenticated
    /// external Backup Key (`Vahren-Backup-Key.vahren-key`) without touching Slot 0 or Slot 2.
    /// Rejects stale or mismatched keys strictly via `load_real_config_strict`.
    pub fn unlock_with_verified_roots(
        &mut self,
        primary_root: [u8; 32],
        secondary_root: [u8; 32],
    ) -> Result<VaultStatus, String> {
        let keys = UnlockedKeys {
            primary_root,
            secondary_root,
            mode: VaultMode::Real,
        };
        self.store.load_real_config_strict(&keys).map_err(|_| {
            "Backup Key does not match this vault (the vault may have been re-keyed or replaced)."
                .to_string()
        })?;
        self.keys = Some(keys);
        self.sync_ai_model_from_config();
        self.status()
    }

    /// Bootstraps a fresh uninitialized local vault from verified 64-byte Real root keys unwrapped
    /// from an iPhone-created `Vahren-Backup-Key.vahren-key` when no Mac SQLite snapshot exists
    /// yet, then keeps the vault unlocked so folder sync can immediately replay all `.vframe` notes.
    pub fn initialize_from_verified_roots(
        &mut self,
        primary_root: [u8; 32],
        secondary_root: [u8; 32],
    ) -> Result<VaultStatus, String> {
        let keys = self
            .store
            .initialize_vault_with_imported_roots(primary_root, secondary_root, self.kdf)?;
        self.keys = Some(keys);
        self.sync_ai_model_from_config();
        self.status()
    }

    /// Seals `<vault>.touchid-wrap` directly from currently unlocked Real keys under a newly
    /// enrolled 32-byte local Touch ID KEK (enables Touch ID on Mac #2 after iCloud Keychain restore
    /// even when the vault has no Slot 0 password).
    pub fn seal_touchid_wrap_from_unlocked(&self, kek: &[u8; 32]) -> Result<(), String> {
        let keys = self.require_real_keys()?;
        let vault_id = self.db_path_hash();
        let blob = seal_touchid_root_wrap_with_kek(keys, &vault_id, kek)?;
        let wrap_path = self.touchid_wrap_path();
        crate::crypto::write_private_file(&wrap_path, &blob)
    }

    /// Unlocks the sanctuary using a 32-byte KEK released by macOS Data Protection Keychain
    /// (`.biometryCurrentSet`) without ever reading or storing the user's memorized passphrase.
    pub fn unlock_with_touchid_kek(&mut self, kek: &[u8; 32]) -> Result<VaultStatus, String> {
        let wrap_path = self.touchid_wrap_path();
        let blob = std::fs::read(&wrap_path).map_err(|_| {
            "Touch ID wrap file missing. Unlock with your password and re-enable Touch ID."
                .to_string()
        })?;
        let vault_id = self.db_path_hash();
        let keys = open_touchid_root_wrap(kek, &vault_id, &blob)?;
        // Strictly verify unwrapped roots decrypt an existing RealVaultConfig row (rejects stale wraps after Re-Key)
        self.store.load_real_config_strict(&keys).map_err(|_| {
            "Touch ID key wrap does not match this vault (it may have been re-keyed). Unlock with passphrase."
                .to_string()
        })?;
        self.keys = Some(keys);
        self.sync_ai_model_from_config();
        self.status()
    }

    /// Generates a 24-word Emergency Recovery Sheet (Slot 2) for the living owner
    /// and optionally writes a 1-page printable HTML sheet to `sheet_dest`.
    pub fn generate_recovery_kit(
        &mut self,
        sheet_dest: Option<&Path>,
    ) -> Result<GeneratedRecoveryKit, String> {
        let keys = self.require_real_keys()?;
        let (words, mut kek, fingerprint) = generate_recovery_mnemonic();
        self.store.seal_recovery_slot(keys, &kek, self.kdf)?;
        kek.zeroize();

        let saved_sheet_path = if let Some(dest) = sheet_dest {
            write_printable_recovery_sheet(
                &words,
                &fingerprint,
                &self.store.db_path().display().to_string(),
                dest,
            )?;
            Some(dest.display().to_string())
        } else {
            None
        };

        Ok(GeneratedRecoveryKit {
            words,
            fingerprint,
            saved_sheet_path,
        })
    }

    /// Recovers a locked sanctuary using the 24-word Emergency Recovery Sheet, resets Slot 0
    /// to `new_real_passphrase`, and unlocks the vault in `Real` mode.
    pub fn recover_with_mnemonic(
        &mut self,
        mnemonic_input: &str,
        new_real_passphrase: &str,
    ) -> Result<VaultStatus, String> {
        let mut kek = parse_recovery_mnemonic(mnemonic_input)?;
        let res = self
            .store
            .recover_slot0_with_recovery_kek(&kek, new_real_passphrase, self.kdf);
        kek.zeroize();
        let keys = res?;
        self.keys = Some(keys);
        self.sync_ai_model_from_config();
        self.status()
    }

    pub fn backup_encrypted_vault(&self, dest: impl AsRef<Path>) -> Result<u64, String> {
        self.require_real_keys()?;
        self.store.backup_encrypted_vault(dest.as_ref())
    }

    /// Configures an optional non-cloud local folder or external drive for rolling encrypted
    /// vault backups (`VaultMode::Real` only) and writes an immediate verified snapshot.
    pub fn set_local_backup_dir(
        &mut self,
        folder: impl AsRef<Path>,
    ) -> Result<(VaultStatus, LocalAutoBackupReport), String> {
        let keys = self.require_real_keys()?;
        let folder_path = folder.as_ref();
        if !folder_path.exists() {
            std::fs::create_dir_all(folder_path)
                .map_err(|e| format!("Could not create backup folder: {e}"))?;
        }
        if !folder_path.is_dir() {
            return Err("Selected local backup target is not a folder.".into());
        }
        let mut cfg = self.store.load_real_config(keys)?;
        cfg.local_backup_dir = Some(folder_path.display().to_string());
        self.store.save_real_config(keys, &cfg)?;
        let report = self.run_local_auto_backup()?;
        Ok((self.status()?, report))
    }

    /// Disables automatic local folder backups (keeps any existing backup files untouched).
    pub fn clear_local_backup_dir(&mut self) -> Result<VaultStatus, String> {
        let keys = self.require_real_keys()?;
        let mut cfg = self.store.load_real_config(keys)?;
        cfg.local_backup_dir = None;
        self.store.save_real_config(keys, &cfg)?;
        self.status()
    }

    /// Writes a rolling atomic encrypted `VACUUM INTO` vault snapshot to the configured local
    /// backup directory (`Vahren-Latest.vahren-vault` + up to 5 timestamped snapshots),
    /// strictly forbidden in Travel Decoy mode.
    pub fn run_local_auto_backup(&self) -> Result<LocalAutoBackupReport, String> {
        let keys = self.require_real_keys()?;
        let mut cfg = self.store.load_real_config(keys)?;
        let Some(dir_str) = cfg.local_backup_dir.clone() else {
            return Err("Local folder auto-backup is not configured.".into());
        };
        let dir = PathBuf::from(&dir_str);
        if !dir.exists() {
            return Err(format!(
                "Local backup folder is not currently connected ({}). Reconnect your drive or pick a new folder.",
                dir.display()
            ));
        }
        if !dir.is_dir() {
            return Err("Configured local backup path is not a folder.".into());
        }

        let (ts_slug, ts_utc) = format_utc_timestamps(store::unix_timestamp_secs());
        let nonce_suffix = &crate::crypto::new_record_id()[..6];
        let tmp_path = dir.join(format!(".vahren-autobackup-{nonce_suffix}.tmp"));
        let stamped_path = dir.join(format!("Vahren-AutoBackup-{ts_slug}-{nonce_suffix}.vahren-vault"));
        let latest_path = dir.join("Vahren-Latest.vahren-vault");
        let latest_tmp = dir.join(format!(".vahren-latest-{nonce_suffix}.tmp"));

        let bytes = self.store.backup_encrypted_vault(&tmp_path)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&tmp_path, std::fs::Permissions::from_mode(0o600));
        }
        std::fs::rename(&tmp_path, &stamped_path)
            .map_err(|e| format!("Could not finalize local auto-backup snapshot: {e}"))?;

        if std::fs::copy(&stamped_path, &latest_tmp).is_ok() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&latest_tmp, std::fs::Permissions::from_mode(0o600));
            }
            let _ = std::fs::rename(&latest_tmp, &latest_path);
        }

        // Prune older timestamped backups, keeping the newest 5 rolling copies.
        const MAX_ROLLING_SNAPSHOTS: usize = 5;
        let mut snapshots: Vec<PathBuf> = std::fs::read_dir(&dir)
            .ok()
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok().map(|x| x.path()))
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("Vahren-AutoBackup-") && n.ends_with(".vahren-vault"))
            })
            .collect();
        snapshots.sort();
        while snapshots.len() > MAX_ROLLING_SNAPSHOTS {
            let oldest = snapshots.remove(0);
            let _ = std::fs::remove_file(&oldest);
        }

        cfg.local_backup_last_utc = Some(ts_utc.clone());
        self.store.save_real_config(keys, &cfg)?;

        Ok(LocalAutoBackupReport {
            folder_path: dir_str,
            latest_path: latest_path.display().to_string(),
            bytes,
            kept_snapshots: snapshots.len(),
            timestamp_utc: ts_utc,
        })
    }

    pub fn configure_decoy_passphrase(
        &mut self,
        current_real_passphrase: &str,
        current_decoy_passphrase: Option<&str>,
        new_decoy_passphrase: &str,
    ) -> Result<bool, String> {
        self.require_real_keys()?;
        self.store.configure_decoy_passphrase(
            current_real_passphrase,
            current_decoy_passphrase,
            new_decoy_passphrase,
            self.kdf,
        )
    }

    pub fn set_idle_lock_minutes(&mut self, minutes: u32) -> Result<VaultStatus, String> {
        let keys = self.require_real_keys()?;
        let mut cfg = self.store.load_real_config(keys)?;
        cfg.idle_lock_minutes = minutes;
        self.store.save_real_config(keys, &cfg)?;
        self.status()
    }

    /// Toggles Assume-Spyware High-Isolation Mode inside encrypted `RealVaultConfig`.
    pub fn set_high_isolation_mode(&mut self, enabled: bool) -> Result<VaultStatus, String> {
        self.clear_chat_leases();
        let keys = self.require_real_keys()?;
        let mut cfg = self.store.load_real_config(keys)?;
        cfg.high_isolation_mode = enabled;
        if enabled && cfg.pbee_token_dir.is_some() {
            cfg.default_pbee_split = true;
        } else if !enabled {
            cfg.default_pbee_split = false;
        }
        self.store.save_real_config(keys, &cfg)?;
        self.status()
    }

    /// Completes the unified 1-scan Max Security onboarding handshake with a paired iPhone:
    /// verifies keyed-BLAKE3 `/v1/health`, persists companion identity + auth secret, and turns
    /// on both `high_isolation_mode` and `default_pbee_split` atomically.
    pub fn complete_onboarding_phone_link(
        &mut self,
        companion_id: &str,
        companion_name: &str,
        endpoint_url: &str,
        pairing_auth_key_hex: &str,
    ) -> Result<VaultStatus, String> {
        let keys = self.require_real_keys()?;
        let normalized = crate::pbee_remote::normalize_remote_presence_url(endpoint_url)?;
        let auth_key = crate::pbee_remote::parse_pairing_auth_key_hex(pairing_auth_key_hex)
            .ok_or_else(|| "Invalid 32-byte pairing authentication key".to_string())?;
        let mut verified_url = normalized.clone();
        let mut verified = false;
        for attempt in 0..14 {
            if crate::pbee_remote::probe_remote_presence_with_auth(&verified_url, Some(&auth_key)) {
                verified = true;
                break;
            }
            if attempt == 6
                && let Ok(bonjour_url) = crate::pbee_remote::resolve_companion_endpoint(
                    Some(companion_name.trim()),
                    &verified_url,
                    Some(&auth_key),
                )
            {
                verified_url = bonjour_url;
                verified = true;
                break;
            }
            if attempt < 13 {
                std::thread::sleep(std::time::Duration::from_millis(350));
            }
        }
        if !verified {
            crate::diagnostics::record(
                "pairing",
                "error",
                format!(
                    "complete_onboarding_phone_link health verify failed url={verified_url} companion={companion_name}"
                ),
            );
            return Err(format!(
                "Could not verify authenticated iPhone Mac Key at {verified_url} (GET /v1/health failed). Keep Vahren open on your iPhone on the same Wi-Fi."
            ));
        }
        crate::diagnostics::record(
            "pairing",
            "info",
            format!(
                "complete_onboarding_phone_link verified url={verified_url} companion={companion_name}"
            ),
        );
        let mut cfg = self.store.load_real_config(keys)?;
        cfg.pbee_token_dir = Some(verified_url);
        cfg.paired_companion_id = Some(companion_id.trim().to_string());
        cfg.paired_companion_name = Some(companion_name.trim().to_string());
        cfg.pairing_auth_key_hex = Some(pairing_auth_key_hex.trim().to_ascii_lowercase());
        cfg.high_isolation_mode = true;
        cfg.default_pbee_split = true;
        self.store.save_real_config(keys, &cfg)?;
        self.clear_chat_leases();
        self.status()
    }

    /// Reconnects to the paired iPhone when DHCP assigns a new Wi-Fi IP address by re-resolving
    /// its Bonjour `_vahren-pbee._tcp` service name and verifying keyed-BLAKE3 `/v1/health`.
    pub fn reconnect_paired_phone(&mut self) -> Result<VaultStatus, String> {
        let keys = self.require_real_keys()?;
        let mut cfg = self.store.load_real_config(keys)?;
        let cached_url = cfg
            .pbee_token_dir
            .clone()
            .ok_or_else(|| "No paired iPhone configured yet.".to_string())?;
        let auth_key = cfg.pairing_auth_key();
        let resolved = crate::pbee_remote::resolve_companion_endpoint(
            cfg.paired_companion_name.as_deref(),
            &cached_url,
            auth_key.as_ref(),
        )?;
        if resolved != cached_url {
            cfg.pbee_token_dir = Some(resolved);
            self.store.save_real_config(keys, &cfg)?;
        }
        self.status()
    }

    /// Upgrades all notes and saved chat threads queued in `pending_pbee_upgrade_ids` (created
    /// locally while the paired iPhone was away) to 2-of-2 split storage once iPhone reconnects.
    pub fn upgrade_pending_pbee_records(&mut self) -> Result<usize, String> {
        let keys = self.require_real_keys()?;
        let cfg = self.store.load_real_config(keys)?;
        let target = cfg
            .presence_target()
            .ok_or_else(|| "Pair an iPhone before upgrading records to 2-device split.".to_string())?;
        if !target.is_connected() {
            return Err("Paired iPhone is not connected. Open Vahren on your iPhone on the same Wi-Fi and tap Reconnect.".into());
        }
        let queued_ids: Vec<String> = cfg.pending_pbee_upgrade_ids.iter().cloned().collect();
        let mut upgraded = 0usize;
        for id in queued_ids {
            if let Some(rec) = self.store.load_single_record(keys, CHAMBER_INNER_HEARTH, &id)? {
                let saved = self.store.upsert_record(
                    keys,
                    RecordDraft {
                        chamber: CHAMBER_INNER_HEARTH,
                        existing_id: Some(&rec.id),
                        title: rec.title,
                        body: rec.body,
                        use_pbee: true,
                        reflections: rec.reflections,
                        tags: rec.tags,
                        created_at_override: Some(rec.created_at),
                        trashed_at: rec.trashed_at,
                    },
                )?;
                if is_chat_record(&saved)
                    && let Ok(mut leases) = self.active_chat_leases.lock()
                    && leases.contains_key(&saved.id)
                {
                    leases.insert(saved.id.clone(), saved);
                }
                upgraded += 1;
            } else {
                let mut cur_cfg = self.store.load_real_config(keys)?;
                cur_cfg.pending_pbee_upgrade_ids.remove(&id);
                self.store.save_real_config(keys, &cur_cfg)?;
            }
        }
        Ok(upgraded)
    }

    pub fn set_preferred_ai_model(&mut self, model: Option<String>) -> Result<VaultStatus, String> {
        let keys = self.require_real_keys()?;
        let mut cfg = self.store.load_real_config(keys)?;
        cfg.preferred_ai_model = model.clone().filter(|m| !m.trim().is_empty());
        self.store.save_real_config(keys, &cfg)?;
        self.ai_config.preferred_model = cfg.preferred_ai_model;
        self.status()
    }

    pub fn pair_token_dir(&mut self, dir: impl AsRef<Path>) -> Result<VaultStatus, String> {
        let keys = self.require_real_keys()?;
        let dir = dir.as_ref();
        if !dir.exists() || !dir.is_dir() {
            return Err(format!(
                "Selected token path is not a folder: {}",
                dir.display()
            ));
        }
        let mut cfg = self.store.load_real_config(keys)?;
        cfg.pbee_token_dir = Some(dir.display().to_string());
        self.store.save_real_config(keys, &cfg)?;
        self.status()
    }

    /// Pairs a zero-dongle remote presence endpoint (a self-hosted `vahren-node` Home Box over
    /// LAN/Tailscale/WireGuard or a local `vahren-ios` iPhone Companion) to hold `S_token` halves.
    pub fn pair_remote_presence(&mut self, endpoint_url: &str) -> Result<VaultStatus, String> {
        let keys = self.require_real_keys()?;
        let normalized = crate::pbee_remote::normalize_remote_presence_url(endpoint_url)?;
        if !crate::pbee_remote::probe_remote_presence(&normalized) {
            return Err(format!(
                "Could not reach Home Box / companion at {normalized} (GET /v1/health failed). Ensure vahren-node or your private tunnel is running."
            ));
        }
        let mut cfg = self.store.load_real_config(keys)?;
        cfg.pbee_token_dir = Some(normalized);
        self.store.save_real_config(keys, &cfg)?;
        self.status()
    }

    pub fn detach_token_dir(
        &mut self,
        convert_to_standard_first: bool,
    ) -> Result<VaultStatus, String> {
        self.clear_chat_leases();
        crate::pbee_remote::clear_pq_session_cache();
        let keys = self.require_real_keys()?;
        if convert_to_standard_first {
            self.store.convert_all_pbee_to_tier1(keys)?;
        }
        let mut cfg = self.store.load_real_config(keys)?;
        cfg.pbee_token_dir = None;
        cfg.default_pbee_split = false;
        cfg.paired_companion_id = None;
        cfg.paired_companion_name = None;
        cfg.pairing_auth_key_hex = None;
        cfg.pending_pbee_upgrade_ids.clear();
        self.store.save_real_config(keys, &cfg)?;
        self.status()
    }

    pub fn list_chamber(&self, chamber: &str) -> Result<ListRecordsResult, String> {
        let keys = self.require_unlocked_keys()?;
        validate_chamber_for_mode(keys.mode, chamber)?;
        self.store.list_records(keys, chamber)
    }

    /// UI chamber listing that respects Assume-Spyware High-Isolation Mode (never triggers bulk
    /// PBEE materialization or bulk note-body decryption into UI RAM).
    pub fn list_chamber_for_ui(&self, chamber: &str) -> Result<ListRecordsResult, String> {
        let keys = self.require_unlocked_keys()?;
        validate_chamber_for_mode(keys.mode, chamber)?;
        self.store.list_records_for_ui(keys, chamber)
    }

    /// If the cached remote companion IP/port drifted (e.g., DHCP change or iPhone bridge restart),
    /// resolves the paired companion over Bonjour once and persists the refreshed endpoint URL.
    fn try_auto_reconnect_remote_presence(&self, keys: &UnlockedKeys) -> bool {
        if keys.mode != VaultMode::Real {
            return false;
        }
        let Ok(mut cfg) = self.store.load_real_config(keys) else {
            return false;
        };
        let Some(cached_url) = cfg.pbee_token_dir.clone() else {
            return false;
        };
        if !cached_url.starts_with("http://") && !cached_url.starts_with("https://") {
            return false;
        }
        let auth_key = cfg.pairing_auth_key();
        match crate::pbee_remote::resolve_companion_endpoint(
            cfg.paired_companion_name.as_deref(),
            &cached_url,
            auth_key.as_ref(),
        ) {
            Ok(resolved) => {
                if resolved != cached_url {
                    cfg.pbee_token_dir = Some(resolved);
                    let _ = self.store.save_real_config(keys, &cfg);
                }
                true
            }
            Err(_) => false,
        }
    }

    /// Decrypts and materializes strictly ONE record on demand (triggering at most 1 PBEE second-half
    /// request if that note is split across iPhone Mac Key or Home Box). Automatically attempts a
    /// Bonjour endpoint heal if the cached iPhone IP/port is unreachable.
    pub fn open_record(&self, chamber: &str, record_id: &str) -> Result<JournalRecord, String> {
        let keys = self.require_unlocked_keys()?;
        validate_chamber_for_mode(keys.mode, chamber)?;
        match self.store.load_single_record(keys, chamber, record_id) {
            Ok(Some(rec)) => Ok(rec),
            Ok(None) => Err("Entry not found in this chamber.".to_string()),
            Err(err)
                if err.contains("Remote presence endpoint unreachable")
                    && self.try_auto_reconnect_remote_presence(keys) =>
            {
                self.store
                    .load_single_record(keys, chamber, record_id)?
                    .ok_or_else(|| "Entry not found in this chamber.".to_string())
            }
            Err(err) => Err(err),
        }
    }

    pub fn search_all_chambers(&self, query: &str) -> Result<Vec<SearchHit>, String> {
        let keys = self.require_unlocked_keys()?;
        self.store.search_all_chambers(keys, query)
    }

    pub fn sanctuary_pulse(&self) -> Result<SanctuaryPulse, String> {
        let keys = self.require_real_keys()?;
        self.store.compute_sanctuary_pulse(keys)
    }

    pub fn save_entry(
        &self,
        chamber: &str,
        existing_id: Option<&str>,
        title: String,
        body: String,
        use_pbee: bool,
    ) -> Result<JournalRecord, String> {
        self.save_entry_full(chamber, existing_id, title, body, use_pbee, None, None)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn save_entry_full(
        &self,
        chamber: &str,
        existing_id: Option<&str>,
        title: String,
        body: String,
        use_pbee: bool,
        tags_override: Option<Vec<String>>,
        created_at_override: Option<u64>,
    ) -> Result<JournalRecord, String> {
        let keys = self.require_unlocked_keys()?;
        validate_chamber_for_mode(keys.mode, chamber)?;

        let skip_existing_pbee_fetch = if let Some(id) = existing_id
            && keys.mode == VaultMode::Real
            && created_at_override.is_some()
            && tags_override.is_some()
        {
            let cfg = self.store.load_real_config(keys)?;
            cfg.high_isolation_mode && cfg.pbee_record_ids.contains(id)
        } else {
            false
        };

        let existing = if skip_existing_pbee_fetch {
            None
        } else {
            existing_id
                .and_then(|id| self.store.load_single_record(keys, chamber, id).ok().flatten())
        };
        let reflections = existing
            .as_ref()
            .map(|r| r.reflections.clone())
            .unwrap_or_default();
        let tags = tags_override
            .or_else(|| existing.as_ref().map(|r| r.tags.clone()))
            .unwrap_or_default();
        let trashed_at = existing.as_ref().and_then(|r| r.trashed_at);

        let save_once = |title: &str, body: &str, reflections: &[AiReflection], tags: &[String]| {
            self.store.upsert_record(
                keys,
                RecordDraft {
                    chamber,
                    existing_id,
                    title: title.to_string(),
                    body: body.to_string(),
                    use_pbee,
                    reflections: reflections.to_vec(),
                    tags: tags.to_vec(),
                    created_at_override,
                    trashed_at,
                },
            )
        };

        let first_attempt = save_once(&title, &body, &reflections, &tags);
        let final_attempt = match first_attempt {
            Ok(rec) => Ok(rec),
            Err(err)
                if use_pbee
                    && (err.contains("Failed connecting to")
                        || err.contains("Failed resolving")
                        || err.contains("Failed writing presence request"))
                    && self.try_auto_reconnect_remote_presence(keys) =>
            {
                save_once(&title, &body, &reflections, &tags)
            }
            Err(err) => Err(err),
        };

        let saved = match final_attempt {
            Ok(rec) => rec,
            Err(err) => {
                if use_pbee
                    && keys.mode == VaultMode::Real
                    && let Ok(cfg) = self.store.load_real_config(keys)
                    && cfg.default_pbee_split
                    && cfg.pbee_token_dir.is_some()
                {
                    return Err(format!(
                        "IPHONE_OFFLINE_CHOICE: Your paired iPhone is not reachable right now ({err}). Reconnect your iPhone to split 2-of-2, or save locally on Mac and upgrade later."
                    ));
                }
                return Err(err);
            }
        };
        if keys.mode == VaultMode::Real
            && chamber == CHAMBER_INNER_HEARTH
            && !saved.pbee_sealed
            && let Ok(cfg) = self.store.load_real_config(keys)
            && cfg.default_pbee_split
            && cfg.pbee_token_dir.is_some()
        {
            let _ = self.queue_pending_pbee_upgrade(keys, &saved.id);
        }
        Ok(saved)
    }

    pub fn trash_entry(&self, chamber: &str, record_id: &str) -> Result<JournalRecord, String> {
        let keys = self.require_unlocked_keys()?;
        validate_chamber_for_mode(keys.mode, chamber)?;
        self.store.trash_record(keys, chamber, record_id)
    }

    pub fn restore_entry(&self, chamber: &str, record_id: &str) -> Result<JournalRecord, String> {
        let keys = self.require_unlocked_keys()?;
        validate_chamber_for_mode(keys.mode, chamber)?;
        self.store.restore_record(keys, chamber, record_id)
    }

    pub fn permanently_shred_entry(&self, chamber: &str, record_id: &str) -> Result<bool, String> {
        let keys = self.require_unlocked_keys()?;
        validate_chamber_for_mode(keys.mode, chamber)?;
        self.store
            .permanently_shred_record(keys, chamber, record_id)
    }

    pub fn delete_reflection(
        &self,
        chamber: &str,
        record_id: &str,
        index: usize,
    ) -> Result<JournalRecord, String> {
        let keys = self.require_unlocked_keys()?;
        validate_chamber_for_mode(keys.mode, chamber)?;
        self.store.delete_reflection(keys, chamber, record_id, index)
    }

    // Attachments & In-RAM Encrypted Voice Memos
    pub fn add_attachment(
        &self,
        chamber: &str,
        record_id: &str,
        file_path: impl AsRef<Path>,
    ) -> Result<AttachmentMeta, String> {
        let keys = self.require_unlocked_keys()?;
        validate_chamber_for_mode(keys.mode, chamber)?;
        self.store
            .add_attachment_from_path(keys, chamber, record_id, file_path.as_ref())
    }

    pub fn add_attachment_bytes(
        &self,
        chamber: &str,
        record_id: &str,
        filename: String,
        mime_type: String,
        data: Vec<u8>,
    ) -> Result<AttachmentMeta, String> {
        let keys = self.require_unlocked_keys()?;
        validate_chamber_for_mode(keys.mode, chamber)?;
        self.store
            .add_attachment_bytes(keys, chamber, record_id, filename, mime_type, data)
    }

    pub fn list_attachments(
        &self,
        chamber: &str,
        record_id: &str,
    ) -> Result<Vec<AttachmentMeta>, String> {
        let keys = self.require_unlocked_keys()?;
        validate_chamber_for_mode(keys.mode, chamber)?;
        self.store.list_attachments(keys, chamber, record_id)
    }

    pub fn read_attachment_bytes(
        &self,
        chamber: &str,
        attachment_id: &str,
    ) -> Result<(AttachmentMeta, Vec<u8>), String> {
        let keys = self.require_unlocked_keys()?;
        validate_chamber_for_mode(keys.mode, chamber)?;
        self.store
            .read_attachment_bytes(keys, chamber, attachment_id)
    }

    pub fn export_attachment(
        &self,
        chamber: &str,
        attachment_id: &str,
        dest: impl AsRef<Path>,
    ) -> Result<AttachmentMeta, String> {
        let keys = self.require_unlocked_keys()?;
        validate_chamber_for_mode(keys.mode, chamber)?;
        self.store
            .export_attachment_to_path(keys, chamber, attachment_id, dest.as_ref())
    }

    pub fn delete_attachment(&self, chamber: &str, attachment_id: &str) -> Result<bool, String> {
        let keys = self.require_unlocked_keys()?;
        validate_chamber_for_mode(keys.mode, chamber)?;
        self.store.delete_attachment(keys, chamber, attachment_id)
    }

    pub fn inspect_disk_proof(&self, chamber: &str, record_id: &str) -> Result<RawDiskProof, String> {
        let keys = self.require_unlocked_keys()?;
        validate_chamber_for_mode(keys.mode, chamber)?;
        self.store.inspect_raw_disk_proof(keys, chamber, record_id)
    }

    pub fn probe_local_ai(&self) -> LocalAiStatus {
        probe_local_ai(&self.ai_config)
    }

    pub fn local_ai_config(&self) -> LocalAiConfig {
        self.ai_config.clone()
    }

    pub fn reflect_on_entry(
        &self,
        chamber: &str,
        record_id: &str,
    ) -> Result<ReflectResult, String> {
        let never = AtomicBool::new(false);
        self.reflect_on_entry_streaming(chamber, record_id, ReflectionLens::QuietMirror, &never, |_| {})
    }

    /// Streams a reflection token-by-token strictly over `127.0.0.1` loopback with cancel support.
    pub fn reflect_on_entry_streaming(
        &self,
        chamber: &str,
        record_id: &str,
        lens: ReflectionLens,
        cancel: &AtomicBool,
        on_token: impl FnMut(&str),
    ) -> Result<ReflectResult, String> {
        let keys = self.require_unlocked_keys()?;
        validate_chamber_for_mode(keys.mode, chamber)?;
        let mut rec = self
            .store
            .load_single_record(keys, chamber, record_id)?
            .ok_or_else(|| "Entry not found or USB Safety Key disconnected".to_string())?;

        let generated =
            generate_quiet_reflection_streaming(&rec.title, &rec.body, lens, &self.ai_config, cancel, on_token)?;
        if generated.is_real_llm && !generated.reflection.response.is_empty() {
            rec.reflections.push(generated.reflection);
            let updated = self.store.upsert_record(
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
            )?;
            Ok(ReflectResult {
                persisted: true,
                cancelled: generated.cancelled,
                updated_record: Some(updated),
                transient_guide: None,
            })
        } else {
            Ok(ReflectResult {
                persisted: false,
                cancelled: generated.cancelled,
                updated_record: None,
                transient_guide: if generated.cancelled {
                    None
                } else {
                    Some(generated.reflection)
                },
            })
        }
    }

    /// Generates a Sunday **Weekly Thread** synthesis over recent active `Inner Hearth` entries.
    pub fn generate_weekly_thread_streaming(
        &self,
        cancel: &AtomicBool,
        on_token: impl FnMut(&str),
    ) -> Result<WeeklyThreadSummary, String> {
        let keys = self.require_real_keys()?;
        if self.store.load_real_config(keys)?.high_isolation_mode {
            return Err(
                "Weekly Reflection bulk synthesis is paused in Assume-Spyware Mode so all notes are never decrypted into RAM together. Turn it off in Settings to run bulk synthesis."
                    .into(),
            );
        }
        let listed = self.store.list_records(keys, CHAMBER_INNER_HEARTH)?;
        generate_weekly_thread(&listed.records, &self.ai_config, cancel, on_token)
    }

    /// Computes an in-RAM private longitudinal memory overview over `My Journal` (zero disk index).
    pub fn memory_overview(&self) -> Result<MemoryOverview, String> {
        let keys = self.require_real_keys()?;
        if self.store.load_real_config(keys)?.high_isolation_mode {
            return Err(
                "Bulk in-RAM memory indexing is paused while Assume-Spyware Mode is active (turn it off in Settings to index all notes)."
                    .into(),
            );
        }
        let listed = self.store.list_records(keys, CHAMBER_INNER_HEARTH)?;
        Ok(build_memory_overview(&listed.records))
    }

    /// Finds semantically related past entries strictly in volatile RAM.
    pub fn related_memories(
        &self,
        target_record_id: Option<&str>,
        query_text: &str,
        query_tags: &[String],
        max_results: usize,
    ) -> Result<Vec<MemoryMatch>, String> {
        let keys = self.require_real_keys()?;
        if self.store.load_real_config(keys)?.high_isolation_mode {
            return Err(
                "Bulk in-RAM related memory search is paused while Assume-Spyware Mode is active."
                    .into(),
            );
        }
        let listed = self.store.list_records(keys, CHAMBER_INNER_HEARTH)?;
        Ok(find_related_memories(
            &listed.records,
            target_record_id,
            query_text,
            query_tags,
            max_results,
        ))
    }

    /// Builds a bounded local-AI context window over past related journal entries.
    pub fn private_context_window(
        &self,
        target_record_id: Option<&str>,
        query_text: &str,
        query_tags: &[String],
    ) -> Result<PrivateContextWindow, String> {
        let keys = self.require_real_keys()?;
        if self.store.load_real_config(keys)?.high_isolation_mode {
            return Err(
                "Bulk in-RAM context window is paused while Assume-Spyware Mode is active."
                    .into(),
            );
        }
        let listed = self.store.list_records(keys, CHAMBER_INNER_HEARTH)?;
        Ok(build_private_context_window(
            &listed.records,
            target_record_id,
            query_text,
            query_tags,
            4,
            1200,
        ))
    }

    // -------------------------------------------------------------------------
    // First-Class Multi-Turn Encrypted Private AI Chat (`VHRNCHAT1`)
    // -------------------------------------------------------------------------

    /// Lists all active and trashed encrypted chat threads inside `Inner Hearth`.
    /// Honors Assume-Spyware Mode (`high_isolation_mode`) by omitting message previews from lists
    /// and never triggering bulk PBEE second-half fetches from iPhone during sidebar listing.
    pub fn list_chat_threads(&self) -> Result<(Vec<ChatThreadSummary>, Vec<ChatThreadSummary>), String> {
        let keys = self.require_real_keys()?;
        let high_iso = self.store.load_real_config(keys)?.high_isolation_mode;
        let listed = if high_iso {
            self.store.list_records_for_ui(keys, CHAMBER_INNER_HEARTH)?
        } else {
            self.store.list_records(keys, CHAMBER_INNER_HEARTH)?
        };
        let mut active: Vec<ChatThreadSummary> = listed
            .records
            .iter()
            .filter(|r| is_chat_record(r))
            .map(|r| summarize_chat_record(r, high_iso))
            .collect();
        for stub in &listed.detached_pbee_records {
            if stub.id.starts_with(crate::chat::CHAT_RECORD_ID_PREFIX) {
                active.push(ChatThreadSummary {
                    id: stub.id.clone(),
                    title: "Protected Chat".to_string(),
                    created_at: 0,
                    updated_at: 0,
                    message_count: 0,
                    preview: String::new(),
                    last_model: None,
                    last_tier: None,
                    use_vault_memory: false,
                    pinned_count: 0,
                    tags: Vec::new(),
                    trashed_at: None,
                    pbee_sealed: true,
                });
            }
        }
        let trashed: Vec<ChatThreadSummary> = listed
            .trashed_records
            .iter()
            .filter(|r| is_chat_record(r))
            .map(|r| summarize_chat_record(r, high_iso))
            .collect();
        Ok((active, trashed))
    }

    fn load_chat_record_with_lease(&self, keys: &UnlockedKeys, thread_id: &str) -> Result<JournalRecord, String> {
        if let Ok(leases) = self.active_chat_leases.lock()
            && let Some(cached) = leases.get(thread_id)
        {
            return Ok(cached.clone());
        }
        let rec = match self
            .store
            .load_single_record(keys, CHAMBER_INNER_HEARTH, thread_id)
        {
            Ok(Some(r)) => r,
            Ok(None) => return Err("Chat thread not found.".to_string()),
            Err(err)
                if err.contains("Remote presence endpoint unreachable")
                    && self.try_auto_reconnect_remote_presence(keys) =>
            {
                self.store
                    .load_single_record(keys, CHAMBER_INNER_HEARTH, thread_id)?
                    .ok_or_else(|| "Chat thread not found.".to_string())?
            }
            Err(err) => return Err(err),
        };
        if rec.pbee_sealed
            && let Ok(mut leases) = self.active_chat_leases.lock()
        {
            leases.clear(); // At most 1 PBEE chat thread leased in volatile RAM at a time
            leases.insert(rec.id.clone(), rec.clone());
        }
        Ok(rec)
    }

    fn resolve_chat_pbee_mode(
        &self,
        keys: &UnlockedKeys,
        existing_pbee: bool,
        allow_local_fallback: bool,
    ) -> Result<(bool, bool), String> {
        let cfg = self.store.load_real_config(keys)?;
        let want_pbee = existing_pbee || (cfg.default_pbee_split && cfg.pbee_token_dir.is_some());
        if !want_pbee {
            return Ok((false, false));
        }
        // Fast path: reuse cached connectivity so Mac-alone chats never stall 2+ seconds on
        // an unreachable paired iPhone before saving locally and queuing for 2-of-2 upgrade.
        let cached_connected = cfg
            .presence_target()
            .map(|t| t.is_connected_cached(std::time::Duration::from_secs(15)))
            .unwrap_or(false);
        if cached_connected {
            return Ok((true, false));
        }
        if allow_local_fallback && !existing_pbee {
            return Ok((false, true));
        }
        let connected = cfg
            .presence_target()
            .map(|t| t.is_connected())
            .unwrap_or(false);
        if connected || self.try_auto_reconnect_remote_presence(keys) {
            Ok((true, false))
        } else {
            Err("IPHONE_OFFLINE_CHOICE: Your paired iPhone is not connected right now. Open Vahren on your iPhone on the same Wi-Fi to split 2-of-2, or choose to save locally on Mac and upgrade later.".into())
        }
    }

    fn queue_pending_pbee_upgrade(&self, keys: &UnlockedKeys, record_id: &str) -> Result<(), String> {
        let mut cfg = self.store.load_real_config(keys)?;
        if cfg.pending_pbee_upgrade_ids.insert(record_id.to_string()) {
            self.store.save_real_config(keys, &cfg)?;
        }
        Ok(())
    }

    /// Loads and decrypts a single encrypted `VHRNCHAT1` conversation thread.
    /// For PBEE-split chat threads, materializes once from the paired iPhone and caches a volatile
    /// in-RAM thread lease until the user switches threads, blurs in High-Isolation mode, or locks.
    pub fn open_chat_thread(&self, thread_id: &str) -> Result<ChatThreadView, String> {
        let keys = self.require_real_keys()?;
        let rec = self.load_chat_record_with_lease(keys, thread_id)?;
        Ok(view_chat_record(&rec))
    }

    /// Creates a new empty encrypted `VHRNCHAT1` chat thread.
    pub fn create_chat_thread(
        &self,
        title: Option<String>,
        model_hint: Option<String>,
        use_vault_memory: bool,
    ) -> Result<ChatThreadView, String> {
        self.create_chat_thread_with_fallback(title, model_hint, use_vault_memory, true)
    }

    pub fn create_chat_thread_with_fallback(
        &self,
        title: Option<String>,
        model_hint: Option<String>,
        use_vault_memory: bool,
        allow_local_fallback: bool,
    ) -> Result<ChatThreadView, String> {
        let keys = self.require_real_keys()?;
        let (use_pbee, queue_upgrade) =
            self.resolve_chat_pbee_mode(keys, false, allow_local_fallback)?;
        let thread_id = new_chat_thread_id();
        let clean_title = title
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "New Private Chat".to_string());
        let payload = ChatThreadPayload {
            format: "VHRNCHAT1".into(),
            model_hint,
            use_vault_memory,
            pinned_record_ids: Vec::new(),
            source_external_id: None,
            messages: Vec::new(),
        };
        let body = encode_chat_thread_body(&payload)?;
        let (rec, actually_queued) = match self.store.upsert_record(
            keys,
            RecordDraft {
                chamber: CHAMBER_INNER_HEARTH,
                existing_id: Some(&thread_id),
                title: clean_title.clone(),
                body: body.clone(),
                use_pbee,
                reflections: Vec::new(),
                tags: vec![CHAT_THREAD_TAG.into()],
                created_at_override: None,
                trashed_at: None,
            },
        ) {
            Ok(rec) => (rec, queue_upgrade),
            Err(_) if use_pbee && allow_local_fallback => {
                let fallback_rec = self.store.upsert_record(
                    keys,
                    RecordDraft {
                        chamber: CHAMBER_INNER_HEARTH,
                        existing_id: Some(&thread_id),
                        title: clean_title,
                        body,
                        use_pbee: false,
                        reflections: Vec::new(),
                        tags: vec![CHAT_THREAD_TAG.into()],
                        created_at_override: None,
                        trashed_at: None,
                    },
                )?;
                (fallback_rec, true)
            }
            Err(e) => return Err(e),
        };
        if actually_queued {
            self.queue_pending_pbee_upgrade(keys, &rec.id)?;
        }
        if rec.pbee_sealed
            && let Ok(mut leases) = self.active_chat_leases.lock()
        {
            leases.clear();
            leases.insert(rec.id.clone(), rec.clone());
        }
        Ok(view_chat_record(&rec))
    }

    /// Updates a chat thread's title, Vault Memory toggle, or pinned Vault Note IDs.
    pub fn update_chat_thread_settings(
        &self,
        thread_id: &str,
        title: Option<String>,
        use_vault_memory: Option<bool>,
        pinned_record_ids: Option<Vec<String>>,
        model_hint: Option<String>,
    ) -> Result<ChatThreadView, String> {
        let keys = self.require_real_keys()?;
        let rec = self.load_chat_record_with_lease(keys, thread_id)?;
        let mut payload = decode_chat_thread_body(&rec.body).unwrap_or_default();
        if let Some(v) = use_vault_memory {
            payload.use_vault_memory = v;
        }
        if let Some(pins) = pinned_record_ids {
            payload.pinned_record_ids = pins;
        }
        if let Some(mh) = model_hint {
            let trimmed = mh.trim().to_string();
            payload.model_hint = if trimmed.is_empty() { None } else { Some(trimmed) };
        }
        let next_title = title
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or(rec.title);
        let body = encode_chat_thread_body(&payload)?;
        let saved = self.store.upsert_record(
            keys,
            RecordDraft {
                chamber: CHAMBER_INNER_HEARTH,
                existing_id: Some(&rec.id),
                title: next_title,
                body,
                use_pbee: rec.pbee_sealed,
                reflections: rec.reflections,
                tags: if rec.tags.iter().any(|t| t == CHAT_THREAD_TAG) {
                    rec.tags
                } else {
                    let mut t = rec.tags;
                    t.push(CHAT_THREAD_TAG.into());
                    t
                },
                created_at_override: Some(rec.created_at),
                trashed_at: rec.trashed_at,
            },
        )?;
        if saved.pbee_sealed
            && let Ok(mut leases) = self.active_chat_leases.lock()
        {
            leases.insert(saved.id.clone(), saved.clone());
        }
        Ok(view_chat_record(&saved))
    }

    /// Moves a chat thread to Trash (or permanently shreds it when `permanent == true`).
    pub fn delete_chat_thread(&self, thread_id: &str, permanent: bool) -> Result<(), String> {
        let keys = self.require_real_keys()?;
        if let Ok(mut leases) = self.active_chat_leases.lock() {
            leases.remove(thread_id);
        }
        if permanent {
            let _ = self
                .store
                .permanently_shred_record(keys, CHAMBER_INNER_HEARTH, thread_id)?;
        } else {
            let _ = self
                .store
                .trash_record(keys, CHAMBER_INNER_HEARTH, thread_id)?;
        }
        Ok(())
    }

    /// Prepares the multi-turn system prompt, history turns, and volatile-RAM Vault & PDF RAG
    /// citations for a chat turn, persisting the user's message immediately before inference runs.
    pub fn prepare_chat_turn(
        &self,
        thread_id: &str,
        user_prompt: &str,
        use_vault_memory: bool,
        pinned_record_ids: &[String],
    ) -> Result<(ChatThreadView, String, Vec<crate::local_ai::ChatTurn>, Vec<ChatCitation>), String> {
        self.prepare_chat_turn_with_fallback(
            thread_id,
            user_prompt,
            use_vault_memory,
            pinned_record_ids,
            true,
        )
    }

    pub fn prepare_chat_turn_with_fallback(
        &self,
        thread_id: &str,
        user_prompt: &str,
        use_vault_memory: bool,
        pinned_record_ids: &[String],
        allow_local_fallback: bool,
    ) -> Result<(ChatThreadView, String, Vec<crate::local_ai::ChatTurn>, Vec<ChatCitation>), String> {
        let keys = self.require_real_keys()?;
        let trimmed_prompt = user_prompt.trim();
        if trimmed_prompt.is_empty() {
            return Err("Enter a message before sending.".into());
        }
        let rec = self.load_chat_record_with_lease(keys, thread_id)?;
        let (use_pbee, queue_upgrade) =
            self.resolve_chat_pbee_mode(keys, rec.pbee_sealed, allow_local_fallback)?;
        let mut payload = decode_chat_thread_body(&rec.body).unwrap_or_default();
        payload.use_vault_memory = use_vault_memory;
        payload.pinned_record_ids = pinned_record_ids.to_vec();

        let should_retitle = payload.messages.is_empty()
            && (rec.title == "New Private Chat" || rec.title == "Private Chat" || rec.title.trim().is_empty());
        let next_title = if should_retitle {
            derive_thread_title_from_prompt(trimmed_prompt)
        } else {
            rec.title.clone()
        };

        let user_msg = make_chat_message(
            ChatRole::User,
            trimmed_prompt.to_string(),
            None,
            None,
            Vec::new(),
        );
        payload.messages.push(user_msg);

        let body = encode_chat_thread_body(&payload)?;
        let next_tags = if rec.tags.iter().any(|t| t == CHAT_THREAD_TAG) {
            rec.tags.clone()
        } else {
            let mut t = rec.tags.clone();
            t.push(CHAT_THREAD_TAG.into());
            t
        };
        let (saved, actually_queued) = match self.store.upsert_record(
            keys,
            RecordDraft {
                chamber: CHAMBER_INNER_HEARTH,
                existing_id: Some(&rec.id),
                title: next_title.clone(),
                body: body.clone(),
                use_pbee,
                reflections: rec.reflections.clone(),
                tags: next_tags.clone(),
                created_at_override: Some(rec.created_at),
                trashed_at: None,
            },
        ) {
            Ok(saved) => (saved, queue_upgrade),
            Err(_) if use_pbee && allow_local_fallback && !rec.pbee_sealed => {
                let fallback = self.store.upsert_record(
                    keys,
                    RecordDraft {
                        chamber: CHAMBER_INNER_HEARTH,
                        existing_id: Some(&rec.id),
                        title: next_title,
                        body,
                        use_pbee: false,
                        reflections: rec.reflections,
                        tags: next_tags,
                        created_at_override: Some(rec.created_at),
                        trashed_at: None,
                    },
                )?;
                (fallback, true)
            }
            Err(e) => return Err(e),
        };
        if actually_queued {
            self.queue_pending_pbee_upgrade(keys, &saved.id)?;
        }
        if saved.pbee_sealed
            && let Ok(mut leases) = self.active_chat_leases.lock()
        {
            leases.insert(saved.id.clone(), saved.clone());
        }

        // Build strictly in-RAM Vault & PDF RAG context (zero disk indexes or temp files)
        let cfg = self.store.load_real_config(keys)?;
        let mut rag_block = String::new();
        let mut citations: Vec<ChatCitation> = Vec::new();
        if use_vault_memory || !pinned_record_ids.is_empty() {
            let rag_records =
                self.load_rag_candidate_records(keys, cfg.high_isolation_mode, pinned_record_ids)?;
            let mut pinned_att_texts: Vec<(String, String, String)> = Vec::new();
            for pid in pinned_record_ids {
                if let Ok(atts) = self.store.list_attachments(keys, CHAMBER_INNER_HEARTH, pid) {
                    for meta in atts.into_iter().take(4) {
                        if let Ok((m, bytes)) =
                            self.store.read_attachment_bytes(keys, CHAMBER_INNER_HEARTH, &meta.id)
                            && let Ok(text) =
                                extract_attachment_text_in_ram(&m.filename, &m.mime_type, &bytes)
                        {
                            pinned_att_texts.push((pid.clone(), m.filename, text));
                        }
                    }
                }
            }
            let (block, cites) = build_chat_rag_context(
                &rag_records,
                pinned_record_ids,
                &pinned_att_texts,
                trimmed_prompt,
                use_vault_memory,
                cfg.high_isolation_mode,
                9_000,
            );
            rag_block = block;
            citations = cites;
        }

        let mut system_prompt = String::from(
            "You are Vahren Private AI, running privately for the user with zero cloud logging or training. Be clear, direct, accurate, and grounded. Do not invent facts or claim legal/medical privilege. When private vault excerpts are provided below, ground your answer in them and cite their titles naturally.",
        );
        if !rag_block.is_empty() {
            system_prompt.push_str("\n\n--- PRIVATE VAULT CONTEXT (LOCAL RAM ONLY) ---\n");
            system_prompt.push_str(&rag_block);
        }

        // Keep up to the most recent 24 turns to fit cleanly within 16K-32K context windows
        let start = payload.messages.len().saturating_sub(24);
        let turns: Vec<crate::local_ai::ChatTurn> = payload.messages[start..]
            .iter()
            .map(|m| crate::local_ai::ChatTurn {
                role: match m.role {
                    ChatRole::User => "user".into(),
                    ChatRole::Assistant => "assistant".into(),
                    ChatRole::System => "system".into(),
                },
                content: m.content.clone(),
            })
            .collect();

        Ok((view_chat_record(&saved), system_prompt, turns, citations))
    }

    fn load_rag_candidate_records(
        &self,
        keys: &UnlockedKeys,
        high_isolation_mode: bool,
        pinned_record_ids: &[String],
    ) -> Result<Vec<JournalRecord>, String> {
        if !high_isolation_mode {
            return Ok(self.store.list_records(keys, CHAMBER_INNER_HEARTH)?.records);
        }
        let mut out = Vec::new();
        for pid in pinned_record_ids {
            if let Ok(Some(rec)) = self.store.load_single_record(keys, CHAMBER_INNER_HEARTH, pid) {
                out.push(rec);
            }
        }
        Ok(out)
    }

    /// Prepares a strictly volatile, RAM-only Ephemeral (Ghost) chat turn.
    /// Guarantees ZERO SQLite writes, ZERO `VHRNCHAT1` records, and ZERO iCloud/sync emissions,
    /// while optionally grounding the answer in volatile-RAM Vault notes or pinned PDFs.
    pub fn prepare_ephemeral_chat_turn(
        &self,
        volatile_history: &[crate::local_ai::ChatTurn],
        user_prompt: &str,
        use_vault_memory: bool,
        pinned_record_ids: &[String],
    ) -> Result<(String, Vec<crate::local_ai::ChatTurn>, Vec<ChatCitation>), String> {
        let keys = self.require_real_keys()?;
        let trimmed_prompt = user_prompt.trim();
        if trimmed_prompt.is_empty() {
            return Err("Enter a message before sending.".into());
        }

        // Read-only volatile-RAM Vault & PDF RAG context (zero disk index, zero DB write)
        let cfg = self.store.load_real_config(keys)?;
        let mut rag_block = String::new();
        let mut citations: Vec<ChatCitation> = Vec::new();
        if use_vault_memory || !pinned_record_ids.is_empty() {
            let rag_records =
                self.load_rag_candidate_records(keys, cfg.high_isolation_mode, pinned_record_ids)?;
            let mut pinned_att_texts: Vec<(String, String, String)> = Vec::new();
            for pid in pinned_record_ids {
                if let Ok(atts) = self.store.list_attachments(keys, CHAMBER_INNER_HEARTH, pid) {
                    for meta in atts.into_iter().take(4) {
                        if let Ok((m, bytes)) =
                            self.store.read_attachment_bytes(keys, CHAMBER_INNER_HEARTH, &meta.id)
                            && let Ok(text) =
                                extract_attachment_text_in_ram(&m.filename, &m.mime_type, &bytes)
                        {
                            pinned_att_texts.push((pid.clone(), m.filename, text));
                        }
                    }
                }
            }
            let (block, cites) = build_chat_rag_context(
                &rag_records,
                pinned_record_ids,
                &pinned_att_texts,
                trimmed_prompt,
                use_vault_memory,
                cfg.high_isolation_mode,
                9_000,
            );
            rag_block = block;
            citations = cites;
        }

        let mut system_prompt = String::from(
            "You are Vahren Ephemeral Private AI, running strictly in volatile memory with zero disk storage, zero cloud logging, and zero training. Be clear, direct, accurate, and grounded. Do not invent facts or claim legal/medical privilege. When private vault excerpts are provided below, ground your answer in them and cite their titles naturally.",
        );
        if !rag_block.is_empty() {
            system_prompt.push_str("\n\n--- PRIVATE VAULT CONTEXT (LOCAL RAM ONLY) ---\n");
            system_prompt.push_str(&rag_block);
        }

        // Keep up to the most recent 23 prior turns plus this new user turn
        let start = volatile_history.len().saturating_sub(23);
        let mut turns: Vec<crate::local_ai::ChatTurn> = volatile_history[start..]
            .iter()
            .filter(|t| matches!(t.role.as_str(), "user" | "assistant"))
            .cloned()
            .collect();
        turns.push(crate::local_ai::ChatTurn {
            role: "user".into(),
            content: trimmed_prompt.to_string(),
        });

        Ok((system_prompt, turns, citations))
    }

    /// Commits a completed assistant reply into the encrypted `VHRNCHAT1` chat thread.
    #[allow(clippy::too_many_arguments)]
    pub fn commit_assistant_reply(
        &self,
        thread_id: &str,
        reply_text: String,
        model: String,
        tier: ChatInferenceTier,
        citations: Vec<ChatCitation>,
        cancelled: bool,
        engine: String,
    ) -> Result<ChatTurnResult, String> {
        let keys = self.require_real_keys()?;
        let rec = self.load_chat_record_with_lease(keys, thread_id)?;
        let (use_pbee, queue_upgrade) =
            self.resolve_chat_pbee_mode(keys, rec.pbee_sealed, true)?;
        let mut payload = decode_chat_thread_body(&rec.body).unwrap_or_default();
        let assistant_msg = make_chat_message(
            ChatRole::Assistant,
            reply_text,
            Some(model),
            Some(tier),
            citations,
        );
        payload.messages.push(assistant_msg.clone());
        let body = encode_chat_thread_body(&payload)?;
        let saved = self.store.upsert_record(
            keys,
            RecordDraft {
                chamber: CHAMBER_INNER_HEARTH,
                existing_id: Some(&rec.id),
                title: rec.title,
                body,
                use_pbee,
                reflections: rec.reflections,
                tags: rec.tags,
                created_at_override: Some(rec.created_at),
                trashed_at: None,
            },
        )?;
        if queue_upgrade {
            self.queue_pending_pbee_upgrade(keys, &saved.id)?;
        }
        if saved.pbee_sealed
            && let Ok(mut leases) = self.active_chat_leases.lock()
        {
            leases.insert(saved.id.clone(), saved.clone());
        }
        Ok(ChatTurnResult {
            thread: view_chat_record(&saved),
            assistant_message: assistant_msg,
            cancelled,
            engine,
        })
    }

    /// Promotes one assistant reply (or full exchange) into a standalone encrypted Vault Note.
    pub fn promote_chat_message_to_note(
        &self,
        thread_id: &str,
        message_id: &str,
    ) -> Result<JournalRecord, String> {
        let keys = self.require_real_keys()?;
        let rec = self.load_chat_record_with_lease(keys, thread_id)?;
        let payload = decode_chat_thread_body(&rec.body)
            .ok_or_else(|| "Selected record is not a chat thread.".to_string())?;
        let msg = payload
            .messages
            .iter()
            .find(|m| m.id == message_id)
            .ok_or_else(|| "Chat message not found.".to_string())?;
        let note_title = format!("From Chat: {}", rec.title);
        let cfg = self.store.load_real_config(keys)?;
        let want_pbee = rec.pbee_sealed || (cfg.default_pbee_split && cfg.pbee_token_dir.is_some());
        let can_split_now = want_pbee
            && cfg
                .presence_target()
                .map(|t| t.is_connected_cached(std::time::Duration::from_secs(15)))
                .unwrap_or(false);
        let saved = match self.store.upsert_record(
            keys,
            RecordDraft {
                chamber: CHAMBER_INNER_HEARTH,
                existing_id: None,
                title: note_title.clone(),
                body: msg.content.clone(),
                use_pbee: can_split_now,
                reflections: Vec::new(),
                tags: vec!["from-chat".into()],
                created_at_override: None,
                trashed_at: None,
            },
        ) {
            Ok(rec) => rec,
            Err(_) if can_split_now => self.store.upsert_record(
                keys,
                RecordDraft {
                    chamber: CHAMBER_INNER_HEARTH,
                    existing_id: None,
                    title: note_title,
                    body: msg.content.clone(),
                    use_pbee: false,
                    reflections: Vec::new(),
                    tags: vec!["from-chat".into()],
                    created_at_override: None,
                    trashed_at: None,
                },
            )?,
            Err(e) => return Err(e),
        };
        if want_pbee && !saved.pbee_sealed {
            let _ = self.queue_pending_pbee_upgrade(keys, &saved.id);
        }
        Ok(saved)
    }

    /// Imports an Anthropic Claude `conversations.json` export 100% offline as encrypted chats.
    pub fn import_claude_export(&self, path: impl AsRef<Path>) -> Result<ImportSummary, String> {
        let keys = self.require_real_keys()?;
        crate::import::import_claude_export(&self.store, keys, path.as_ref())
    }

    /// Returns lightweight metadata for non-chat Vault Notes (plus attachment counts) so the
    /// Private Chat "Attach Note / PDF" picker can list selectable private sources cleanly.
    /// Uses `list_records_for_ui` so High-Isolation Mode is respected and PBEE shares are NEVER
    /// bulk-materialized over the network during boot or Chat tab load.
    pub fn list_attachable_vault_notes(&self) -> Result<Vec<(String, String, usize, u64)>, String> {
        let keys = self.require_real_keys()?;
        let listed = self.store.list_records_for_ui(keys, CHAMBER_INNER_HEARTH)?;
        let mut out = Vec::new();
        for rec in listed.records {
            if is_chat_record(&rec) {
                continue;
            }
            let att_count = self
                .store
                .list_attachments(keys, CHAMBER_INNER_HEARTH, &rec.id)
                .map(|v| v.len())
                .unwrap_or(0);
            out.push((rec.id, rec.title, att_count, rec.updated_at));
        }
        Ok(out)
    }

    /// Exports selected entries + their attachments into a standalone `*.vahren-counsel` encrypted
    /// handoff file with the mandatory post-*U.S. v. Heppner* Legal Reality Notice.
    pub fn export_counsel_handoff(
        &self,
        chamber: &str,
        record_ids: &[String],
        recipient_role: CounselRecipientRole,
        sender_note: &str,
        handoff_passphrase: &str,
        dest_path: &Path,
    ) -> Result<CounselExportSummary, String> {
        let keys = self.require_real_keys()?;
        validate_chamber_for_mode(keys.mode, chamber)?;
        let mut entries = Vec::new();
        let mut attachments = Vec::new();
        for rid in record_ids {
            if let Some(rec) = self.store.load_single_record(keys, chamber, rid)? {
                let atts = self.store.list_attachments(keys, chamber, rid)?;
                for meta in atts {
                    let (m, bytes) = self.store.read_attachment_bytes(keys, chamber, &meta.id)?;
                    attachments.push(crate::store::EncryptedAttachmentPayload {
                        meta: m,
                        data: bytes,
                    });
                }
                entries.push(rec);
            }
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let env = seal_counsel_handoff(
            &entries,
            &attachments,
            recipient_role,
            sender_note,
            handoff_passphrase,
            self.kdf,
            now,
        )?;
        let json = serde_json::to_string_pretty(&env)
            .map_err(|e| format!("Counsel packet encode failed: {e}"))?;
        std::fs::write(dest_path, json)
            .map_err(|e| format!("Failed writing counsel packet: {e}"))?;

        Ok(CounselExportSummary {
            packet_path: dest_path.display().to_string(),
            recipient_role,
            entry_count: entries.len(),
            attachment_count: attachments.len(),
            packet_digest_hex: env.packet_digest_hex,
        })
    }

    /// Returns (or lazily generates & persists inside encrypted `RealVaultConfig`) this vault's
    /// post-quantum `X-Wing` (`FIPS 203 ML-KEM-1024 + X25519`) Counsel Public Key Card (`vahren-pk1:...`).
    pub fn get_or_create_counsel_pq_identity(&self) -> Result<CounselPqIdentityCard, String> {
        let keys = self.require_real_keys()?;
        let mut cfg = self.store.load_real_config(keys)?;
        if let Some(secret_b64) = cfg.counsel_pq_secret_b64.as_deref()
            && let Ok(id) = CounselPqIdentity::from_secret_b64(secret_b64)
        {
            return Ok(id.card());
        }
        let id = CounselPqIdentity::generate()?;
        cfg.counsel_pq_secret_b64 = Some(id.to_secret_b64().to_string());
        self.store.save_real_config(keys, &cfg)?;
        Ok(id.card())
    }

    /// Exports selected entries + attachments into a passphrase-free `VHRNCNS2` `*.vahren-counsel`
    /// packet sealed directly to the recipient's `vahren-pk1:...` post-quantum Public Key Card.
    pub fn export_counsel_handoff_pq(
        &self,
        chamber: &str,
        record_ids: &[String],
        recipient_role: CounselRecipientRole,
        sender_note: &str,
        recipient_public_key_card: &str,
        dest_path: &Path,
    ) -> Result<CounselExportSummary, String> {
        let keys = self.require_real_keys()?;
        validate_chamber_for_mode(keys.mode, chamber)?;
        let mut entries = Vec::new();
        let mut attachments = Vec::new();
        for rid in record_ids {
            if let Some(rec) = self.store.load_single_record(keys, chamber, rid)? {
                let atts = self.store.list_attachments(keys, chamber, rid)?;
                for meta in atts {
                    let (m, bytes) = self.store.read_attachment_bytes(keys, chamber, &meta.id)?;
                    attachments.push(crate::store::EncryptedAttachmentPayload {
                        meta: m,
                        data: bytes,
                    });
                }
                entries.push(rec);
            }
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let env = seal_counsel_handoff_to_public_key(
            &entries,
            &attachments,
            recipient_role,
            sender_note,
            recipient_public_key_card,
            now,
        )?;
        let json = serde_json::to_string_pretty(&env)
            .map_err(|e| format!("PQ counsel packet encode failed: {e}"))?;
        std::fs::write(dest_path, json)
            .map_err(|e| format!("Failed writing PQ counsel packet: {e}"))?;
        Ok(CounselExportSummary {
            packet_path: dest_path.display().to_string(),
            recipient_role,
            entry_count: entries.len(),
            attachment_count: attachments.len(),
            packet_digest_hex: env.packet_digest_hex,
        })
    }

    /// Decrypts a received `VHRNCNS2` post-quantum `*.vahren-counsel` file using this vault's
    /// stored `CounselPqIdentity` and renders a self-contained HTML reader into `dest_dir`.
    pub fn open_counsel_handoff_pq_file(
        &self,
        packet_path: &Path,
        dest_dir: &Path,
    ) -> Result<CounselOpenReport, String> {
        let keys = self.require_real_keys()?;
        let cfg = self.store.load_real_config(keys)?;
        let secret_b64 = cfg.counsel_pq_secret_b64.as_deref().ok_or_else(|| {
            "This vault has not generated a PQ Public Key Card yet. Generate one in Settings -> Advanced first.".to_string()
        })?;
        let id = CounselPqIdentity::from_secret_b64(secret_b64)?;
        open_counsel_pq_packet_file_to_dir(packet_path, &id, dest_dir)
    }

    /// Reads the encrypted Real-only configuration (returns default/error in Decoy or Locked mode).
    pub fn load_real_config(&self) -> Result<crate::store::RealVaultConfig, String> {
        let keys = self.require_real_keys()?;
        self.store.load_real_config(keys)
    }

    /// Updates the encrypted Real-only configuration (never written to plaintext SQLite columns).
    pub fn save_real_config(&self, cfg: &crate::store::RealVaultConfig) -> Result<(), String> {
        let keys = self.require_real_keys()?;
        self.store.save_real_config(keys, cfg)
    }

    /// Returns decrypted attachments in a single Real chamber (for E2EE folder/iCloud sync).
    pub fn list_chamber_attachments_for_sync(
        &self,
        chamber: &str,
    ) -> Result<Vec<EncryptedAttachmentPayload>, String> {
        let keys = self.require_real_keys()?;
        validate_chamber_for_mode(keys.mode, chamber)?;
        self.store.list_chamber_decrypted_attachments(keys, chamber)
    }

    /// Inserts an authenticated synced attachment into a Real chamber (idempotent by `attachment_id`).
    pub fn upsert_synced_attachment(
        &self,
        payload: &EncryptedAttachmentPayload,
    ) -> Result<bool, String> {
        let keys = self.require_real_keys()?;
        validate_chamber_for_mode(keys.mode, &payload.meta.chamber)?;
        self.store.upsert_synced_attachment(keys, payload)
    }

    /// Builds a portable Real-only transfer bundle (`primary_root`, `secondary_root`, Home Box URL,
    /// and active Inner Hearth entries) for 1-click QR linking with iPhone. Travel Decoy is barred.
    pub fn build_local_transfer_bundle(&self) -> Result<crate::transfer::TransferredVaultBundle, String> {
        let keys = self.require_real_keys()?;
        let cfg = self.store.load_real_config(keys).unwrap_or_default();
        let listed = self.list_chamber(CHAMBER_INNER_HEARTH)?;
        let entries = listed
            .records
            .into_iter()
            .map(|r| crate::transfer::TransferredEntry {
                id: r.id,
                title: r.title,
                body: r.body,
                tags: r.tags,
                created_at: r.created_at,
                updated_at: r.updated_at,
            })
            .collect();
        Ok(crate::transfer::TransferredVaultBundle::from_raw(
            &keys.primary_root,
            Some(&keys.secondary_root),
            cfg.sync_relay_url,
            entries,
        ))
    }

    /// Seals the Real vault into a passphrase-encrypted `VHRNBK01` archive and encodes it into a
    /// looping rateless fountain-coded `VUR1` animated optical QR stream (zero Wi-Fi/Bluetooth/USB).
    pub fn generate_airgap_qr_stream(
        &self,
        passphrase: &str,
        extra_fountain_frames: usize,
    ) -> Result<crate::ur_qr::AirGapQrStream, String> {
        let bundle = self.build_local_transfer_bundle()?;
        crate::ur_qr::build_airgap_qr_stream(&bundle, passphrase, extra_fountain_frames)
    }

    /// Seals 1 single Real `Inner Hearth` note under `primary_root` (`VHRNNT01`) into a looping
    /// `VUR1` optical QR stream for instant zero-password `Mac <-> Cold Phone` transfer.
    pub fn generate_single_note_airgap_qr(
        &self,
        chamber: &str,
        record_id: &str,
        extra_fountain_frames: usize,
    ) -> Result<crate::ur_qr::AirGapQrStream, String> {
        let keys = self.require_real_keys()?;
        if chamber != CHAMBER_INNER_HEARTH {
            return Err("Single-note optical QR is only available for My Vault notes.".into());
        }
        let rec = self
            .store
            .load_single_record(keys, chamber, record_id)?
            .ok_or_else(|| "Note not found.".to_string())?;
        let entry = crate::transfer::TransferredEntry {
            id: rec.id,
            title: rec.title,
            body: rec.body,
            tags: rec.tags,
            created_at: rec.created_at,
            updated_at: rec.updated_at,
        };
        crate::ur_qr::build_single_note_airgap_qr_stream(
            &entry,
            &keys.primary_root,
            extra_fountain_frames,
        )
    }

    /// Decrypts a `VHRNNT01` single-note optical payload under `primary_root` and saves or updates
    /// that note inside `Inner Hearth`.
    pub fn import_optical_note_payload(&self, payload: &[u8]) -> Result<JournalRecord, String> {
        let keys = self.require_real_keys()?;
        let entry = crate::ur_qr::open_vhrnnt01_note(payload, &keys.primary_root)?;
        self.save_entry_full(
            CHAMBER_INNER_HEARTH,
            Some(&entry.id),
            entry.title,
            entry.body,
            false,
            Some(entry.tags),
            Some(entry.created_at),
        )
    }

    /// Opens a passphrase-encrypted `VHRNBK01` optical backup payload and imports its notes into
    /// `Inner Hearth` (without replacing the current Mac vault file or Travel Decoy).
    pub fn import_optical_backup_payload(
        &self,
        payload: &[u8],
        passphrase: &str,
    ) -> Result<usize, String> {
        let _ = self.require_real_keys()?;
        let bundle = crate::ur_qr::open_vhrnbk01_archive(payload, passphrase)?;
        let count = bundle.entries.len();
        for entry in bundle.entries {
            self.save_entry_full(
                CHAMBER_INNER_HEARTH,
                Some(&entry.id),
                entry.title,
                entry.body,
                false,
                Some(entry.tags),
                Some(entry.created_at),
            )?;
        }
        Ok(count)
    }

    /// Runs a scoped closure with borrowed active `UnlockedKeys` strictly inside Rust RAM
    /// (used by `vahren-sync` without ever exposing raw key bytes over IPC).
    pub fn with_unlocked_keys<F, R>(&self, f: F) -> Result<R, String>
    where
        F: FnOnce(&UnlockedKeys) -> Result<R, String>,
    {
        let keys = self
            .keys
            .as_ref()
            .ok_or_else(|| "Sanctuary is locked".to_string())?;
        f(keys)
    }

    /// Exports raw `db_path` for backup/sync callers.
    pub fn db_path(&self) -> &Path {
        self.store.db_path()
    }

    pub fn generate_heirloom_shards(
        &self,
        output_dir: impl AsRef<Path>,
    ) -> Result<Vec<ExportedShardSummary>, String> {
        self.generate_heirloom_shards_named(output_dir, None)
    }

    pub fn generate_heirloom_shards_named(
        &self,
        output_dir: impl AsRef<Path>,
        guardian_names: Option<[String; 5]>,
    ) -> Result<Vec<ExportedShardSummary>, String> {
        let keys = self.require_real_keys()?;
        generate_heirloom_shard_files_custom(
            &keys.secondary_root,
            output_dir.as_ref(),
            guardian_names,
        )
    }

    pub fn verify_heir_recovery(
        &self,
        shard_paths: &[PathBuf],
    ) -> Result<HeirRecoveryReport, String> {
        verify_heir_recovery_from_files(&self.store, shard_paths)
    }

    pub fn verify_heir_recovery_inputs(
        &self,
        inputs: &[ShardInput],
    ) -> Result<HeirRecoveryReport, String> {
        verify_heir_recovery_from_inputs(&self.store, inputs)
    }

    pub fn export_heir_recovery_pack(
        &self,
        shard_paths: &[PathBuf],
        dest_dir: impl AsRef<Path>,
    ) -> Result<HeirPackExportSummary, String> {
        export_heir_recovery_pack(&self.store, shard_paths, dest_dir.as_ref())
    }

    pub fn export_heir_recovery_pack_inputs(
        &self,
        inputs: &[ShardInput],
        dest_dir: impl AsRef<Path>,
    ) -> Result<HeirPackExportSummary, String> {
        export_heir_recovery_pack_from_inputs(&self.store, inputs, dest_dir.as_ref())
    }

    pub fn export_markdown_to_file(
        &self,
        dest: impl AsRef<Path>,
    ) -> Result<SovereignExportSummary, String> {
        let keys = self.require_unlocked_keys()?;
        export_markdown_to_path(&self.store, keys, dest.as_ref())
    }

    pub fn export_json_to_file(
        &self,
        dest: impl AsRef<Path>,
    ) -> Result<SovereignExportSummary, String> {
        let keys = self.require_unlocked_keys()?;
        export_json_to_path(&self.store, keys, dest.as_ref())
    }

    pub fn import_vahren_json(&self, json_path: impl AsRef<Path>) -> Result<ImportSummary, String> {
        let keys = self.require_unlocked_keys()?;
        import_vahren_json(&self.store, keys, json_path.as_ref())
    }

    pub fn import_markdown_folder(
        &self,
        chamber: &str,
        folder: impl AsRef<Path>,
    ) -> Result<ImportSummary, String> {
        let keys = self.require_unlocked_keys()?;
        validate_chamber_for_mode(keys.mode, chamber)?;
        import_markdown_folder(&self.store, keys, chamber, folder.as_ref())
    }

    pub fn import_chatgpt_export(
        &self,
        json_path: impl AsRef<Path>,
    ) -> Result<ImportSummary, String> {
        let keys = self.require_real_keys()?;
        import_chatgpt_export(&self.store, keys, json_path.as_ref())
    }

    pub fn create_estate_template(&self, template_id: &str) -> Result<JournalRecord, String> {
        let keys = self.require_real_keys()?;
        create_estate_starter_template(&self.store, keys, template_id)
    }

    fn sync_ai_model_from_config(&mut self) {
        if let Some(keys) = self.keys.as_ref()
            && keys.mode == VaultMode::Real
            && let Ok(cfg) = self.store.load_real_config(keys)
        {
            self.ai_config.preferred_model = cfg.preferred_ai_model;
        }
    }

    fn require_unlocked_keys(&self) -> Result<&UnlockedKeys, String> {
        self.keys
            .as_ref()
            .ok_or_else(|| "Vault is locked: enter your passphrase to unlock".to_string())
    }

    fn require_real_keys(&self) -> Result<&UnlockedKeys, String> {
        let keys = self.require_unlocked_keys()?;
        if keys.mode != VaultMode::Real {
            return Err("Operation unavailable in current session".into());
        }
        Ok(keys)
    }
}

/// Converts Unix epoch seconds to `(YYYYMMDD-HHMMSS, YYYY-MM-DDTHH:MM:SSZ)` using Howard Hinnant's
/// civil-from-days algorithm with zero external date-crate dependencies.
fn format_utc_timestamps(unix_secs: u64) -> (String, String) {
    let days = (unix_secs / 86_400) as i64;
    let rem = unix_secs % 86_400;
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let second = rem % 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };

    let slug = format!("{year:04}{month:02}{day:02}-{hour:02}{minute:02}{second:02}");
    let iso = format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z");
    (slug, iso)
}

fn validate_chamber_for_mode(mode: VaultMode, chamber: &str) -> Result<(), String> {
    let valid = match mode {
        VaultMode::Real => matches!(chamber, CHAMBER_INNER_HEARTH | CHAMBER_FAMILY_ESTATE),
        VaultMode::Decoy => matches!(
            chamber,
            CHAMBER_DECOY_NOTES | CHAMBER_DECOY_PACKING | CHAMBER_DECOY_RECIPES
        ),
    };
    if !valid {
        return Err(format!("Unknown folder: {chamber}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    use tempfile::tempdir;

    use super::*;
    use crate::crypto::{KdfParams, SEALED_HEADER_LEN};

    fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
        !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
    }

    #[test]
    fn zero_plaintext_and_zero_forensic_token_path_leak_on_disk() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("vault.db");
        let secret_usb = dir.path().join("SECRET_USB_VOLUME_9912");
        fs::create_dir_all(&secret_usb).unwrap();

        let mut vault = SanctuaryVault::open_with_kdf(&db_path, KdfParams::fast_for_tests()).unwrap();
        vault
            .create_sanctuary("sovereign-passphrase-2026", None)
            .unwrap();
        vault.pair_token_dir(&secret_usb).unwrap();

        let secret_title = "CONFIDENTIAL_THERAPY_REFLECTION_9941";
        let secret_body = "My unguarded private admission that must NEVER appear in vault.db!";
        let rec = vault
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                secret_title.into(),
                secret_body.into(),
                true,
            )
            .unwrap();

        let proof = vault
            .inspect_disk_proof(CHAMBER_INNER_HEARTH, &rec.id)
            .unwrap();
        assert_eq!(proof.blob_bytes % 512, 16);
        assert!(proof.pbee_sealed);

        vault.lock().unwrap();
        drop(vault);

        let mut all_disk_bytes = Vec::new();
        for entry in fs::read_dir(dir.path()).unwrap() {
            let p = entry.unwrap().path();
            if p.is_file() {
                all_disk_bytes.extend(fs::read(&p).unwrap());
            }
        }
        assert!(!all_disk_bytes.is_empty());
        assert!(!contains_subslice(&all_disk_bytes, secret_title.as_bytes()));
        assert!(!contains_subslice(&all_disk_bytes, secret_body.as_bytes()));
        assert!(!contains_subslice(&all_disk_bytes, b"SECRET_USB_VOLUME_9912"));
        assert!(!contains_subslice(&all_disk_bytes, b"pbee_token_dir"));
        assert!(!contains_subslice(&all_disk_bytes, b"cfg-000000"));
        assert!(!contains_subslice(&all_disk_bytes, CHAMBER_INNER_HEARTH.as_bytes()));
        assert!(!contains_subslice(&all_disk_bytes, CHAMBER_FAMILY_ESTATE.as_bytes()));
    }

    #[test]
    fn dual_slot_plausible_deniability_and_safe_decoy_rotation() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("vault.db");

        let mut vault = SanctuaryVault::open_with_kdf(&db_path, KdfParams::fast_for_tests()).unwrap();
        vault
            .create_sanctuary("real-sanctuary-secret", Some("travel-decoy-v1"))
            .unwrap();

        let slot0 = vault.store.read_header_slot(0).unwrap().unwrap();
        let slot1 = vault.store.read_header_slot(1).unwrap().unwrap();
        let slot2 = vault.store.read_header_slot(2).unwrap().unwrap();
        assert_eq!(slot0.wrapped_root.len(), SEALED_HEADER_LEN);
        assert_eq!(slot1.wrapped_root.len(), SEALED_HEADER_LEN);
        assert_eq!(slot2.wrapped_root.len(), SEALED_HEADER_LEN);

        vault.lock().unwrap();
        let decoy_status = vault.unlock("travel-decoy-v1").unwrap();
        assert_eq!(decoy_status.mode, Some(VaultMode::Decoy));
        assert!(vault.list_chamber(CHAMBER_INNER_HEARTH).is_err());

        vault
            .save_entry(
                CHAMBER_DECOY_NOTES,
                None,
                "Airport Coffee Receipt".into(),
                "$6.50 latte at Gate B12".into(),
                false,
            )
            .unwrap();

        vault.lock().unwrap();
        vault.unlock("real-sanctuary-secret").unwrap();
        let preserved = vault
            .configure_decoy_passphrase(
                "real-sanctuary-secret",
                Some("travel-decoy-v1"),
                "travel-decoy-v2",
            )
            .unwrap();
        assert!(preserved);

        vault.lock().unwrap();
        assert!(vault.unlock("travel-decoy-v1").is_err());
        vault.unlock("travel-decoy-v2").unwrap();
        let notes = vault.list_chamber(CHAMBER_DECOY_NOTES).unwrap();
        assert!(notes.records.iter().any(|r| r.title == "Airport Coffee Receipt"));
    }

    #[test]
    fn pbee_split_detach_reconnect_and_safe_convert_before_unpair() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("vault.db");
        let usb_dir = dir.path().join("usb-key");
        let usb_moved = dir.path().join("usb-unplugged");
        fs::create_dir_all(&usb_dir).unwrap();

        let mut vault = SanctuaryVault::open_with_kdf(&db_path, KdfParams::fast_for_tests()).unwrap();
        vault.create_sanctuary("pbee-pass-test", None).unwrap();
        vault.pair_token_dir(&usb_dir).unwrap();

        let rec = vault
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "Tier-0 PBEE Entry".into(),
                "Exists only while USB key is attached.".into(),
                true,
            )
            .unwrap();
        assert_eq!(vault.status().unwrap().pbee_record_count, 1);

        fs::rename(&usb_dir, &usb_moved).unwrap();
        let detached = vault.list_chamber(CHAMBER_INNER_HEARTH).unwrap();
        assert!(!detached.token_dir_connected);
        assert_eq!(detached.records.len(), 0);
        assert_eq!(detached.detached_pbee_records.len(), 1);

        fs::rename(&usb_moved, &usb_dir).unwrap();
        vault.detach_token_dir(true).unwrap();
        assert_eq!(vault.status().unwrap().pbee_record_count, 0);
        assert!(!crypto::token_share_path(&usb_dir, &rec.id).unwrap().exists());
        let after = vault.list_chamber(CHAMBER_INNER_HEARTH).unwrap();
        assert_eq!(after.records.len(), 1);
        assert!(!after.records[0].pbee_sealed);
    }

    #[test]
    fn soft_trash_restore_shred_and_passphrase_rotation() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("vault.db");

        let mut vault = SanctuaryVault::open_with_kdf(&db_path, KdfParams::fast_for_tests()).unwrap();
        vault.create_sanctuary("initial-pass-01", None).unwrap();

        let rec = vault
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "Draft Note".into(),
                "Keep safe through trash and passphrase rotation.".into(),
                false,
            )
            .unwrap();

        vault.trash_entry(CHAMBER_INNER_HEARTH, &rec.id).unwrap();
        let listed = vault.list_chamber(CHAMBER_INNER_HEARTH).unwrap();
        assert_eq!(listed.records.len(), 0);
        assert_eq!(listed.trashed_records.len(), 1);

        vault.restore_entry(CHAMBER_INNER_HEARTH, &rec.id).unwrap();
        assert_eq!(vault.list_chamber(CHAMBER_INNER_HEARTH).unwrap().records.len(), 1);

        vault
            .change_passphrase("initial-pass-01", "stronger-pass-02")
            .unwrap();
        vault.lock().unwrap();
        assert!(vault.unlock("initial-pass-01").is_err());
        vault.unlock("stronger-pass-02").unwrap();
        assert_eq!(
            vault.list_chamber(CHAMBER_INNER_HEARTH).unwrap().records[0].title,
            "Draft Note"
        );

        assert!(
            vault
                .permanently_shred_entry(CHAMBER_INNER_HEARTH, &rec.id)
                .unwrap()
        );
        let empty = vault.list_chamber(CHAMBER_INNER_HEARTH).unwrap();
        assert_eq!(empty.records.len(), 0);
        assert_eq!(empty.trashed_records.len(), 0);
    }

    #[test]
    fn emergency_24_word_recovery_sheet_recovers_entire_sanctuary_and_rejects_typos() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("vault.db");
        let sheet_html = dir.path().join("recovery-sheet.html");

        let mut vault = SanctuaryVault::open_with_kdf(&db_path, KdfParams::fast_for_tests()).unwrap();
        vault.create_sanctuary("forgotten-old-pw", None).unwrap();
        vault
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "Deepest Inner Thought".into(),
                "Must survive forgotten passphrase via 24-word Personal Recovery Sheet.".into(),
                false,
            )
            .unwrap();

        let kit = vault.generate_recovery_kit(Some(&sheet_html)).unwrap();
        assert_eq!(kit.words.len(), 24);
        assert!(sheet_html.exists());
        assert!(vault.status().unwrap().has_recovery_kit);

        vault.lock().unwrap();

        // Corrupting 1 word MUST fail BLAKE3 checksum
        let mut bad_words = kit.words.clone();
        bad_words[0] = if bad_words[0] == "acorn" {
            "amber".into()
        } else {
            "acorn".into()
        };
        assert!(
            vault
                .recover_with_mnemonic(&bad_words.join(" "), "brand-new-pass-99")
                .is_err()
        );

        // Exact 24 words recovers BOTH Inner Hearth + Estate roots and resets Slot 0!
        let status = vault
            .recover_with_mnemonic(&kit.words.join(" "), "brand-new-pass-99")
            .unwrap();
        assert!(status.unlocked);
        assert_eq!(
            vault.list_chamber(CHAMBER_INNER_HEARTH).unwrap().records[0].title,
            "Deepest Inner Thought"
        );

        vault.lock().unwrap();
        assert!(vault.unlock("forgotten-old-pw").is_err());
        vault.unlock("brand-new-pass-99").unwrap();
    }

    #[test]
    fn heirloom_named_guardian_packets_and_pdf_recovery_pack() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("vault.db");
        let shards_dir = dir.path().join("guardian-packets");
        let pack_dir = dir.path().join("maya-recovered-pack");

        let deed_pdf = dir.path().join("home-deed.pdf");
        fs::write(&deed_pdf, b"%PDF-1.7 FAKE DEED DOCUMENT BYTES").unwrap();
        let private_pdf = dir.path().join("private-therapy-notes.pdf");
        fs::write(&private_pdf, b"%PDF-1.7 PRIVATE INCINERATE BYTES").unwrap();

        let mut vault = SanctuaryVault::open_with_kdf(&db_path, KdfParams::fast_for_tests()).unwrap();
        vault.create_sanctuary("mortality-proof-pass", None).unwrap();

        let hearth = vault
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "Private Secret".into(),
                "Must never be readable from shards.".into(),
                false,
            )
            .unwrap();
        vault
            .add_attachment(CHAMBER_INNER_HEARTH, &hearth.id, &private_pdf)
            .unwrap();

        let family = vault
            .save_entry(
                CHAMBER_FAMILY_ESTATE,
                None,
                "Home Deed & Mortgage".into(),
                "Attached is our home deed PDF.".into(),
                false,
            )
            .unwrap();
        vault
            .add_attachment(CHAMBER_FAMILY_ESTATE, &family.id, &deed_pdf)
            .unwrap();

        let summaries = vault
            .generate_heirloom_shards_named(
                &shards_dir,
                Some([
                    "Maya (Spouse)".into(),
                    "Home Fireproof Safe".into(),
                    "Brother Sam".into(),
                    "Best Friend Elena".into(),
                    "Offsite Safety Box".into(),
                ]),
            )
            .unwrap();
        assert_eq!(summaries.len(), 5);
        for s in &summaries {
            assert!(Path::new(&s.instructions_path).exists());
            let html = fs::read_to_string(&s.instructions_path).unwrap();
            assert!(html.contains(&s.label));
        }
        vault.lock().unwrap();

        let paths: Vec<PathBuf> = summaries.iter().map(|s| PathBuf::from(&s.path)).collect();
        assert!(vault.verify_heir_recovery(&paths[0..2]).is_err());

        let quorum = vec![paths[0].clone(), paths[2].clone(), paths[4].clone()];
        let report = vault.verify_heir_recovery(&quorum).unwrap();
        assert_eq!(report.recovered_bequeath_records.len(), 1);
        assert_eq!(report.recovered_attachments.len(), 1);
        assert_eq!(report.unreadable_private_attachments_count, 1);

        let pack = vault.export_heir_recovery_pack(&quorum, &pack_dir).unwrap();
        assert_eq!(pack.records_written, 1);
        assert_eq!(pack.attachments_written, 1);
    }

    #[test]
    fn encrypted_backup_vacuum_tags_backdating_voice_memo_and_global_search() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("vault.db");
        let backup_path = dir.path().join("vault-backup.vahren.db");

        let mut vault = SanctuaryVault::open_with_kdf(&db_path, KdfParams::fast_for_tests()).unwrap();
        vault.create_sanctuary("backup-pass-2026", None).unwrap();

        let rec = vault
            .save_entry_full(
                CHAMBER_INNER_HEARTH,
                None,
                "Kyoto Evening Reflection".into(),
                "Walked along the Philosopher's Path thinking about next year.".into(),
                false,
                Some(vec!["#clarity".into(), "travel".into()]),
                Some(1_700_000_000),
            )
            .unwrap();
        assert_eq!(rec.created_at, 1_700_000_000);
        assert_eq!(rec.tags, vec!["clarity".to_string(), "travel".to_string()]);

        // Store in-RAM encrypted voice memo and read it back bit-for-bit
        let memo_bytes = vec![0x1A, 0x45, 0xDF, 0xA3, 0x99, 0x42];
        let att = vault
            .add_attachment_bytes(
                CHAMBER_INNER_HEARTH,
                &rec.id,
                "voice-memo.webm".into(),
                "audio/webm".into(),
                memo_bytes.clone(),
            )
            .unwrap();
        let (_, read_back) = vault
            .read_attachment_bytes(CHAMBER_INNER_HEARTH, &att.id)
            .unwrap();
        assert_eq!(read_back, memo_bytes);

        // Global search matches by #tag across unlocked chambers
        let hits = vault.search_all_chambers("#clarity").unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Kyoto Evening Reflection");

        let pulse = vault.sanctuary_pulse().unwrap();
        assert_eq!(pulse.hearth_entries, 1);
        assert_eq!(pulse.total_attachments, 1);

        // Atomic encrypted VACUUM INTO backup opens cleanly with same passphrase!
        let bytes = vault.backup_encrypted_vault(&backup_path).unwrap();
        assert!(bytes > 0);
        let mut reopened =
            SanctuaryVault::open_with_kdf(&backup_path, KdfParams::fast_for_tests()).unwrap();
        reopened.unlock("backup-pass-2026").unwrap();
        assert_eq!(
            reopened.list_chamber(CHAMBER_INNER_HEARTH).unwrap().records[0].title,
            "Kyoto Evening Reflection"
        );
    }

    #[test]
    fn streaming_loopback_ai_lenses_embedding_filter_and_weekly_thread() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("vault.db");
        let mut vault = SanctuaryVault::open_with_kdf(&db_path, KdfParams::fast_for_tests()).unwrap();
        vault.create_sanctuary("ai-stream-pass", None).unwrap();
        let rec = vault
            .save_entry_full(
                CHAMBER_INNER_HEARTH,
                None,
                "Decision Point".into(),
                "Should I leave my job to build something independent?".into(),
                false,
                Some(vec!["decision".into()]),
                None,
            )
            .unwrap();

        // 1. Offline mode keeps guide transient & produces offline Weekly Digest
        vault.set_ai_config(LocalAiConfig {
            ollama_port: 1,
            openai_compat_ports: vec![2],
            preferred_model: None,
        });
        let offline = vault
            .reflect_on_entry(CHAMBER_INNER_HEARTH, &rec.id)
            .unwrap();
        assert!(!offline.persisted);
        assert!(offline.transient_guide.is_some());
        let cancel = AtomicBool::new(false);
        let digest = vault
            .generate_weekly_thread_streaming(&cancel, |_| {})
            .unwrap();
        assert!(!digest.is_real_llm);
        assert!(digest.body.contains("#decision"));

        // 2. Live streaming mock Ollama server on 127.0.0.1:0 (NDJSON multi-token stream!)
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            for _ in 0..5 {
                if let Ok((mut stream, _)) = listener.accept() {
                    let mut req_bytes = Vec::new();
                    let mut buf = [0u8; 4096];
                    loop {
                        let n = stream.read(&mut buf).unwrap_or(0);
                        if n == 0 {
                            break;
                        }
                        req_bytes.extend_from_slice(&buf[..n]);
                        if let Some(pos) = req_bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                            let hdr = String::from_utf8_lossy(&req_bytes[..pos]);
                            let content_len: usize = hdr
                                .lines()
                                .find_map(|l| {
                                    l.to_ascii_lowercase()
                                        .strip_prefix("content-length:")
                                        .and_then(|v| v.trim().parse().ok())
                                })
                                .unwrap_or(0);
                            if req_bytes.len() >= pos + 4 + content_len {
                                break;
                            }
                        }
                    }
                    let req = String::from_utf8_lossy(&req_bytes);
                    if req.starts_with("GET /api/tags") {
                        let body = r#"{"models":[{"name":"nomic-embed-text:latest"},{"name":"llama3.2:latest"}]}"#;
                        let http = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                            body.len(),
                            body
                        );
                        let _ = stream.write_all(http.as_bytes());
                    } else {
                        let ndjson = "{\"response\":\"Quiet \",\"done\":false}\n{\"response\":\"clarity \",\"done\":false}\n{\"response\":\"emerges.\",\"done\":true}\n";
                        let http = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                            ndjson.len(),
                            ndjson
                        );
                        let _ = stream.write_all(http.as_bytes());
                    }
                    let _ = stream.flush();
                }
            }
        });

        vault.set_ai_config(LocalAiConfig {
            ollama_port: port,
            openai_compat_ports: vec![],
            preferred_model: None,
        });
        let status = vault.probe_local_ai();
        assert_eq!(status.active_model.as_deref(), Some("llama3.2:latest"));

        let mut streamed_chunks = Vec::new();
        let live = vault
            .reflect_on_entry_streaming(
                CHAMBER_INNER_HEARTH,
                &rec.id,
                ReflectionLens::ClarifyDecision,
                &cancel,
                |tok| streamed_chunks.push(tok.to_string()),
            )
            .unwrap();
        assert!(live.persisted);
        assert_eq!(streamed_chunks, vec!["Quiet ", "clarity ", "emerges."]);
        let saved_refl = &live.updated_record.unwrap().reflections[0];
        assert_eq!(saved_refl.response, "Quiet clarity emerges.");
        assert_eq!(saved_refl.prompt_summary, "Clarify a Decision");

        let weekly = vault
            .generate_weekly_thread_streaming(&cancel, |_| {})
            .unwrap();
        assert!(weekly.is_real_llm);
        assert_eq!(weekly.body, "Quiet clarity emerges.");
        server.join().unwrap();
    }

    #[test]
    fn sovereign_export_iso_dates_and_offline_importers_roundtrip() {
        let dir = tempdir().unwrap();
        let db1 = dir.path().join("vault1.db");
        let db2 = dir.path().join("vault2.db");
        let export_json = dir.path().join("export.json");
        let export_md = dir.path().join("export.md");
        let obs_dir = dir.path().join("obsidian");
        fs::create_dir_all(&obs_dir).unwrap();
        fs::write(
            obs_dir.join("sunday-walk.md"),
            "# Sunday Walk\nCleared my head by the lake.",
        )
        .unwrap();

        let chatgpt_json = dir.path().join("conversations.json");
        fs::write(
            &chatgpt_json,
            r#"[{"title":"Career Pivot","create_time":1700000000.0,"mapping":{"n1":{"message":{"author":{"role":"user"},"create_time":1700000001.0,"content":{"parts":["Thinking about leaving corporate life."]}}},"n2":{"message":{"author":{"role":"assistant"},"create_time":1700000002.0,"content":{"parts":["Let's break down your runway first."]}}}}}]"#,
        )
        .unwrap();

        let mut v1 = SanctuaryVault::open_with_kdf(&db1, KdfParams::fast_for_tests()).unwrap();
        v1.create_sanctuary("export-pass-01", None).unwrap();
        v1.create_estate_template("financial-map").unwrap();
        v1.export_json_to_file(&export_json).unwrap();
        v1.export_markdown_to_file(&export_md).unwrap();
        let md_text = fs::read_to_string(&export_md).unwrap();
        assert!(md_text.contains("T") && md_text.contains("Z"));

        let mut v2 = SanctuaryVault::open_with_kdf(&db2, KdfParams::fast_for_tests()).unwrap();
        v2.create_sanctuary("import-pass-02", None).unwrap();

        assert_eq!(v2.import_vahren_json(&export_json).unwrap().imported, 1);
        assert_eq!(
            v2.import_vahren_json(&export_json)
                .unwrap()
                .skipped_duplicates,
            1
        );
        assert_eq!(
            v2.import_markdown_folder(CHAMBER_INNER_HEARTH, &obs_dir)
                .unwrap()
                .imported,
            1
        );
        assert_eq!(v2.import_chatgpt_export(&chatgpt_json).unwrap().imported, 1);
    }

    #[test]
    fn paper_envelope_codes_mixed_with_files_unlock_html_family_binder() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("vault.db");
        let shards_dir = dir.path().join("envelopes");
        let binder_dir = dir.path().join("family-binder");
        let pdf_path = dir.path().join("will.pdf");
        fs::write(&pdf_path, b"%PDF-1.4\nFAMILY_WILL_CONTENT\n%%EOF").unwrap();

        let mut vault = SanctuaryVault::open_with_kdf(&db_path, KdfParams::fast_for_tests()).unwrap();
        vault.create_sanctuary("everyday-pass-2026", None).unwrap();
        vault
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "Private Vent".into(),
                "NEVER_VISIBLE_IN_FAMILY_BINDER".into(),
                false,
            )
            .unwrap();
        let fam = vault
            .save_entry(
                CHAMBER_FAMILY_ESTATE,
                None,
                "Important Contacts & Will".into(),
                "Our mortgage is with First Local Bank.".into(),
                false,
            )
            .unwrap();
        vault
            .add_attachment(CHAMBER_FAMILY_ESTATE, &fam.id, &pdf_path)
            .unwrap();

        let exported = vault.generate_heirloom_shards(&shards_dir).unwrap();
        assert!(exported[0].paper_code.starts_with("VHRN-1-"));
        let instr_html = fs::read_to_string(&exported[1].instructions_path).unwrap();
        assert!(instr_html.contains(&exported[1].paper_code));
        vault.lock().unwrap();

        // Mix 1 file + 2 printed Paper Envelope Codes (zero USB drives needed for safes!)
        let mixed = vec![
            ShardInput::FilePath {
                path: PathBuf::from(&exported[0].path),
            },
            ShardInput::PaperCode {
                code: exported[1].paper_code.clone(),
            },
            ShardInput::PaperCode {
                code: exported[3].paper_code.clone(),
            },
        ];
        let report = vault.verify_heir_recovery_inputs(&mixed).unwrap();
        assert_eq!(report.recovered_bequeath_records.len(), 1);
        assert_eq!(report.recovered_attachments.len(), 1);
        assert!(report.unreadable_private_records_count >= 1);

        let pack = vault
            .export_heir_recovery_pack_inputs(&mixed, &binder_dir)
            .unwrap();
        let html = fs::read_to_string(&pack.html_binder_path).unwrap();
        assert!(html.contains("Important Contacts &amp; Will"));
        assert!(html.contains("will.pdf"));
        assert!(!html.contains("NEVER_VISIBLE_IN_FAMILY_BINDER"));
    }

    #[test]
    fn touchid_kek_wrap_unlocks_without_storing_passphrase_and_rekey_invalidates_old_keys() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("rekey.db");
        let shards_dir = dir.path().join("old-shards");
        let pdf_path = dir.path().join("deed.pdf");
        fs::write(&pdf_path, b"%PDF-1.4\nHOUSE_DEED_BYTES\n%%EOF").unwrap();

        let mut vault = SanctuaryVault::open_with_kdf(&db_path, KdfParams::fast_for_tests()).unwrap();
        vault
            .create_sanctuary("real-rekey-pass-2026", Some("decoy-rekey-pass-2026"))
            .unwrap();

        let keep = vault
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "Keep This Thought".into(),
                "Survives re-key cleanly.".into(),
                false,
            )
            .unwrap();
        let doomed = vault
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "Delete Before Rekey".into(),
                "SECRET_TO_CRYPTO_SHRED".into(),
                false,
            )
            .unwrap();
        let fam = vault
            .save_entry(
                CHAMBER_FAMILY_ESTATE,
                None,
                "Home Deed".into(),
                "Attached PDF.".into(),
                false,
            )
            .unwrap();
        let att = vault
            .add_attachment(CHAMBER_FAMILY_ESTATE, &fam.id, &pdf_path)
            .unwrap();

        // Generate Recovery Sheet & Family Envelopes under OLD roots
        let old_kit = vault.generate_recovery_kit(None).unwrap();
        let old_shards = vault.generate_heirloom_shards(&shards_dir).unwrap();

        // Enable Touch ID KEK wrap (random KEK only; raw passphrase is NOT inside the wrap file)
        let kek = vault
            .prepare_touchid_kek_wrap("real-rekey-pass-2026")
            .unwrap();
        let raw_wrap = fs::read(vault.touchid_wrap_path()).unwrap();
        assert!(
            !raw_wrap
                .windows(b"real-rekey-pass-2026".len())
                .any(|w| w == b"real-rekey-pass-2026")
        );

        // Lock and unlock strictly via the random 32B KEK (zero passphrase needed)
        vault.lock().unwrap();
        let unlocked_status = vault.unlock_with_touchid_kek(&kek).unwrap();
        assert_eq!(unlocked_status.mode, Some(VaultMode::Real));

        // Wrong KEK MUST fail
        let mut wrong_kek = *kek;
        wrong_kek[0] ^= 0xFF;
        vault.lock().unwrap();
        assert!(vault.unlock_with_touchid_kek(&wrong_kek).is_err());
        vault.unlock_with_touchid_kek(&kek).unwrap();

        // Save pre-rekey wrap bytes to prove even restoring a stale .touchid-wrap after Re-Key fails!
        let stale_wrap_bytes = std::fs::read(vault.touchid_wrap_path()).unwrap();

        // Delete the doomed note, then run Re-Key & Compact (crypto-shredding via root rotation)
        vault
            .permanently_shred_entry(CHAMBER_INNER_HEARTH, &doomed.id)
            .unwrap();
        let summary = vault.rotate_vault_roots("real-rekey-pass-2026").unwrap();
        assert_eq!(summary.rotated_records, 2);
        assert_eq!(summary.rotated_attachments, 1);
        assert!(summary.invalidated_recovery_kit);
        assert!(!vault.has_touchid_wrap());

        // Surviving entries + attachment decrypt cleanly under new roots
        let hearth = vault.list_chamber(CHAMBER_INNER_HEARTH).unwrap();
        assert_eq!(hearth.records.len(), 1);
        assert_eq!(hearth.records[0].id, keep.id);
        let family = vault.list_chamber(CHAMBER_FAMILY_ESTATE).unwrap();
        assert_eq!(family.records.len(), 1);
        let att_bytes = vault
            .read_attachment_bytes(CHAMBER_FAMILY_ESTATE, &att.id)
            .unwrap();
        assert_eq!(att_bytes.1, b"%PDF-1.4\nHOUSE_DEED_BYTES\n%%EOF");

        // Re-unlock with passphrase works, old Touch ID wrap fails (even if restored from backup!),
        // old Recovery Sheet fails, old Family Shards recover 0 records, and Travel Decoy survives!
        vault.lock().unwrap();
        assert!(vault.unlock_with_touchid_kek(&kek).is_err());
        std::fs::write(vault.touchid_wrap_path(), &stale_wrap_bytes).unwrap();
        assert!(vault.unlock_with_touchid_kek(&kek).is_err());
        let _ = vault.delete_touchid_wrap();
        assert!(
            vault
                .recover_with_mnemonic(&old_kit.words.join(" "), "should-not-work-2026")
                .is_err()
        );
        let old_shard_paths: Vec<PathBuf> = old_shards[..3]
            .iter()
            .map(|s| PathBuf::from(&s.path))
            .collect();
        let old_heir_report = vault.verify_heir_recovery(&old_shard_paths).unwrap();
        assert_eq!(old_heir_report.recovered_bequeath_records.len(), 0);

        let decoy_status = vault.unlock("decoy-rekey-pass-2026").unwrap();
        assert_eq!(decoy_status.mode, Some(VaultMode::Decoy));

        // Forensic check passes after Re-Key & Compact
        let audit = SanctuaryVault::forensic_audit_path(&db_path).unwrap();
        assert!(audit.passed_all_forensic_checks);
    }

    #[test]
    fn high_isolation_mode_defers_pbee_materialization_and_redacts_list_bodies() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("isolation.db");
        let token_dir = dir.path().join("pbee-token");
        fs::create_dir_all(&token_dir).unwrap();

        let mut vault = SanctuaryVault::open_with_kdf(&db_path, KdfParams::fast_for_tests()).unwrap();
        vault
            .create_sanctuary("isolation-real-pass", Some("isolation-decoy-pass"))
            .unwrap();
        vault.pair_token_dir(&token_dir).unwrap();

        let tier1 = vault
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "Standard Note".into(),
                "BODY_MUST_NOT_APPEAR_IN_BULK_LIST".into(),
                false,
            )
            .unwrap();
        let split = vault
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "Split Secret".into(),
                "SPLIT_BODY_REQUIRES_EXPLICIT_OPEN".into(),
                true,
            )
            .unwrap();

        // Turn on Assume-Spyware High-Isolation Mode
        let st = vault.set_high_isolation_mode(true).unwrap();
        assert!(st.high_isolation_mode);

        // UI listing must NOT materialize PBEE (even when token dir is connected!) and must strip Tier-1 bodies
        let listed = vault.list_chamber_for_ui(CHAMBER_INNER_HEARTH).unwrap();
        assert!(listed.token_dir_connected);
        assert_eq!(listed.records.len(), 1);
        assert_eq!(listed.records[0].id, tier1.id);
        assert_eq!(listed.records[0].title, "Standard Note");
        assert!(listed.records[0].body.is_empty());
        assert_eq!(listed.detached_pbee_records.len(), 1);
        assert_eq!(listed.detached_pbee_records[0].id, split.id);

        // Bulk in-RAM memory indexing is paused
        assert!(vault.memory_overview().is_err());

        // On-demand single-record open materializes strictly 1 record cleanly
        let opened_tier1 = vault.open_record(CHAMBER_INNER_HEARTH, &tier1.id).unwrap();
        assert_eq!(opened_tier1.body, "BODY_MUST_NOT_APPEAR_IN_BULK_LIST");

        let opened_split = vault.open_record(CHAMBER_INNER_HEARTH, &split.id).unwrap();
        assert_eq!(opened_split.body, "SPLIT_BODY_REQUIRES_EXPLICIT_OPEN");
    }

    #[test]
    fn touchid_first_onboarding_and_initial_passphrase_seal() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("touchid-first.db");
        let mut vault = SanctuaryVault::open_with_kdf(&db_path, KdfParams::fast_for_tests()).unwrap();

        let kek = crate::crypto::random_touchid_kek();
        let st = vault.create_sanctuary_with_touchid_kek(&kek).unwrap();
        assert!(st.initialized);
        assert!(st.unlocked);
        assert_eq!(st.mode, Some(VaultMode::Real));
        assert!(!st.has_passphrase);
        assert!(vault.has_touchid_wrap());

        // Write an encrypted entry while hardware-only
        let saved = vault
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "First Touch ID Note".into(),
                "Saved with zero initial typing.".into(),
                false,
            )
            .unwrap();

        // Lock and verify arbitrary password fails while Touch ID KEK unlocks cleanly
        vault.lock().unwrap();
        assert!(vault.unlock("random-wrong-passphrase").is_err());

        let unlocked = vault.unlock_with_touchid_kek(&kek).unwrap();
        assert!(unlocked.unlocked);
        assert!(!unlocked.has_passphrase);
        let opened = vault.open_record(CHAMBER_INNER_HEARTH, &saved.id).unwrap();
        assert_eq!(opened.body, "Saved with zero initial typing.");

        // Add optional Backup Password later without invalidating Touch ID KEK
        let sealed = vault.set_initial_passphrase("amber cedar harbor lantern").unwrap();
        assert!(sealed.has_passphrase);
        assert!(vault.set_initial_passphrase("another-pass").is_err());

        // Both Touch ID KEK and Backup Password unlock the exact same entries
        vault.lock().unwrap();
        vault.unlock("amber cedar harbor lantern").unwrap();
        assert_eq!(
            vault.open_record(CHAMBER_INNER_HEARTH, &saved.id).unwrap().body,
            "Saved with zero initial typing."
        );
        vault.lock().unwrap();
        vault.unlock_with_touchid_kek(&kek).unwrap();
        assert_eq!(
            vault.open_record(CHAMBER_INNER_HEARTH, &saved.id).unwrap().body,
            "Saved with zero initial typing."
        );

        let audit = SanctuaryVault::forensic_audit_path(&db_path).unwrap();
        assert!(audit.passed_all_forensic_checks);
    }

    #[test]
    fn destroy_vault_crypto_shreds_and_resets_to_uninitialized() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("destroy-me.db");
        let mut vault = SanctuaryVault::open_with_kdf(&db_path, KdfParams::fast_for_tests()).unwrap();

        let kek = crate::crypto::random_touchid_kek();
        vault.create_sanctuary_with_touchid_kek(&kek).unwrap();
        vault
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "Ephemeral".into(),
                "Must vanish on destroy.".into(),
                false,
            )
            .unwrap();
        assert!(vault.has_touchid_wrap());

        let reset = vault.destroy_vault_permanently().unwrap();
        assert!(!reset.initialized);
        assert!(!reset.unlocked);
        assert!(!vault.has_touchid_wrap());
        assert!(vault.unlock_with_touchid_kek(&kek).is_err());

        // Can cleanly initialize a brand-new vault at the same path afterward
        let fresh = vault.create_sanctuary("fresh-start-pass", None).unwrap();
        assert!(fresh.initialized);
        assert!(fresh.unlocked);
    }

    #[test]
    fn encrypted_multi_turn_chat_rag_streaming_and_chatgpt_claude_import_end_to_end() {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let dir = tempdir().unwrap();
        let db_path = dir.path().join("chat-vault.db");
        let mut vault = SanctuaryVault::open_with_kdf(&db_path, KdfParams::fast_for_tests()).unwrap();
        vault.create_sanctuary("chat-master-pass", None).unwrap();

        // 1. Add a private Vault Note + synthetic PDF attachment
        let note = vault
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "Lease Agreement Notes".into(),
                "Landlord notice period is 60 days prior to renewal date.".into(),
                false,
            )
            .unwrap();
        let pdf_path = dir.path().join("lease.pdf");
        std::fs::write(
            &pdf_path,
            b"%PDF-1.4\n1 0 obj\n<< /Length 64 >>\nstream\nBT (Security deposit is $3200 held in escrow.) Tj ET\nendstream\nendobj\n%%EOF\n",
        )
        .unwrap();
        vault
            .add_attachment(CHAMBER_INNER_HEARTH, &note.id, &pdf_path)
            .unwrap();

        // 2. Start an ephemeral mock OpenAI-compatible 127.0.0.1 server
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let srv = std::thread::spawn(move || {
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = [0u8; 8192];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                if req.starts_with("GET /v1/models") {
                    let body = r#"{"data":[{"id":"qwen3-8b-mock"}]}"#;
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    let _ = stream.write_all(resp.as_bytes());
                } else {
                    assert!(req.contains("60 days"));
                    assert!(req.contains("$3200"));
                    let sse = "data: {\"choices\":[{\"delta\":{\"content\":\"Your lease requires \"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"60 days notice and $3200 deposit.\"}}]}\n\ndata: [DONE]\n\n";
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        sse.len(),
                        sse
                    );
                    let _ = stream.write_all(resp.as_bytes());
                }
            }
        });

        // 3. Create thread, prepare RAG turn, stream completion, commit reply, promote to note
        let thread = vault.create_chat_thread(None, None, true).unwrap();
        let (_pre, sys_prompt, turns, cites) = vault
            .prepare_chat_turn(&thread.id, "What is my deposit and notice period?", true, std::slice::from_ref(&note.id))
            .unwrap();
        assert_eq!(cites.len(), 2);

        let cfg = crate::local_ai::LocalAiConfig {
            ollama_port: 1,
            openai_compat_ports: vec![port],
            preferred_model: None,
        };
        let cancel = AtomicBool::new(false);
        let mut streamed = String::new();
        let comp = crate::local_ai::stream_local_chat_messages(
            &sys_prompt,
            &turns,
            &cfg,
            &cancel,
            |tok| streamed.push_str(tok),
        )
        .unwrap();
        srv.join().unwrap();
        assert_eq!(streamed, "Your lease requires 60 days notice and $3200 deposit.");

        let committed = vault
            .commit_assistant_reply(
                &thread.id,
                comp.response,
                comp.model,
                ChatInferenceTier::OnDeviceSilicon,
                cites,
                comp.cancelled,
                comp.engine,
            )
            .unwrap();
        assert_eq!(committed.thread.payload.messages.len(), 2);
        assert_eq!(committed.thread.title, "What is my deposit and notice period?");

        let promoted = vault
            .promote_chat_message_to_note(&thread.id, &committed.assistant_message.id)
            .unwrap();
        assert!(promoted.body.contains("60 days notice"));

        // 4. Import ChatGPT & Claude conversations.json into resumable threads with deduplication
        let cgpt_path = dir.path().join("chatgpt.json");
        std::fs::write(
            &cgpt_path,
            r#"[{"id":"cg-1","title":"Tax Strategy","create_time":1750000000,"current_node":"n2","mapping":{"n1":{"parent":null,"message":{"id":"m1","author":{"role":"user"},"create_time":1750000001,"content":{"parts":["Check Q4 estimated tax"]}}},"n2":{"parent":"n1","message":{"id":"m2","author":{"role":"assistant"},"create_time":1750000002,"metadata":{"model_slug":"gpt-5"},"content":{"parts":["Review safe harbor rules."]}}}}}]"#,
        )
        .unwrap();
        let s1 = vault.import_chatgpt_export(&cgpt_path).unwrap();
        assert_eq!(s1.imported, 1);
        let s1_dup = vault.import_chatgpt_export(&cgpt_path).unwrap();
        assert_eq!(s1_dup.imported, 0);
        assert_eq!(s1_dup.skipped_duplicates, 1);

        let claude_path = dir.path().join("claude.json");
        std::fs::write(
            &claude_path,
            r#"[{"uuid":"cl-1","name":"Doctor Prep","created_at":"2026-06-15T10:00:00Z","chat_messages":[{"uuid":"cm1","sender":"human","text":"Questions for cardiologist?","created_at":"2026-06-15T10:01:00Z"},{"uuid":"cm2","sender":"assistant","text":"Ask about baseline ECG and lab cadence.","created_at":"2026-06-15T10:02:00Z"}]}]"#,
        )
        .unwrap();
        let s2 = vault.import_claude_export(&claude_path).unwrap();
        assert_eq!(s2.imported, 1);
        let s2_dup = vault.import_claude_export(&claude_path).unwrap();
        assert_eq!(s2_dup.skipped_duplicates, 1);

        let (active_threads, _) = vault.list_chat_threads().unwrap();
        assert_eq!(active_threads.len(), 3);

        // Forensic check: vault passes all uniform 512B/4KiB encryption invariants!
        let audit = vault.store.forensic_audit().unwrap();
        assert!(audit.passed_all_forensic_checks);
    }

    #[test]
    fn ephemeral_chat_turn_performs_zero_sqlite_writes_and_supports_in_ram_rag() {
        let dir = tempdir().unwrap();
        let db = dir.path().join("vault.db");
        let mut vault = SanctuaryVault::open_with_kdf(&db, KdfParams::fast_for_tests()).unwrap();
        vault.create_sanctuary("sovereign-passphrase", None).unwrap();

        let note = vault
            .save_entry_full(
                CHAMBER_INNER_HEARTH,
                None,
                "Tax Residency Memo".to_string(),
                "Key date: April 15 filing deadline and Form 8840 check.".to_string(),
                false,
                Some(vec!["tax".into()]),
                None,
            )
            .unwrap();

        let (threads_before, trashed_before) = vault.list_chat_threads().unwrap();
        assert_eq!(threads_before.len(), 0);
        assert_eq!(trashed_before.len(), 0);

        let prior_history = vec![
            crate::local_ai::ChatTurn {
                role: "user".into(),
                content: "First ephemeral question".into(),
            },
            crate::local_ai::ChatTurn {
                role: "assistant".into(),
                content: "First ephemeral answer".into(),
            },
        ];

        let (sys, turns, cites) = vault
            .prepare_ephemeral_chat_turn(
                &prior_history,
                "What form is in my Tax Residency Memo?",
                true,
                std::slice::from_ref(&note.id),
            )
            .unwrap();

        assert!(sys.contains("Form 8840"));
        assert_eq!(turns.len(), 3);
        assert_eq!(turns[2].role, "user");
        assert!(!cites.is_empty());
        assert_eq!(cites[0].record_id, note.id);

        // Critical guarantee: Ephemeral Chat created ZERO SQLite chat rows!
        let (threads_after, trashed_after) = vault.list_chat_threads().unwrap();
        assert_eq!(threads_after.len(), 0);
        assert_eq!(trashed_after.len(), 0);
        let raw_db = std::fs::read(&db).unwrap();
        assert!(
            !raw_db.windows(24).any(|w| w == b"First ephemeral question"),
            "Ephemeral history must never be written to vault.db"
        );
    }

    #[test]
    fn local_auto_backup_writes_rolling_encrypted_snapshots_prunes_old_and_blocks_decoy() {
        let dir = tempdir().unwrap();
        let db = dir.path().join("vault.db");
        let backup_dir = dir.path().join("external-drive-backups");
        let mut vault = SanctuaryVault::open_with_kdf(&db, KdfParams::fast_for_tests()).unwrap();
        vault
            .create_sanctuary("real-passphrase-123", Some("decoy-passphrase-456"))
            .unwrap();
        vault
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "Secret Sovereign Plan".to_string(),
                "Never leaked in plaintext to local auto-backup.".to_string(),
                false,
            )
            .unwrap();

        let (st, rep1) = vault.set_local_backup_dir(&backup_dir).unwrap();
        assert_eq!(
            st.local_backup_dir.as_deref(),
            Some(backup_dir.to_string_lossy().as_ref())
        );
        assert!(st.local_backup_last_utc.is_some());
        assert!(rep1.bytes > 0);
        assert_eq!(rep1.kept_snapshots, 1);
        let latest = backup_dir.join("Vahren-Latest.vahren-vault");
        assert!(latest.exists());
        assert!(SanctuaryVault::verify_vault_snapshot_file(&latest).unwrap());

        // Zero plaintext leak in snapshot bytes
        let snap_bytes = std::fs::read(&latest).unwrap();
        assert!(
            !snap_bytes
                .windows(21)
                .any(|w| w == b"Secret Sovereign Plan")
        );

        // Run 6 additional backups and verify rolling retention caps at 5 stamped files
        for _ in 0..6 {
            let rep = vault.run_local_auto_backup().unwrap();
            assert!(rep.kept_snapshots <= 5);
        }
        let stamped_count = std::fs::read_dir(&backup_dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("Vahren-AutoBackup-")
            })
            .count();
        assert_eq!(stamped_count, 5);

        // Travel Decoy mode must be strictly rejected from running or configuring local auto-backup
        vault.lock().unwrap();
        vault.unlock("decoy-passphrase-456").unwrap();
        assert!(vault.run_local_auto_backup().is_err());
        assert!(vault.set_local_backup_dir(&backup_dir).is_err());
    }

    type MockIphoneSlots = std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, Vec<u8>>>>;
    type MockIphoneServer = (
        String,
        MockIphoneSlots,
        std::sync::Arc<std::sync::atomic::AtomicUsize>,
        std::sync::Arc<std::sync::atomic::AtomicBool>,
    );

    /// Spins up a mock keyed-BLAKE3 authenticated iPhone presence server on loopback.
    fn spawn_mock_authenticated_iphone(auth_key: [u8; 32]) -> MockIphoneServer {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
        use std::sync::{Arc, Mutex};

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let slots: Arc<Mutex<std::collections::HashMap<String, Vec<u8>>>> =
            Arc::new(Mutex::new(std::collections::HashMap::new()));
        let get_hits = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));

        let bg_slots = slots.clone();
        let bg_hits = get_hits.clone();
        let bg_stop = stop.clone();
        std::thread::spawn(move || {
            while !bg_stop.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
                        let mut raw = Vec::new();
                        let mut buf = [0u8; 4096];
                        let header_end = loop {
                            match stream.read(&mut buf) {
                                Ok(0) | Err(_) => break None,
                                Ok(n) => {
                                    raw.extend_from_slice(&buf[..n]);
                                    if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                                        break Some(pos);
                                    }
                                }
                            }
                        };
                        let Some(header_end) = header_end else { continue };
                        let hdr = String::from_utf8_lossy(&raw[..header_end]).to_string();
                        let mut lines = hdr.lines();
                        let first = lines.next().unwrap_or("");
                        let mut parts = first.split_whitespace();
                        let method = parts.next().unwrap_or("").to_string();
                        let path = parts.next().unwrap_or("").to_string();
                        let mut content_len = 0usize;
                        let mut pair_ts: Option<u64> = None;
                        let mut pair_mac: Option<String> = None;
                        for line in lines {
                            if let Some((k, v)) = line.split_once(':') {
                                let kl = k.trim().to_ascii_lowercase();
                                if kl == "content-length" {
                                    content_len = v.trim().parse().unwrap_or(0);
                                } else if kl == "x-vahren-pair-ts" {
                                    pair_ts = v.trim().parse().ok();
                                } else if kl == "x-vahren-pair-auth" {
                                    pair_mac = Some(v.trim().to_string());
                                }
                            }
                        }
                        let body_start = header_end + 4;
                        while raw.len() < body_start + content_len {
                            match stream.read(&mut buf) {
                                Ok(0) | Err(_) => break,
                                Ok(n) => raw.extend_from_slice(&buf[..n]),
                            }
                        }
                        let body = &raw[body_start..raw.len().min(body_start + content_len)];
                        let now = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap()
                            .as_secs();
                        let authed = match (pair_ts, pair_mac.as_deref()) {
                            (Some(ts), Some(mac)) => crate::pbee_remote::verify_pair_auth_mac(
                                &auth_key, &method, &path, ts, now, body, mac,
                            ),
                            _ => false,
                        };
                        if !authed {
                            let _ = stream.write_all(b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 12\r\nConnection: close\r\n\r\nUnauthorized");
                            continue;
                        }
                        let resp_mac = crate::pbee_remote::compute_pair_resp_mac(
                            &auth_key,
                            &method,
                            &path,
                            pair_ts.unwrap(),
                            pair_mac.as_deref().unwrap(),
                        );
                        if method == "GET" && path == "/v1/health" {
                            let hdr = format!(
                                "HTTP/1.1 200 OK\r\nContent-Length: 11\r\nX-Vahren-Pair-Resp: {resp_mac}\r\nConnection: close\r\n\r\n{{\"ok\":true}}"
                            );
                            let _ = stream.write_all(hdr.as_bytes());
                        } else if let Some(slot) = path.strip_prefix("/v1/pbee/") {
                            if method == "PUT" {
                                bg_slots.lock().unwrap().insert(slot.to_string(), body.to_vec());
                                let hdr = format!(
                                    "HTTP/1.1 201 Created\r\nContent-Length: 2\r\nX-Vahren-Pair-Resp: {resp_mac}\r\nConnection: close\r\n\r\nOK"
                                );
                                let _ = stream.write_all(hdr.as_bytes());
                            } else if method == "GET" {
                                bg_hits.fetch_add(1, Ordering::SeqCst);
                                if let Some(val) = bg_slots.lock().unwrap().get(slot).cloned() {
                                    let hdr = format!(
                                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nX-Vahren-Pair-Resp: {resp_mac}\r\nConnection: close\r\n\r\n",
                                        val.len()
                                    );
                                    let _ = stream.write_all(hdr.as_bytes());
                                    let _ = stream.write_all(&val);
                                } else {
                                    let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\nConnection: close\r\n\r\nNot Found");
                                }
                            } else if method == "DELETE" {
                                bg_slots.lock().unwrap().remove(slot);
                                let hdr = format!(
                                    "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nX-Vahren-Pair-Resp: {resp_mac}\r\nConnection: close\r\n\r\nOK"
                                );
                                let _ = stream.write_all(hdr.as_bytes());
                            }
                        } else {
                            let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\nConnection: close\r\n\r\nNot Found");
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(std::time::Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
        });
        (format!("http://127.0.0.1:{}", addr.port()), slots, get_hits, stop)
    }

    #[test]
    fn pbee_remote_auth_rejects_missing_or_tampered_mac_and_stale_timestamp() {
        let key = [0x42u8; 32];
        let now = 1_760_000_000u64;
        let mac = crate::pbee_remote::compute_pair_auth_mac(
            &key,
            "PUT",
            "/v1/pbee/abcdef",
            now,
            b"secret-share",
        );
        assert!(crate::pbee_remote::verify_pair_auth_mac(
            &key,
            "PUT",
            "/v1/pbee/abcdef",
            now,
            now + 10,
            b"secret-share",
            &mac
        ));
        assert!(!crate::pbee_remote::verify_pair_auth_mac(
            &key,
            "PUT",
            "/v1/pbee/abcdef",
            now,
            now + 10,
            b"tampered-share",
            &mac
        ));
        assert!(!crate::pbee_remote::verify_pair_auth_mac(
            &key,
            "PUT",
            "/v1/pbee/abcdef",
            now,
            now + 120,
            b"secret-share",
            &mac
        ));
        let wrong_key = [0x99u8; 32];
        assert!(!crate::pbee_remote::verify_pair_auth_mac(
            &wrong_key,
            "PUT",
            "/v1/pbee/abcdef",
            now,
            now,
            b"secret-share",
            &mac
        ));
    }

    #[test]
    fn onboarding_phone_link_and_chat_pbee_split_with_offline_queue_and_ephemeral_zero_writes() {
        use std::io::{Read, Write};
        use std::net::TcpStream;
        use std::sync::atomic::Ordering;

        let dir = tempdir().unwrap();
        let db = dir.path().join("vault.db");
        let mut vault = SanctuaryVault::open_with_kdf(&db, KdfParams::fast_for_tests()).unwrap();
        vault.create_sanctuary("max-security-passphrase", None).unwrap();

        // 1. Start unified 1-scan onboarding server on loopback
        let bundle = vault.build_local_transfer_bundle().unwrap();
        let handle =
            crate::transfer::start_onboarding_phone_link_server(bundle, 60, Some("127.0.0.1"))
                .unwrap();
        assert!(handle.offer.uri.starts_with("vahren://pair-max?"));
        let auth_hex = handle.pairing_auth_key_hex().unwrap();
        let auth_key = crate::pbee_remote::parse_pairing_auth_key_hex(&auth_hex).unwrap();

        // Start authenticated mock iPhone presence server
        let (iphone_url, slots, get_hits, stop_iphone) = spawn_mock_authenticated_iphone(auth_key);

        // Unauthenticated probe MUST fail against authenticated iPhone
        assert!(!crate::pbee_remote::probe_remote_presence(&iphone_url));
        assert!(crate::pbee_remote::probe_remote_presence_with_auth(
            &iphone_url,
            Some(&auth_key)
        ));

        // Simulate iPhone claiming /v1/onboard/claim with valid transfer proof
        let url_part = handle.offer.endpoint_url.strip_prefix("http://").unwrap();
        let k_param = handle
            .offer
            .uri
            .split("&k=")
            .nth(1)
            .unwrap()
            .to_string();
        // Derive proof using the base64url key from QR URI
        fn decode_b64url(s: &str) -> Vec<u8> {
            let mut out = Vec::new();
            let mut buf: u32 = 0;
            let mut bits: u8 = 0;
            for b in s.bytes() {
                let v = match b {
                    b'A'..=b'Z' => b - b'A',
                    b'a'..=b'z' => b - b'a' + 26,
                    b'0'..=b'9' => b - b'0' + 52,
                    b'-' | b'+' => 62,
                    b'_' | b'/' => 63,
                    _ => continue,
                };
                buf = (buf << 6) | (v as u32);
                bits += 6;
                if bits >= 8 {
                    bits -= 8;
                    out.push(((buf >> bits) & 0xff) as u8);
                }
            }
            out
        }
        let key_bytes = decode_b64url(&k_param);
        let mut transfer_key = [0u8; 32];
        transfer_key.copy_from_slice(&key_bytes);
        let proof_hex =
            crate::transfer::compute_transfer_proof_hex(&transfer_key, &handle.offer.session_id);
        let claim_body = serde_json::json!({
            "session_id": handle.offer.session_id,
            "proof_hex": proof_hex,
            "companion_id": "iphone-abc123",
            "companion_name": "Vahren-abc123",
            "presence_url": iphone_url,
        })
        .to_string();
        let mut stream = TcpStream::connect(url_part).unwrap();
        let http_req = format!(
            "POST /v1/onboard/claim HTTP/1.1\r\nHost: {url_part}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{claim_body}",
            claim_body.len()
        );
        stream.write_all(http_req.as_bytes()).unwrap();
        let mut resp_buf = Vec::new();
        stream.read_to_end(&mut resp_buf).unwrap();
        let resp_str = String::from_utf8_lossy(&resp_buf);
        assert!(resp_str.starts_with("HTTP/1.1 200"));

        let status = handle.status();
        assert!(status.claimed);
        let claimed = status.claimed_companion.unwrap();
        assert_eq!(claimed.companion_name, "Vahren-abc123");

        // Complete Max Security onboarding on Mac
        let st = vault
            .complete_onboarding_phone_link(
                &claimed.companion_id,
                &claimed.companion_name,
                &claimed.presence_url,
                &auth_hex,
            )
            .unwrap();
        assert!(st.high_isolation_mode);
        assert!(st.default_pbee_split);
        assert!(st.pairing_authenticated);
        assert!(st.token_dir_connected);

        // 2. Saved AI Chat Thread splits 2-of-2 with iPhone AND uses per-thread RAM lease
        let thread = vault.create_chat_thread(None, None, false).unwrap();
        assert!(thread.pbee_sealed);
        assert_eq!(slots.lock().unwrap().len(), 1);

        let (t2, _, _, _) = vault
            .prepare_chat_turn_with_fallback(&thread.id, "Sensitive legal draft", false, &[], false)
            .unwrap();
        assert!(t2.pbee_sealed);
        let res = vault
            .commit_assistant_reply(
                &thread.id,
                "Grounded private answer".into(),
                "qwen3".into(),
                ChatInferenceTier::OnDeviceSilicon,
                Vec::new(),
                false,
                "llama-server".into(),
            )
            .unwrap();
        assert!(res.thread.pbee_sealed);
        // Per-thread RAM lease means zero extra GET approval prompts while actively chatting!
        assert_eq!(get_hits.load(Ordering::SeqCst), 0);

        // Listing chats in High-Isolation mode must NOT materialize PBEE chat from iPhone
        let (active_chats, _) = vault.list_chat_threads().unwrap();
        assert_eq!(active_chats.len(), 1);
        assert!(active_chats[0].pbee_sealed);
        assert_eq!(get_hits.load(Ordering::SeqCst), 0);

        // Scrubbing lease + reopening triggers exactly 1 iPhone GET approval
        vault.clear_chat_leases();
        let reopened = vault.open_chat_thread(&thread.id).unwrap();
        assert_eq!(reopened.payload.messages.len(), 2);
        assert_eq!(get_hits.load(Ordering::SeqCst), 1);

        // 3. Ephemeral Chat still writes 0 SQLite rows and 0 new iPhone slots
        let slots_before_eph = slots.lock().unwrap().len();
        let (_, turns, _) = vault
            .prepare_ephemeral_chat_turn(&[], "Ghost question", false, &[])
            .unwrap();
        assert_eq!(turns.len(), 1);
        assert_eq!(slots.lock().unwrap().len(), slots_before_eph);

        // 4. Take iPhone offline -> strict mode refuses silent downgrade, explicit fallback queues upgrade
        stop_iphone.store(true, Ordering::SeqCst);
        std::thread::sleep(std::time::Duration::from_millis(30));
        let err = vault
            .create_chat_thread_with_fallback(None, None, false, false)
            .unwrap_err();
        assert!(err.starts_with("IPHONE_OFFLINE_CHOICE:"));

        let fallback_thread = vault
            .create_chat_thread_with_fallback(None, None, false, true)
            .unwrap();
        assert!(!fallback_thread.pbee_sealed);
        assert_eq!(vault.status().unwrap().pending_pbee_upgrade_count, 1);

        // Bring a new authenticated iPhone online, re-point, and verify 1-click upgrade clears queue
        let (iphone_url2, slots2, _, stop_iphone2) = spawn_mock_authenticated_iphone(auth_key);
        vault
            .complete_onboarding_phone_link("iphone-abc123", "Vahren-abc123", &iphone_url2, &auth_hex)
            .unwrap();
        let upgraded = vault.upgrade_pending_pbee_records().unwrap();
        assert_eq!(upgraded, 1);
        assert_eq!(vault.status().unwrap().pending_pbee_upgrade_count, 0);
        assert_eq!(slots2.lock().unwrap().len(), 1);
        stop_iphone2.store(true, Ordering::SeqCst);
    }

    #[test]
    fn promote_chat_message_preserves_2of2_pbee_uses_active_lease_and_queues_when_offline() {
        use std::sync::atomic::Ordering;

        let dir = tempdir().unwrap();
        let db = dir.path().join("vault.db");
        let mut vault = SanctuaryVault::open_with_kdf(&db, KdfParams::fast_for_tests()).unwrap();
        vault.create_sanctuary("promote-pbee-pass", None).unwrap();

        let auth_key = [0x42u8; 32];
        let auth_hex: String = auth_key.iter().map(|b| format!("{b:02x}")).collect();
        let (iphone_url, slots, get_hits, stop_iphone) = spawn_mock_authenticated_iphone(auth_key);

        vault
            .complete_onboarding_phone_link("iphone-prom1", "Vahren-prom1", &iphone_url, &auth_hex)
            .unwrap();

        // Create a 2-of-2 chat thread and commit an assistant reply
        let thread = vault.create_chat_thread(None, None, false).unwrap();
        assert!(thread.pbee_sealed);
        vault
            .prepare_chat_turn_with_fallback(&thread.id, "Draft key clauses", false, &[], false)
            .unwrap();
        let reply = vault
            .commit_assistant_reply(
                &thread.id,
                "Clause 1: single-trigger acceleration.".into(),
                "gemma-4".into(),
                ChatInferenceTier::OnDeviceSilicon,
                Vec::new(),
                false,
                "llama-server".into(),
            )
            .unwrap();
        let msg_id = reply.thread.payload.messages.last().unwrap().id.clone();
        assert_eq!(get_hits.load(Ordering::SeqCst), 0);

        // 1. Promote while iPhone is connected: MUST reuse RAM lease (0 GET prompts) AND seal 2-of-2!
        let promoted = vault
            .promote_chat_message_to_note(&thread.id, &msg_id)
            .unwrap();
        assert!(
            promoted.pbee_sealed,
            "promoted note from 2-of-2 chat must remain 2-of-2 PBEE sealed"
        );
        assert_eq!(
            get_hits.load(Ordering::SeqCst),
            0,
            "promote must reuse active chat lease without prompting iPhone a second time"
        );
        assert_eq!(slots.lock().unwrap().len(), 2); // 1 chat slot + 1 promoted note slot

        // 2. Take iPhone offline -> promote again (still in RAM lease) -> saves locally & queues upgrade!
        stop_iphone.store(true, Ordering::SeqCst);
        std::thread::sleep(std::time::Duration::from_millis(30));
        let promoted_offline = vault
            .promote_chat_message_to_note(&thread.id, &msg_id)
            .unwrap();
        assert!(!promoted_offline.pbee_sealed);
        assert_eq!(vault.status().unwrap().pending_pbee_upgrade_count, 1);

        // 3. Rapid lock/unlock cycles preserve queued upgrades cleanly and scrub chat leases
        for _ in 0..3 {
            vault.lock().unwrap();
            vault.unlock("promote-pbee-pass").unwrap();
        }
        assert_eq!(vault.status().unwrap().pending_pbee_upgrade_count, 1);

        // Reconnect iPhone and verify queued promoted note upgrades cleanly to 2-of-2
        let (iphone_url2, slots2, _, stop_iphone2) = spawn_mock_authenticated_iphone(auth_key);
        vault
            .complete_onboarding_phone_link("iphone-prom1", "Vahren-prom1", &iphone_url2, &auth_hex)
            .unwrap();
        let upgraded = vault.upgrade_pending_pbee_records().unwrap();
        assert_eq!(upgraded, 1);
        assert_eq!(vault.status().unwrap().pending_pbee_upgrade_count, 0);
        assert_eq!(slots2.lock().unwrap().len(), 1);
        stop_iphone2.store(true, Ordering::SeqCst);
    }
}
