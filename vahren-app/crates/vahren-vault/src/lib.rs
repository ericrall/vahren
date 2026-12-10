//! `vahren-vault` — Deep, zero-plaintext local-first sanctuary engine for Vahren `v0.1`.
//!
//! Exposes a single cohesive interface [`SanctuaryVault`] consumed by both the native Tauri v2
//! desktop shell and automated cryptographic/persistence integration tests.

#![forbid(unsafe_code)]

pub mod crypto;
pub mod export;
pub mod heirloom;
pub mod local_ai;
pub mod store;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::crypto::{
    CHAMBER_DECOY_NOTES, CHAMBER_DECOY_PACKING, CHAMBER_DECOY_RECIPES, CHAMBER_FAMILY_ESTATE,
    CHAMBER_INNER_HEARTH, KdfParams, UnlockedKeys, VaultMode,
};
use crate::export::{SovereignExportSummary, export_json_to_path, export_markdown_to_path};
use crate::heirloom::{
    ExportedShardSummary, HeirRecoveryReport, generate_heirloom_shard_files,
    verify_heir_recovery_from_files,
};
use crate::local_ai::{LocalAiConfig, LocalAiStatus, generate_quiet_reflection, probe_local_ai};
use crate::store::{
    AiReflection, EncryptedStore, JournalRecord, ListRecordsResult, RawDiskProof, RecordDraft,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultStatus {
    pub db_path: String,
    pub initialized: bool,
    pub unlocked: bool,
    pub mode: Option<VaultMode>,
    pub paired_token_dir: Option<String>,
    pub token_dir_connected: bool,
    pub kdf_summary: String,
}

/// Deep module orchestrating encrypted storage, volatile key lifecycle, two-location Tier-0 PBEE,
/// real 3-of-5 `GF(256)` Shamir Heirloom recovery, loopback-only local AI, and sovereign exports.
pub struct SanctuaryVault {
    store: EncryptedStore,
    keys: Option<UnlockedKeys>,
    kdf: KdfParams,
    ai_config: LocalAiConfig,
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
        })
    }

    pub fn set_ai_config(&mut self, config: LocalAiConfig) {
        self.ai_config = config;
    }

    pub fn status(&self) -> Result<VaultStatus, String> {
        let initialized = self.store.is_initialized()?;
        let paired_dir = self.store.paired_token_dir()?;
        let token_dir_connected = paired_dir
            .as_ref()
            .map(|d| d.exists() && d.is_dir())
            .unwrap_or(false);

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

        // Never expose paired token folder details while in Decoy mode (zero coercion tell!).
        let visible_token_dir = match self.keys.as_ref().map(|k| k.mode) {
            Some(VaultMode::Decoy) => None,
            _ => paired_dir.map(|d| d.display().to_string()),
        };

        Ok(VaultStatus {
            db_path: self.store.db_path().display().to_string(),
            initialized,
            unlocked: self.keys.is_some(),
            mode: self.keys.as_ref().map(|k| k.mode),
            paired_token_dir: visible_token_dir,
            token_dir_connected: match self.keys.as_ref().map(|k| k.mode) {
                Some(VaultMode::Decoy) => false,
                _ => token_dir_connected,
            },
            kdf_summary,
        })
    }

    /// Initializes a brand-new sanctuary on disk and leaves it unlocked in `Real` mode.
    pub fn create_sanctuary(
        &mut self,
        real_passphrase: &str,
        decoy_passphrase: Option<&str>,
    ) -> Result<VaultStatus, String> {
        let keys = self
            .store
            .initialize_vault(real_passphrase, decoy_passphrase, self.kdf)?;
        self.keys = Some(keys);
        self.status()
    }

    /// Unlocks Slot 0 (Real) or Slot 1 (Decoy) via Argon2id.
    pub fn unlock(&mut self, passphrase: &str) -> Result<VaultStatus, String> {
        let keys = self.store.unlock(passphrase)?;
        self.keys = Some(keys);
        self.status()
    }

    /// Immediately drops and deterministically zeroizes (`ZeroizeOnDrop`) all in-RAM root keys.
    pub fn lock(&mut self) -> Result<VaultStatus, String> {
        self.keys = None;
        self.status()
    }

    /// Configures or rotates the Travel Decoy passphrase (Slot 1) while unlocked in `Real` mode.
    pub fn configure_decoy_passphrase(
        &mut self,
        current_real_passphrase: &str,
        decoy_passphrase: &str,
    ) -> Result<(), String> {
        let keys = self.require_real_keys()?;
        let _ = keys;
        self.store
            .configure_decoy_passphrase(current_real_passphrase, decoy_passphrase, self.kdf)
    }

    /// Pairs a physical USB drive, external volume, or separate folder for Tier-0 PBEE splitting.
    pub fn pair_token_dir(&mut self, dir: impl AsRef<Path>) -> Result<VaultStatus, String> {
        self.require_real_keys()?;
        let dir = dir.as_ref();
        if !dir.exists() || !dir.is_dir() {
            return Err(format!("Selected token path is not a folder: {}", dir.display()));
        }
        self.store
            .set_setting("pbee_token_dir", &dir.display().to_string())?;
        self.status()
    }

    /// Detaches the configured PBEE token directory setting.
    pub fn detach_token_dir(&mut self) -> Result<VaultStatus, String> {
        self.require_real_keys()?;
        self.store.delete_setting("pbee_token_dir")?;
        self.status()
    }

    pub fn list_chamber(&self, chamber: &str) -> Result<ListRecordsResult, String> {
        let keys = self.require_unlocked_keys()?;
        validate_chamber_for_mode(keys.mode, chamber)?;
        self.store.list_records(keys, chamber)
    }

    pub fn save_entry(
        &self,
        chamber: &str,
        existing_id: Option<&str>,
        title: String,
        body: String,
        use_pbee: bool,
    ) -> Result<JournalRecord, String> {
        let keys = self.require_unlocked_keys()?;
        validate_chamber_for_mode(keys.mode, chamber)?;

        // Preserve existing AI reflections when editing an entry's text.
        let reflections: Vec<AiReflection> = if let Some(id) = existing_id {
            self.store
                .load_single_record(keys, chamber, id)
                .ok()
                .flatten()
                .map(|r| r.reflections)
                .unwrap_or_default()
        } else {
            Vec::new()
        };

        self.store.upsert_record(
            keys,
            RecordDraft {
                chamber,
                existing_id,
                title,
                body,
                use_pbee,
                reflections,
            },
        )
    }

    pub fn delete_entry(&self, chamber: &str, record_id: &str) -> Result<bool, String> {
        let keys = self.require_unlocked_keys()?;
        validate_chamber_for_mode(keys.mode, chamber)?;
        self.store.delete_record(keys, chamber, record_id)
    }

    pub fn inspect_disk_proof(&self, chamber: &str, record_id: &str) -> Result<RawDiskProof, String> {
        let keys = self.require_unlocked_keys()?;
        validate_chamber_for_mode(keys.mode, chamber)?;
        self.store.inspect_raw_disk_proof(keys, chamber, record_id)
    }

    pub fn probe_local_ai(&self) -> LocalAiStatus {
        probe_local_ai(&self.ai_config)
    }

    /// Runs an opt-in private local reflection on an existing entry and persists it encrypted.
    pub fn reflect_on_entry(
        &self,
        chamber: &str,
        record_id: &str,
    ) -> Result<JournalRecord, String> {
        let keys = self.require_unlocked_keys()?;
        validate_chamber_for_mode(keys.mode, chamber)?;
        let mut rec = self
            .store
            .load_single_record(keys, chamber, record_id)?
            .ok_or_else(|| "Entry not found or PBEE token disconnected".to_string())?;

        let reflection = generate_quiet_reflection(&rec.title, &rec.body, &self.ai_config)?;
        rec.reflections.push(reflection);

        self.store.upsert_record(
            keys,
            RecordDraft {
                chamber,
                existing_id: Some(&rec.id),
                title: rec.title,
                body: rec.body,
                use_pbee: rec.pbee_sealed,
                reflections: rec.reflections,
            },
        )
    }

    /// Generates 5 real checksummed `GF(256)` Shamir `.vahren-shard` files from `estate_root` ONLY.
    pub fn generate_heirloom_shards(
        &self,
        output_dir: impl AsRef<Path>,
    ) -> Result<Vec<ExportedShardSummary>, String> {
        let keys = self.require_real_keys()?;
        generate_heirloom_shard_files(&keys.secondary_root, output_dir.as_ref())
    }

    /// Independently verifies heir recovery directly from >= 3 `.vahren-shard` files on disk,
    /// decrypting `family-estate` (`BEQUEATH`) records while proving `inner-hearth` (`INCINERATE`)
    /// entries remain cryptographically unreadable.
    pub fn verify_heir_recovery(
        &self,
        shard_paths: &[PathBuf],
    ) -> Result<HeirRecoveryReport, String> {
        verify_heir_recovery_from_files(&self.store, shard_paths)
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

    fn require_unlocked_keys(&self) -> Result<&UnlockedKeys, String> {
        self.keys
            .as_ref()
            .ok_or_else(|| "Sanctuary is locked — enter passphrase to unlock".to_string())
    }

    fn require_real_keys(&self) -> Result<&UnlockedKeys, String> {
        let keys = self.require_unlocked_keys()?;
        if keys.mode != VaultMode::Real {
            return Err("Operation unavailable in current session".into());
        }
        Ok(keys)
    }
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
    fn zero_plaintext_on_disk_and_bucket_padding_enforced() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("vault.db");

        let mut vault = SanctuaryVault::open_with_kdf(&db_path, KdfParams::fast_for_tests()).unwrap();
        vault
            .create_sanctuary("sovereign-passphrase-2026", None)
            .unwrap();

        let secret_title = "CONFIDENTIAL_THERAPY_REFLECTION_9941";
        let secret_body = "My unguarded private admission that must NEVER appear in vault.db!";
        let rec = vault
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                secret_title.into(),
                secret_body.into(),
                false,
            )
            .unwrap();

        // Check raw disk proof shows >= 512-byte bucket + Poly1305 tag (528 bytes)
        let proof = vault
            .inspect_disk_proof(CHAMBER_INNER_HEARTH, &rec.id)
            .unwrap();
        assert_eq!(proof.blob_bytes % 512, 16); // 512-byte bucket + 16-byte AEAD tag
        assert!(!proof.pbee_sealed);

        // Lock and close so WAL flushes cleanly, then scan EVERY file in vault directory for plaintext leaks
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
        assert!(!contains_subslice(&all_disk_bytes, CHAMBER_INNER_HEARTH.as_bytes()));
        assert!(!contains_subslice(&all_disk_bytes, CHAMBER_FAMILY_ESTATE.as_bytes()));
    }

    #[test]
    fn dual_slot_plausible_deniability_and_decoy_isolation() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("vault.db");

        let mut vault = SanctuaryVault::open_with_kdf(&db_path, KdfParams::fast_for_tests()).unwrap();
        vault
            .create_sanctuary("real-sanctuary-secret", Some("travel-decoy-border"))
            .unwrap();

        // Verify both header slots have identical ciphertext lengths (zero structural tell)
        let slot0 = vault.store.read_header_slot(0).unwrap().unwrap();
        let slot1 = vault.store.read_header_slot(1).unwrap().unwrap();
        assert_eq!(slot0.wrapped_root.len(), SEALED_HEADER_LEN);
        assert_eq!(slot1.wrapped_root.len(), SEALED_HEADER_LEN);

        // Save a sensitive real entry
        vault
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "Real Private Thought".into(),
                "Never show under border coercion.".into(),
                false,
            )
            .unwrap();

        // Lock and unlock with Decoy passphrase
        vault.lock().unwrap();
        let decoy_status = vault.unlock("travel-decoy-border").unwrap();
        assert_eq!(decoy_status.mode, Some(VaultMode::Decoy));

        // Real chambers are completely rejected in Decoy mode
        assert!(vault.list_chamber(CHAMBER_INNER_HEARTH).is_err());
        assert!(vault.list_chamber(CHAMBER_FAMILY_ESTATE).is_err());

        // Benign seeded Decoy folders are present and editable
        let notes = vault.list_chamber(CHAMBER_DECOY_NOTES).unwrap();
        assert_eq!(notes.records.len(), 1);
        vault
            .save_entry(
                CHAMBER_DECOY_NOTES,
                None,
                "Airport Coffee Receipt".into(),
                "$6.50 latte at Gate B12".into(),
                false,
            )
            .unwrap();

        // Exporting in Decoy mode MUST export zero real entries
        let decoy_export = dir.path().join("decoy-export.md");
        vault.export_markdown_to_file(&decoy_export).unwrap();
        let exported_text = fs::read_to_string(&decoy_export).unwrap();
        assert!(exported_text.contains("Airport Coffee Receipt"));
        assert!(!exported_text.contains("Real Private Thought"));
        assert!(!exported_text.contains("Vahren Sanctuary"));

        // Wrong passphrase fails cleanly
        vault.lock().unwrap();
        assert!(vault.unlock("totally-wrong-pw").is_err());
    }

    #[test]
    fn pbee_two_location_disk_split_enforces_physical_token_presence() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("vault.db");
        let usb_token_dir = dir.path().join("usb-home-box-token");
        let usb_detached_dir = dir.path().join("usb-unplugged-somewhere-else");
        fs::create_dir_all(&usb_token_dir).unwrap();

        let mut vault = SanctuaryVault::open_with_kdf(&db_path, KdfParams::fast_for_tests()).unwrap();
        vault
            .create_sanctuary("pbee-passphrase-test", None)
            .unwrap();
        vault.pair_token_dir(&usb_token_dir).unwrap();

        let rec = vault
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "Tier-0 PBEE Entry".into(),
                "Exists only when USB token share S_token is physically present.".into(),
                true,
            )
            .unwrap();
        assert!(rec.pbee_sealed);

        // Verify .vtoken share file actually exists on the paired USB directory
        let token_file = crypto::token_share_path(&usb_token_dir, &rec.id);
        assert!(token_file.exists());

        // While connected, materialization succeeds cleanly
        let listed = vault.list_chamber(CHAMBER_INNER_HEARTH).unwrap();
        assert_eq!(listed.records.len(), 1);
        assert_eq!(listed.detached_pbee_records.len(), 0);
        assert_eq!(listed.records[0].title, "Tier-0 PBEE Entry");

        // Unplug USB drive (rename folder away) -> record becomes mathematically unrecoverable!
        fs::rename(&usb_token_dir, &usb_detached_dir).unwrap();
        let detached_list = vault.list_chamber(CHAMBER_INNER_HEARTH).unwrap();
        assert!(!detached_list.token_dir_connected);
        assert_eq!(detached_list.records.len(), 0);
        assert_eq!(detached_list.detached_pbee_records.len(), 1);
        assert_eq!(detached_list.detached_pbee_records[0].id, rec.id);

        // Reconnect USB drive -> entry materializes cleanly again!
        fs::rename(&usb_detached_dir, &usb_token_dir).unwrap();
        let reconnected = vault.list_chamber(CHAMBER_INNER_HEARTH).unwrap();
        assert!(reconnected.token_dir_connected);
        assert_eq!(reconnected.records.len(), 1);
        assert_eq!(
            reconnected.records[0].body,
            "Exists only when USB token share S_token is physically present."
        );
    }

    #[test]
    fn heirloom_3_of_5_shamir_unlocks_bequeath_only_and_cryptographically_incinerates_hearth() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("vault.db");
        let shards_dir = dir.path().join("heirloom-shards");

        let mut vault = SanctuaryVault::open_with_kdf(&db_path, KdfParams::fast_for_tests()).unwrap();
        vault
            .create_sanctuary("mortality-proof-passphrase", None)
            .unwrap();

        // Write 2 private Inner Hearth entries (INCINERATE) + 2 Family Estate entries (BEQUEATH)
        vault
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "Private Secret #1".into(),
                "Dies cleanly with me — never derivable from Estate Root.".into(),
                false,
            )
            .unwrap();
        vault
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "Private Secret #2".into(),
                "Also cryptographically isolated.".into(),
                false,
            )
            .unwrap();
        vault
            .save_entry(
                CHAMBER_FAMILY_ESTATE,
                None,
                "Household Financial Map & Home Deed".into(),
                "Mortgage account, insurance contacts, and deed location for Maya.".into(),
                false,
            )
            .unwrap();
        vault
            .save_entry(
                CHAMBER_FAMILY_ESTATE,
                None,
                "Farewell Letter to Family".into(),
                "Everything I want you to know.".into(),
                false,
            )
            .unwrap();

        // Generate 5 real .vahren-shard files on disk
        let summaries = vault.generate_heirloom_shards(&shards_dir).unwrap();
        assert_eq!(summaries.len(), 5);

        // Lock the sanctuary completely (no passphrase in RAM!)
        vault.lock().unwrap();

        let paths: Vec<PathBuf> = summaries.iter().map(|s| PathBuf::from(&s.path)).collect();

        // 2 shards MUST fail (information-theoretically zero leakage)
        assert!(vault.verify_heir_recovery(&paths[0..2]).is_err());

        // Any 3 shards (e.g. shards 1, 3, 5) MUST unlock ONLY the 2 BEQUEATH records
        // and leave BOTH Inner Hearth INCINERATE records cryptographically unreadable!
        let quorum = vec![paths[0].clone(), paths[2].clone(), paths[4].clone()];
        let report = vault.verify_heir_recovery(&quorum).unwrap();
        assert_eq!(report.recovered_bequeath_records.len(), 2);
        assert_eq!(report.unreadable_private_records_count, 2);

        let titles: Vec<&str> = report
            .recovered_bequeath_records
            .iter()
            .map(|r| r.title.as_str())
            .collect();
        assert!(titles.contains(&"Household Financial Map & Home Deed"));
        assert!(titles.contains(&"Farewell Letter to Family"));
        assert!(!titles.contains(&"Private Secret #1"));
        assert!(!titles.contains(&"Private Secret #2"));
    }

    #[test]
    fn loopback_local_ai_detects_ollama_and_falls_back_honestly() {
        // 1. Offline fallback when unused ephemeral ports are probed
        let offline_cfg = LocalAiConfig {
            ollama_port: 1,
            openai_compat_ports: vec![2],
            preferred_model: None,
        };
        let status = probe_local_ai(&offline_cfg);
        assert!(!status.available);
        assert_eq!(status.kind, local_ai::LocalAiKind::OfflinePrompts);

        // 2. Real mock Ollama server on 127.0.0.1:0
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();

        let server = thread::spawn(move || {
            for _ in 0..3 {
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
                    let resp_json = if req.starts_with("GET /api/tags") {
                        r#"{"models":[{"name":"llama3.2:latest"}]}"#
                    } else {
                        r#"{"response":"Notice the quiet clarity beneath that tension. What single promise to yourself matters most tomorrow?"}"#
                    };
                    let http = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        resp_json.len(),
                        resp_json
                    );
                    let _ = stream.write_all(http.as_bytes());
                    let _ = stream.flush();
                }
            }
        });

        let live_cfg = LocalAiConfig {
            ollama_port: port,
            openai_compat_ports: vec![],
            preferred_model: None,
        };
        let detected = probe_local_ai(&live_cfg);
        assert!(detected.available);
        assert_eq!(detected.kind, local_ai::LocalAiKind::Ollama);
        assert_eq!(detected.active_model.as_deref(), Some("llama3.2:latest"));

        let refl = local_ai::generate_quiet_reflection(
            "Late Night Note",
            "Feeling stretched thin across too many commitments.",
            &live_cfg,
        )
        .unwrap();
        assert!(refl.engine.contains("ollama"));
        assert!(refl.response.contains("quiet clarity"));

        server.join().unwrap();
    }
}
