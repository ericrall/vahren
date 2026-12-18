//! Zero-Trust Folder & iCloud Drive Encrypted Backup + Multi-Mac Sync Transport (`v0.9.0`).
//!
//! Keeps the live SQLite WAL database strictly local (`~/Library/Application Support/.../vault.db`)
//! to eliminate SQLite `-wal`/`-shm` cloud-sync corruption, and writes ONLY:
//! 1. `vahren-vault-snapshot.db`: an atomic `VACUUM INTO` encrypted SQLite snapshot replaced via
//!    temp-file + `sync_all` + `rename` (zero `-wal`/`-shm` files ever touch iCloud Drive).
//! 2. `frames/<stream_hex>/<opaque_peer_hex>/<seq_20>-<hash_16>.vframe`: immutable, append-only
//!    4 KiB-padded `XChaCha20-Poly1305` hash-chained frames per device. Because each Mac appends
//!    exclusively to its own opaque peer directory, concurrent offline writes across multiple Macs
//!    never collide or create iCloud conflict copies, and converge deterministically via
//!    [`ReplicatedJournalState`].
//! 3. `attachments/<stream_hex>/<attachment_id>.vatt`: immutable 4 KiB-padded `XChaCha20-Poly1305`
//!    encrypted attachment blobs (PDFs, images, voice memos).
//!
//! Security & sovereignty invariants:
//! - Strictly opt-in (off by default).
//! - Travel Decoy vaults are structurally barred (`DecoySyncForbidden`) and never read or write the
//!   sync folder.
//! - Two-Half Presence (`PBEE`) notes are excluded from Tier-1 sync frames so split entries keep
//!   their two-location guarantee (their `S_node` share inside the snapshot holds 0 bits alone).
//! - Apple / iCloud Drive sees zero note titles, zero bodies, zero tags, zero attachment filenames,
//!   and zero device hostnames.

use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
#[cfg(target_os = "macos")]
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rand::RngCore;
use rand_core::OsRng;
use serde::{Deserialize, Serialize};
use vahren_vault::SanctuaryVault;
use vahren_vault::crypto::{
    ATTACHMENT_PADDING_BUCKET, CHAMBER_FAMILY_ESTATE, CHAMBER_INNER_HEARTH, format_iso_utc,
    pad_payload_bucket, unpad_payload, validate_object_id,
};
use vahren_vault::store::{
    CloudBackupKeyMode, EncryptedAttachmentPayload, FolderPeerCursor, JournalRecord,
};
use zeroize::Zeroize;

use crate::backup_key::{
    BACKUP_KEY_FILENAME, TRUST_CARD_FILENAME, read_backup_key_envelope,
    refresh_trust_card_if_present,
};

use crate::envelope::{
    DeltaOp, GENESIS_CHAIN_HASH, ReplicatedJournalState, SyncDelta, SyncError, SyncKeyMaterial,
    SyncScope, UniformSyncFrame, compute_delta_rev_hash, verify_and_decode_frames,
};

/// Portable sentinel stored inside encrypted `RealVaultConfig` when using Apple's shared
/// Mac + iPhone iCloud Drive Ubiquity Container (`iCloud.digital.rall.vahren/Documents`, shown
/// visibly in Finder & iOS Files as `iCloud Drive / Vahren`).
pub const ICLOUD_DEFAULT_SENTINEL: &str = "icloud://Vahren";

/// Shared Apple iCloud Drive Ubiquity Container identifier used by both macOS and iOS builds.
pub const ICLOUD_UBIQUITY_CONTAINER_ID: &str = "iCloud.digital.rall.vahren";
const ICLOUD_UBIQUITY_DIR_NAME: &str = "iCloud~digital~rall~vahren";

/// Single-file atomic `VACUUM INTO` snapshot filename stored inside the sync folder.
pub const SNAPSHOT_FILENAME: &str = "vahren-vault-snapshot.db";

const README_FILENAME: &str = "README-DO-NOT-EDIT.txt";
const MACHINE_SALT_FILENAME: &str = "machine.salt";
const ATTACHMENT_MAGIC: &[u8; 8] = b"VHRNATT1";
const MAX_VFRAME_BYTES: usize = 16 * 1024 * 1024;
const MAX_VATT_BYTES: usize = 40 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ICloudDriveProbe {
    pub icloud_drive_available: bool,
    pub default_folder_path: Option<String>,
    pub snapshot_found: bool,
    pub snapshot_evicted: bool,
    pub snapshot_path: Option<String>,
    pub snapshot_bytes: Option<u64>,
    pub snapshot_modified_utc: Option<String>,
    pub frame_count: usize,
    pub backup_key_found: bool,
    pub backup_key_evicted: bool,
    pub backup_key_mode: Option<CloudBackupKeyMode>,
    pub backup_key_id: Option<String>,
    pub backup_key_fingerprint: Option<String>,
    pub backup_key_created_utc: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FolderSyncReport {
    pub folder_path: String,
    pub device_id: String,
    pub pulled_inner_frames: usize,
    pub pushed_inner_frames: usize,
    pub pulled_family_frames: usize,
    pub pushed_family_frames: usize,
    pub pulled_attachments: usize,
    pub pushed_attachments: usize,
    pub conflict_copies_created: usize,
    pub pending_icloud_stubs: usize,
    pub snapshot_written: bool,
    pub snapshot_bytes: Option<u64>,
    pub synced_at_utc: String,
}

/// Returns the legacy macOS iCloud Drive root (`~/Library/Mobile Documents/com~apple~CloudDocs`)
/// used by `v0.9.0`/`v0.10.0` before the shared Mac + iPhone Ubiquity Container (`v0.11.0`).
pub fn default_icloud_drive_root() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    let root = PathBuf::from(home)
        .join("Library")
        .join("Mobile Documents")
        .join("com~apple~CloudDocs");
    if root.is_dir() {
        Some(root)
    } else {
        None
    }
}

/// Returns the shared Mac + iPhone iCloud Drive Ubiquity Container `Documents` directory
/// (`~/Library/Mobile Documents/iCloud~digital~rall~vahren/Documents`) when entitled or already
/// materialized on disk, falling back to legacy `com~apple~CloudDocs/Vahren` on unentitled dev
/// binaries.
pub fn default_icloud_vahren_dir() -> Option<PathBuf> {
    if let Some(ubiq_docs) = vahren_macos_keychain::icloud_ubiquity_documents_dir() {
        return Some(ubiq_docs);
    }
    if let Some(home) = std::env::var_os("HOME") {
        let ubiq = PathBuf::from(home)
            .join("Library")
            .join("Mobile Documents")
            .join(ICLOUD_UBIQUITY_DIR_NAME)
            .join("Documents");
        if ubiq.is_dir() {
            return Some(ubiq);
        }
    }
    default_icloud_drive_root().map(|root| root.join("Vahren"))
}

fn dir_has_any_vahren_cloud_state(dir: &Path) -> bool {
    dir.join(SNAPSHOT_FILENAME).is_file()
        || dir.join(format!(".{SNAPSHOT_FILENAME}.icloud")).is_file()
        || dir.join(BACKUP_KEY_FILENAME).is_file()
        || dir.join(format!(".{BACKUP_KEY_FILENAME}.icloud")).is_file()
        || count_vframe_files(&dir.join("frames")) > 0
}

fn copy_dir_missing_files(src: &Path, dst: &Path) {
    let Ok(entries) = fs::read_dir(src) else {
        return;
    };
    let _ = fs::create_dir_all(dst);
    for entry in entries.flatten() {
        let name_os = entry.file_name();
        let Some(name) = name_os.to_str() else {
            continue;
        };
        if name.starts_with('.') || name.contains(".tmp-") {
            continue;
        }
        let src_path = entry.path();
        let dst_path = dst.join(name);
        if src_path.is_dir() {
            copy_dir_missing_files(&src_path, &dst_path);
        } else if src_path.is_file() && !dst_path.exists() {
            let _ = fs::copy(&src_path, &dst_path);
        }
    }
}

/// Non-destructively mirrors an existing `v0.9.0`/`v0.10.0` `com~apple~CloudDocs/Vahren` folder
/// into the shared `iCloud.digital.rall.vahren/Documents` container on first `v0.11.0` run so
/// upgrading Mac users seamlessly share their vault with iPhone without losing a single file.
fn migrate_legacy_clouddocs_if_needed(target_dir: &Path) {
    let Some(legacy_root) = default_icloud_drive_root() else {
        return;
    };
    let legacy_dir = legacy_root.join("Vahren");
    if legacy_dir == target_dir || !legacy_dir.is_dir() {
        return;
    }
    if dir_has_any_vahren_cloud_state(target_dir) {
        return;
    }
    if dir_has_any_vahren_cloud_state(&legacy_dir) {
        copy_dir_missing_files(&legacy_dir, target_dir);
    }
}

/// Resolves a stored folder spec (`"icloud://Vahren"` or an explicit path) to a filesystem path.
pub fn resolve_sync_folder_path(folder_spec: &str) -> Result<PathBuf, String> {
    let trimmed = folder_spec.trim();
    if trimmed.is_empty() {
        return Err("Sync folder path cannot be empty.".into());
    }
    if trimmed == ICLOUD_DEFAULT_SENTINEL {
        let dir = default_icloud_vahren_dir().ok_or_else(|| {
            "iCloud Drive is not enabled on this Mac. Turn on iCloud Drive in macOS System Settings -> Apple Account -> iCloud, or choose another folder."
                .to_string()
        })?;
        migrate_legacy_clouddocs_if_needed(&dir);
        return Ok(dir);
    }
    Ok(PathBuf::from(trimmed))
}

