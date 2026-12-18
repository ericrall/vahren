//! Pure-Rust, zero-RSA HTTP/1.1 client for `vahren-relay` and `vahren-node` (Home Sanctuary Box).
//!
//! Strictly opt-in: never makes outbound requests unless explicitly invoked with a user-configured
//! relay or LAN Home Node URL. Uses `std::net::TcpStream` with strict timeouts (no TLS/RSA crates
//! pulled into the workspace; pair with LAN/Tailscale/WireGuard or a TLS-terminating reverse proxy
//! until audited HTTPS transport is added for hosted relays).

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rand::RngCore;
use rand_core::OsRng;
use serde::{Deserialize, Serialize};
use vahren_core::heirloom::RecoveryShard;
use vahren_vault::SanctuaryVault;
use vahren_vault::crypto::{CHAMBER_FAMILY_ESTATE, CHAMBER_INNER_HEARTH, format_iso_utc};
use vahren_vault::store::JournalRecord;

use crate::envelope::{
    DeltaOp, GENESIS_CHAIN_HASH, ReplicatedJournalState, SyncDelta, SyncKeyMaterial, SyncScope,
    UniformSyncFrame, compute_delta_rev_hash, verify_and_decode_frames,
};
use crate::hsm_gate::{HsmAlertReceipt, SignedLivenessAction};

const IO_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_HTTP_RESPONSE_BYTES: usize = 100 * 1024 * 1024; // 100 MiB cap

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelayHealth {
    pub service: String,
    pub version: String,
    pub streams_count: usize,
    pub frames_count: usize,
    pub backups_count: usize,
    pub hsm_gates_count: usize,
    pub pbee_slots_count: usize,
    pub local_ai_reachable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupUploadReceipt {
    pub backup_id_hex: String,
    pub bytes: usize,
    pub sha256_hex: String,
    pub uploaded_at_utc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveSyncReport {
    pub relay_url: String,
    pub device_id: String,
    pub pulled_inner_frames: usize,
    pub pushed_inner_frames: usize,
    pub pulled_family_frames: usize,
    pub pushed_family_frames: usize,
    pub conflict_copies_created: usize,
    pub synced_at_utc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HsmRegisterRequest {
    pub vault_id: String,
    pub owner_slh_dsa_pk_hex: String,
    pub shard_5_index: u8,
    pub shard_5_bytes_hex: String,
    pub required_delay_days: u64,
    pub initial_day: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HsmStatusResponse {
    pub vault_id: String,
    pub state: String,
    pub last_checkin_day: u64,
    pub required_delay_days: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HsmInitiateRequest {
    pub current_day: u64,
    pub guardian_request_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HsmReleaseRequest {
    pub current_day: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HsmReleaseResponse {
    pub shard_index: u8,
    pub shard_bytes_hex: String,
}

/// Derives the deterministic opaque 32-byte backup identifier from `EstateRoot` (`secondary_root`).
/// Because it depends ONLY on `EstateRoot`, heirs who reconstruct `EstateRoot` from 3 printed
/// Family Envelopes can fetch the encrypted `vault.db` snapshot off a Home Node or relay even if
/// the owner's laptop was lost or destroyed — while `InnerHearthRoot` stays unreachable.
pub fn derive_estate_backup_id_hex(estate_root: &[u8; 32]) -> String {
    let mut h = blake3::Hasher::new_keyed(estate_root);
    h.update(b"VAHREN-ESTATE-BACKUP-ID-v1");
    hex::encode(h.finalize().as_bytes())
}

fn validate_http_token_free(s: &str, label: &str) -> Result<(), String> {
    if s.bytes().any(|b| b <= 0x20 || b == 0x7F || matches!(b, b'?' | b'#' | b'@')) {
        return Err(format!("Invalid characters in {label}"));
    }
    Ok(())
}

fn parse_http_base(base_url: &str) -> Result<(String, u16, String), String> {
    let trimmed = base_url.trim().trim_end_matches('/');
    validate_http_token_free(trimmed, "relay URL")?;
    let rest = if let Some(r) = trimmed.strip_prefix("http://") {
        r
    } else if trimmed.starts_with("https://") {
        return Err(
            "Direct HTTPS is not yet built into the zero-RSA client; connect to a local Home Node (`http://127.0.0.1:18770`) or tunnel over Tailscale/WireGuard/local TLS proxy."
                .into(),
        );
    } else {
        return Err("Relay URL must start with http:// (e.g. http://127.0.0.1:18770)".into());
    };

    let (host_port, base_path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], rest[idx..].to_string()),
        None => (rest, String::new()),
    };
    if host_port.is_empty() {
        return Err("Relay URL missing host".into());
    }
    let (host, port) = match host_port.rsplit_once(':') {
        Some((h, p)) if !h.is_empty() => {
            let parsed = p
                .parse::<u16>()
                .map_err(|_| format!("Invalid port in relay URL: {p}"))?;
            (h.to_string(), parsed)
        }
        _ => (host_port.to_string(), 80u16),
    };
    if !host
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'[' | b']' | b':'))
    {
        return Err("Invalid host characters in relay URL".into());
    }
    Ok((host, port, base_path))
}

fn http_request(
    base_url: &str,
    method: &str,
    path: &str,
    content_type: Option<&str>,
    body: &[u8],
) -> Result<(u16, Vec<u8>), String> {
    let (host, port, base_path) = parse_http_base(base_url)?;
    if path.bytes().any(|b| b < 0x21 || b == 0x7F) {
        return Err("Invalid characters in HTTP request path".into());
    }
    let full_path = format!("{base_path}{path}");
    let addr = (host.as_str(), port)
        .to_socket_addrs()
        .map_err(|e| format!("Failed resolving relay host {host}:{port}: {e}"))?
        .next()
        .ok_or_else(|| format!("No socket address for {host}:{port}"))?;

    let mut stream = TcpStream::connect_timeout(&addr, IO_TIMEOUT)
        .map_err(|e| format!("Failed connecting to relay at {host}:{port}: {e}"))?;
    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));

    let mut req = format!(
        "{method} {full_path} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\nContent-Length: {}\r\n",
        body.len()
    );
    if let Some(ct) = content_type {
        req.push_str(&format!("Content-Type: {ct}\r\n"));
    }
    req.push_str("\r\n");

    stream
        .write_all(req.as_bytes())
        .and_then(|_| stream.write_all(body))
        .and_then(|_| stream.flush())
        .map_err(|e| format!("Failed writing request to relay: {e}"))?;

    let mut raw = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                if raw.len() + n > MAX_HTTP_RESPONSE_BYTES {
                    return Err("Relay response exceeded maximum allowed size".into());
                }
                raw.extend_from_slice(&chunk[..n]);
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(format!("Failed reading relay response: {e}")),
        }
    }

    let header_end = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| "Malformed HTTP response from relay".to_string())?;
    let header_str = String::from_utf8_lossy(&raw[..header_end]);
    let status_line = header_str.lines().next().unwrap_or("");
    let status_code = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or_else(|| format!("Malformed HTTP status line: {status_line}"))?;
    let resp_body = raw[header_end + 4..].to_vec();
    Ok((status_code, resp_body))
}

