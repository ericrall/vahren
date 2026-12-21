//! `vahren-relay` — Zero-plaintext blind E2EE sync relay, encrypted vault backup store,
//! LAN PBEE share store, and `FIPS 205 SLH-DSA` 30-day Family Check-In HTTP server.
//!
//! Security boundary:
//! - Stores ONLY opaque 4 KiB-padded `UniformSyncFrame` ciphertexts, opaque encrypted `vault.db`
//!   backup blobs, opaque Home-Node PBEE shares, and `SLH-DSA`-authenticated HSM liveness state.
//! - Rejects any non-4KiB-aligned frame, sequence gap, rollback, or frame-hash mismatch.
//! - Zero user accounts, zero emails, zero RSA, `#![forbid(unsafe_code)]`.

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rand::RngCore;
use rand_core::OsRng;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use vahren_core::heirloom::{LivenessState, RecoveryShard};
use vahren_core::hybrid_kem::{
    MlKem1024Backend, PhysicalPsk, PqChannelKeys, TripleHybridCiphertext, TripleHybridSecretKey,
    PQ_KEM_ALG_X25519_PSK, PQ_KEM_ALG_XWING_MLKEM1024, triple_hybrid_decaps, triple_hybrid_keygen,
    x25519_psk_decaps,
};
use vahren_sync::client::{
    BackupUploadReceipt, HsmInitiateRequest, HsmRegisterRequest, HsmReleaseRequest,
    HsmReleaseResponse, HsmStatusResponse, RelayHealth,
};
use vahren_sync::envelope::{
    GENESIS_CHAIN_HASH, SYNC_FRAME_BUCKET, UniformSyncFrame, compute_frame_hash,
};
use vahren_sync::hsm_gate::{AuthenticatedSwissHsm, SignedLivenessAction};
use vahren_vault::crypto::format_iso_utc;
use vahren_vault::transfer::{base64_decode_std, base64_encode_std};

const MAX_REQUEST_BYTES: usize = 100 * 1024 * 1024; // 100 MiB
const MAX_CONCURRENT_CONNS: usize = 64;
const REQUEST_DEADLINE: Duration = Duration::from_secs(15);
const PQ_KEY_ROTATION_SECS: u64 = 3600;
const PQ_SESSION_TTL_SECS: u64 = 900;
const MAX_PQ_SESSIONS: usize = 64;

struct RotatingPqKey {
    key_id: String,
    secret_key: TripleHybridSecretKey<MlKem1024Backend>,
    created_at: Instant,
}

impl RotatingPqKey {
    fn generate() -> Result<Self, String> {
        let (_, secret_key) = triple_hybrid_keygen::<MlKem1024Backend>()
            .map_err(|_| "Failed generating ML-KEM-1024 + X25519 relay keypair".to_string())?;
        let mut id_bytes = [0u8; 8];
        OsRng.fill_bytes(&mut id_bytes);
        Ok(Self {
            key_id: hex::encode(id_bytes),
            secret_key,
            created_at: Instant::now(),
        })
    }
}

struct PqServerSession {
    keys: PqChannelKeys,
    last_client_seq: Option<u64>,
    last_active: Instant,
}

#[derive(Serialize)]
struct PqKeyResponse {
    key_id: String,
    kem_alg: String,
    x25519_pk_b64: String,
    mlkem1024_pk_b64: String,
    psk_bound: bool,
}

#[derive(Deserialize)]
struct PqHandshakeRequest {
    key_id: String,
    kem_alg: String,
    x25519_ephemeral_pk_b64: String,
    #[serde(default)]
    mlkem1024_ct_b64: Option<String>,
}

#[derive(Serialize)]
struct PqHandshakeResponse {
    pq_session_id: String,
    kem_alg: String,
    confirm_mac_hex: String,
    ttl_secs: u64,
}

struct RelayState {
    conn: Connection,
    hsm_gates: HashMap<String, AuthenticatedSwissHsm>,
    service_name: String,
    /// Authoritative clock override strictly for deterministic unit tests (never settable via HTTP).
    test_clock_day: Option<u64>,
    /// Optional loopback AI port override strictly for deterministic LAN GPU tests.
    test_ai_port: Option<u16>,
    /// Strict security policy: reject unencrypted `/v1/ai/chat` and `/v1/pbee/*` requests.
    require_pq: bool,
    /// Ephemeral RAM-only rotating `X-Wing` (`ML-KEM-1024 + X25519`) responder keypair.
    pq_current_key: RotatingPqKey,
    pq_previous_key: Option<RotatingPqKey>,
    /// Bounded RAM-only active PQ channel sessions (`ZeroizeOnDrop` via `PqChannelKeys`).
    pq_sessions: HashMap<String, PqServerSession>,
}

impl RelayState {
    fn open(db_path: &Path, service_name: String) -> Result<Self, String> {
        if let Some(parent) = db_path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed creating relay DB directory: {e}"))?;
        }
        let conn = Connection::open(db_path)
            .map_err(|e| format!("Failed opening relay SQLite DB: {e}"))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = FULL;
             CREATE TABLE IF NOT EXISTS sync_frames (
                 stream_id TEXT NOT NULL,
                 seq INTEGER NOT NULL,
                 prev_frame_hash BLOB NOT NULL,
                 nonce BLOB NOT NULL,
                 ciphertext BLOB NOT NULL,
                 frame_hash BLOB NOT NULL,
                 PRIMARY KEY (stream_id, seq)
             );
             CREATE TABLE IF NOT EXISTS encrypted_backups (
                 backup_id TEXT PRIMARY KEY,
                 blob BLOB NOT NULL,
                 sha256_hex TEXT NOT NULL,
                 uploaded_at_utc TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS pbee_slots (
                 slot_id TEXT PRIMARY KEY,
                 blob BLOB NOT NULL
             );",
        )
        .map_err(|e| format!("Failed initializing relay schema: {e}"))?;