/// Probes macOS iCloud Drive (or `override_root` in tests) for an existing encrypted Vahren snapshot,
/// Backup Key envelope, and sync frames so another Mac or iPhone vault can restore in 1 click.
pub fn probe_icloud_drive(override_root: Option<&Path>) -> ICloudDriveProbe {
    let vahren_dir = match override_root {
        Some(p) if p.is_dir() => Some(p.join("Vahren")),
        Some(_) => None,
        None => {
            if let Some(dir) = default_icloud_vahren_dir() {
                migrate_legacy_clouddocs_if_needed(&dir);
                Some(dir)
            } else {
                None
            }
        }
    };
    let Some(vahren_dir) = vahren_dir else {
        return ICloudDriveProbe {
            icloud_drive_available: false,
            default_folder_path: None,
            snapshot_found: false,
            snapshot_evicted: false,
            snapshot_path: None,
            snapshot_bytes: None,
            snapshot_modified_utc: None,
            frame_count: 0,
            backup_key_found: false,
            backup_key_evicted: false,
            backup_key_mode: None,
            backup_key_id: None,
            backup_key_fingerprint: None,
            backup_key_created_utc: None,
        };
    };

    let snap_path = vahren_dir.join(SNAPSHOT_FILENAME);
    let evicted_stub = vahren_dir.join(format!(".{SNAPSHOT_FILENAME}.icloud"));

    let (snapshot_found, snapshot_evicted, snapshot_bytes, snapshot_modified_utc) =
        if snap_path.is_file() {
            let meta = fs::metadata(&snap_path).ok();
            let bytes = meta.as_ref().map(|m| m.len());
            let mod_utc = meta
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| format_iso_utc(d.as_secs()));
            (true, false, bytes, mod_utc)
        } else if evicted_stub.is_file() {
            (true, true, None, None)
        } else {
            (false, false, None, None)
        };

    let key_evicted_stub = vahren_dir.join(format!(".{BACKUP_KEY_FILENAME}.icloud"));
    let (
        backup_key_found,
        backup_key_evicted,
        backup_key_mode,
        backup_key_id,
        backup_key_fingerprint,
        backup_key_created_utc,
    ) = match read_backup_key_envelope(&vahren_dir) {
        Ok(Some(env)) => (
            true,
            false,
            Some(env.mode),
            Some(env.key_id),
            Some(env.vault_fingerprint),
            Some(env.created_at_utc),
        ),
        _ if key_evicted_stub.is_file() => (true, true, None, None, None, None),
        _ => (false, false, None, None, None, None),
    };

    let frame_count = count_vframe_files(&vahren_dir.join("frames"));

    ICloudDriveProbe {
        icloud_drive_available: true,
        default_folder_path: Some(vahren_dir.display().to_string()),
        snapshot_found,
        snapshot_evicted,
        snapshot_path: if snapshot_found {
            Some(snap_path.display().to_string())
        } else {
            None
        },
        snapshot_bytes,
        snapshot_modified_utc,
        frame_count,
        backup_key_found,
        backup_key_evicted,
        backup_key_mode,
        backup_key_id,
        backup_key_fingerprint,
        backup_key_created_utc,
    }
}

fn count_vframe_files(frames_root: &Path) -> usize {
    let mut total = 0usize;
    let Ok(streams) = fs::read_dir(frames_root) else {
        return 0;
    };
    for s_entry in streams.flatten() {
        let Ok(peers) = fs::read_dir(s_entry.path()) else {
            continue;
        };
        for p_entry in peers.flatten() {
            let Ok(files) = fs::read_dir(p_entry.path()) else {
                continue;
            };
            for f in files.flatten() {
                if let Some(name) = f.file_name().to_str()
                    && name.ends_with(".vframe")
                    && !name.starts_with('.')
                {
                    total += 1;
                }
            }
        }
    }
    total
}

/// Derives a stable, machine-local anonymous `device_id` using a random 32-byte `machine.salt`
/// stored strictly beside the local `vault.db` (never copied into `vahren-vault-snapshot.db`),
/// guaranteeing that restoring a snapshot on a second Mac produces a distinct peer stream.
pub fn ensure_local_machine_device_id(
    vault: &SanctuaryVault,
    primary_root: &[u8; 32],
) -> Result<String, String> {
    let parent = vault
        .db_path()
        .parent()
        .unwrap_or_else(|| Path::new("."));
    let salt_path = parent.join(MACHINE_SALT_FILENAME);
    let salt: [u8; 32] = if let Ok(bytes) = fs::read(&salt_path)
        && bytes.len() == 32
    {
        bytes
            .try_into()
            .map_err(|_| "Corrupt local machine salt".to_string())?
    } else {
        let mut fresh = [0u8; 32];
        OsRng.fill_bytes(&mut fresh);
        write_file_atomic(&salt_path, &fresh)?;
        fresh
    };
    let tag = blake3::keyed_hash(primary_root, &salt);
    Ok(format!("mac-{}", hex::encode(&tag.as_bytes()[..4])))
}

fn derive_peer_dir_hex(sync_key: &[u8; 32], device_id: &str) -> String {
    let mut h = blake3::Hasher::new_keyed(sync_key);
    h.update(b"VAHREN-FOLDER-PEER-DIR-v1|");
    h.update(device_id.as_bytes());
    hex::encode(&h.finalize().as_bytes()[..12])
}

fn derive_peer_stream_id(
    sync_key: &[u8; 32],
    base_stream_id: &[u8; 32],
    peer_hex: &str,
) -> [u8; 32] {
    let mut h = blake3::Hasher::new_keyed(sync_key);
    h.update(b"VAHREN-FOLDER-PEER-STREAM-v1|");
    h.update(base_stream_id);
    h.update(b"|");
    h.update(peer_hex.as_bytes());
    *h.finalize().as_bytes()
}

fn derive_attachment_sync_key(sync_key: &[u8; 32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new_keyed(sync_key);
    h.update(b"VAHREN-FOLDER-ATT-KEY-v1");
    *h.finalize().as_bytes()
}

fn build_attachment_aad(base_stream_id: &[u8; 32], attachment_id: &str) -> Vec<u8> {
    let mut aad = Vec::with_capacity(24 + 32 + 1 + attachment_id.len());
    aad.extend_from_slice(b"vahren-folder-att-v1|");
    aad.extend_from_slice(base_stream_id);
    aad.push(b'|');
    aad.extend_from_slice(attachment_id.as_bytes());
    aad
}

fn seal_folder_attachment(
    sync_key: &[u8; 32],
    base_stream_id: &[u8; 32],
    payload: &EncryptedAttachmentPayload,
) -> Result<Vec<u8>, String> {
    let mut raw = serde_json::to_vec(payload)
        .map_err(|e| format!("Failed serializing synced attachment: {e}"))?;
    let mut padded = pad_payload_bucket(&raw, ATTACHMENT_PADDING_BUCKET);
    raw.zeroize();

    let mut nonce = [0u8; 24];
    OsRng.fill_bytes(&mut nonce);

    let mut att_key = derive_attachment_sync_key(sync_key);
    let aad = build_attachment_aad(base_stream_id, &payload.meta.id);
    let cipher = XChaCha20Poly1305::new((&att_key).into());
    let ct = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: &padded,
                aad: &aad,
            },
        )
        .map_err(|_| "Attachment encryption failed".to_string());
    att_key.zeroize();
    padded.zeroize();
    let ct = ct?;

    let mut out = Vec::with_capacity(ATTACHMENT_MAGIC.len() + 24 + ct.len());
    out.extend_from_slice(ATTACHMENT_MAGIC);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    Ok(out)
}

fn open_folder_attachment(
    sync_key: &[u8; 32],
    base_stream_id: &[u8; 32],
    expected_attachment_id: &str,
    blob: &[u8],
) -> Result<EncryptedAttachmentPayload, String> {
    if blob.len() < ATTACHMENT_MAGIC.len() + 24 + 16 || &blob[..8] != ATTACHMENT_MAGIC {
        return Err("Corrupt or unrecognized encrypted attachment file".into());
    }
    let nonce = &blob[8..32];
    let ct = &blob[32..];
    let mut att_key = derive_attachment_sync_key(sync_key);
    let aad = build_attachment_aad(base_stream_id, expected_attachment_id);
    let cipher = XChaCha20Poly1305::new((&att_key).into());
    let decrypted = cipher
        .decrypt(
            XNonce::from_slice(nonce),
            Payload { msg: ct, aad: &aad },
        )
        .map_err(|_| "Encrypted attachment authentication failed (wrong key or tampered file)".to_string());
    att_key.zeroize();
    let mut padded = decrypted?;
    let unpadded = unpad_payload(&padded)
        .map_err(|_| "Encrypted attachment padding error".to_string())?;
    padded.zeroize();
    let payload: EncryptedAttachmentPayload = serde_json::from_slice(&unpadded)
        .map_err(|e| format!("Failed decoding synced attachment JSON: {e}"))?;
    if payload.meta.id != expected_attachment_id {
        return Err("Synced attachment ID mismatch".into());
    }
    Ok(payload)
}

fn write_file_atomic(dest: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = dest
        .parent()
        .ok_or_else(|| format!("Destination missing parent folder: {}", dest.display()))?;
    fs::create_dir_all(parent)
        .map_err(|e| format!("Failed creating folder {}: {e}", parent.display()))?;
    let name = dest
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("file");
    let mut rand_bytes = [0u8; 8];
    OsRng.fill_bytes(&mut rand_bytes);
    let tmp_path = parent.join(format!(".{name}.tmp-{}", hex::encode(rand_bytes)));

    let write_res = (|| -> Result<(), String> {
        let mut f = File::create(&tmp_path)
            .map_err(|e| format!("Failed creating temp file {}: {e}", tmp_path.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = f.set_permissions(fs::Permissions::from_mode(0o600));
        }
        f.write_all(bytes)
            .map_err(|e| format!("Failed writing temp file {}: {e}", tmp_path.display()))?;
        f.sync_all()
            .map_err(|e| format!("Failed flushing temp file {}: {e}", tmp_path.display()))?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(e) = fs::rename(&tmp_path, dest) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "Failed atomically replacing {}: {e}",
            dest.display()
        ));
    }
    Ok(())
}