pub fn check_relay_health(relay_url: &str) -> Result<RelayHealth, String> {
    let (code, body) = http_request(relay_url, "GET", "/v1/health", None, &[])?;
    if code != 200 {
        return Err(format!("Relay health check failed (HTTP {code})"));
    }
    serde_json::from_slice(&body).map_err(|e| format!("Invalid health JSON: {e}"))
}

pub fn push_frame(relay_url: &str, frame: &UniformSyncFrame) -> Result<u64, String> {
    let sid = hex::encode(frame.stream_id);
    let payload = serde_json::to_vec(frame).map_err(|e| format!("Frame serialize failed: {e}"))?;
    let (code, body) = http_request(
        relay_url,
        "POST",
        &format!("/v1/streams/{sid}/frames"),
        Some("application/json"),
        &payload,
    )?;
    if code != 200 && code != 201 {
        return Err(format!(
            "Relay rejected frame ({code}): {}",
            String::from_utf8_lossy(&body)
        ));
    }
    let val: serde_json::Value =
        serde_json::from_slice(&body).map_err(|e| format!("Invalid push response JSON: {e}"))?;
    val.get("seq")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| "Missing seq in relay push response".to_string())
}

pub fn pull_frames_since(
    relay_url: &str,
    stream_id: &[u8; 32],
    after_seq: u64,
) -> Result<Vec<UniformSyncFrame>, String> {
    let sid = hex::encode(stream_id);
    let (code, body) = http_request(
        relay_url,
        "GET",
        &format!("/v1/streams/{sid}/frames?after={after_seq}"),
        None,
        &[],
    )?;
    if code != 200 {
        return Err(format!(
            "Relay pull failed ({code}): {}",
            String::from_utf8_lossy(&body)
        ));
    }
    serde_json::from_slice(&body).map_err(|e| format!("Invalid frames JSON: {e}"))
}