        Ok(Self {
            conn,
            hsm_gates: HashMap::new(),
            service_name,
            test_clock_day: None,
            test_ai_port: None,
            require_pq: false,
            pq_current_key: RotatingPqKey::generate()?,
            pq_previous_key: None,
            pq_sessions: HashMap::new(),
        })
    }

    fn maybe_rotate_pq_key(&mut self) {
        if self.pq_current_key.created_at.elapsed() >= Duration::from_secs(PQ_KEY_ROTATION_SECS)
            && let Ok(fresh) = RotatingPqKey::generate()
        {
            let prev = std::mem::replace(&mut self.pq_current_key, fresh);
            self.pq_previous_key = Some(prev);
        }
    }

    fn current_pq_key_response(&mut self) -> PqKeyResponse {
        self.maybe_rotate_pq_key();
        let pk = self.pq_current_key.secret_key.public_key();
        PqKeyResponse {
            key_id: self.pq_current_key.key_id.clone(),
            kem_alg: PQ_KEM_ALG_XWING_MLKEM1024.to_string(),
            x25519_pk_b64: base64_encode_std(&pk.x25519_pk),
            mlkem1024_pk_b64: base64_encode_std(&pk.mlkem_pk_bytes()),
            psk_bound: false,
        }
    }

    fn prune_pq_sessions(&mut self) {
        let ttl = Duration::from_secs(PQ_SESSION_TTL_SECS);
        self.pq_sessions.retain(|_, s| s.last_active.elapsed() < ttl);
    }

    fn establish_pq_session(&mut self, req: &PqHandshakeRequest) -> Result<PqHandshakeResponse, (u16, String)> {
        self.prune_pq_sessions();
        let target_key = if self.pq_current_key.key_id == req.key_id {
            &self.pq_current_key.secret_key
        } else if let Some(prev) = self.pq_previous_key.as_ref()
            && prev.key_id == req.key_id
        {
            &prev.secret_key
        } else {
            return Err((409, "PQ key rotated or unknown; fetch GET /v1/pq/key again".into()));
        };

        let eph_raw = base64_decode_std(&req.x25519_ephemeral_pk_b64)
            .map_err(|_| (400, "Invalid x25519_ephemeral_pk_b64".to_string()))?;
        let eph_arr: [u8; 32] = eph_raw
            .try_into()
            .map_err(|_| (400, "x25519_ephemeral_pk must be 32 bytes".to_string()))?;

        // Home Box LAN endpoints operate without a per-device pairing secret unless explicitly bound;
        // explicit zero PSK still provides full IND-CCA ML-KEM-1024 + X25519 hybrid forward secrecy.
        let psk = PhysicalPsk([0u8; 32]);
        let (session_key, negotiated_alg) = match req.kem_alg.as_str() {
            PQ_KEM_ALG_XWING_MLKEM1024 => {
                let ct_b64 = req
                    .mlkem1024_ct_b64
                    .as_deref()
                    .ok_or_else(|| (400, "Missing mlkem1024_ct_b64".to_string()))?;
                let ct_raw = base64_decode_std(ct_b64)
                    .map_err(|_| (400, "Invalid mlkem1024_ct_b64".to_string()))?;
                let ct = TripleHybridCiphertext::<MlKem1024Backend>::from_parts(eph_arr, &ct_raw)
                    .map_err(|_| (400, "Invalid ML-KEM-1024 ciphertext".to_string()))?;
                let sk = triple_hybrid_decaps::<MlKem1024Backend>(target_key, &ct, &psk)
                    .map_err(|_| (400, "ML-KEM-1024 decapsulation failed".to_string()))?;
                (sk, PQ_KEM_ALG_XWING_MLKEM1024.to_string())
            }
            PQ_KEM_ALG_X25519_PSK => {
                let sk = x25519_psk_decaps(target_key, &eph_arr, &psk)
                    .map_err(|_| (400, "X25519 decapsulation failed".to_string()))?;
                (sk, PQ_KEM_ALG_X25519_PSK.to_string())
            }
            _ => return Err((400, "Unsupported kem_alg".into())),
        };

        if self.pq_sessions.len() >= MAX_PQ_SESSIONS
            && let Some(oldest_id) = self
                .pq_sessions
                .iter()
                .min_by_key(|(_, s)| s.last_active)
                .map(|(k, _)| k.clone())
        {
            self.pq_sessions.remove(&oldest_id);
        }

        let mut sid_raw = [0u8; 16];
        OsRng.fill_bytes(&mut sid_raw);
        let pq_session_id = hex::encode(sid_raw);
        let keys = PqChannelKeys::derive(&session_key, &pq_session_id);
        let confirm_mac_hex = keys.confirm_mac_hex.clone();
        self.pq_sessions.insert(
            pq_session_id.clone(),
            PqServerSession {
                keys,
                last_client_seq: None,
                last_active: Instant::now(),
            },
        );
        Ok(PqHandshakeResponse {
            pq_session_id,
            kem_alg: negotiated_alg,
            confirm_mac_hex,
            ttl_secs: PQ_SESSION_TTL_SECS,
        })
    }

    fn checkout_pq_session(
        &mut self,
        session_id: &str,
        seq: u64,
    ) -> Result<PqChannelKeys, (u16, String)> {
        self.prune_pq_sessions();
        let entry = self
            .pq_sessions
            .get_mut(session_id)
            .ok_or_else(|| (401, "Unknown or expired PQ session; renegotiate handshake".to_string()))?;
        if let Some(prev) = entry.last_client_seq
            && seq <= prev
        {
            return Err((401, "PQ frame sequence replay rejected".into()));
        }
        entry.last_client_seq = Some(seq);
        entry.last_active = Instant::now();
        Ok(entry.keys.clone())
    }

    fn current_epoch_day(&self) -> u64 {
        if let Some(day) = self.test_clock_day {
            return day;
        }
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() / 86_400)
            .unwrap_or(0)
    }

    fn health(&self, local_ai_reachable: bool) -> RelayHealth {
        let streams_count: i64 = self
            .conn
            .query_row("SELECT COUNT(DISTINCT stream_id) FROM sync_frames", [], |r| {
                r.get(0)
            })
            .unwrap_or(0);
        let frames_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM sync_frames", [], |r| r.get(0))
            .unwrap_or(0);
        let backups_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM encrypted_backups", [], |r| r.get(0))
            .unwrap_or(0);
        let pbee_slots_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM pbee_slots", [], |r| r.get(0))
            .unwrap_or(0);

        RelayHealth {
            service: self.service_name.clone(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            streams_count: streams_count as usize,
            frames_count: frames_count as usize,
            backups_count: backups_count as usize,
            hsm_gates_count: self.hsm_gates.len(),
            pbee_slots_count: pbee_slots_count as usize,
            local_ai_reachable,
        }
    }

    fn push_frame(&mut self, stream_id_hex: &str, frame: UniformSyncFrame) -> Result<u64, String> {
        let sid_from_frame = hex::encode(frame.stream_id);
        if sid_from_frame != stream_id_hex {
            return Err("stream_id in URL does not match frame payload".into());
        }
        if frame.ciphertext.len() < SYNC_FRAME_BUCKET + 16
            || frame.ciphertext.len() % SYNC_FRAME_BUCKET != 16
        {
            return Err("Frame ciphertext violates 4 KiB uniform padding invariant".into());
        }

        let last: Option<(u64, Vec<u8>)> = self
            .conn
            .query_row(
                "SELECT seq, frame_hash FROM sync_frames WHERE stream_id = ?1 ORDER BY seq DESC LIMIT 1",
                params![stream_id_hex],
                |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, Vec<u8>>(1)?)),
            )
            .optional()
            .map_err(|e| format!("DB query failed: {e}"))?;

        let (expected_seq, expected_prev) = match last {
            None => (1u64, GENESIS_CHAIN_HASH),
            Some((seq, hash_vec)) => {
                let prev: [u8; 32] = hash_vec
                    .try_into()
                    .map_err(|_| "Corrupt stored frame_hash".to_string())?;
                (seq + 1, prev)
            }
        };

        if frame.seq != expected_seq {
            return Err(format!(
                "Invalid sequence number: expected {expected_seq}, got {}",
                frame.seq
            ));
        }
        if frame.prev_frame_hash != expected_prev {
            return Err("Parent frame hash mismatch (possible rollback or fork)".into());
        }
        let recomputed = compute_frame_hash(
            &frame.stream_id,
            frame.seq,
            &frame.prev_frame_hash,
            &frame.nonce,
            &frame.ciphertext,
        );
        if recomputed != frame.frame_hash {
            return Err("Frame hash integrity check failed".into());
        }

        self.conn
            .execute(
                "INSERT INTO sync_frames (stream_id, seq, prev_frame_hash, nonce, ciphertext, frame_hash)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    stream_id_hex,
                    frame.seq as i64,
                    frame.prev_frame_hash.as_slice(),
                    frame.nonce.as_slice(),
                    frame.ciphertext.as_slice(),
                    frame.frame_hash.as_slice(),
                ],
            )
            .map_err(|e| format!("Failed inserting frame: {e}"))?;

        Ok(frame.seq)
    }

    fn pull_frames(&self, stream_id_hex: &str, after_seq: u64) -> Result<Vec<UniformSyncFrame>, String> {
        if after_seq > i64::MAX as u64 {
            return Err("after_seq exceeds signed 64-bit SQLite range".into());
        }
        let sid_bytes: [u8; 32] = hex::decode(stream_id_hex)
            .map_err(|_| "Invalid stream_id hex".to_string())?
            .try_into()
            .map_err(|_| "stream_id must be 32 bytes (64 hex chars)".to_string())?;

        let mut stmt = self
            .conn
            .prepare(
                "SELECT seq, prev_frame_hash, nonce, ciphertext, frame_hash
                 FROM sync_frames WHERE stream_id = ?1 AND seq > ?2 ORDER BY seq ASC",
            )
            .map_err(|e| format!("Prepare failed: {e}"))?;
        let rows = stmt
            .query_map(params![stream_id_hex, after_seq as i64], |r| {
                Ok((
                    r.get::<_, i64>(0)? as u64,
                    r.get::<_, Vec<u8>>(1)?,
                    r.get::<_, Vec<u8>>(2)?,
                    r.get::<_, Vec<u8>>(3)?,
                    r.get::<_, Vec<u8>>(4)?,
                ))
            })
            .map_err(|e| format!("Query failed: {e}"))?;

        let mut out = Vec::new();
        for row in rows {
            let (seq, prev_v, nonce_v, ct, fh_v) = row.map_err(|e| format!("Row error: {e}"))?;
            out.push(UniformSyncFrame {
                stream_id: sid_bytes,
                seq,
                prev_frame_hash: prev_v
                    .try_into()
                    .map_err(|_| "Corrupt prev_frame_hash".to_string())?,
                nonce: nonce_v
                    .try_into()
                    .map_err(|_| "Corrupt nonce".to_string())?,
                ciphertext: ct,
                frame_hash: fh_v
                    .try_into()
                    .map_err(|_| "Corrupt frame_hash".to_string())?,
            });
        }
        Ok(out)
    }

    fn put_backup(&mut self, backup_id_hex: &str, blob: &[u8]) -> Result<BackupUploadReceipt, String> {
        validate_hex_id(backup_id_hex)?;
        let mut h = Sha256::new();
        h.update(blob);
        let sha256_hex = hex::encode(h.finalize());
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let uploaded_at_utc = format_iso_utc(now);

        self.conn
            .execute(
                "INSERT OR REPLACE INTO encrypted_backups (backup_id, blob, sha256_hex, uploaded_at_utc)
                 VALUES (?1, ?2, ?3, ?4)",
                params![backup_id_hex, blob, &sha256_hex, &uploaded_at_utc],
            )
            .map_err(|e| format!("Failed saving backup blob: {e}"))?;

        Ok(BackupUploadReceipt {
            backup_id_hex: backup_id_hex.to_string(),
            bytes: blob.len(),
            sha256_hex,
            uploaded_at_utc,
        })
    }

    fn get_backup(&self, backup_id_hex: &str) -> Result<Option<Vec<u8>>, String> {
        validate_hex_id(backup_id_hex)?;
        self.conn
            .query_row(
                "SELECT blob FROM encrypted_backups WHERE backup_id = ?1",
                params![backup_id_hex],
                |r| r.get::<_, Vec<u8>>(0),
            )
            .optional()
            .map_err(|e| format!("Failed reading backup: {e}"))
    }

    fn put_pbee_slot(&mut self, slot_hex: &str, blob: &[u8]) -> Result<(), String> {
        validate_hex_id(slot_hex)?;
        if blob.is_empty() || blob.len() > 16 * 1024 * 1024 {
            return Err("PBEE slot payload must be between 1 byte and 16 MiB".into());
        }
        self.conn
            .execute(
                "INSERT OR REPLACE INTO pbee_slots (slot_id, blob) VALUES (?1, ?2)",
                params![slot_hex, blob],
            )
            .map_err(|e| format!("Failed writing PBEE slot: {e}"))?;
        Ok(())
    }

    fn get_pbee_slot(&self, slot_hex: &str) -> Result<Option<Vec<u8>>, String> {
        validate_hex_id(slot_hex)?;
        self.conn
            .query_row(
                "SELECT blob FROM pbee_slots WHERE slot_id = ?1",
                params![slot_hex],
                |r| r.get::<_, Vec<u8>>(0),
            )
            .optional()
            .map_err(|e| format!("Failed reading PBEE slot: {e}"))
    }

    fn delete_pbee_slot(&mut self, slot_hex: &str) -> Result<bool, String> {
        validate_hex_id(slot_hex)?;
        let n = self
            .conn
            .execute("DELETE FROM pbee_slots WHERE slot_id = ?1", params![slot_hex])
            .map_err(|e| format!("Failed deleting PBEE slot: {e}"))?;
        Ok(n > 0)
    }
}