fn write_vault_snapshot_atomic(vault: &SanctuaryVault, snapshot_path: &Path) -> Result<u64, String> {
    let parent = snapshot_path
        .parent()
        .ok_or_else(|| "Snapshot destination missing parent folder".to_string())?;
    fs::create_dir_all(parent)
        .map_err(|e| format!("Failed creating sync folder {}: {e}", parent.display()))?;

    let mut rand_bytes = [0u8; 8];
    OsRng.fill_bytes(&mut rand_bytes);
    let tmp_path = parent.join(format!(
        ".{SNAPSHOT_FILENAME}.tmp-{}",
        hex::encode(rand_bytes)
    ));

    let bytes = match vault.backup_encrypted_vault(&tmp_path) {
        Ok(b) => b,
        Err(e) => {
            let _ = fs::remove_file(&tmp_path);
            return Err(e);
        }
    };

    if let Ok(f) = File::open(&tmp_path) {
        let _ = f.sync_all();
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o600));
    }

    if let Err(e) = fs::rename(&tmp_path, snapshot_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "Failed atomically updating encrypted snapshot {}: {e}",
            snapshot_path.display()
        ));
    }
    Ok(bytes)
}

fn ensure_sync_folder_layout(folder: &Path) -> Result<(), String> {
    fs::create_dir_all(folder.join("frames"))
        .map_err(|e| format!("Failed creating frames directory: {e}"))?;
    fs::create_dir_all(folder.join("attachments"))
        .map_err(|e| format!("Failed creating attachments directory: {e}"))?;
    let readme = folder.join(README_FILENAME);
    if !readme.exists() {
        let note = format!(
            "Vahren Zero-Trust Encrypted Backup & Mac / iPhone Sync Folder\n\n\
Double-click {TRUST_CARD_FILENAME} (when present) to view your verified Backup Key card and recovery steps offline.\n\
Do not edit or rename files inside this folder.\n\
All notes, attachments, snapshots, and Backup Key envelopes are encrypted on your Mac or iPhone before syncing.\n\
Open Vahren on any Mac or iPhone signed into iCloud to restore and unlock.\n"
        );
        let _ = write_file_atomic(&readme, note.as_bytes());
    }
    Ok(())
}

struct FolderChamberSyncArgs<'a> {
    folder: &'a Path,
    device_id: &'a str,
    chamber: &'a str,
    sync_key: &'a [u8; 32],
    base_stream_id: &'a [u8; 32],
    pbee_record_ids: &'a HashSet<String>,
    shredded_record_ids: &'a BTreeMap<String, u64>,
    device_cursors: &'a mut BTreeMap<String, FolderPeerCursor>,
}

struct ChamberSyncOutcome {
    pulled_frames: usize,
    pushed_frames: usize,
    pulled_attachments: usize,
    pushed_attachments: usize,
    conflicts_created: usize,
    pending_icloud_stubs: usize,
}

fn matches_any_ancestor_upsert(
    deltas_for_record: &[&SyncDelta],
    rec: &JournalRecord,
) -> Option<String> {
    for d in deltas_for_record {
        if let DeltaOp::UpsertEntry {
            title, body, tags, ..
        } = &d.op
            && title == &rec.title
            && body == &rec.body
            && tags == &rec.tags
        {
            return Some(compute_delta_rev_hash(d));
        }
    }
    None
}