pub fn upload_encrypted_backup(
    relay_url: &str,
    backup_id_hex: &str,
    encrypted_db_bytes: &[u8],
) -> Result<BackupUploadReceipt, String> {
    let (code, body) = http_request(
        relay_url,
        "PUT",
        &format!("/v1/backups/{backup_id_hex}"),
        Some("application/octet-stream"),
        encrypted_db_bytes,
    )?;
    if code != 200 && code != 201 {
        return Err(format!(
            "Backup upload failed ({code}): {}",
            String::from_utf8_lossy(&body)
        ));
    }
    serde_json::from_slice(&body).map_err(|e| format!("Invalid backup receipt JSON: {e}"))
}

pub fn download_encrypted_backup(relay_url: &str, backup_id_hex: &str) -> Result<Vec<u8>, String> {
    let (code, body) = http_request(
        relay_url,
        "GET",
        &format!("/v1/backups/{backup_id_hex}"),
        None,
        &[],
    )?;
    if code != 200 {
        return Err(format!(
            "Backup download failed ({code}): {}",
            String::from_utf8_lossy(&body)
        ));
    }
    Ok(body)
}

pub fn hsm_register(
    relay_url: &str,
    req: &HsmRegisterRequest,
) -> Result<HsmStatusResponse, String> {
    let payload = serde_json::to_vec(req).map_err(|e| format!("Serialize error: {e}"))?;
    let (code, body) = http_request(
        relay_url,
        "POST",
        "/v1/hsm/register",
        Some("application/json"),
        &payload,
    )?;
    if code != 200 && code != 201 {
        return Err(format!(
            "HSM register failed ({code}): {}",
            String::from_utf8_lossy(&body)
        ));
    }
    serde_json::from_slice(&body).map_err(|e| format!("Invalid HSM status JSON: {e}"))
}

pub fn hsm_status(relay_url: &str, vault_id: &str) -> Result<HsmStatusResponse, String> {
    let (code, body) = http_request(
        relay_url,
        "GET",
        &format!("/v1/hsm/{vault_id}/status"),
        None,
        &[],
    )?;
    if code != 200 {
        return Err(format!(
            "HSM status failed ({code}): {}",
            String::from_utf8_lossy(&body)
        ));
    }
    serde_json::from_slice(&body).map_err(|e| format!("Invalid HSM status JSON: {e}"))
}

pub fn hsm_initiate(
    relay_url: &str,
    vault_id: &str,
    current_day: u64,
    note: &str,
) -> Result<HsmAlertReceipt, String> {
    let payload = serde_json::to_vec(&HsmInitiateRequest {
        current_day,
        guardian_request_note: note.to_string(),
    })
    .map_err(|e| format!("Serialize error: {e}"))?;
    let (code, body) = http_request(
        relay_url,
        "POST",
        &format!("/v1/hsm/{vault_id}/initiate"),
        Some("application/json"),
        &payload,
    )?;
    if code != 200 {
        return Err(format!(
            "HSM initiate failed ({code}): {}",
            String::from_utf8_lossy(&body)
        ));
    }
    serde_json::from_slice(&body).map_err(|e| format!("Invalid HSM alert JSON: {e}"))
}

pub fn hsm_submit_owner_action(
    relay_url: &str,
    action: &SignedLivenessAction,
) -> Result<HsmStatusResponse, String> {
    let payload = serde_json::to_vec(action).map_err(|e| format!("Serialize error: {e}"))?;
    let (code, body) = http_request(
        relay_url,
        "POST",
        &format!("/v1/hsm/{}/owner-action", action.vault_id),
        Some("application/json"),
        &payload,
    )?;
    if code != 200 {
        return Err(format!(
            "HSM owner action rejected ({code}): {}",
            String::from_utf8_lossy(&body)
        ));
    }
    serde_json::from_slice(&body).map_err(|e| format!("Invalid HSM status JSON: {e}"))
}

