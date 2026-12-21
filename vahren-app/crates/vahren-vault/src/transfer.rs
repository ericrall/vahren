//! Single-use, local Wi-Fi encrypted vault transfer & device linking (`Mac <-> iPhone`).
//!
//! Speaks the exact same wire protocol as iOS `VaultTransferService.swift`:
//! - Ephemeral 120-second single-use HTTP endpoint `POST /v1/transfer/claim` (or `/v1/onboard/claim`)
//! - QR URI: `vahren://transfer?url=http://<lan-ip>:<port>&sid=<32-hex>&k=<base64url-32B>`
//! - Proof verification: constant-time `BLAKE3_keyed(transfer_key, "CLAIM|" || session_id)`
//! - Live PQ forward secrecy (`v2`): ephemeral `X-Wing` (`FIPS 203 ML-KEM-1024 + X25519 + transfer_key PSK`)
//!   encapsulation deriving a forward-secret `SessionKey`, sealing the bundle with `XChaCha20-Poly1305`
//!   and AAD `"VAHREN-LIVE-TRANSFER-PQ-v2|" || session_id || "|" || kem_alg` (plus negotiated `X25519 + PSK`
//!   fallback for iOS 18-25 and backward-compatible `v1` fallback for older clients).
//! - Zero third-party cloud relay, `#![forbid(unsafe_code)]`, zero RSA, Travel Decoy strictly excluded.