fn sync_one_chamber_folder(
    vault: &mut SanctuaryVault,
    args: FolderChamberSyncArgs<'_>,
) -> Result<ChamberSyncOutcome, String> {
    let FolderChamberSyncArgs {
        folder,
        device_id,
        chamber,
        sync_key,
        base_stream_id,
        pbee_record_ids,
        shredded_record_ids,
        device_cursors,
    } = args;

    let stream_hex = hex::encode(base_stream_id);
    let stream_frames_dir = folder.join("frames").join(&stream_hex);
    fs::create_dir_all(&stream_frames_dir)
        .map_err(|e| format!("Failed creating stream frames dir: {e}"))?;

    let our_peer_hex = derive_peer_dir_hex(sync_key, device_id);
    let mut peer_dirs: Vec<(String, PathBuf)> = Vec::new();
    for entry in fs::read_dir(&stream_frames_dir)
        .map_err(|e| format!("Failed reading stream frames dir: {e}"))?
        .flatten()
    {
        let p = entry.path();
        if p.is_dir()
            && let Some(name) = entry.file_name().to_str()
            && !name.starts_with('.')
            && name.bytes().all(|b| b.is_ascii_hexdigit())
            && !name.is_empty()
        {
            peer_dirs.push((name.to_string(), p));
        }
    }
    peer_dirs.sort_by(|a, b| a.0.cmp(&b.0));

    let mut all_remote_deltas: Vec<SyncDelta> = Vec::new();
    let mut pulled_frames = 0usize;
    let mut pending_icloud_stubs = 0usize;
    let mut our_next_seq = 1u64;
    let mut our_head_hash = GENESIS_CHAIN_HASH;

    for (peer_hex, peer_path) in &peer_dirs {
        let peer_stream_id = derive_peer_stream_id(sync_key, base_stream_id, peer_hex);
        let mut peer_frames: Vec<UniformSyncFrame> = Vec::new();
        let mut peer_stubs = 0usize;

        for f_entry in fs::read_dir(peer_path)
            .map_err(|e| format!("Failed reading peer frames dir: {e}"))?
            .flatten()
        {
            let fname_os = f_entry.file_name();
            let Some(fname) = fname_os.to_str() else {
                continue;
            };
            if fname.starts_with('.') && fname.ends_with(".icloud") {
                peer_stubs += 1;
                pending_icloud_stubs += 1;
                continue;
            }
            if !fname.ends_with(".vframe") || fname.starts_with('.') || fname.contains(".tmp-") {
                continue;
            }
            let fpath = f_entry.path();
            let meta = fs::metadata(&fpath)
                .map_err(|e| format!("Failed inspecting frame {fname}: {e}"))?;
            if meta.len() as usize > MAX_VFRAME_BYTES {
                return Err(format!("Sync frame {fname} exceeds maximum size limit."));
            }
            let raw = fs::read(&fpath)
                .map_err(|e| format!("Failed reading sync frame {fname}: {e}"))?;
            let frame: UniformSyncFrame = serde_json::from_slice(&raw)
                .map_err(|e| format!("Corrupt sync frame JSON in {fname}: {e}"))?;
            peer_frames.push(frame);
        }

        peer_frames.sort_by_key(|f| f.seq);

        let verify_res = verify_and_decode_frames(
            &peer_frames,
            sync_key,
            &peer_stream_id,
            1,
            GENESIS_CHAIN_HASH,
        );

        let (deltas, next_seq, head_hash) = match verify_res {
            Ok(v) => v,
            Err(SyncError::InvalidChainLink { .. }) if peer_stubs > 0 => {
                return Err(
                    "iCloud Drive is still downloading encrypted sync files from another Mac. Try syncing again in a few seconds."
                        .into(),
                );
            }
            Err(e) => {
                return Err(format!(
                    "Sync frame verification failed for {chamber} (peer {peer_hex}): {e:?}"
                ));
            }
        };

        let cursor_key = format!("{}/{peer_hex}", &stream_hex[..16]);
        let prev_cursor = device_cursors.get(&cursor_key);
        let prev_seq = prev_cursor.map(|c| c.seq).unwrap_or(0);

        // Strict monotonic anti-rollback check against our local encrypted cursor
        if prev_seq > 0 {
            if next_seq <= prev_seq {
                if peer_stubs > 0 {
                    return Err(
                        "iCloud Drive is still materializing newer sync files. Try syncing again shortly."
                            .into(),
                    );
                }
                return Err(format!(
                    "Sync folder rollback detected on {chamber} (peer {peer_hex}): expected at least seq {prev_seq}, found {}",
                    next_seq.saturating_sub(1)
                ));
            }
            if let Some(prev) = prev_cursor
                && let Some(anchor) = peer_frames.get((prev_seq - 1) as usize)
                && hex::encode(anchor.frame_hash) != prev.head_hex
            {
                return Err(format!(
                    "Sync folder history tamper detected at seq {prev_seq} on {chamber} (peer {peer_hex})"
                ));
            }
        }

        let new_count = peer_frames.iter().filter(|f| f.seq > prev_seq).count();
        if peer_hex != &our_peer_hex {
            pulled_frames += new_count;
        } else {
            our_next_seq = next_seq;
            our_head_hash = head_hash;
        }

        if next_seq > 1 {
            device_cursors.insert(
                cursor_key,
                FolderPeerCursor {
                    seq: next_seq - 1,
                    head_hex: hex::encode(head_hash),
                },
            );
        }

        all_remote_deltas.extend(deltas);
    }

    // Build deterministic causal-frontier state from all verified peer frames
    let mut remote_state_only = ReplicatedJournalState::default();
    let mut merged = ReplicatedJournalState::default();
    let mut deltas_by_rec: BTreeMap<String, Vec<&SyncDelta>> = BTreeMap::new();
    for d in &all_remote_deltas {
        remote_state_only.apply_delta(d);
        merged.apply_delta(d);
        deltas_by_rec.entry(d.record_id.clone()).or_default().push(d);
    }

    // Inspect local active & trashed records (strictly excluding PBEE split records)
    let listed = vault.list_chamber(chamber)?;
    let local_active: BTreeMap<String, JournalRecord> = listed
        .records
        .into_iter()
        .filter(|r| !r.pbee_sealed && !pbee_record_ids.contains(&r.id))
        .map(|r| (r.id.clone(), r))
        .collect();
    let local_trashed: BTreeMap<String, JournalRecord> = listed
        .trashed_records
        .into_iter()
        .filter(|r| !r.pbee_sealed && !pbee_record_ids.contains(&r.id))
        .map(|r| (r.id.clone(), r))
        .collect();

    let mut deltas_to_push: Vec<SyncDelta> = Vec::new();

    // 1. Diff active local records against remote causal DAG
    for (rec_id, rec) in &local_active {
        let remote_match = remote_state_only.entries.get(rec_id);
        let matches_remote_live = remote_match
            .map(|re| {
                !re.deleted
                    && re.title == rec.title
                    && re.body == rec.body
                    && re.tags == rec.tags
            })
            .unwrap_or(false);
        if matches_remote_live {
            continue;
        }

        let rec_history = deltas_by_rec
            .get(rec_id)
            .map(|v| v.as_slice())
            .unwrap_or(&[]);
        let matched_ancestor_rev = matches_any_ancestor_upsert(rec_history, rec);

        // If another Mac advanced (or soft-deleted) this record and our local copy still holds an
        // unmodified ancestor revision, fast-forward cleanly without creating a phantom conflict!
        if let Some(re) = remote_match
            && matched_ancestor_rev.is_some()
            && !(re.deleted && re.device_id == device_id)
        {
            continue;
        }

        let (base_rev, lamport) = match remote_match {
            Some(re) if re.deleted && re.device_id == device_id => {
                // User restored a note this device previously trashed
                (Some(re.rev_hash.clone()), re.lamport_ts + 1)
            }
            Some(re) if pulled_frames == 0 => {
                // No concurrent remote changes arrived: clean causal descendant of remote frontier
                (Some(re.rev_hash.clone()), re.lamport_ts + 1)
            }
            Some(re) => {
                // Concurrent offline edit racing with newly pulled remote frames: fork cleanly
                // so ReplicatedJournalState preserves both revisions without data loss
                (None, re.lamport_ts.max(1) + 1)
            }
            None => (None, 1),
        };

        let delta = SyncDelta {
            device_id: device_id.to_string(),
            record_id: rec_id.clone(),
            lamport_ts: lamport,
            base_rev_hash: base_rev,
            op: DeltaOp::UpsertEntry {
                title: rec.title.clone(),
                body: rec.body.clone(),
                tags: rec.tags.clone(),
                updated_at: rec.updated_at,
            },
        };
        merged.apply_delta(&delta);
        deltas_to_push.push(delta);
    }

    // 2. Diff trashed local records against remote causal DAG
    for (rec_id, rec) in &local_trashed {
        let Some(re) = remote_state_only.entries.get(rec_id) else {
            continue;
        };
        if re.deleted {
            continue;
        }
        // Propagate SoftDelete if our local trashed copy matches the remote frontier/ancestor,
        // was trashed at or after the remote update, or no concurrent remote edits arrived.
        let rec_history = deltas_by_rec
            .get(rec_id)
            .map(|v| v.as_slice())
            .unwrap_or(&[]);
        let matches_frontier =
            re.title == rec.title && re.body == rec.body && re.tags == rec.tags;
        let matches_ancestor = matches_any_ancestor_upsert(rec_history, rec).is_some();
        let trashed_at = rec.trashed_at.unwrap_or(rec.updated_at);
        if matches_frontier || trashed_at >= re.updated_at || (matches_ancestor && pulled_frames == 0)
        {
            let delta = SyncDelta {
                device_id: device_id.to_string(),
                record_id: rec_id.clone(),
                lamport_ts: re.lamport_ts + 1,
                base_rev_hash: if matches_frontier || pulled_frames == 0 {
                    Some(re.rev_hash.clone())
                } else {
                    None
                },
                op: DeltaOp::SoftDelete {
                    deleted_at: trashed_at.max(re.updated_at),
                },
            };
            merged.apply_delta(&delta);
            deltas_to_push.push(delta);
        }
    }

    // 2b. Propagate permanently shredded local tombstones as causal SoftDelete frames so
    //     deleting a note or chat permanently (even immediately after trashing) never resurrects!
    for (rec_id, &shredded_at) in shredded_record_ids {
        if local_active.contains_key(rec_id) || local_trashed.contains_key(rec_id) {
            continue;
        }
        let Some(re) = remote_state_only.entries.get(rec_id) else {
            continue;
        };
        if re.deleted {
            continue;
        }
        if shredded_at >= re.updated_at || pulled_frames == 0 {
            let delta = SyncDelta {
                device_id: device_id.to_string(),
                record_id: rec_id.clone(),
                lamport_ts: re.lamport_ts + 1,
                base_rev_hash: if pulled_frames == 0 || shredded_at >= re.updated_at {
                    Some(re.rev_hash.clone())
                } else {
                    None
                },
                op: DeltaOp::SoftDelete {
                    deleted_at: shredded_at.max(re.updated_at),
                },
            };
            merged.apply_delta(&delta);
            deltas_to_push.push(delta);
        }
    }

    // 3. Apply merged causal frontier back into local SQLite vault
    let mut conflicts_created = 0usize;
    let mut synced_record_ids: HashSet<String> = HashSet::new();
    for (entry_id, entry) in &merged.entries {
        if pbee_record_ids.contains(entry_id) {
            continue;
        }

        if entry.deleted {
            if local_active.contains_key(entry_id) {
                vault.trash_entry(chamber, entry_id)?;
            }
            continue;
        }

        if let Some(&shredded_at) = shredded_record_ids.get(entry_id)
            && entry.updated_at <= shredded_at
        {
            continue;
        }

        synced_record_ids.insert(entry_id.clone());

        if local_trashed.contains_key(entry_id) {
            vault.restore_entry(chamber, entry_id)?;
        }

        let existing_local = local_active
            .get(entry_id)
            .or_else(|| local_trashed.get(entry_id));
        let needs_local_write = match existing_local {
            None => true,
            Some(loc) => {
                loc.title != entry.title || loc.body != entry.body || loc.tags != entry.tags
            }
        };

        if needs_local_write {
            if entry_id.contains("__conflict_") && existing_local.is_none() {
                conflicts_created += 1;
            }
            let created_override = if existing_local.is_some() {
                None
            } else {
                Some(entry.updated_at)
            };
            vault.save_entry_full(
                chamber,
                Some(entry_id),
                entry.title.clone(),
                entry.body.clone(),
                false,
                Some(entry.tags.clone()),
                created_override,
            )?;
        }
    }

    // 4. Write new local deltas atomically into OUR peer directory ONLY
    let mut pushed_frames = 0usize;
    if !deltas_to_push.is_empty() {
        let our_dir = stream_frames_dir.join(&our_peer_hex);
        fs::create_dir_all(&our_dir)
            .map_err(|e| format!("Failed creating local peer sync dir: {e}"))?;
        let our_stream_id = derive_peer_stream_id(sync_key, base_stream_id, &our_peer_hex);
        let mut cur_seq = our_next_seq;
        let mut cur_head = our_head_hash;

        for delta in &deltas_to_push {
            let frame =
                UniformSyncFrame::seal(sync_key, &our_stream_id, cur_seq, cur_head, delta)
                    .map_err(|e| format!("Failed sealing folder sync frame: {e:?}"))?;
            let hash_short = &hex::encode(frame.frame_hash)[..16];
            let fname = format!("{cur_seq:020}-{hash_short}.vframe");
            let payload = serde_json::to_vec(&frame)
                .map_err(|e| format!("Failed serializing folder sync frame: {e}"))?;
            write_file_atomic(&our_dir.join(fname), &payload)?;
            cur_head = frame.frame_hash;
            cur_seq += 1;
            pushed_frames += 1;
        }

        let cursor_key = format!("{}/{our_peer_hex}", &stream_hex[..16]);
        device_cursors.insert(
            cursor_key,
            FolderPeerCursor {
                seq: cur_seq - 1,
                head_hex: hex::encode(cur_head),
            },
        );
    }

    // 5. Sync immutable 4 KiB-padded encrypted attachments for non-PBEE records
    let att_dir = folder.join("attachments").join(&stream_hex);
    fs::create_dir_all(&att_dir)
        .map_err(|e| format!("Failed creating attachments sync dir: {e}"))?;

    let local_atts = vault.list_chamber_attachments_for_sync(chamber)?;
    let mut local_att_ids: HashSet<String> = HashSet::new();
    let mut pushed_attachments = 0usize;
    for att in &local_atts {
        if pbee_record_ids.contains(&att.meta.record_id) {
            continue;
        }
        local_att_ids.insert(att.meta.id.clone());
        let dest = att_dir.join(format!("{}.vatt", att.meta.id));
        if !dest.exists() {
            let sealed = seal_folder_attachment(sync_key, base_stream_id, att)?;
            write_file_atomic(&dest, &sealed)?;
            pushed_attachments += 1;
        }
    }

    let mut pulled_attachments = 0usize;
    for f_entry in fs::read_dir(&att_dir)
        .map_err(|e| format!("Failed reading attachments sync dir: {e}"))?
        .flatten()
    {
        let fname_os = f_entry.file_name();
        let Some(fname) = fname_os.to_str() else {
            continue;
        };
        if fname.starts_with('.') && fname.ends_with(".icloud") {
            pending_icloud_stubs += 1;
            continue;
        }
        let Some(att_id) = fname.strip_suffix(".vatt") else {
            continue;
        };
        if fname.starts_with('.') || local_att_ids.contains(att_id) {
            continue;
        }
        if validate_object_id(att_id).is_err() {
            continue;
        }
        let fpath = f_entry.path();
        let meta = fs::metadata(&fpath)
            .map_err(|e| format!("Failed inspecting synced attachment {fname}: {e}"))?;
        if meta.len() as usize > MAX_VATT_BYTES {
            continue;
        }
        let blob = fs::read(&fpath)
            .map_err(|e| format!("Failed reading synced attachment {fname}: {e}"))?;
        let payload = open_folder_attachment(sync_key, base_stream_id, att_id, &blob)?;
        if payload.meta.chamber != chamber {
            return Err("Synced attachment chamber mismatch".into());
        }
        if !synced_record_ids.contains(&payload.meta.record_id)
            && !local_active.contains_key(&payload.meta.record_id)
            && !local_trashed.contains_key(&payload.meta.record_id)
        {
            continue;
        }
        if vault.upsert_synced_attachment(&payload)? {
            pulled_attachments += 1;
        }
    }

    Ok(ChamberSyncOutcome {
        pulled_frames,
        pushed_frames,
        pulled_attachments,
        pushed_attachments,
        conflicts_created,
        pending_icloud_stubs,
    })
}