pub fn hsm_try_release(
    relay_url: &str,
    vault_id: &str,
    current_day: u64,
) -> Result<RecoveryShard, String> {
    let payload = serde_json::to_vec(&HsmReleaseRequest { current_day })
        .map_err(|e| format!("Serialize error: {e}"))?;
    let (code, body) = http_request(
        relay_url,
        "POST",
        &format!("/v1/hsm/{vault_id}/release"),
        Some("application/json"),
        &payload,
    )?;
    if code != 200 {
        return Err(format!(
            "HSM release refused ({code}): {}",
            String::from_utf8_lossy(&body)
        ));
    }
    let parsed: HsmReleaseResponse =
        serde_json::from_slice(&body).map_err(|e| format!("Invalid release JSON: {e}"))?;
    let bytes =
        hex::decode(&parsed.shard_bytes_hex).map_err(|_| "Corrupt shard hex".to_string())?;
    Ok(RecoveryShard {
        index: parsed.shard_index,
        label: "Swiss HSM Shard 5".into(),
        bytes,
    })
}

/// Snapshots the encrypted SQLite vault via `VACUUM INTO` and uploads the opaque ciphertext blob
/// to `relay_url` under an `EstateRoot`-derived backup ID.
pub fn backup_vault_to_relay(
    vault: &mut SanctuaryVault,
    relay_url: &str,
) -> Result<BackupUploadReceipt, String> {
    let backup_id_hex = vault.with_unlocked_keys(|keys| {
        if keys.mode != vahren_vault::crypto::VaultMode::Real {
            return Err("Backup upload is barred in Travel Decoy mode.".into());
        }
        Ok(derive_estate_backup_id_hex(&keys.secondary_root))
    })?;

    let mut rand_suffix = [0u8; 8];
    OsRng.fill_bytes(&mut rand_suffix);
    let tmp_path = std::env::temp_dir().join(format!(
        "vahren-relay-backup-{}.db",
        hex::encode(rand_suffix)
    ));
    vault.backup_encrypted_vault(&tmp_path)?;
    let bytes = std::fs::read(&tmp_path)
        .map_err(|e| format!("Failed reading encrypted backup snapshot: {e}"))?;
    let _ = std::fs::remove_file(&tmp_path);

    let receipt = upload_encrypted_backup(relay_url, &backup_id_hex, &bytes)?;
    let mut cfg = vault.load_real_config()?;
    cfg.sync_relay_url = Some(relay_url.trim().trim_end_matches('/').to_string());
    cfg.last_backup_utc = Some(receipt.uploaded_at_utc.clone());
    vault.save_real_config(&cfg)?;
    Ok(receipt)
}

fn decode_hash_hex(hex_opt: Option<&str>) -> [u8; 32] {
    hex_opt
        .and_then(|s| hex::decode(s).ok())
        .and_then(|v| <[u8; 32]>::try_from(v).ok())
        .unwrap_or(GENESIS_CHAIN_HASH)
}

struct ChamberSyncArgs<'a> {
    relay_url: &'a str,
    device_id: &'a str,
    chamber: &'a str,
    sync_key: &'a [u8; 32],
    stream_id: &'a [u8; 32],
    last_seq: u64,
    last_head_hash: [u8; 32],
}