fn validate_hex_id(id: &str) -> Result<(), String> {
    if id.len() < 16 || id.len() > 128 || !id.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("Invalid hex identifier".into());
    }
    Ok(())
}

fn format_liveness_state(st: LivenessState) -> String {
    match st {
        LivenessState::Idle => "idle".into(),
        LivenessState::CountdownStarted { .. } => "countdown_started".into(),
        LivenessState::AbortedByLivingOwner => "aborted_by_living_owner".into(),
        LivenessState::Released => "released".into(),
    }
}

type ParsedHttpRequest = (String, String, HashMap<String, String>, Vec<u8>);

fn read_http_request(stream: &mut TcpStream) -> Result<ParsedHttpRequest, String> {
    let deadline = Instant::now() + REQUEST_DEADLINE;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    let mut buf = Vec::new();
    let mut tmp = [0u8; 4096];
    let header_end = loop {
        if Instant::now() >= deadline {
            return Err("HTTP header read deadline exceeded".into());
        }
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos;
        }
        let n = stream
            .read(&mut tmp)
            .map_err(|e| format!("Read error: {e}"))?;
        if n == 0 {
            return Err("EOF before HTTP headers".into());
        }
        buf.extend_from_slice(&tmp[..n]);
        if buf.len() > 65_536 {
            return Err("HTTP header too large".into());
        }
    };

    let header_str = String::from_utf8_lossy(&buf[..header_end]).to_string();
    let mut lines = header_str.lines();
    let req_line = lines.next().ok_or_else(|| "Empty request line".to_string())?;
    let mut parts = req_line.split_whitespace();
    let method = parts
        .next()
        .ok_or_else(|| "Missing HTTP method".to_string())?
        .to_string();
    let path = parts
        .next()
        .ok_or_else(|| "Missing HTTP path".to_string())?
        .to_string();

    let mut content_len: Option<usize> = None;
    let mut headers: HashMap<String, String> = HashMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim();
            let val = v.trim();
            headers.insert(key.to_ascii_lowercase(), val.to_string());
            if key.eq_ignore_ascii_case("transfer-encoding") {
                return Err("Transfer-Encoding not supported on blind relay".into());
            }
            if key.eq_ignore_ascii_case("content-length") {
                if content_len.is_some() {
                    return Err("Duplicate Content-Length header rejected".into());
                }
                content_len = Some(
                    val.parse::<usize>()
                        .map_err(|_| "Invalid Content-Length header".to_string())?,
                );
            }
        }
    }
    let content_len = content_len.unwrap_or(0);
    if content_len > MAX_REQUEST_BYTES {
        return Err("Request body exceeds 100 MiB limit".into());
    }

    let mut body = buf[header_end + 4..].to_vec();
    while body.len() < content_len {
        if Instant::now() >= deadline {
            return Err("HTTP body read deadline exceeded".into());
        }
        let need = (content_len - body.len()).min(tmp.len());
        let n = stream
            .read(&mut tmp[..need])
            .map_err(|e| format!("Body read error: {e}"))?;
        if n == 0 {
            return Err("Truncated HTTP request body".into());
        }
        body.extend_from_slice(&tmp[..n]);
    }
    body.truncate(content_len);
    Ok((method, path, headers, body))
}