use std::io::{Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use qrcode::{Color, EcLevel, QrCode};
use rand::RngCore;
use rand_core::OsRng;
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;
use vahren_core::hybrid_kem::{
    MlKem1024Backend, PhysicalPsk, TripleHybridPublicKey, PQ_KEM_ALG_X25519_PSK,
    PQ_KEM_ALG_XWING_MLKEM1024, triple_hybrid_encaps, x25519_psk_encaps,
};
use zeroize::Zeroizing;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TransferredEntry {
    pub id: String,
    pub title: String,
    pub body: String,
    pub tags: Vec<String>,
    pub created_at: u64,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TransferredVaultBundle {
    pub primary_root_b64: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secondary_root_b64: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relay_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pairing_auth_key_hex: Option<String>,
    pub entries: Vec<TransferredEntry>,
}

impl TransferredVaultBundle {
    pub fn from_raw(
        primary_root: &[u8; 32],
        secondary_root: Option<&[u8; 32]>,
        relay_url: Option<String>,
        entries: Vec<TransferredEntry>,
    ) -> Self {
        Self {
            primary_root_b64: base64_encode_std(primary_root),
            secondary_root_b64: secondary_root.map(|s| base64_encode_std(s)),
            relay_url,
            pairing_auth_key_hex: None,
            entries,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ClaimedCompanionInfo {
    pub companion_id: String,
    pub companion_name: String,
    pub presence_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceTransferOffer {
    pub uri: String,
    pub qr_svg: String,
    pub endpoint_url: String,
    pub session_id: String,
    pub expires_in_secs: u64,
    pub entry_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceTransferStatus {
    pub active: bool,
    pub claimed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claimed_companion: Option<ClaimedCompanionInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub negotiated_kem_alg: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TransferClaimRequest {
    session_id: String,
    proof_hex: String,
    #[serde(default)]
    companion_id: Option<String>,
    #[serde(default)]
    companion_name: Option<String>,
    #[serde(default)]
    presence_url: Option<String>,
    #[serde(default)]
    kem_alg: Option<String>,
    #[serde(default)]
    x25519_pk_b64: Option<String>,
    #[serde(default)]
    mlkem1024_pk_b64: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct TransferClaimResponse {
    nonce_b64: String,
    ciphertext_b64: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kem_alg: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    x25519_ephemeral_pk_b64: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mlkem1024_ct_b64: Option<String>,
}

/// Running handle for a single-use, time-bounded local Wi-Fi transfer or onboarding link server.
/// Automatically stops and scrubs ephemeral key material on drop or claim.
pub struct LocalTransferServerHandle {
    stop_flag: Arc<AtomicBool>,
    claimed_flag: Arc<AtomicBool>,
    claimed_companion: Arc<Mutex<Option<ClaimedCompanionInfo>>>,
    negotiated_kem_alg: Arc<Mutex<Option<String>>>,
    pairing_auth_key_hex: Option<Zeroizing<String>>,
    pub offer: DeviceTransferOffer,
}

impl LocalTransferServerHandle {
    pub fn stop(&self) {
        self.stop_flag.store(true, Ordering::SeqCst);
    }

    pub fn is_claimed(&self) -> bool {
        self.claimed_flag.load(Ordering::SeqCst)
    }

    pub fn is_active(&self) -> bool {
        !self.stop_flag.load(Ordering::SeqCst) && !self.claimed_flag.load(Ordering::SeqCst)
    }

    pub fn claimed_companion(&self) -> Option<ClaimedCompanionInfo> {
        self.claimed_companion.lock().ok().and_then(|g| g.clone())
    }

    pub fn negotiated_kem_alg(&self) -> Option<String> {
        self.negotiated_kem_alg.lock().ok().and_then(|g| g.clone())
    }

    pub fn pairing_auth_key_hex(&self) -> Option<String> {
        self.pairing_auth_key_hex.as_ref().map(|z| z.to_string())
    }

    pub fn status(&self) -> DeviceTransferStatus {
        DeviceTransferStatus {
            active: self.is_active(),
            claimed: self.is_claimed(),
            claimed_companion: self.claimed_companion(),
            negotiated_kem_alg: self.negotiated_kem_alg(),
        }
    }
}

impl Drop for LocalTransferServerHandle {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
    }
}

/// Starts a single-use encrypted local transfer session on an ephemeral TCP port (`0.0.0.0:0`).
pub fn start_local_transfer_server(
    bundle: TransferredVaultBundle,
    ttl_secs: u64,
    override_host: Option<&str>,
) -> Result<LocalTransferServerHandle, String> {
    start_session_server(bundle, ttl_secs, override_host, "transfer", None)
}

/// Starts a unified 1-scan Max Security onboarding session (`vahren://pair-max?...`):
/// generates a fresh 256-bit `pairing_auth_key` embedded inside the encrypted bundle so
/// iPhone receives vault roots + LAN auth secret and returns its Bonjour presence endpoint
/// in a single scan.
pub fn start_onboarding_phone_link_server(
    mut bundle: TransferredVaultBundle,
    ttl_secs: u64,
    override_host: Option<&str>,
) -> Result<LocalTransferServerHandle, String> {
    let mut auth_key = Zeroizing::new([0u8; 32]);
    OsRng.fill_bytes(&mut *auth_key);
    let auth_hex = Zeroizing::new(hex::encode(*auth_key));
    bundle.pairing_auth_key_hex = Some(auth_hex.to_string());
    start_session_server(bundle, ttl_secs, override_host, "pair-max", Some(auth_hex))
}

fn start_session_server(
    bundle: TransferredVaultBundle,
    ttl_secs: u64,
    override_host: Option<&str>,
    uri_verb: &str,
    pairing_auth_key_hex: Option<Zeroizing<String>>,
) -> Result<LocalTransferServerHandle, String> {
    let entry_count = bundle.entries.len();
    let encoded_bundle = Zeroizing::new(
        serde_json::to_vec(&bundle).map_err(|e| format!("Failed serializing transfer bundle: {e}"))?,
    );

    let mut transfer_key = Zeroizing::new([0u8; 32]);
    OsRng.fill_bytes(&mut *transfer_key);

    let mut sid_bytes = [0u8; 16];
    OsRng.fill_bytes(&mut sid_bytes);
    let session_id = hex::encode(sid_bytes);

    let listener = TcpListener::bind("0.0.0.0:0")
        .map_err(|e| format!("Could not bind local transfer socket: {e}"))?;
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("Failed configuring transfer socket: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("Failed reading transfer port: {e}"))?
        .port();

    let host = override_host
        .map(|s| s.to_string())
        .unwrap_or_else(detect_local_ipv4);
    let endpoint_url = format!("http://{host}:{port}");
    let key_b64url = base64_encode_url_nopad(&*transfer_key);
    let uri = format!(
        "vahren://{uri_verb}?url={}&sid={}&k={}",
        percent_encode_query(&endpoint_url),
        session_id,
        key_b64url
    );
    let qr_svg = render_qr_svg(&uri)?;

    let stop_flag = Arc::new(AtomicBool::new(false));
    let claimed_flag = Arc::new(AtomicBool::new(false));
    let claimed_companion: Arc<Mutex<Option<ClaimedCompanionInfo>>> = Arc::new(Mutex::new(None));
    let negotiated_kem_alg: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let payload_slot = Arc::new(Mutex::new(Some(encoded_bundle)));

    let bg_stop = stop_flag.clone();
    let bg_claimed = claimed_flag.clone();
    let bg_companion = claimed_companion.clone();
    let bg_kem = negotiated_kem_alg.clone();
    let bg_sid = session_id.clone();
    let bg_deadline = Instant::now() + Duration::from_secs(ttl_secs);

    std::thread::spawn(move || {
        while !bg_stop.load(Ordering::SeqCst)
            && !bg_claimed.load(Ordering::SeqCst)
            && Instant::now() < bg_deadline
        {
            match listener.accept() {
                Ok((stream, _)) => {
                    handle_claim_connection(
                        stream,
                        &bg_sid,
                        &transfer_key,
                        &payload_slot,
                        &bg_companion,
                        &bg_kem,
                        &bg_claimed,
                        &bg_stop,
                    );
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(40));
                }
                Err(_) => break,
            }
        }
        bg_stop.store(true, Ordering::SeqCst);
        if let Ok(mut guard) = payload_slot.lock() {
            *guard = None;
        }
    });

    Ok(LocalTransferServerHandle {
        stop_flag,
        claimed_flag,
        claimed_companion,
        negotiated_kem_alg,
        pairing_auth_key_hex,
        offer: DeviceTransferOffer {
            uri,
            qr_svg,
            endpoint_url,
            session_id,
            expires_in_secs: ttl_secs,
            entry_count,
        },
    })
}

#[allow(clippy::too_many_arguments)]
fn handle_claim_connection(
    mut stream: TcpStream,
    session_id: &str,
    transfer_key: &[u8; 32],
    payload_slot: &Arc<Mutex<Option<Zeroizing<Vec<u8>>>>>,
    claimed_companion: &Arc<Mutex<Option<ClaimedCompanionInfo>>>,
    negotiated_kem_alg: &Arc<Mutex<Option<String>>>,
    claimed_flag: &Arc<AtomicBool>,
    stop_flag: &Arc<AtomicBool>,
) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    let mut raw = Vec::new();
    let mut buf = [0u8; 4096];
    let header_end = loop {
        match stream.read(&mut buf) {
            Ok(0) => return,
            Ok(n) => {
                raw.extend_from_slice(&buf[..n]);
                if raw.len() > 128 * 1024 {
                    write_http(&mut stream, 413, "text/plain", b"Request too large");
                    return;
                }
                if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                    break pos;
                }
            }
            Err(_) => return,
        }
    };

    let header_str = String::from_utf8_lossy(&raw[..header_end]).to_string();
    let mut lines = header_str.lines();
    let req_line = lines.next().unwrap_or("");
    let mut req_parts = req_line.split_whitespace();
    let method = req_parts.next().unwrap_or("");
    let path = req_parts.next().unwrap_or("");

    let content_length: usize = lines
        .find_map(|l| {
            let (k, v) = l.split_once(':')?;
            if k.trim().eq_ignore_ascii_case("content-length") {
                v.trim().parse::<usize>().ok()
            } else {
                None
            }
        })
        .unwrap_or(0);

    if content_length > 64 * 1024 {
        write_http(&mut stream, 413, "text/plain", b"Body too large");
        return;
    }

    let body_start = header_end + 4;
    while raw.len() < body_start + content_length {
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => raw.extend_from_slice(&buf[..n]),
            Err(_) => return,
        }
    }

    if method != "POST" || (path != "/v1/transfer/claim" && path != "/v1/onboard/claim") {
        write_http(&mut stream, 404, "text/plain", b"Not found");
        return;
    }

    let body = &raw[body_start..raw.len().min(body_start + content_length)];
    let Ok(req) = serde_json::from_slice::<TransferClaimRequest>(body) else {
        write_http(&mut stream, 400, "text/plain", b"Invalid JSON");
        return;
    };

    if req.session_id != session_id {
        write_http(&mut stream, 403, "text/plain", b"Invalid session id");
        return;
    }

    let expected_proof = compute_transfer_proof_hex(transfer_key, session_id);
    let got_proof = req.proof_hex.to_ascii_lowercase();
    let proof_ok = expected_proof.len() == got_proof.len()
        && bool::from(expected_proof.as_bytes().ct_eq(got_proof.as_bytes()));
    if !proof_ok {
        write_http(&mut stream, 403, "text/plain", b"Invalid transfer proof");
        return;
    }

    // Negotiate ephemeral PQ forward secrecy BEFORE consuming the one-time transfer payload.
    struct TransferSealPlan {
        seal_key: Zeroizing<[u8; 32]>,
        aad: String,
        kem_alg: Option<String>,
        x25519_eph_b64: Option<String>,
        mlkem_ct_b64: Option<String>,
    }
    let plan = match req.kem_alg.as_deref() {
        Some(PQ_KEM_ALG_XWING_MLKEM1024) => {
            let Some(x_b64) = req.x25519_pk_b64.as_deref() else {
                write_http(&mut stream, 400, "text/plain", b"Missing x25519_pk_b64");
                return;
            };
            let Some(ml_b64) = req.mlkem1024_pk_b64.as_deref() else {
                write_http(&mut stream, 400, "text/plain", b"Missing mlkem1024_pk_b64");
                return;
            };
            let Ok(x_raw) = base64_decode_std(x_b64) else {
                write_http(&mut stream, 400, "text/plain", b"Invalid x25519_pk_b64");
                return;
            };
            let Ok(x_arr): Result<[u8; 32], _> = x_raw.try_into() else {
                write_http(&mut stream, 400, "text/plain", b"Invalid x25519_pk length");
                return;
            };
            let Ok(ml_raw) = base64_decode_std(ml_b64) else {
                write_http(&mut stream, 400, "text/plain", b"Invalid mlkem1024_pk_b64");
                return;
            };
            let Ok(pk) = TripleHybridPublicKey::<MlKem1024Backend>::from_parts(x_arr, &ml_raw)
            else {
                write_http(&mut stream, 400, "text/plain", b"Invalid ML-KEM-1024 public key");
                return;
            };
            let psk = PhysicalPsk(*transfer_key);
            let Ok((session_key, ct)) = triple_hybrid_encaps::<MlKem1024Backend>(&pk, &psk) else {
                write_http(&mut stream, 500, "text/plain", b"PQ encapsulation failed");
                return;
            };
            let alg = PQ_KEM_ALG_XWING_MLKEM1024.to_string();
            TransferSealPlan {
                seal_key: Zeroizing::new(session_key.0),
                aad: format!("VAHREN-LIVE-TRANSFER-PQ-v2|{session_id}|{alg}"),
                kem_alg: Some(alg),
                x25519_eph_b64: Some(base64_encode_std(&ct.x25519_ephemeral_pk)),
                mlkem_ct_b64: Some(base64_encode_std(&ct.mlkem_ct_bytes())),
            }
        }
        Some(PQ_KEM_ALG_X25519_PSK) => {
            let Some(x_b64) = req.x25519_pk_b64.as_deref() else {
                write_http(&mut stream, 400, "text/plain", b"Missing x25519_pk_b64");
                return;
            };
            let Ok(x_raw) = base64_decode_std(x_b64) else {
                write_http(&mut stream, 400, "text/plain", b"Invalid x25519_pk_b64");
                return;
            };
            let Ok(x_arr): Result<[u8; 32], _> = x_raw.try_into() else {
                write_http(&mut stream, 400, "text/plain", b"Invalid x25519_pk length");
                return;
            };
            let psk = PhysicalPsk(*transfer_key);
            let Ok((session_key, eph_pk)) = x25519_psk_encaps(&x_arr, &psk) else {
                write_http(&mut stream, 500, "text/plain", b"X25519 encapsulation failed");
                return;
            };
            let alg = PQ_KEM_ALG_X25519_PSK.to_string();
            TransferSealPlan {
                seal_key: Zeroizing::new(session_key.0),
                aad: format!("VAHREN-LIVE-TRANSFER-PQ-v2|{session_id}|{alg}"),
                kem_alg: Some(alg),
                x25519_eph_b64: Some(base64_encode_std(&eph_pk)),
                mlkem_ct_b64: None,
            }
        }
        Some(_) => {
            write_http(&mut stream, 400, "text/plain", b"Unsupported kem_alg");
            return;
        }
        None => TransferSealPlan {
            seal_key: Zeroizing::new(*transfer_key),
            aad: format!("VAHREN-LIVE-TRANSFER-v1|{session_id}"),
            kem_alg: None,
            x25519_eph_b64: None,
            mlkem_ct_b64: None,
        },
    };
    let TransferSealPlan {
        seal_key,
        aad,
        kem_alg: resp_kem_alg,
        x25519_eph_b64: resp_x25519_eph_b64,
        mlkem_ct_b64: resp_mlkem_ct_b64,
    } = plan;

    let plain_opt = match payload_slot.lock() {
        Ok(mut guard) => guard.take(),
        Err(_) => None,
    };
    let Some(plain) = plain_opt else {
        write_http(&mut stream, 410, "text/plain", b"Transfer already claimed");
        return;
    };

    let mut nonce = [0u8; 24];
    OsRng.fill_bytes(&mut nonce);
    let cipher = XChaCha20Poly1305::new((&*seal_key).into());
    let Ok(ciphertext) = cipher.encrypt(
        XNonce::from_slice(&nonce),
        Payload {
            msg: &plain,
            aad: aad.as_bytes(),
        },
    ) else {
        write_http(&mut stream, 500, "text/plain", b"Encryption error");
        return;
    };

    if let Some(url) = req.presence_url.filter(|u| !u.trim().is_empty()) {
        let cid = req
            .companion_id
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "iphone-key".to_string());
        let cname = req
            .companion_name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("Vahren-{cid}"));
        if let Ok(mut guard) = claimed_companion.lock() {
            *guard = Some(ClaimedCompanionInfo {
                companion_id: cid,
                companion_name: cname,
                presence_url: url,
            });
        }
    }
    if let Ok(mut guard) = negotiated_kem_alg.lock() {
        *guard = resp_kem_alg.clone();
    }

    let alg_for_log = resp_kem_alg.as_deref().unwrap_or("legacy-v1-psk");
    let resp = TransferClaimResponse {
        nonce_b64: base64_encode_std(&nonce),
        ciphertext_b64: base64_encode_std(&ciphertext),
        kem_alg: resp_kem_alg.clone(),
        x25519_ephemeral_pk_b64: resp_x25519_eph_b64,
        mlkem1024_ct_b64: resp_mlkem_ct_b64,
    };
    let resp_json = serde_json::to_vec(&resp).unwrap_or_default();
    write_http(&mut stream, 200, "application/json", &resp_json);
    crate::diagnostics::record(
        "pairing",
        "info",
        format!(
            "onboard/transfer claim succeeded path={path} kem={alg_for_log} companion_present={}",
            claimed_companion
                .lock()
                .map(|g| g.is_some())
                .unwrap_or(false)
        ),
    );
    claimed_flag.store(true, Ordering::SeqCst);
    stop_flag.store(true, Ordering::SeqCst);
}

fn write_http(stream: &mut TcpStream, status: u16, content_type: &str, body: &[u8]) {
    let header = format!(
        "HTTP/1.1 {status} OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

pub fn compute_transfer_proof_hex(transfer_key: &[u8; 32], session_id: &str) -> String {
    let mut h = blake3::Hasher::new_keyed(transfer_key);
    h.update(b"CLAIM|");
    h.update(session_id.as_bytes());
    hex::encode(h.finalize().as_bytes())
}

/// Renders a crisp standalone inline SVG QR code with a 4-module quiet zone (CSP-safe, zero JS).
pub fn render_qr_svg(data: &str) -> Result<String, String> {
    let code = QrCode::with_error_correction_level(data.as_bytes(), EcLevel::M)
        .map_err(|e| format!("QR encoding failed: {e}"))?;
    let w = code.width();
    let quiet = 4usize;
    let total = w + quiet * 2;
    let mut path = String::with_capacity(w * w * 6);
    for y in 0..w {
        for x in 0..w {
            if code[(x, y)] == Color::Dark {
                path.push_str(&format!("M{},{}h1v1h-1z", x + quiet, y + quiet));
            }
        }
    }
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {total} {total}\" shape-rendering=\"crispEdges\" role=\"img\" aria-label=\"Vahren local transfer QR code\"><rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/><path d=\"{path}\" fill=\"#0a0b0d\"/></svg>"
    ))
}

fn detect_local_ipv4() -> String {
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0")
        && sock.connect("192.0.2.1:80").is_ok()
        && let Ok(local) = sock.local_addr()
        && let IpAddr::V4(v4) = local.ip()
        && !v4.is_loopback()
    {
        return v4.to_string();
    }
    "127.0.0.1".to_string()
}

fn percent_encode_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 16);
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub fn base64_encode_std(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    base64_encode_with_table(input, TABLE, true)
}

pub fn base64_encode_url_nopad(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    base64_encode_with_table(input, TABLE, false)
}

pub fn base64_decode_std(input: &str) -> Result<Vec<u8>, String> {
    base64_decode_any(input)
}

pub fn base64_decode_url_nopad(input: &str) -> Result<Vec<u8>, String> {
    base64_decode_any(input)
}

fn base64_decode_any(input: &str) -> Result<Vec<u8>, String> {
    let clean: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if clean.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::with_capacity((clean.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;
    for b in clean {
        if b == b'=' {
            break;
        }
        let val = match b {
            b'A'..=b'Z' => (b - b'A') as u32,
            b'a'..=b'z' => (b - b'a' + 26) as u32,
            b'0'..=b'9' => (b - b'0' + 52) as u32,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return Err("Invalid base64 character".into()),
        };
        buf = (buf << 6) | val;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Ok(out)
}

fn base64_encode_with_table(input: &[u8], table: &[u8; 64], pad: bool) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(table[((n >> 18) & 0x3F) as usize] as char);
        out.push(table[((n >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(table[((n >> 6) & 0x3F) as usize] as char);
        } else if pad {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(table[(n & 0x3F) as usize] as char);
        } else if pad {
            out.push('=');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qr_svg_and_single_use_local_transfer_enforce_proof() {
        let root = [0x42u8; 32];
        let bundle = TransferredVaultBundle::from_raw(
            &root,
            None,
            Some("http://192.168.1.50:18770".into()),
            vec![TransferredEntry {
                id: "mac-note-1".into(),
                title: "From MacBook".into(),
                body: "Linked to iPhone in 3 seconds.".into(),
                tags: vec!["mac".into()],
                created_at: 1_796_900_000,
                updated_at: 1_796_900_000,
            }],
        );
        let handle = start_local_transfer_server(bundle, 15, Some("127.0.0.1")).unwrap();
        assert!(handle.offer.uri.starts_with("vahren://transfer?url="));
        assert!(handle.offer.qr_svg.starts_with("<svg "));
        assert!(handle.is_active());
        assert!(!handle.is_claimed());

        // Bad proof rejected with HTTP 403
        let addr = handle.offer.endpoint_url.trim_start_matches("http://");
        let mut s = TcpStream::connect(addr).unwrap();
        let bad_body = format!(
            "{{\"session_id\":\"{}\",\"proof_hex\":\"{}\"}}",
            handle.offer.session_id,
            "00".repeat(32)
        );
        let req = format!(
            "POST /v1/transfer/claim HTTP/1.1\r\nHost: {addr}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            bad_body.len(),
            bad_body
        );
        s.write_all(req.as_bytes()).unwrap();
        let mut resp = String::new();
        s.read_to_string(&mut resp).unwrap();
        assert!(resp.starts_with("HTTP/1.1 403"), "got: {resp}");
        assert!(handle.is_active());

        handle.stop();
    }

    #[test]
    fn pq_xwing_mlkem1024_local_transfer_claim_provides_forward_secrecy() {
        use vahren_core::hybrid_kem::{
            TripleHybridCiphertext, triple_hybrid_decaps, triple_hybrid_keygen,
        };

        let root = [0x99u8; 32];
        let bundle = TransferredVaultBundle::from_raw(
            &root,
            Some(&[0x33u8; 32]),
            None,
            vec![TransferredEntry {
                id: "pq-note-1".into(),
                title: "Quantum-Hardened Handoff".into(),
                body: "Protected by ephemeral FIPS 203 ML-KEM-1024 + X25519 + QR PSK.".into(),
                tags: vec!["pq".into()],
                created_at: 1_797_900_000,
                updated_at: 1_797_900_000,
            }],
        );
        let handle = start_onboarding_phone_link_server(bundle, 15, Some("127.0.0.1")).unwrap();
        let uri = handle.offer.uri.clone();
        let k_param = uri.split("&k=").nth(1).unwrap();
        let k_bytes: [u8; 32] = base64_decode_url_nopad(k_param).unwrap().try_into().unwrap();
        let proof = compute_transfer_proof_hex(&k_bytes, &handle.offer.session_id);

        // Client generates ephemeral X-Wing (ML-KEM-1024 + X25519) keypair
        let (eph_pk, eph_sk) = triple_hybrid_keygen::<MlKem1024Backend>().unwrap();
        let req_json = serde_json::json!({
            "session_id": handle.offer.session_id,
            "proof_hex": proof,
            "companion_id": "iphone-pq-test",
            "companion_name": "iPhone PQ",
            "presence_url": "http://127.0.0.1:49999",
            "kem_alg": PQ_KEM_ALG_XWING_MLKEM1024,
            "x25519_pk_b64": base64_encode_std(&eph_pk.x25519_pk),
            "mlkem1024_pk_b64": base64_encode_std(&eph_pk.mlkem_pk_bytes()),
        })
        .to_string();

        let addr = handle.offer.endpoint_url.trim_start_matches("http://");
        let mut s = TcpStream::connect(addr).unwrap();
        let http_req = format!(
            "POST /v1/onboard/claim HTTP/1.1\r\nHost: {addr}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            req_json.len(),
            req_json
        );
        s.write_all(http_req.as_bytes()).unwrap();
        let mut raw_resp = String::new();
        s.read_to_string(&mut raw_resp).unwrap();
        assert!(raw_resp.starts_with("HTTP/1.1 200"), "got: {raw_resp}");
        assert!(!raw_resp.contains("Quantum-Hardened Handoff"));

        let body = raw_resp.split("\r\n\r\n").nth(1).unwrap();
        let parsed: TransferClaimResponse = serde_json::from_str(body).unwrap();
        assert_eq!(parsed.kem_alg.as_deref(), Some(PQ_KEM_ALG_XWING_MLKEM1024));
        assert_eq!(
            handle.negotiated_kem_alg().as_deref(),
            Some(PQ_KEM_ALG_XWING_MLKEM1024)
        );

        let eph_x: [u8; 32] = base64_decode_std(parsed.x25519_ephemeral_pk_b64.as_deref().unwrap())
            .unwrap()
            .try_into()
            .unwrap();
        let ml_ct = base64_decode_std(parsed.mlkem1024_ct_b64.as_deref().unwrap()).unwrap();
        let ct = TripleHybridCiphertext::<MlKem1024Backend>::from_parts(eph_x, &ml_ct).unwrap();
        let session_key =
            triple_hybrid_decaps::<MlKem1024Backend>(&eph_sk, &ct, &PhysicalPsk(k_bytes)).unwrap();

        let nonce: [u8; 24] = base64_decode_std(&parsed.nonce_b64)
            .unwrap()
            .try_into()
            .unwrap();
        let ciphertext = base64_decode_std(&parsed.ciphertext_b64).unwrap();
        let aad = format!(
            "VAHREN-LIVE-TRANSFER-PQ-v2|{}|{}",
            handle.offer.session_id, PQ_KEM_ALG_XWING_MLKEM1024
        );
        // Raw QR transfer_key alone MUST NOT decrypt the PQ-sealed bundle!
        let legacy_cipher = XChaCha20Poly1305::new((&k_bytes).into());
        assert!(legacy_cipher
            .decrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: &ciphertext,
                    aad: aad.as_bytes()
                }
            )
            .is_err());

        // Decapsulated X-Wing session key decrypts cleanly
        let pq_cipher = XChaCha20Poly1305::new((&session_key.0).into());
        let plain = pq_cipher
            .decrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: &ciphertext,
                    aad: aad.as_bytes(),
                },
            )
            .unwrap();
        let decoded: TransferredVaultBundle = serde_json::from_slice(&plain).unwrap();
        assert_eq!(decoded.entries.len(), 1);
        assert_eq!(decoded.entries[0].title, "Quantum-Hardened Handoff");
        assert!(decoded.pairing_auth_key_hex.is_some());
    }
}