fn sync_one_chamber(
    vault: &mut SanctuaryVault,
    args: ChamberSyncArgs<'_>,
) -> Result<(u64, [u8; 32], usize, usize, usize), String> {
    let ChamberSyncArgs {
        relay_url,
        device_id,
        chamber,
        sync_key,
        stream_id,
        last_seq,
        last_head_hash,
    } = args;
    // 1. Pull full remote log from seq=0 so our causal-frontier reducer has complete DAG history
    //    (while still verifying chain integrity from genesis -> tip).
    let all_remote_frames = pull_frames_since(relay_url, stream_id, 0)?;
    let (remote_deltas, next_seq, head_hash) = verify_and_decode_frames(
        &all_remote_frames,
        sync_key,
        stream_id,
        1,
        GENESIS_CHAIN_HASH,
    )
    .map_err(|e| format!("Relay frame verification failed for {chamber}: {e:?}"))?;

    // Anti-rollback guard against our locally stored encrypted cursor!
    if next_seq <= last_seq && last_seq > 0 {
        return Err(format!(
            "Relay rollback detected on {chamber}: local seq {last_seq} ahead of relay seq {}",
            next_seq.saturating_sub(1)
        ));
    }
    if last_seq > 0 {
        let anchor = all_remote_frames
            .get((last_seq - 1) as usize)
            .ok_or_else(|| format!("Relay truncated frame {last_seq} on {chamber}"))?;
        if anchor.frame_hash != last_head_hash {
            return Err(format!(
                "Relay history fork/tamper detected at seq {last_seq} on {chamber}"
            ));
        }
    }

    let pulled_new_count = all_remote_frames
        .iter()
        .filter(|f| f.seq > last_seq)
        .count();

    // 2. Build remote causal frontier state
    let mut merged = ReplicatedJournalState::default();
    let mut remote_state_only = ReplicatedJournalState::default();
    for d in &remote_deltas {
        merged.apply_delta(d);
        remote_state_only.apply_delta(d);
    }

    // 3. Collect local active, trashed, and permanently shredded records in this chamber
    let listed = vault.list_chamber(chamber)?;
    let local_map: BTreeMap<String, JournalRecord> = listed
        .records
        .into_iter()
        .map(|r| (r.id.clone(), r))
        .collect();
    let local_trashed: BTreeMap<String, JournalRecord> = listed
        .trashed_records
        .into_iter()
        .map(|r| (r.id.clone(), r))
        .collect();
    let shredded_record_ids = vault
        .load_real_config()
        .map(|c| c.shredded_record_ids)
        .unwrap_or_default();

    let mut deltas_to_push: Vec<SyncDelta> = Vec::new();
    for (rec_id, rec) in &local_map {
        let remote_match = remote_state_only.entries.get(rec_id);
        let matches_remote = remote_match
            .map(|re| {
                !re.deleted
                    && re.title == rec.title
                    && re.body == rec.body
                    && re.tags == rec.tags
            })
            .unwrap_or(false);
        if matches_remote {
            continue;
        }
        // Only treat as a causal descendant if we had already seen the remote revision previously
        // AND our local updated_at strictly exceeds remote; otherwise mark as concurrent fork on base!
        let (base_rev, lamport) = match remote_match {
            Some(re) if rec.updated_at > re.updated_at && pulled_new_count == 0 => {
                (Some(re.rev_hash.clone()), re.lamport_ts + 1)
            }
            Some(re) => (None, re.lamport_ts.max(1) + 1),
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
        let _ = compute_delta_rev_hash(&delta);
        merged.apply_delta(&delta);
        deltas_to_push.push(delta);
    }

    for (rec_id, rec) in &local_trashed {
        let Some(re) = remote_state_only.entries.get(rec_id) else {
            continue;
        };
        if re.deleted {
            continue;
        }
        let trashed_at = rec.trashed_at.unwrap_or(rec.updated_at);
        if trashed_at >= re.updated_at || pulled_new_count == 0 {
            let delta = SyncDelta {
                device_id: device_id.to_string(),
                record_id: rec_id.clone(),
                lamport_ts: re.lamport_ts + 1,
                base_rev_hash: Some(re.rev_hash.clone()),
                op: DeltaOp::SoftDelete {
                    deleted_at: trashed_at.max(re.updated_at),
                },
            };
            merged.apply_delta(&delta);
            deltas_to_push.push(delta);
        }
    }

    for (rec_id, &shredded_at) in &shredded_record_ids {
        if local_map.contains_key(rec_id) || local_trashed.contains_key(rec_id) {
            continue;
        }
        let Some(re) = remote_state_only.entries.get(rec_id) else {
            continue;
        };
        if re.deleted {
            continue;
        }
        if shredded_at >= re.updated_at || pulled_new_count == 0 {
            let delta = SyncDelta {
                device_id: device_id.to_string(),
                record_id: rec_id.clone(),
                lamport_ts: re.lamport_ts + 1,
                base_rev_hash: Some(re.rev_hash.clone()),
                op: DeltaOp::SoftDelete {
                    deleted_at: shredded_at.max(re.updated_at),
                },
            };
            merged.apply_delta(&delta);
            deltas_to_push.push(delta);
        }
    }

    // 4. Persist any remote entries or newly created conflict copies back into local vault
    let mut conflicts_created = 0usize;
    for (entry_id, entry) in &merged.entries {
        if entry.deleted {
            if local_map.contains_key(entry_id) {
                vault.trash_entry(chamber, entry_id)?;
            }
            continue;
        }
        if let Some(&shredded_at) = shredded_record_ids.get(entry_id)
            && entry.updated_at <= shredded_at
        {
            continue;
        }
        let needs_local_write = match local_map.get(entry_id) {
            None => true,
            Some(loc) => {
                loc.title != entry.title || loc.body != entry.body || loc.tags != entry.tags
            }
        };
        if needs_local_write {
            if entry_id.contains("__conflict_") {
                conflicts_created += 1;
            }
            let preserve_pbee = local_map.get(entry_id).map(|r| r.pbee_sealed).unwrap_or(false);
            vault.save_entry_full(
                chamber,
                Some(entry_id),
                entry.title.clone(),
                entry.body.clone(),
                preserve_pbee,
                Some(entry.tags.clone()),
                Some(entry.updated_at),
            )?;
        }
    }

    // 5. Push new local deltas as 4 KiB hash-chained encrypted frames
    let mut cur_seq = next_seq;
    let mut cur_head = head_hash;
    let mut pushed_count = 0usize;
    for delta in &deltas_to_push {
        let frame = UniformSyncFrame::seal(sync_key, stream_id, cur_seq, cur_head, delta)
            .map_err(|e| format!("Failed sealing sync frame: {e:?}"))?;
        let assigned = push_frame(relay_url, &frame)?;
        if assigned != cur_seq {
            return Err(format!(
                "Relay sequence mismatch: expected {cur_seq}, got {assigned}"
            ));
        }
        cur_head = frame.frame_hash;
        cur_seq += 1;
        pushed_count += 1;
    }

    Ok((
        cur_seq - 1,
        cur_head,
        pulled_new_count,
        pushed_count,
        conflicts_created,
    ))
}

/// Executes a full end-to-end encrypted blind-relay sync for BOTH isolated streams (`My Journal`
/// and `Family Folder`) against `relay_url`. Rejects Travel Decoy vaults structurally.
pub fn sync_vault_with_relay(
    vault: &mut SanctuaryVault,
    relay_url: &str,
) -> Result<LiveSyncReport, String> {
    let clean_url = relay_url.trim().trim_end_matches('/').to_string();
    let (ih_key, ih_stream, fe_key, fe_stream) = vault.with_unlocked_keys(|keys| {
        let mat = SyncKeyMaterial::derive_from_unlocked(keys).map_err(|e| match e {
            crate::envelope::SyncError::DecoySyncForbidden => {
                "Sync is structurally disabled in Travel Decoy mode.".to_string()
            }
            other => format!("Sync key derivation failed: {other:?}"),
        })?;
        let (ik, is) = mat.key_and_stream(SyncScope::InnerHearth);
        let (fk, fs) = mat.key_and_stream(SyncScope::FamilyEstate);
        Ok((*ik, *is, *fk, *fs))
    })?;

    let mut cfg = vault.load_real_config()?;
    let device_id = cfg.sync_device_id.clone().unwrap_or_else(|| {
        let mut r = [0u8; 4];
        OsRng.fill_bytes(&mut r);
        format!("mac-{}", hex::encode(r))
    });
    cfg.sync_device_id = Some(device_id.clone());
    cfg.sync_relay_url = Some(clean_url.clone());

    let (ih_seq, ih_head, pulled_ih, pushed_ih, conf_ih) = sync_one_chamber(
        vault,
        ChamberSyncArgs {
            relay_url: &clean_url,
            device_id: &device_id,
            chamber: CHAMBER_INNER_HEARTH,
            sync_key: &ih_key,
            stream_id: &ih_stream,
            last_seq: cfg.sync_inner_seq,
            last_head_hash: decode_hash_hex(cfg.sync_inner_head_hex.as_deref()),
        },
    )?;
    let (fe_seq, fe_head, pulled_fe, pushed_fe, conf_fe) = sync_one_chamber(
        vault,
        ChamberSyncArgs {
            relay_url: &clean_url,
            device_id: &device_id,
            chamber: CHAMBER_FAMILY_ESTATE,
            sync_key: &fe_key,
            stream_id: &fe_stream,
            last_seq: cfg.sync_family_seq,
            last_head_hash: decode_hash_hex(cfg.sync_family_head_hex.as_deref()),
        },
    )?;

    cfg.sync_inner_seq = ih_seq;
    cfg.sync_inner_head_hex = if ih_seq > 0 {
        Some(hex::encode(ih_head))
    } else {
        None
    };
    cfg.sync_family_seq = fe_seq;
    cfg.sync_family_head_hex = if fe_seq > 0 {
        Some(hex::encode(fe_head))
    } else {
        None
    };
    vault.save_real_config(&cfg)?;

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    Ok(LiveSyncReport {
        relay_url: clean_url,
        device_id,
        pulled_inner_frames: pulled_ih,
        pushed_inner_frames: pushed_ih,
        pulled_family_frames: pulled_fe,
        pushed_family_frames: pushed_fe,
        conflict_copies_created: conf_ih + conf_fe,
        synced_at_utc: format_iso_utc(now),
    })
}