fn write_http_response(stream: &mut TcpStream, status: u16, content_type: &str, body: &[u8]) {
    write_http_response_with_headers(stream, status, content_type, &[], body);
}

fn write_http_response_with_headers(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    extra_headers: &[(&str, String)],
    body: &[u8],
) {
    let reason = match status {
        200 => "OK",
        201 => "Created",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        409 => "Conflict",
        426 => "Upgrade Required",
        503 => "Service Unavailable",
        _ => "Internal Server Error",
    };
    let mut header = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n",
        body.len()
    );
    for (k, v) in extra_headers {
        header.push_str(&format!("{k}: {v}\r\n"));
    }
    header.push_str("\r\n");
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

struct PqRequestContext {
    keys: PqChannelKeys,
    seq: u64,
    plaintext: Option<zeroize::Zeroizing<Vec<u8>>>,
}

fn parse_pq_request_context(
    state: &Arc<Mutex<RelayState>>,
    headers: &HashMap<String, String>,
    method: &str,
    path: &str,
    body: &[u8],
    expect_encrypted_body: bool,
) -> Result<Option<PqRequestContext>, (u16, String)> {
    let Some(sid) = headers.get("x-vahren-pq-session").map(|s| s.trim()) else {
        if lock_state(state).require_pq {
            return Err((
                426,
                "Post-quantum session required (GET /v1/pq/key + POST /v1/pq/handshake)".into(),
            ));
        }
        return Ok(None);
    };
    let seq: u64 = headers
        .get("x-vahren-pq-seq")
        .and_then(|s| s.trim().parse::<u64>().ok())
        .ok_or_else(|| (400, "Missing or invalid X-Vahren-PQ-Seq header".to_string()))?;
    let keys = lock_state(state).checkout_pq_session(sid, seq)?;
    if expect_encrypted_body {
        let nonce_b64 = headers
            .get("x-vahren-pq-nonce")
            .ok_or_else(|| (400, "Missing X-Vahren-PQ-Nonce header".to_string()))?;
        let nonce_raw = base64_decode_std(nonce_b64)
            .map_err(|_| (400, "Invalid X-Vahren-PQ-Nonce base64".to_string()))?;
        let nonce: [u8; 24] = nonce_raw
            .try_into()
            .map_err(|_| (400, "X-Vahren-PQ-Nonce must be 24 bytes".to_string()))?;
        let ctx = format!("{method} {path}");
        let plain = keys
            .open_c2s(seq, &ctx, &nonce, body)
            .map_err(|_| (401, "PQ ciphertext authentication failed".to_string()))?;
        Ok(Some(PqRequestContext {
            keys,
            seq,
            plaintext: Some(plain),
        }))
    } else {
        Ok(Some(PqRequestContext {
            keys,
            seq,
            plaintext: None,
        }))
    }
}