/// Runs a full bidirectional Zero-Trust E2EE sync between the local SQLite vault and `folder_spec`
/// (e.g. `"icloud://Vahren"` or a custom folder path), keeping the live SQLite WAL strictly local
/// and optionally refreshing the atomic `vahren-vault-snapshot.db` (`VACUUM INTO`) backup.
///
/// Structurally rejects Travel Decoy vaults (`DecoySyncForbidden`).
pub fn sync_vault_with_folder(
    vault: &mut SanctuaryVault,
    folder_spec: &str,
    write_snapshot: bool,
) -> Result<FolderSyncReport, String> {
    let (primary_root, ih_key, ih_stream, fe_key, fe_stream) = vault.with_unlocked_keys(|keys| {
        let mat = SyncKeyMaterial::derive_from_unlocked(keys).map_err(|e| match e {
            SyncError::DecoySyncForbidden => {
                "iCloud Drive sync is structurally disabled in Travel Decoy mode.".to_string()
            }
            other => format!("Sync key derivation failed: {other:?}"),
        })?;
        let (ik, is) = mat.key_and_stream(SyncScope::InnerHearth);
        let (fk, fs_id) = mat.key_and_stream(SyncScope::FamilyEstate);
        Ok((keys.primary_root, *ik, *is, *fk, *fs_id))
    })?;

    let folder = resolve_sync_folder_path(folder_spec)?;
    ensure_sync_folder_layout(&folder)?;

    let device_id = ensure_local_machine_device_id(vault, &primary_root)?;
    let mut cfg = vault.load_real_config()?;
    let pbee_ids = cfg.pbee_record_ids.clone();
    let shredded_ids = cfg.shredded_record_ids.clone();
    let mut device_cursors = cfg
        .icloud_device_cursors
        .get(&device_id)
        .cloned()
        .unwrap_or_default();

    let ih = sync_one_chamber_folder(
        vault,
        FolderChamberSyncArgs {
            folder: &folder,
            device_id: &device_id,
            chamber: CHAMBER_INNER_HEARTH,
            sync_key: &ih_key,
            base_stream_id: &ih_stream,
            pbee_record_ids: &pbee_ids,
            shredded_record_ids: &shredded_ids,
            device_cursors: &mut device_cursors,
        },
    )?;

    let fe = sync_one_chamber_folder(
        vault,
        FolderChamberSyncArgs {
            folder: &folder,
            device_id: &device_id,
            chamber: CHAMBER_FAMILY_ESTATE,
            sync_key: &fe_key,
            base_stream_id: &fe_stream,
            pbee_record_ids: &pbee_ids,
            shredded_record_ids: &shredded_ids,
            device_cursors: &mut device_cursors,
        },
    )?;

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let synced_at_utc = format_iso_utc(now);

    // Reload RealVaultConfig in case record writes touched it, then persist cursors & timestamp
    cfg = vault.load_real_config()?;
    cfg.icloud_folder_path = Some(folder_spec.trim().to_string());
    cfg.icloud_last_sync_utc = Some(synced_at_utc.clone());
    cfg.icloud_device_cursors
        .insert(device_id.clone(), device_cursors);
    vault.save_real_config(&cfg)?;

    let snapshot_path = folder.join(SNAPSHOT_FILENAME);
    let total_pushed =
        ih.pushed_frames + fe.pushed_frames + ih.pushed_attachments + fe.pushed_attachments;
    let should_write_snapshot = write_snapshot || !snapshot_path.exists() || total_pushed > 0;
    let (snapshot_written, snapshot_bytes) = if should_write_snapshot {
        let bytes = write_vault_snapshot_atomic(vault, &snapshot_path)?;
        (true, Some(bytes))
    } else {
        (false, fs::metadata(&snapshot_path).ok().map(|m| m.len()))
    };

    refresh_trust_card_if_present(&folder, &synced_at_utc);

    Ok(FolderSyncReport {
        folder_path: folder.display().to_string(),
        device_id,
        pulled_inner_frames: ih.pulled_frames,
        pushed_inner_frames: ih.pushed_frames,
        pulled_family_frames: fe.pulled_frames,
        pushed_family_frames: fe.pushed_frames,
        pulled_attachments: ih.pulled_attachments + fe.pulled_attachments,
        pushed_attachments: ih.pushed_attachments + fe.pushed_attachments,
        conflict_copies_created: ih.conflicts_created + fe.conflicts_created,
        pending_icloud_stubs: ih.pending_icloud_stubs + fe.pending_icloud_stubs,
        snapshot_written,
        snapshot_bytes,
        synced_at_utc,
    })
}