fn lock_state(state: &Arc<Mutex<RelayState>>) -> std::sync::MutexGuard<'_, RelayState> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

fn home_box_local_ai_config(
    state: &Arc<Mutex<RelayState>>,
    preferred_model: Option<String>,
) -> vahren_vault::local_ai::LocalAiConfig {
    let mut cfg = vahren_vault::local_ai::LocalAiConfig {
        preferred_model,
        ..vahren_vault::local_ai::LocalAiConfig::default()
    };
    if let Some(port) = lock_state(state).test_ai_port {
        cfg.ollama_port = 1;
        cfg.openai_compat_ports = vec![port];
        return cfg;
    }
    if let Ok(port_str) = std::env::var("VAHREN_NODE_AI_PORT")
        && let Ok(port) = port_str.trim().parse::<u16>()
        && port > 0
    {
        cfg.ollama_port = 1;
        cfg.openai_compat_ports = vec![port];
    }
    cfg
}

fn handle_client(mut stream: TcpStream, state: Arc<Mutex<RelayState>>) {
    let Ok((method, full_path, headers, body)) = read_http_request(&mut stream) else {
        write_http_response(&mut stream, 400, "text/plain", b"Malformed HTTP request");
        return;
    };
    let (path, query) = full_path.split_once('?').unwrap_or((&full_path, ""));

    // Live Post-Quantum Key Exchange endpoints (X-Wing: FIPS 203 ML-KEM-1024 + X25519)
    if method == "GET" && path == "/v1/pq/key" {
        let resp = lock_state(&state).current_pq_key_response();
        let json = serde_json::to_vec(&resp).unwrap_or_default();
        write_http_response(&mut stream, 200, "application/json", &json);
        return;
    }

    if method == "POST" && path == "/v1/pq/handshake" {
        let Ok(req) = serde_json::from_slice::<PqHandshakeRequest>(&body) else {
            write_http_response(&mut stream, 400, "text/plain", b"Invalid PQ handshake JSON");
            return;
        };
        match lock_state(&state).establish_pq_session(&req) {
            Ok(resp) => {
                let json = serde_json::to_vec(&resp).unwrap_or_default();
                write_http_response(&mut stream, 200, "application/json", &json);
            }
            Err((status, msg)) => {
                write_http_response(&mut stream, status, "text/plain", msg.as_bytes());
            }
        }
        return;
    }

    // Health check (probe loopback AI strictly OUTSIDE the RelayState mutex)
    if method == "GET" && path == "/v1/health" {
        let local_ai_reachable = TcpStream::connect_timeout(
            &SocketAddr::from(([127, 0, 0, 1], 18434)),
            Duration::from_millis(80),
        )
        .is_ok()
            || TcpStream::connect_timeout(
                &SocketAddr::from(([127, 0, 0, 1], 11434)),
                Duration::from_millis(80),
            )
            .is_ok();
        let h = lock_state(&state).health(local_ai_reachable);
        let json = serde_json::to_vec(&h).unwrap_or_default();
        write_http_response(&mut stream, 200, "application/json", &json);
        return;
    }

    // Home Sanctuary Box LAN GPU AI endpoints: /v1/ai/models and /v1/ai/chat
    // Proxies strictly to this Home Box's own 127.0.0.1 loopback LLM (zero prompt logging, zero DB persistence).
    if path == "/v1/ai/models" && method == "GET" {
        let cfg = home_box_local_ai_config(&state, None);
        let status = vahren_vault::local_ai::probe_local_ai(&cfg);
        let json = serde_json::to_vec(&status).unwrap_or_default();
        write_http_response(&mut stream, 200, "application/json", &json);
        return;
    }

    if path == "/v1/ai/chat" && method == "POST" {
        #[derive(serde::Deserialize)]
        struct LanChatReq {
            #[serde(default)]
            system_prompt: String,
            #[serde(default)]
            model: Option<String>,
            messages: Vec<vahren_vault::local_ai::ChatTurn>,
        }

        let pq_ctx = match parse_pq_request_context(&state, &headers, "POST", path, &body, true) {
            Ok(v) => v,
            Err((status, msg)) => {
                write_http_response(&mut stream, status, "text/plain", msg.as_bytes());
                return;
            }
        };
        let req_bytes: &[u8] = match pq_ctx.as_ref().and_then(|c| c.plaintext.as_ref()) {
            Some(pt) => pt.as_slice(),
            None => body.as_slice(),
        };
        let Ok(req) = serde_json::from_slice::<LanChatReq>(req_bytes) else {
            write_http_response(&mut stream, 400, "text/plain", b"Invalid LAN AI chat JSON");
            return;
        };
        if req.messages.is_empty() {
            write_http_response(&mut stream, 400, "text/plain", b"messages cannot be empty");
            return;
        }
        let pq_keys = pq_ctx.map(|c| c.keys);
        let cfg = home_box_local_ai_config(&state, req.model);
        let _ = stream.set_write_timeout(Some(Duration::from_secs(180)));
        let header = if pq_keys.is_some() {
            "HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nX-Vahren-PQ-Encrypted: 1\r\nConnection: close\r\n\r\n"
        } else {
            "HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nConnection: close\r\n\r\n"
        };
        if stream.write_all(header.as_bytes()).is_err() {
            return;
        }
        let _ = stream.flush();

        let emit_line = |stream: &mut TcpStream,
                         pq_keys: Option<&PqChannelKeys>,
                         line_seq: &mut u64,
                         plain_json: &str|
         -> bool {
            let wire_line = if let Some(keys) = pq_keys {
                let seq = *line_seq;
                *line_seq += 1;
                let Ok((nonce, ct)) = keys.seal_s2c(seq, "POST /v1/ai/chat", plain_json.as_bytes())
                else {
                    return false;
                };
                serde_json::json!({
                    "seq": seq,
                    "nonce_b64": base64_encode_std(&nonce),
                    "ct_b64": base64_encode_std(&ct),
                })
                .to_string()
                    + "\n"
            } else {
                format!("{plain_json}\n")
            };
            stream.write_all(wire_line.as_bytes()).is_ok() && stream.flush().is_ok()
        };

        let cancel = AtomicBool::new(false);
        let mut line_seq = 0u64;
        let res = vahren_vault::local_ai::stream_local_chat_messages(
            &req.system_prompt,
            &req.messages,
            &cfg,
            &cancel,
            |tok| {
                let plain = serde_json::json!({ "token": tok }).to_string();
                if !emit_line(&mut stream, pq_keys.as_ref(), &mut line_seq, &plain) {
                    cancel.store(true, Ordering::Relaxed);
                }
            },
        );
        match res {
            Ok(done) => {
                let tail = serde_json::json!({
                    "done": true,
                    "model": done.model,
                    "engine": format!("home-box ({})", done.engine),
                    "cancelled": done.cancelled
                })
                .to_string();
                let _ = emit_line(&mut stream, pq_keys.as_ref(), &mut line_seq, &tail);
            }
            Err(err) => {
                let tail = serde_json::json!({ "error": err }).to_string();
                let _ = emit_line(&mut stream, pq_keys.as_ref(), &mut line_seq, &tail);
            }
        }
        let _ = stream.flush();
        return;
    }

    // Sync stream endpoints: /v1/streams/{stream_id_hex}/frames
    if let Some(rest) = path.strip_prefix("/v1/streams/")
        && let Some(sid) = rest.strip_suffix("/frames")
    {
        if method == "POST" {
            let Ok(frame) = serde_json::from_slice::<UniformSyncFrame>(&body) else {
                write_http_response(&mut stream, 400, "text/plain", b"Invalid frame JSON");
                return;
            };
            let res = lock_state(&state).push_frame(sid, frame);
            match res {
                Ok(seq) => {
                    let out = format!("{{\"seq\":{seq}}}");
                    write_http_response(&mut stream, 201, "application/json", out.as_bytes());
                }
                Err(e) => write_http_response(&mut stream, 409, "text/plain", e.as_bytes()),
            }
            return;
        }
        if method == "GET" {
            let after_seq = query
                .split('&')
                .find_map(|kv| kv.strip_prefix("after="))
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0);
            let res = lock_state(&state).pull_frames(sid, after_seq);
            match res {
                Ok(frames) => {
                    let json = serde_json::to_vec(&frames).unwrap_or_default();
                    write_http_response(&mut stream, 200, "application/json", &json);
                }
                Err(e) => write_http_response(&mut stream, 400, "text/plain", e.as_bytes()),
            }
            return;
        }
    }

    // Encrypted backup snapshot endpoints: /v1/backups/{backup_id_hex}
    if let Some(backup_id) = path.strip_prefix("/v1/backups/") {
        if method == "PUT" {
            let res = lock_state(&state).put_backup(backup_id, &body);
            match res {
                Ok(receipt) => {
                    let json = serde_json::to_vec(&receipt).unwrap_or_default();
                    write_http_response(&mut stream, 201, "application/json", &json);
                }
                Err(e) => write_http_response(&mut stream, 400, "text/plain", e.as_bytes()),
            }
            return;
        }
        if method == "GET" {
            let res = lock_state(&state).get_backup(backup_id);
            match res {
                Ok(Some(bytes)) => {
                    write_http_response(&mut stream, 200, "application/octet-stream", &bytes);
                }
                Ok(None) => write_http_response(&mut stream, 404, "text/plain", b"Backup not found"),
                Err(e) => write_http_response(&mut stream, 400, "text/plain", e.as_bytes()),
            }
            return;
        }
    }

    // Home Sanctuary Box PBEE slot endpoints: /v1/pbee/{slot_hex}
    if let Some(slot_id) = path.strip_prefix("/v1/pbee/") {
        if method == "PUT" {
            let pq_ctx = match parse_pq_request_context(&state, &headers, "PUT", path, &body, true) {
                Ok(v) => v,
                Err((status, msg)) => {
                    write_http_response(&mut stream, status, "text/plain", msg.as_bytes());
                    return;
                }
            };
            let plain_blob: &[u8] = match pq_ctx.as_ref().and_then(|c| c.plaintext.as_ref()) {
                Some(pt) => pt.as_slice(),
                None => body.as_slice(),
            };
            match lock_state(&state).put_pbee_slot(slot_id, plain_blob) {
                Ok(()) => write_http_response(&mut stream, 201, "application/json", b"{\"ok\":true}"),
                Err(e) => write_http_response(&mut stream, 400, "text/plain", e.as_bytes()),
            }
            return;
        }
        if method == "GET" {
            let pq_ctx = match parse_pq_request_context(&state, &headers, "GET", path, &body, false) {
                Ok(v) => v,
                Err((status, msg)) => {
                    write_http_response(&mut stream, status, "text/plain", msg.as_bytes());
                    return;
                }
            };
            match lock_state(&state).get_pbee_slot(slot_id) {
                Ok(Some(bytes)) => {
                    if let Some(ctx_pq) = pq_ctx {
                        let ctx = format!("GET {path}");
                        match ctx_pq.keys.seal_s2c(ctx_pq.seq, &ctx, &bytes) {
                            Ok((nonce, ct)) => {
                                write_http_response_with_headers(
                                    &mut stream,
                                    200,
                                    "application/octet-stream",
                                    &[
                                        ("X-Vahren-PQ-Nonce", base64_encode_std(&nonce)),
                                        ("X-Vahren-PQ-Seq", ctx_pq.seq.to_string()),
                                    ],
                                    &ct,
                                );
                            }
                            Err(_) => write_http_response(
                                &mut stream,
                                500,
                                "text/plain",
                                b"PQ response sealing failed",
                            ),
                        }
                    } else {
                        write_http_response(&mut stream, 200, "application/octet-stream", &bytes);
                    }
                }
                Ok(None) => write_http_response(&mut stream, 404, "text/plain", b"Slot not found"),
                Err(e) => write_http_response(&mut stream, 400, "text/plain", e.as_bytes()),
            }
            return;
        }
        if method == "DELETE" {
            match lock_state(&state).delete_pbee_slot(slot_id) {
                Ok(deleted) => {
                    let out = format!("{{\"deleted\":{deleted}}}");
                    write_http_response(&mut stream, 200, "application/json", out.as_bytes());
                }
                Err(e) => write_http_response(&mut stream, 400, "text/plain", e.as_bytes()),
            }
            return;
        }
    }

    // 30-day SLH-DSA HSM Gate endpoints (authoritative server clock; no unauthenticated overwrite)
    if method == "POST" && path == "/v1/hsm/register" {
        let Ok(req) = serde_json::from_slice::<HsmRegisterRequest>(&body) else {
            write_http_response(&mut stream, 400, "text/plain", b"Invalid HSM register JSON");
            return;
        };
        if req.shard_5_index == 0 {
            write_http_response(&mut stream, 400, "text/plain", b"shard_5_index must be non-zero");
            return;
        }
        let Ok(pk) = hex::decode(&req.owner_slh_dsa_pk_hex) else {
            write_http_response(&mut stream, 400, "text/plain", b"Invalid owner_slh_dsa_pk_hex");
            return;
        };
        if pk.len() != 64 {
            write_http_response(&mut stream, 400, "text/plain", b"Invalid SLH-DSA-SHAKE-256f public key length");
            return;
        }
        let Ok(shard_bytes) = hex::decode(&req.shard_5_bytes_hex) else {
            write_http_response(&mut stream, 400, "text/plain", b"Invalid shard_5_bytes_hex");
            return;
        };
        let mut guard = lock_state(&state);
        if guard.hsm_gates.contains_key(&req.vault_id) {
            write_http_response(&mut stream, 409, "text/plain", b"HSM gate already registered for vault_id");
            return;
        }
        let now_day = guard.current_epoch_day();
        let shard = RecoveryShard {
            index: req.shard_5_index,
            label: "Swiss HSM Shard 5".into(),
            bytes: shard_bytes,
        };
        let hsm = AuthenticatedSwissHsm::new(
            req.vault_id.clone(),
            pk,
            shard,
            req.required_delay_days,
            now_day,
        );
        let resp = HsmStatusResponse {
            vault_id: req.vault_id.clone(),
            state: format_liveness_state(hsm.state()),
            last_checkin_day: hsm.last_checkin_day,
            required_delay_days: hsm.required_delay_days(),
        };
        guard.hsm_gates.insert(req.vault_id, hsm);
        let json = serde_json::to_vec(&resp).unwrap_or_default();
        write_http_response(&mut stream, 201, "application/json", &json);
        return;
    }

    if let Some(rest) = path.strip_prefix("/v1/hsm/") {
        if let Some(vault_id) = rest.strip_suffix("/status")
            && method == "GET"
        {
            let guard = lock_state(&state);
            if let Some(hsm) = guard.hsm_gates.get(vault_id) {
                let resp = HsmStatusResponse {
                    vault_id: vault_id.to_string(),
                    state: format_liveness_state(hsm.state()),
                    last_checkin_day: hsm.last_checkin_day,
                    required_delay_days: hsm.required_delay_days(),
                };
                let json = serde_json::to_vec(&resp).unwrap_or_default();
                write_http_response(&mut stream, 200, "application/json", &json);
            } else {
                write_http_response(&mut stream, 404, "text/plain", b"HSM gate not found");
            }
            return;
        }
        if let Some(vault_id) = rest.strip_suffix("/initiate")
            && method == "POST"
        {
            let Ok(req) = serde_json::from_slice::<HsmInitiateRequest>(&body) else {
                write_http_response(&mut stream, 400, "text/plain", b"Invalid initiate JSON");
                return;
            };
            let mut guard = lock_state(&state);
            let now_day = guard.current_epoch_day();
            if let Some(hsm) = guard.hsm_gates.get_mut(vault_id) {
                match hsm.initiate_heir_recovery(now_day, req.guardian_request_note.as_bytes()) {
                    Ok(alert) => {
                        let json = serde_json::to_vec(&alert).unwrap_or_default();
                        write_http_response(&mut stream, 200, "application/json", &json);
                    }
                    Err(e) => {
                        let msg = format!("{e:?}");
                        write_http_response(&mut stream, 409, "text/plain", msg.as_bytes());
                    }
                }
            } else {
                write_http_response(&mut stream, 404, "text/plain", b"HSM gate not found");
            }
            return;
        }
        if let Some(vault_id) = rest.strip_suffix("/owner-action")
            && method == "POST"
        {
            let Ok(action) = serde_json::from_slice::<SignedLivenessAction>(&body) else {
                write_http_response(&mut stream, 400, "text/plain", b"Invalid owner action JSON");
                return;
            };
            let mut guard = lock_state(&state);
            if let Some(hsm) = guard.hsm_gates.get_mut(vault_id) {
                match hsm.submit_owner_action(&action) {
                    Ok(st) => {
                        let resp = HsmStatusResponse {
                            vault_id: vault_id.to_string(),
                            state: format_liveness_state(st),
                            last_checkin_day: hsm.last_checkin_day,
                            required_delay_days: hsm.required_delay_days(),
                        };
                        let json = serde_json::to_vec(&resp).unwrap_or_default();
                        write_http_response(&mut stream, 200, "application/json", &json);
                    }
                    Err(e) => {
                        let msg = format!("{e:?}");
                        write_http_response(&mut stream, 403, "text/plain", msg.as_bytes());
                    }
                }
            } else {
                write_http_response(&mut stream, 404, "text/plain", b"HSM gate not found");
            }
            return;
        }
        if let Some(vault_id) = rest.strip_suffix("/release")
            && method == "POST"
        {
            let Ok(_req) = serde_json::from_slice::<HsmReleaseRequest>(&body) else {
                write_http_response(&mut stream, 400, "text/plain", b"Invalid release JSON");
                return;
            };
            let mut guard = lock_state(&state);
            let now_day = guard.current_epoch_day();
            if let Some(hsm) = guard.hsm_gates.get_mut(vault_id) {
                match hsm.try_release_shard_5(now_day) {
                    Ok(shard) => {
                        let resp = HsmReleaseResponse {
                            shard_index: shard.index,
                            shard_bytes_hex: hex::encode(&shard.bytes),
                        };
                        let json = serde_json::to_vec(&resp).unwrap_or_default();
                        write_http_response(&mut stream, 200, "application/json", &json);
                    }
                    Err(e) => {
                        let msg = format!("{e:?}");
                        write_http_response(&mut stream, 403, "text/plain", msg.as_bytes());
                    }
                }
            } else {
                write_http_response(&mut stream, 404, "text/plain", b"HSM gate not found");
            }
            return;
        }
    }

    write_http_response(&mut stream, 404, "text/plain", b"Not Found");
}

pub struct RunningRelayServer {
    pub addr: SocketAddr,
    state: Arc<Mutex<RelayState>>,
    shutdown: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl RunningRelayServer {
    pub fn base_url(&self) -> String {
        format!("http://{}", self.addr)
    }

    /// Sets an authoritative server clock day strictly for deterministic local integration tests.
    /// Never exposed over HTTP.
    pub fn set_test_clock_day(&self, day: Option<u64>) {
        lock_state(&self.state).test_clock_day = day;
    }

    /// Sets a loopback LLM test port strictly for deterministic Home Box LAN GPU tests.
    pub fn set_test_ai_port(&self, port: Option<u16>) {
        lock_state(&self.state).test_ai_port = port;
    }

    /// Enforces mandatory post-quantum (`X-Wing`) channel encryption on `/v1/ai/chat` and `/v1/pbee/*`.
    pub fn set_require_pq(&self, required: bool) {
        lock_state(&self.state).require_pq = required;
    }

    pub fn stop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(self.addr);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for RunningRelayServer {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Starts a live SQLite-backed blind relay server on `bind_addr` (e.g. `"127.0.0.1:18770"` or
/// `"127.0.0.1:0"` for an ephemeral test port).
pub fn start_relay_server(
    bind_addr: &str,
    db_path: &Path,
    service_name: &str,
) -> Result<RunningRelayServer, String> {
    let relay_state = Arc::new(Mutex::new(RelayState::open(
        db_path,
        service_name.to_string(),
    )?));
    let listener =
        TcpListener::bind(bind_addr).map_err(|e| format!("Failed binding {bind_addr}: {e}"))?;
    let addr = listener
        .local_addr()
        .map_err(|e| format!("Failed reading local_addr: {e}"))?;
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("set_nonblocking failed: {e}"))?;

    let shutdown = Arc::new(AtomicBool::new(false));
    let stop_flag = shutdown.clone();
    let state_for_loop = relay_state.clone();
    let active_conns = Arc::new(AtomicUsize::new(0));
    let handle = thread::spawn(move || {
        while !stop_flag.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let prev = active_conns.fetch_add(1, Ordering::SeqCst);
                    if prev >= MAX_CONCURRENT_CONNS {
                        active_conns.fetch_sub(1, Ordering::SeqCst);
                        write_http_response(&mut stream, 503, "text/plain", b"Relay busy");
                        continue;
                    }
                    let _ = stream.set_nonblocking(false);
                    let st = state_for_loop.clone();
                    let conns = active_conns.clone();
                    thread::spawn(move || {
                        handle_client(stream, st);
                        conns.fetch_sub(1, Ordering::SeqCst);
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(15));
                }
                Err(_) => break,
            }
        }
    });

    Ok(RunningRelayServer {
        addr,
        state: relay_state,
        shutdown,
        handle: Some(handle),
    })
}