/// Copies an encrypted `vahren-vault-snapshot.db` from iCloud Drive (or a backup folder) into the
/// local vault path cleanly without ever opening live SQLite WAL inside iCloud Drive.
pub fn restore_snapshot_to_local(
    snapshot_path: &Path,
    local_db_path: &Path,
) -> Result<u64, String> {
    if !snapshot_path.is_file() {
        let stub = snapshot_path
            .parent()
            .map(|p| p.join(format!(".{SNAPSHOT_FILENAME}.icloud")));
        if let Some(stub_path) = stub
            && stub_path.is_file()
        {
            #[cfg(target_os = "macos")]
            {
                let _ = Command::new("/usr/bin/brctl")
                    .arg("download")
                    .arg(snapshot_path)
                    .status();
            }
            if !snapshot_path.is_file() {
                return Err(
                    "Your encrypted Vahren snapshot is stored in iCloud Drive and macOS is downloading it now. Wait a moment (or click the cloud icon in Finder -> iCloud Drive -> Vahren) and try again."
                        .into(),
                );
            }
        } else {
            return Err(format!(
                "No encrypted Vahren snapshot found at {}",
                snapshot_path.display()
            ));
        }
    }

    let parent = local_db_path
        .parent()
        .ok_or_else(|| "Local vault path missing parent directory".to_string())?;
    fs::create_dir_all(parent)
        .map_err(|e| format!("Failed creating local vault directory: {e}"))?;

    let mut rand_bytes = [0u8; 8];
    OsRng.fill_bytes(&mut rand_bytes);
    let tmp_path = parent.join(format!(
        ".vault-restore.tmp-{}",
        hex::encode(rand_bytes)
    ));

    let copied = fs::copy(snapshot_path, &tmp_path)
        .map_err(|e| format!("Failed copying encrypted snapshot from iCloud Drive: {e}"))?;

    let is_valid = match SanctuaryVault::verify_vault_snapshot_file(&tmp_path) {
        Ok(valid) => valid,
        Err(e) => {
            let _ = fs::remove_file(&tmp_path);
            return Err(format!("Snapshot is not a valid Vahren vault file: {e}"));
        }
    };
    if !is_valid {
        let _ = fs::remove_file(&tmp_path);
        return Err("Selected snapshot file is empty or uninitialized.".into());
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o600));
    }

    // Clear stale WAL/SHM/Touch-ID wrap sidecars before atomically swapping in the restored vault
    let base = local_db_path.as_os_str();
    for suffix in ["-wal", "-shm", ".touchid-wrap"] {
        let mut p = base.to_os_string();
        p.push(suffix);
        let _ = fs::remove_file(PathBuf::from(p));
    }

    if let Err(e) = fs::rename(&tmp_path, local_db_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Failed installing restored local vault: {e}"));
    }

    Ok(copied)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vahren_vault::crypto::{KdfParams, VaultMode};

    fn collect_all_files(root: &Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            if let Ok(entries) = fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.is_dir() {
                        stack.push(p);
                    } else {
                        out.push(p);
                    }
                }
            }
        }
        out
    }

    fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
        !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
    }

    #[test]
    fn multi_mac_folder_sync_and_snapshot_bootstrap_converge_without_wal() {
        let mac_a_dir = tempfile::tempdir().unwrap();
        let mac_b_dir = tempfile::tempdir().unwrap();
        let icloud_dir = tempfile::tempdir().unwrap();
        let sync_folder = icloud_dir.path().join("Vahren");
        let sync_spec = sync_folder.to_string_lossy().to_string();

        let mac_a_db = mac_a_dir.path().join("vault.db");
        let mac_b_db = mac_b_dir.path().join("vault.db");

        // 1. Mac A creates vault, writes private + family notes and an attachment, syncs to folder
        let mut vault_a =
            SanctuaryVault::open_with_kdf(&mac_a_db, KdfParams::fast_for_tests()).unwrap();
        vault_a
            .create_sanctuary("amber cedar harbor", Some("travel decoy pass"))
            .unwrap();
        let shared_note = vault_a
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "Sunday Plan".into(),
                "SUPER_SECRET_MAC_A_PARAGRAPH".into(),
                false,
            )
            .unwrap();
        let to_trash_note = vault_a
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "Old Draft".into(),
                "Will be trashed later on Mac B".into(),
                false,
            )
            .unwrap();
        vault_a
            .save_entry(
                CHAMBER_FAMILY_ESTATE,
                None,
                "Home Deed".into(),
                "Safe deposit box #12".into(),
                false,
            )
            .unwrap();
        vault_a
            .add_attachment_bytes(
                CHAMBER_INNER_HEARTH,
                &shared_note.id,
                "secret-scan.pdf".into(),
                "application/pdf".into(),
                b"PDF_CONFIDENTIAL_PAYLOAD_9911".to_vec(),
            )
            .unwrap();

        let rep_a1 = sync_vault_with_folder(&mut vault_a, &sync_spec, true).unwrap();
        assert_eq!(rep_a1.pushed_inner_frames, 2);
        assert_eq!(rep_a1.pushed_family_frames, 1);
        assert_eq!(rep_a1.pushed_attachments, 1);
        assert!(rep_a1.snapshot_written);

        // Verify ZERO -wal/-shm files and ZERO plaintext leaks inside sync folder
        let files = collect_all_files(&sync_folder);
        for f in &files {
            let name = f.file_name().unwrap().to_string_lossy();
            assert!(!name.ends_with("-wal"), "WAL file leaked into sync folder: {name}");
            assert!(!name.ends_with("-shm"), "SHM file leaked into sync folder: {name}");
            if name.ends_with(".vframe") || name.ends_with(".vatt") || name == SNAPSHOT_FILENAME {
                let raw = fs::read(f).unwrap();
                assert!(!contains_subslice(&raw, b"SUPER_SECRET_MAC_A_PARAGRAPH"));
                assert!(!contains_subslice(&raw, b"PDF_CONFIDENTIAL_PAYLOAD_9911"));
                assert!(!contains_subslice(&raw, b"secret-scan.pdf"));
                assert!(!contains_subslice(&raw, b"Sunday Plan"));
            }
        }

        // Probe detects snapshot cleanly
        let probe = probe_icloud_drive(Some(icloud_dir.path()));
        assert!(probe.icloud_drive_available);
        assert!(probe.snapshot_found);
        assert!(!probe.snapshot_evicted);
        assert_eq!(probe.frame_count, 3);

        // 2. Mac B bootstraps from snapshot into its OWN local directory and unlocks
        let snap_path = sync_folder.join(SNAPSHOT_FILENAME);
        let restored_bytes = restore_snapshot_to_local(&snap_path, &mac_b_db).unwrap();
        assert!(restored_bytes > 0);
        let mut vault_b =
            SanctuaryVault::open_with_kdf(&mac_b_db, KdfParams::fast_for_tests()).unwrap();
        vault_b.unlock("amber cedar harbor").unwrap();

        // Sync once on Mac B so Mac B establishes its own distinct machine device_id & cursors
        let rep_b0 = sync_vault_with_folder(&mut vault_b, &sync_spec, false).unwrap();
        assert_ne!(rep_a1.device_id, rep_b0.device_id);
        assert_eq!(rep_b0.pushed_inner_frames, 0);
        assert_eq!(rep_b0.pushed_family_frames, 0);

        // 3. Offline concurrent edits on BOTH Macs!
        //    - Both Mac A and Mac B edit `shared_note` offline (true concurrent conflict)
        //    - Mac A writes a brand-new note
        //    - Mac B trashes `to_trash_note` and attaches a new file to `shared_note`
        vault_a
            .save_entry(
                CHAMBER_INNER_HEARTH,
                Some(&shared_note.id),
                "Sunday Plan".into(),
                "Edited offline on Mac A flight.".into(),
                false,
            )
            .unwrap();
        vault_a
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "Mac A Only Note".into(),
                "Written on Mac A.".into(),
                false,
            )
            .unwrap();

        vault_b
            .save_entry(
                CHAMBER_INNER_HEARTH,
                Some(&shared_note.id),
                "Sunday Plan".into(),
                "Edited offline on Mac B train.".into(),
                false,
            )
            .unwrap();
        vault_b
            .trash_entry(CHAMBER_INNER_HEARTH, &to_trash_note.id)
            .unwrap();
        vault_b
            .add_attachment_bytes(
                CHAMBER_INNER_HEARTH,
                &shared_note.id,
                "mac-b-photo.png".into(),
                "image/png".into(),
                b"PNG_FROM_MAC_B_8822".to_vec(),
            )
            .unwrap();

        // 4. Both Macs sync through the shared folder (Mac A -> Mac B -> Mac A)
        let rep_a2 = sync_vault_with_folder(&mut vault_a, &sync_spec, true).unwrap();
        assert_eq!(rep_a2.pushed_inner_frames, 2);

        let rep_b1 = sync_vault_with_folder(&mut vault_b, &sync_spec, true).unwrap();
        assert_eq!(rep_b1.pulled_inner_frames, 2);
        assert_eq!(rep_b1.pushed_inner_frames, 2); // concurrent edit + soft delete
        assert_eq!(rep_b1.pushed_attachments, 1);
        assert_eq!(rep_b1.conflict_copies_created, 1);

        let rep_a3 = sync_vault_with_folder(&mut vault_a, &sync_spec, false).unwrap();
        assert_eq!(rep_a3.pulled_inner_frames, 2);
        assert_eq!(rep_a3.pulled_attachments, 1);
        assert_eq!(rep_a3.pushed_inner_frames, 0);

        // Next idle sync on both produces zero pushes & zero conflicts (stable fixed point!)
        let rep_b2 = sync_vault_with_folder(&mut vault_b, &sync_spec, false).unwrap();
        assert_eq!(rep_b2.pushed_inner_frames, 0);
        assert_eq!(rep_b2.pushed_attachments, 0);

        // Verify both Macs converged identically:
        // - Both offline edits preserved (canonical + conflict copy)
        // - Mac A Only Note present on both
        // - Old Draft moved to Trash on both
        // - Both attachments present on both Macs
        let list_a = vault_a.list_chamber(CHAMBER_INNER_HEARTH).unwrap();
        let list_b = vault_b.list_chamber(CHAMBER_INNER_HEARTH).unwrap();

        let bodies_a: BTreeMap<String, String> = list_a
            .records
            .iter()
            .map(|r| (r.id.clone(), r.body.clone()))
            .collect();
        let bodies_b: BTreeMap<String, String> = list_b
            .records
            .iter()
            .map(|r| (r.id.clone(), r.body.clone()))
            .collect();
        assert_eq!(bodies_a, bodies_b);
        assert_eq!(bodies_a.len(), 3); // canonical + conflict copy + Mac A Only Note
        let vals: Vec<&str> = bodies_a.values().map(|s| s.as_str()).collect();
        assert!(vals.contains(&"Edited offline on Mac A flight."));
        assert!(vals.contains(&"Edited offline on Mac B train."));
        assert!(vals.contains(&"Written on Mac A."));

        assert_eq!(list_a.trashed_records.len(), 1);
        assert_eq!(list_b.trashed_records.len(), 1);
        assert_eq!(list_a.trashed_records[0].id, to_trash_note.id);
        assert_eq!(list_b.trashed_records[0].id, to_trash_note.id);

        let atts_a = vault_a
            .list_attachments(CHAMBER_INNER_HEARTH, &shared_note.id)
            .unwrap();
        let atts_b = vault_b
            .list_attachments(CHAMBER_INNER_HEARTH, &shared_note.id)
            .unwrap();
        assert_eq!(atts_a.len(), 2);
        assert_eq!(atts_b.len(), 2);
    }

    #[test]
    fn decoy_vault_cannot_sync_to_folder() {
        let dir = tempfile::tempdir().unwrap();
        let sync_dir = tempfile::tempdir().unwrap();
        let target = sync_dir.path().join("Vahren");
        let db = dir.path().join("vault.db");

        let mut vault = SanctuaryVault::open_with_kdf(&db, KdfParams::fast_for_tests()).unwrap();
        vault
            .create_sanctuary("real master pass", Some("decoy travel pass"))
            .unwrap();
        vault.lock().unwrap();
        let st = vault.unlock("decoy travel pass").unwrap();
        assert_eq!(st.mode, Some(VaultMode::Decoy));

        let err = sync_vault_with_folder(&mut vault, &target.to_string_lossy(), true).unwrap_err();
        assert!(err.contains("Travel Decoy"));
        assert!(!target.exists(), "Decoy sync must create zero files");
    }

    #[test]
    fn pbee_split_notes_never_leak_into_folder_sync_frames() {
        let dir = tempfile::tempdir().unwrap();
        let usb_dir = tempfile::tempdir().unwrap();
        let sync_dir = tempfile::tempdir().unwrap();
        let target = sync_dir.path().join("Vahren");
        let db = dir.path().join("vault.db");

        let mut vault = SanctuaryVault::open_with_kdf(&db, KdfParams::fast_for_tests()).unwrap();
        vault.create_sanctuary("real master pass", None).unwrap();
        vault.pair_token_dir(usb_dir.path()).unwrap();

        vault
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "Top Secret Split".into(),
                "PBEE_ONLY_NEVER_IN_SYNC_FRAME".into(),
                true,
            )
            .unwrap();
        vault
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "Normal Note".into(),
                "Synced cleanly".into(),
                false,
            )
            .unwrap();

        let rep = sync_vault_with_folder(&mut vault, &target.to_string_lossy(), true).unwrap();
        assert_eq!(
            rep.pushed_inner_frames, 1,
            "Only the non-PBEE note should produce a sync frame"
        );
    }

    #[test]
    fn tampered_frame_rejected_without_corrupting_local_vault() {
        let dir = tempfile::tempdir().unwrap();
        let sync_dir = tempfile::tempdir().unwrap();
        let target = sync_dir.path().join("Vahren");
        let db = dir.path().join("vault.db");

        let mut vault = SanctuaryVault::open_with_kdf(&db, KdfParams::fast_for_tests()).unwrap();
        vault.create_sanctuary("real master pass", None).unwrap();
        vault
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "Intact Note".into(),
                "Original intact body".into(),
                false,
            )
            .unwrap();
        sync_vault_with_folder(&mut vault, &target.to_string_lossy(), true).unwrap();

        // Corrupt the first .vframe ciphertext byte
        let frame_file = collect_all_files(&target.join("frames"))
            .into_iter()
            .find(|p| p.extension().and_then(|s| s.to_str()) == Some("vframe"))
            .unwrap();
        let mut frame: UniformSyncFrame =
            serde_json::from_slice(&fs::read(&frame_file).unwrap()).unwrap();
        frame.ciphertext[0] ^= 0xFF;
        fs::write(&frame_file, serde_json::to_vec(&frame).unwrap()).unwrap();

        let err = sync_vault_with_folder(&mut vault, &target.to_string_lossy(), false).unwrap_err();
        assert!(err.contains("verification failed"));

        // Local vault remains completely intact
        let list = vault.list_chamber(CHAMBER_INNER_HEARTH).unwrap();
        assert_eq!(list.records.len(), 1);
        assert_eq!(list.records[0].body, "Original intact body");
    }

    #[test]
    fn iphone_created_backup_key_and_frames_without_snapshot_bootstrap_fresh_mac() {
        let sync_dir = tempfile::tempdir().unwrap();
        let target = sync_dir.path().join("Vahren");
        fs::create_dir_all(&target).unwrap();

        // Simulate an iPhone creating a vault first: writes Vahren-Backup-Key.vahren-key + .vframe
        // under an iOS peer directory with ZERO SQLite snapshot file.
        let mut primary_root = [0u8; 32];
        let mut secondary_root = [0u8; 32];
        primary_root.copy_from_slice(&[0x31u8; 32]);
        secondary_root.copy_from_slice(&[0x42u8; 32]);

        let ios_db_dir = tempfile::tempdir().unwrap();
        let mut ios_sim = SanctuaryVault::open_with_kdf(
            ios_db_dir.path().join("ios-sim.db"),
            KdfParams::fast_for_tests(),
        )
        .unwrap();
        ios_sim
            .initialize_from_verified_roots(primary_root, secondary_root)
            .unwrap();
        ios_sim
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "Written on iPhone First".into(),
                "Synced from iPhone to a brand-new Mac with zero prior SQLite snapshot.".into(),
                false,
            )
            .unwrap();
        let (env, code) = crate::backup_key::seal_split_backup_key(&ios_sim).unwrap();
        sync_vault_with_folder(&mut ios_sim, &target.to_string_lossy(), false).unwrap();
        crate::backup_key::write_backup_key_and_trust_card(&target, &env, "2026-12-16T04:00:00Z")
            .unwrap();
        // Remove any snapshot so the folder strictly mirrors an iPhone-first vault
        let _ = fs::remove_file(target.join(SNAPSHOT_FILENAME));
        assert!(!target.join(SNAPSHOT_FILENAME).exists());

        // Probe sees backup_key_found = true, snapshot_found = false, frame_count = 1
        let probe = probe_icloud_drive(Some(sync_dir.path()));
        assert!(!probe.snapshot_found);
        assert!(probe.backup_key_found);
        assert_eq!(probe.frame_count, 1);

        // Fresh Mac unwraps Vahren-Backup-Key.vahren-key, bootstraps local SQLite from roots, and syncs
        let read_env = crate::backup_key::read_backup_key_envelope(&target)
            .unwrap()
            .unwrap();
        let roots = crate::backup_key::open_split_backup_key(&read_env, &code).unwrap();
        let mut p = [0u8; 32];
        let mut s = [0u8; 32];
        p.copy_from_slice(&roots[..32]);
        s.copy_from_slice(&roots[32..]);

        let mac_dir = tempfile::tempdir().unwrap();
        let mut mac_vault = SanctuaryVault::open_with_kdf(
            mac_dir.path().join("vault.db"),
            KdfParams::fast_for_tests(),
        )
        .unwrap();
        mac_vault.initialize_from_verified_roots(p, s).unwrap();
        let rep = sync_vault_with_folder(&mut mac_vault, &target.to_string_lossy(), true).unwrap();
        assert_eq!(rep.pulled_inner_frames, 1);
        assert!(target.join(SNAPSHOT_FILENAME).is_file());

        let records = mac_vault.list_chamber(CHAMBER_INNER_HEARTH).unwrap().records;
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].title, "Written on iPhone First");
        assert!(records[0].body.contains("brand-new Mac"));
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn live_rust_mac_to_swift_iphone_and_back_icloud_folder_interop() {
        let ios_pkg = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../vahren-ios");
        if !ios_pkg.join("Package.swift").is_file() {
            return;
        }
        let shared = tempfile::tempdir().unwrap();
        let target = shared.path().join("Vahren");
        let mac_dir = tempfile::tempdir().unwrap();
        let mut mac_vault = SanctuaryVault::open_with_kdf(
            mac_dir.path().join("vault.db"),
            KdfParams::fast_for_tests(),
        )
        .unwrap();
        mac_vault.create_sanctuary("mac-master-pass", None).unwrap();
        mac_vault
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "From Mac Rust".into(),
                "MAC_RUST_INITIAL_BODY_4412".into(),
                false,
            )
            .unwrap();
        mac_vault
            .save_entry(
                CHAMBER_FAMILY_ESTATE,
                None,
                "Family Binder Note".into(),
                "MAC_FAMILY_BODY_3311".into(),
                false,
            )
            .unwrap();

        let (env, split_code) = crate::backup_key::seal_split_backup_key(&mac_vault).unwrap();
        let rep1 = sync_vault_with_folder(&mut mac_vault, &target.to_string_lossy(), true).unwrap();
        assert_eq!(rep1.pushed_inner_frames, 1);
        assert_eq!(rep1.pushed_family_frames, 1);
        crate::backup_key::write_backup_key_and_trust_card(&target, &env, &rep1.synced_at_utc)
            .unwrap();

        // Invoke Swift VahrenMobileKit against the exact Rust-generated iCloud Drive folder
        let out = Command::new("swift")
            .arg("test")
            .arg("--filter")
            .arg("liveRustSwiftICloudFolderInterop")
            .current_dir(&ios_pkg)
            .env("VAHREN_ICLOUD_INTEROP_DIR", &target)
            .env("VAHREN_ICLOUD_INTEROP_CODE", split_code.as_str())
            .output()
            .expect("failed running swift interop test");
        assert!(
            out.status.success(),
            "Swift interop failed:\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );

        // Now Mac (Rust) syncs again and pulls Swift's causal edit + new iPhone note with ZERO conflicts!
        let rep2 =
            sync_vault_with_folder(&mut mac_vault, &target.to_string_lossy(), false).unwrap();
        assert_eq!(
            rep2.pulled_inner_frames, 2,
            "Mac should pull both Swift's edit and Swift's new note"
        );
        assert_eq!(
            rep2.conflict_copies_created, 0,
            "Causal edit from Swift must produce ZERO phantom conflicts (proves byte-for-byte rev_hash parity!)"
        );

        let records = mac_vault.list_chamber(CHAMBER_INNER_HEARTH).unwrap().records;
        assert_eq!(records.len(), 2);
        let edited = records
            .iter()
            .find(|r| r.title == "From Mac Rust")
            .expect("Mac note should remain");
        assert_eq!(edited.body, "EDITED_CAUSALLY_ON_IPHONE_SWIFT_8899");
        let from_ios = records
            .iter()
            .find(|r| r.title == "From iPhone Swift")
            .expect("New iPhone note should appear on Mac");
        assert_eq!(from_ios.body, "IPHONE_SWIFT_NEW_NOTE_5521");
        assert_eq!(from_ios.tags, vec!["mobile", "synced"]);
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn live_rust_mac_to_swift_iphone_chat_thread_concurrent_merge_interop() {
        let ios_pkg = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../vahren-ios");
        if !ios_pkg.join("Package.swift").is_file() {
            return;
        }
        let shared = tempfile::tempdir().unwrap();
        let target = shared.path().join("Vahren");
        let mac_dir = tempfile::tempdir().unwrap();
        let mut mac_vault = SanctuaryVault::open_with_kdf(
            mac_dir.path().join("vault.db"),
            KdfParams::fast_for_tests(),
        )
        .unwrap();
        mac_vault.create_sanctuary("mac-chat-master-pass", None).unwrap();

        // 1. Mac creates a VHRNCHAT1 thread with Turn 1 and syncs to shared folder
        let thread = mac_vault
            .create_chat_thread(Some("Private Health Prep".into()), Some("qwen3-8b-q4".into()), false)
            .unwrap();
        mac_vault
            .prepare_chat_turn(&thread.id, "Mac initial private prompt", false, &[])
            .unwrap();
        mac_vault
            .commit_assistant_reply(
                &thread.id,
                "Mac initial local reply.".into(),
                "qwen3-8b-q4".into(),
                vahren_vault::chat::ChatInferenceTier::OnDeviceSilicon,
                Vec::new(),
                false,
                "local-llm".into(),
            )
            .unwrap();

        let (env, split_code) = crate::backup_key::seal_split_backup_key(&mac_vault).unwrap();
        let rep1 = sync_vault_with_folder(&mut mac_vault, &target.to_string_lossy(), true).unwrap();
        assert_eq!(rep1.pushed_inner_frames, 1);
        crate::backup_key::write_backup_key_and_trust_card(&target, &env, &rep1.synced_at_utc)
            .unwrap();

        // 2. While iPhone pulls and appends Turn 2 offline, Mac ALSO appends Turn 3 offline!
        let out = Command::new("swift")
            .arg("test")
            .arg("--filter")
            .arg("liveRustSwiftChatThreadConcurrentMergeInterop")
            .current_dir(&ios_pkg)
            .env("VAHREN_CHAT_INTEROP_DIR", &target)
            .env("VAHREN_CHAT_INTEROP_CODE", split_code.as_str())
            .output()
            .expect("failed running swift chat interop test");
        assert!(
            out.status.success(),
            "Swift chat interop failed:\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );

        // Concurrent Mac offline append BEFORE pulling iPhone's frame!
        mac_vault
            .prepare_chat_turn(&thread.id, "Mac concurrent offline prompt", false, &[])
            .unwrap();
        mac_vault
            .commit_assistant_reply(
                &thread.id,
                "Mac concurrent offline reply.".into(),
                "qwen3-8b-q4".into(),
                vahren_vault::chat::ChatInferenceTier::OnDeviceSilicon,
                Vec::new(),
                false,
                "local-llm".into(),
            )
            .unwrap();

        // 3. Mac syncs: concurrent Mac + iPhone chat turns MUST merge with ALL 6 messages & ZERO conflicts!
        let rep2 = sync_vault_with_folder(&mut mac_vault, &target.to_string_lossy(), false).unwrap();
        assert_eq!(
            rep2.conflict_copies_created, 0,
            "Concurrent Mac + iPhone chat turns must merge without creating conflict copies!"
        );
        let merged = mac_vault.open_chat_thread(&thread.id).unwrap();
        let contents: Vec<&str> = merged
            .payload
            .messages
            .iter()
            .map(|m| m.content.as_str())
            .collect();
        assert_eq!(contents.len(), 6, "Expected all 6 messages across Mac + iPhone, got: {contents:?}");
        assert!(contents.contains(&"Mac initial private prompt"));
        assert!(contents.contains(&"Mac initial local reply."));
        assert!(contents.contains(&"iPhone offline follow-up question"));
        assert!(contents.contains(&"iPhone on-device reply."));
        assert!(contents.contains(&"Mac concurrent offline prompt"));
        assert!(contents.contains(&"Mac concurrent offline reply."));
    }

    #[test]
    fn permanent_shred_immediately_after_trash_never_resurrects_on_icloud_sync() {
        let shared = tempfile::tempdir().unwrap();
        let sync_dir = shared.path().join("Vahren");
        let sync_spec = sync_dir.to_string_lossy().to_string();

        let mac_a_dir = tempfile::tempdir().unwrap();
        let mut mac_a = SanctuaryVault::open_with_kdf(
            mac_a_dir.path().join("vault.db"),
            KdfParams::fast_for_tests(),
        )
        .unwrap();
        mac_a.create_sanctuary("shred-sync-pass-2026", None).unwrap();

        let doomed = mac_a
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "Delete Me Forever".into(),
                "Must never return after shred".into(),
                false,
            )
            .unwrap();
        let keeper = mac_a
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "Keep Me".into(),
                "Survives intact".into(),
                false,
            )
            .unwrap();

        // Sync both notes to iCloud Drive and bootstrap Mac B
        let rep1 = sync_vault_with_folder(&mut mac_a, &sync_spec, true).unwrap();
        assert_eq!(rep1.pushed_inner_frames, 2);

        let mac_b_dir = tempfile::tempdir().unwrap();
        let mac_b_db = mac_b_dir.path().join("vault.db");
        restore_snapshot_to_local(&sync_dir.join(SNAPSHOT_FILENAME), &mac_b_db).unwrap();
        let mut mac_b =
            SanctuaryVault::open_with_kdf(&mac_b_db, KdfParams::fast_for_tests()).unwrap();
        mac_b.unlock("shred-sync-pass-2026").unwrap();
        sync_vault_with_folder(&mut mac_b, &sync_spec, false).unwrap();
        assert_eq!(mac_b.list_chamber(CHAMBER_INNER_HEARTH).unwrap().records.len(), 2);

        // Mac A trashes AND immediately permanently shreds BEFORE any sync runs!
        mac_a.trash_entry(CHAMBER_INNER_HEARTH, &doomed.id).unwrap();
        assert!(
            mac_a
                .permanently_shred_entry(CHAMBER_INNER_HEARTH, &doomed.id)
                .unwrap()
        );

        // Next background sync on Mac A MUST push SoftDelete and NEVER resurrect `doomed`!
        let rep_shred = sync_vault_with_folder(&mut mac_a, &sync_spec, true).unwrap();
        assert_eq!(rep_shred.pushed_inner_frames, 1);
        let listed_a = mac_a.list_chamber(CHAMBER_INNER_HEARTH).unwrap();
        assert_eq!(listed_a.records.len(), 1);
        assert_eq!(listed_a.records[0].id, keeper.id);
        assert_eq!(listed_a.trashed_records.len(), 0);

        // Lock -> unlock -> sync again on Mac A: still permanently gone!
        mac_a.lock().unwrap();
        mac_a.unlock("shred-sync-pass-2026").unwrap();
        sync_vault_with_folder(&mut mac_a, &sync_spec, false).unwrap();
        let listed_a2 = mac_a.list_chamber(CHAMBER_INNER_HEARTH).unwrap();
        assert_eq!(listed_a2.records.len(), 1);
        assert_eq!(listed_a2.trashed_records.len(), 0);

        // Mac B syncs: receives SoftDelete (moves `doomed` out of active notes) and does NOT re-push it!
        sync_vault_with_folder(&mut mac_b, &sync_spec, false).unwrap();
        let listed_b = mac_b.list_chamber(CHAMBER_INNER_HEARTH).unwrap();
        assert_eq!(listed_b.records.len(), 1);
        assert_eq!(listed_b.records[0].id, keeper.id);

        // Mac A syncs once more after Mac B: still permanently gone!
        sync_vault_with_folder(&mut mac_a, &sync_spec, false).unwrap();
        assert_eq!(mac_a.list_chamber(CHAMBER_INNER_HEARTH).unwrap().records.len(), 1);
    }

    #[test]
    fn permanent_chat_delete_and_edited_then_trashed_note_never_resurrect() {
        let shared = tempfile::tempdir().unwrap();
        let sync_dir = shared.path().join("Vahren");
        let sync_spec = sync_dir.to_string_lossy().to_string();

        let mac_a_dir = tempfile::tempdir().unwrap();
        let mut mac_a = SanctuaryVault::open_with_kdf(
            mac_a_dir.path().join("vault.db"),
            KdfParams::fast_for_tests(),
        )
        .unwrap();
        mac_a.create_sanctuary("chat-shred-pass-2026", None).unwrap();

        let note = mac_a
            .save_entry(CHAMBER_INNER_HEARTH, None, "Draft".into(), "V1".into(), false)
            .unwrap();
        let thread = mac_a
            .create_chat_thread(Some("Temp Chat".into()), None, false)
            .unwrap();
        sync_vault_with_folder(&mut mac_a, &sync_spec, true).unwrap();

        let mac_b_dir = tempfile::tempdir().unwrap();
        let mac_b_db = mac_b_dir.path().join("vault.db");
        restore_snapshot_to_local(&sync_dir.join(SNAPSHOT_FILENAME), &mac_b_db).unwrap();
        let mut mac_b =
            SanctuaryVault::open_with_kdf(&mac_b_db, KdfParams::fast_for_tests()).unwrap();
        mac_b.unlock("chat-shred-pass-2026").unwrap();
        sync_vault_with_folder(&mut mac_b, &sync_spec, false).unwrap();

        // Mac B adds a concurrent note so Mac A gets pulled_frames > 0 on its next sync
        mac_b
            .save_entry(CHAMBER_INNER_HEARTH, None, "From Mac B".into(), "Hello".into(), false)
            .unwrap();
        sync_vault_with_folder(&mut mac_b, &sync_spec, false).unwrap();

        // Mac A edits `note`, immediately trashes it, and permanently deletes `thread`
        mac_a
            .save_entry(
                CHAMBER_INNER_HEARTH,
                Some(&note.id),
                "Draft Edited".into(),
                "V2 before trash".into(),
                false,
            )
            .unwrap();
        mac_a.trash_entry(CHAMBER_INNER_HEARTH, &note.id).unwrap();
        mac_a.delete_chat_thread(&thread.id, true).unwrap();

        // Mac A syncs with pulled_frames > 0: `note` MUST stay trashed and `thread` MUST stay shredded!
        let rep = sync_vault_with_folder(&mut mac_a, &sync_spec, false).unwrap();
        assert!(rep.pulled_inner_frames >= 1);
        let listed = mac_a.list_chamber(CHAMBER_INNER_HEARTH).unwrap();
        assert!(listed.records.iter().all(|r| r.id != note.id && r.id != thread.id));
        assert!(listed.records.iter().any(|r| r.title == "From Mac B"));
        assert!(listed.trashed_records.iter().any(|r| r.id == note.id));
        assert!(listed.trashed_records.iter().all(|r| r.id != thread.id));
    }

    #[test]
    fn icloud_backup_key_mode_a_and_mode_b_unlock_and_fresh_mac_restore_matrix() {
        let shared = tempfile::tempdir().unwrap();
        let sync_dir = shared.path().join("Vahren");
        let sync_spec = sync_dir.to_string_lossy().to_string();

        let mac1_dir = tempfile::tempdir().unwrap();
        let mut mac1 = SanctuaryVault::open_with_kdf(
            mac1_dir.path().join("vault.db"),
            KdfParams::fast_for_tests(),
        )
        .unwrap();
        let tid_kek = vahren_vault::crypto::random_touchid_kek();
        mac1.create_sanctuary_with_touchid_kek(&tid_kek).unwrap();
        mac1.save_entry(
            CHAMBER_INNER_HEARTH,
            None,
            "Cloud Key Note".into(),
            "Restored across devices".into(),
            false,
        )
        .unwrap();

        // Mode A: iCloud Keychain E2EE Backup Key
        let (env_a, kc_kek) = crate::backup_key::seal_keychain_backup_key(&mac1).unwrap();
        let rep = sync_vault_with_folder(&mut mac1, &sync_spec, true).unwrap();
        crate::backup_key::write_backup_key_and_trust_card(&sync_dir, &env_a, &rep.synced_at_utc)
            .unwrap();

        // Locked local Mac unlocks directly with Mode A Backup Key
        mac1.lock().unwrap();
        let loaded_a = crate::backup_key::read_backup_key_envelope(&sync_dir)
            .unwrap()
            .unwrap();
        let roots_a = crate::backup_key::open_keychain_backup_key(&loaded_a, &kc_kek).unwrap();
        let mut p = [0u8; 32];
        let mut s = [0u8; 32];
        p.copy_from_slice(&roots_a[..32]);
        s.copy_from_slice(&roots_a[32..]);
        assert!(mac1.unlock_with_verified_roots(p, s).unwrap().unlocked);

        // Fresh Mac #2 with NO snapshot bootstraps cleanly from Mode A roots + .vframe files
        let mac2_dir = tempfile::tempdir().unwrap();
        let mut mac2 = SanctuaryVault::open_with_kdf(
            mac2_dir.path().join("vault.db"),
            KdfParams::fast_for_tests(),
        )
        .unwrap();
        mac2.initialize_from_verified_roots(p, s).unwrap();
        sync_vault_with_folder(&mut mac2, &sync_spec, false).unwrap();
        assert_eq!(
            mac2.list_chamber(CHAMBER_INNER_HEARTH).unwrap().records[0].title,
            "Cloud Key Note"
        );

        // Mode B: Zero-Apple 2-of-2 Split Backup Key
        let (env_b, split_code) = crate::backup_key::seal_split_backup_key(&mac1).unwrap();
        crate::backup_key::write_backup_key_and_trust_card(&sync_dir, &env_b, &rep.synced_at_utc)
            .unwrap();
        let loaded_b = crate::backup_key::read_backup_key_envelope(&sync_dir)
            .unwrap()
            .unwrap();
        assert!(crate::backup_key::open_split_backup_key(&loaded_b, "VHRN-K2-WRONG-CODE").is_err());
        let roots_b = crate::backup_key::open_split_backup_key(&loaded_b, &split_code).unwrap();
        let mut p2 = [0u8; 32];
        let mut s2 = [0u8; 32];
        p2.copy_from_slice(&roots_b[..32]);
        s2.copy_from_slice(&roots_b[32..]);

        mac1.lock().unwrap();
        assert!(mac1.unlock_with_verified_roots(p2, s2).unwrap().unlocked);
    }
}
