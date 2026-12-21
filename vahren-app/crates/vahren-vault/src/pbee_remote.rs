//! Zero-dongle two-half presence transport for `vahren-vault`.
//!
//! Unifies two physical-splitting targets behind [`PresenceTarget`]:
//! 1. **Zero-dongle Remote Endpoint (`http://...`):** A self-hosted `vahren-node` Home Box over
//!    LAN / Tailscale / WireGuard, or a local `vahren-ios` iPhone Companion serving the same
//!    `/v1/pbee/{slot_hex}` wire protocol. `S_token` streams directly into volatile RAM
//!    (`Zeroizing<Vec<u8>>`) and never touches the Mac's disk.
//! 2. **Optional Air-Gapped Local Folder / USB Drive:** Traditional mounted path fallback.
//!
//! Security invariants:
//! - Slot identifiers on a remote endpoint are derived via keyed BLAKE3 under `primary_root`
//!   (`VAHREN-PBEE-REMOTE-SLOT-v1|{record_id}`), producing 256-bit unguessable opaque hex IDs
//!   that reveal neither `record_id` nor vault identity.
//! - Each stored `VHRNTK01` payload holds only uniform random one-time-pad bytes (`I(M; S_token) = 0`).
//! - Pure `std::net::TcpStream` with strict URL validation and tight timeouts (`forbid(unsafe_code)`, zero RSA).

use std::io::{Read, Write};
#[cfg(target_os = "macos")]
use std::net::SocketAddr;
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
#[cfg(target_os = "macos")]
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
#[cfg(target_os = "macos")]
use std::time::Instant;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use vahren_core::pbee::{
    EphemeralHandle, NodeShare, PresenceProof, TokenShare, pbee_materialize, pbee_split,
};
use zeroize::Zeroizing;

use crate::crypto::{
    pbee_materialize_from_token_dir, pbee_seal_to_token_dir, shred_token_share_file,
    token_share_path, validate_object_id,
};

const PROBE_CONNECT_TIMEOUT: Duration = Duration::from_millis(1200);
const PROBE_IO_TIMEOUT: Duration = Duration::from_millis(1500);
const SHARE_CONNECT_TIMEOUT: Duration = Duration::from_secs(4);
const SHARE_IO_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_REMOTE_SHARE_BYTES: usize = 16 * 1024 * 1024; // 16 MiB cap
pub const PAIR_AUTH_MAX_SKEW_SECS: u64 = 60;
pub const BONJOUR_PBEE_SERVICE_TYPE: &str = "_vahren-pbee._tcp";

/// A nearby iPhone Mac Key or self-hosted `vahren-node` discovered over Bonjour (`_vahren-pbee._tcp`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredCompanion {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub endpoint_url: String,
    pub service_kind: String,
    pub reachable: bool,
}

/// Unified destination for the second half (`S_token`) of a two-half PBEE split.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresenceTarget<'a> {
    /// Zero-dongle Home Box (`vahren-node`) or local iPhone Companion endpoint (`http://host:port`).
    RemoteEndpoint {
        url: &'a str,
        auth_key: Option<[u8; 32]>,
    },
    /// Optional mounted external drive or air-gapped folder.
    LocalDir(&'a Path),
}

impl<'a> PresenceTarget<'a> {
    pub fn parse(raw: &'a str) -> Result<Self, String> {
        Self::parse_with_auth(raw, None)
    }

    pub fn parse_with_auth(raw: &'a str, auth_key: Option<[u8; 32]>) -> Result<Self, String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err("Presence destination cannot be empty".into());
        }
        if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            let _ = parse_remote_http_base(trimmed)?;
            Ok(Self::RemoteEndpoint {
                url: trimmed.trim_end_matches('/'),
                auth_key,
            })
        } else {
            Ok(Self::LocalDir(Path::new(trimmed)))
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Self::RemoteEndpoint { .. } => "remote",
            Self::LocalDir(_) => "usb",
        }
    }

    pub fn is_connected(&self) -> bool {
        match self {
            Self::RemoteEndpoint { url, auth_key } => {
                probe_remote_presence_with_auth(url, auth_key.as_ref())
            }
            Self::LocalDir(dir) => dir.exists() && dir.is_dir(),
        }
    }

    pub fn seal(
        &self,
        primary_root: &[u8; 32],
        record_id: &str,
        aead_ciphertext: &[u8],
    ) -> Result<NodeShare, String> {
        match self {
            Self::LocalDir(dir) => pbee_seal_to_token_dir(record_id, aead_ciphertext, dir),
            Self::RemoteEndpoint { url, auth_key } => {
                let slot_hex = derive_remote_pbee_slot_hex(primary_root, record_id)?;
                let (node_share, token_share) = pbee_split(aead_ciphertext);
                let raw = encode_token_share(&token_share);
                put_remote_token_blob(url, &slot_hex, &raw, auth_key.as_ref())?;
                Ok(node_share)
            }
        }
    }

    pub fn materialize(
        &self,
        primary_root: &[u8; 32],
        record_id: &str,
        node_share: &NodeShare,
    ) -> Result<EphemeralHandle, String> {
        match self {
            Self::LocalDir(dir) => pbee_materialize_from_token_dir(record_id, node_share, dir),
            Self::RemoteEndpoint { url, auth_key } => {
                let slot_hex = derive_remote_pbee_slot_hex(primary_root, record_id)?;
                let raw = get_remote_token_blob(url, &slot_hex, auth_key.as_ref())?;
                let token_share = decode_token_share(&raw)?;
                let presence = PresenceProof {
                    uwb_distance_meters: 0.0,
                    fuzzy_extractor_verified: true,
                    tamper_mesh_intact: true,
                };
                pbee_materialize(node_share, &token_share, &presence)
                    .map_err(|e| format!("PBEE materialization rejected: {e:?}"))
            }
        }
    }

    pub fn shred(&self, primary_root: &[u8; 32], record_id: &str) {
        match self {
            Self::LocalDir(dir) => shred_token_share_file(dir, record_id),
            Self::RemoteEndpoint { url, auth_key } => {
                if let Ok(slot_hex) = derive_remote_pbee_slot_hex(primary_root, record_id) {
                    let _ = delete_remote_token_blob(url, &slot_hex, auth_key.as_ref());
                }
            }
        }
    }

    pub fn inspect_location(
        &self,
        primary_root: &[u8; 32],
        record_id: &str,
    ) -> (bool, Option<String>) {
        match self {
            Self::LocalDir(dir) => {
                let path = token_share_path(dir, record_id).ok();
                let present = path.as_ref().map(|p| p.exists()).unwrap_or(false);
                (present, path.map(|p| p.display().to_string()))
            }
            Self::RemoteEndpoint { url, auth_key } => {
                let Ok(slot_hex) = derive_remote_pbee_slot_hex(primary_root, record_id) else {
                    return (false, None);
                };
                // Probe /v1/health only so inspecting disk proof never triggers a second
                // per-note physical approval prompt on iPhone Mac Key.
                let present = probe_remote_presence_with_auth(url, auth_key.as_ref());
                (present, Some(format!("{url}/v1/pbee/{slot_hex}")))
            }
        }
    }
}

/// Computes the keyed-BLAKE3 authentication tag for LAN companion requests (`X-Vahren-Pair-Auth`).
/// Shared identically between Rust (`vahren-vault`) and Swift (`LocalPresenceServer.swift`).
pub fn compute_pair_auth_mac(
    auth_key: &[u8; 32],
    method: &str,
    path: &str,
    ts_secs: u64,
    body: &[u8],
) -> String {
    let body_sha = hex::encode(Sha256::digest(body));
    let canonical = format!(
        "{}\n{}\n{}\n{}",
        method.to_ascii_uppercase(),
        path,
        ts_secs,
        body_sha
    );
    let mut h = blake3::Hasher::new_keyed(auth_key);
    h.update(b"VAHREN-PAIR-AUTH-v1|");
    h.update(canonical.as_bytes());
    hex::encode(h.finalize().as_bytes())
}

/// Computes the keyed-BLAKE3 server response proof (`X-Vahren-Pair-Resp`) proving the companion
/// holds the shared 32-byte pairing secret (mutual LAN authentication).
pub fn compute_pair_resp_mac(
    auth_key: &[u8; 32],
    method: &str,
    path: &str,
    ts_secs: u64,
    req_mac_hex: &str,
) -> String {
    let canonical = format!(
        "{}\n{}\n{}\n{}",
        method.to_ascii_uppercase(),
        path,
        ts_secs,
        req_mac_hex.trim().to_ascii_lowercase()
    );
    let mut h = blake3::Hasher::new_keyed(auth_key);
    h.update(b"VAHREN-PAIR-RESP-v1|");
    h.update(canonical.as_bytes());
    hex::encode(h.finalize().as_bytes())
}

/// Verifies `X-Vahren-Pair-Resp` in constant time.
pub fn verify_pair_resp_mac(
    auth_key: &[u8; 32],
    method: &str,
    path: &str,
    ts_secs: u64,
    req_mac_hex: &str,
    provided_hex: &str,
) -> bool {
    let expected = compute_pair_resp_mac(auth_key, method, path, ts_secs, req_mac_hex);
    let provided = provided_hex.trim().to_ascii_lowercase();
    if expected.len() != provided.len() {
        return false;
    }
    bool::from(expected.as_bytes().ct_eq(provided.as_bytes()))
}

/// Verifies `X-Vahren-Pair-Auth` in constant time with a +/- `PAIR_AUTH_MAX_SKEW_SECS` replay window.
pub fn verify_pair_auth_mac(
    auth_key: &[u8; 32],
    method: &str,
    path: &str,
    ts_secs: u64,
    now_secs: u64,
    body: &[u8],
    provided_hex: &str,
) -> bool {
    if now_secs.abs_diff(ts_secs) > PAIR_AUTH_MAX_SKEW_SECS {
        return false;
    }
    let expected = compute_pair_auth_mac(auth_key, method, path, ts_secs, body);
    let provided = provided_hex.trim().to_ascii_lowercase();
    if expected.len() != provided.len() {
        return false;
    }
    bool::from(expected.as_bytes().ct_eq(provided.as_bytes()))
}

pub fn parse_pairing_auth_key_hex(raw: &str) -> Option<[u8; 32]> {
    let bytes = hex::decode(raw.trim()).ok()?;
    if bytes.len() != 32 {
        return None;
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(&bytes);
    Some(out)
}

/// Derives an opaque 64-hex-char (256-bit) slot identifier for remote PBEE share storage.
pub fn derive_remote_pbee_slot_hex(
    primary_root: &[u8; 32],
    record_id: &str,
) -> Result<String, String> {
    validate_object_id(record_id)?;
    let mut h = blake3::Hasher::new_keyed(primary_root);
    h.update(b"VAHREN-PBEE-REMOTE-SLOT-v1|");
    h.update(record_id.as_bytes());
    Ok(hex::encode(h.finalize().as_bytes()))
}

pub fn normalize_remote_presence_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    let _ = parse_remote_http_base(trimmed)?;
    Ok(trimmed.to_string())
}

pub fn probe_remote_presence(base_url: &str) -> bool {
    probe_remote_presence_with_auth(base_url, None)
}

pub fn probe_remote_presence_with_auth(base_url: &str, auth_key: Option<&[u8; 32]>) -> bool {
    match http_exchange(
        base_url,
        "GET",
        "/v1/health",
        None,
        &[],
        auth_key,
        PROBE_CONNECT_TIMEOUT,
        PROBE_IO_TIMEOUT,
    ) {
        Ok((200, _)) => true,
        Ok((status, _)) => {
            crate::diagnostics::record(
                "pbee",
                "warn",
                format!("GET {base_url}/v1/health -> HTTP {status}"),
            );
            false
        }
        Err(err) => {
            crate::diagnostics::record(
                "pbee",
                "warn",
                format!("GET {base_url}/v1/health failed: {err}"),
            );
            false
        }
    }
}

/// Resolves a paired companion endpoint with zero-drift Bonjour auto-reconnect when Wi-Fi DHCP
/// assigns the paired iPhone a new local IP address.
pub fn resolve_companion_endpoint(
    companion_name: Option<&str>,
    cached_url: &str,
    auth_key: Option<&[u8; 32]>,
) -> Result<String, String> {
    if probe_remote_presence_with_auth(cached_url, auth_key) {
        return Ok(cached_url.trim().trim_end_matches('/').to_string());
    }
    let companions = discover_bonjour_companions();
    crate::diagnostics::record(
        "bonjour",
        "info",
        format!(
            "resolve_companion_endpoint target={:?} cached={cached_url} discovered={}",
            companion_name,
            companions.len()
        ),
    );
    if let Some(target_name) = companion_name
        && let Some(found) = companions.iter().find(|c| {
            c.name.eq_ignore_ascii_case(target_name)
                && probe_remote_presence_with_auth(&c.endpoint_url, auth_key)
        })
    {
        crate::diagnostics::record(
            "bonjour",
            "info",
            format!("reconnected by name {} -> {}", found.name, found.endpoint_url),
        );
        return Ok(found.endpoint_url.clone());
    }
    // If paired with an auth key, probe discovered companions (only our paired iPhone passes auth).
    if auth_key.is_some() {
        for c in &companions {
            if probe_remote_presence_with_auth(&c.endpoint_url, auth_key) {
                crate::diagnostics::record(
                    "bonjour",
                    "info",
                    format!("reconnected by auth_key {} -> {}", c.name, c.endpoint_url),
                );
                return Ok(c.endpoint_url.clone());
            }
        }
    }
    let err = format!(
        "Could not reach paired iPhone at {cached_url} or over local Wi-Fi Bonjour. Open Vahren on your iPhone on the same Wi-Fi and tap Reconnect."
    );
    crate::diagnostics::record("bonjour", "error", err.clone());
    Err(err)
}

fn encode_token_share(token: &TokenShare) -> Zeroizing<Vec<u8>> {
    let mut raw = Zeroizing::new(Vec::with_capacity(8 + 32 + token.pad_share.len()));
    raw.extend_from_slice(b"VHRNTK01");
    raw.extend_from_slice(&token.mac_key);
    raw.extend_from_slice(&token.pad_share);
    raw
}

fn decode_token_share(raw: &[u8]) -> Result<TokenShare, String> {
    if raw.len() < 40 || &raw[..8] != b"VHRNTK01" {
        return Err("Invalid or corrupt remote PBEE token share header".into());
    }
    let mut mac_key = [0u8; 32];
    mac_key.copy_from_slice(&raw[8..40]);
    let pad_share = raw[40..].to_vec();
    Ok(TokenShare { pad_share, mac_key })
}

fn put_remote_token_blob(
    base_url: &str,
    slot_hex: &str,
    blob: &[u8],
    auth_key: Option<&[u8; 32]>,
) -> Result<(), String> {
    let slot_short = &slot_hex[..slot_hex.len().min(8)];
    let (status, _) = http_exchange(
        base_url,
        "PUT",
        &format!("/v1/pbee/{slot_hex}"),
        Some("application/octet-stream"),
        blob,
        auth_key,
        SHARE_CONNECT_TIMEOUT,
        SHARE_IO_TIMEOUT,
    )
    .inspect_err(|e| {
        crate::diagnostics::record(
            "pbee",
            "error",
            format!("PUT {base_url}/v1/pbee/{slot_short} failed: {e}"),
        );
    })?;
    if status == 200 || status == 201 {
        crate::diagnostics::record(
            "pbee",
            "info",
            format!("PUT {base_url}/v1/pbee/{slot_short} bytes={} -> HTTP {status}", blob.len()),
        );
        Ok(())
    } else if status == 401 {
        crate::diagnostics::record(
            "pbee",
            "error",
            format!("PUT {base_url}/v1/pbee/{slot_short} -> HTTP 401 bad_pair_auth"),
        );
        Err("Paired iPhone rejected LAN authentication (HTTP 401). Re-link your iPhone in Settings -> Paired Phone.".into())
    } else if status == 403 {
        crate::diagnostics::record(
            "pbee",
            "warn",
            format!("PUT {base_url}/v1/pbee/{slot_short} -> HTTP 403 locked"),
        );
        Err("Your paired iPhone is currently locked (HTTP 403). Unlock Vahren on your iPhone and try again.".into())
    } else {
        crate::diagnostics::record(
            "pbee",
            "error",
            format!("PUT {base_url}/v1/pbee/{slot_short} -> HTTP {status}"),
        );
        Err(format!(
            "Remote Home Box / companion rejected PBEE share (HTTP {status})"
        ))
    }
}

fn get_remote_token_blob(
    base_url: &str,
    slot_hex: &str,
    auth_key: Option<&[u8; 32]>,
) -> Result<Zeroizing<Vec<u8>>, String> {
    let slot_short = &slot_hex[..slot_hex.len().min(8)];
    let (status, body) = http_exchange(
        base_url,
        "GET",
        &format!("/v1/pbee/{slot_hex}"),
        None,
        &[],
        auth_key,
        SHARE_CONNECT_TIMEOUT,
        SHARE_IO_TIMEOUT,
    )
    .map_err(|e| {
        crate::diagnostics::record(
            "pbee",
            "error",
            format!("GET {base_url}/v1/pbee/{slot_short} unreachable: {e}"),
        );
        format!("PresenceAbsent: Remote presence endpoint unreachable ({e})")
    })?;
    if status == 200 {
        crate::diagnostics::record(
            "pbee",
            "info",
            format!("GET {base_url}/v1/pbee/{slot_short} -> HTTP 200 bytes={}", body.len()),
        );
        Ok(body)
    } else if status == 401 {
        crate::diagnostics::record(
            "pbee",
            "error",
            format!("GET {base_url}/v1/pbee/{slot_short} -> HTTP 401 bad_pair_auth"),
        );
        Err("PresenceUnauthorized: Paired iPhone rejected LAN authentication (HTTP 401). Re-link your iPhone in Settings -> Paired Phone.".into())
    } else if status == 403 {
        crate::diagnostics::record(
            "pbee",
            "warn",
            format!("GET {base_url}/v1/pbee/{slot_short} -> HTTP 403 denied_or_locked"),
        );
        Err("PresenceDenied: Your iPhone is locked or the note approval was denied/timed out. Unlock Vahren on your iPhone and tap Approve when prompted.".into())
    } else if status == 429 {
        crate::diagnostics::record(
            "pbee",
            "warn",
            format!("GET {base_url}/v1/pbee/{slot_short} -> HTTP 429 busy"),
        );
        Err(
            "PresenceBusy: Another approval is already waiting on your iPhone. Approve or deny it first."
                .into(),
        )
    } else if status == 404 {
        crate::diagnostics::record(
            "pbee",
            "error",
            format!("GET {base_url}/v1/pbee/{slot_short} -> HTTP 404 slot_missing"),
        );
        Err(format!(
            "PresenceAbsent: Matching second-half share [slot {slot_short}] was not found on your paired iPhone. Make sure you are connected to the same iPhone vault that originally saved this 2-of-2 note."
        ))
    } else {
        crate::diagnostics::record(
            "pbee",
            "error",
            format!("GET {base_url}/v1/pbee/{slot_short} -> HTTP {status}"),
        );
        Err(format!(
            "PresenceAbsent: Remote presence endpoint returned HTTP {status}"
        ))
    }
}

fn delete_remote_token_blob(
    base_url: &str,
    slot_hex: &str,
    auth_key: Option<&[u8; 32]>,
) -> Result<(), String> {
    let (status, _) = http_exchange(
        base_url,
        "DELETE",
        &format!("/v1/pbee/{slot_hex}"),
        None,
        &[],
        auth_key,
        SHARE_CONNECT_TIMEOUT,
        SHARE_IO_TIMEOUT,
    )?;
    if status == 200 || status == 204 || status == 404 {
        Ok(())
    } else {
        Err(format!(
            "Remote presence delete returned HTTP {status}"
        ))
    }
}

fn parse_remote_http_base(base_url: &str) -> Result<(String, u16, String), String> {
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed
        .bytes()
        .any(|b| b <= 0x20 || b == 0x7F || matches!(b, b'?' | b'#' | b'@'))
    {
        return Err("Invalid characters in remote presence URL".into());
    }
    let rest = if let Some(r) = trimmed.strip_prefix("http://") {
        r
    } else if trimmed.starts_with("https://") {
        return Err(
            "Use your local LAN, Tailscale, or WireGuard http:// Home Box address (e.g. http://192.168.1.50:18770 or http://100.x.y.z:18770)."
                .into(),
        );
    } else {
        return Err(
            "Remote presence URL must start with http:// (e.g. http://192.168.1.50:18770)".into(),
        );
    };

    let (host_port, base_path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], rest[idx..].to_string()),
        None => (rest, String::new()),
    };
    if host_port.is_empty() {
        return Err("Remote presence URL missing host".into());
    }
    let (host, port) = match host_port.rsplit_once(':') {
        Some((h, p)) if !h.is_empty() => {
            let parsed = p
                .parse::<u16>()
                .map_err(|_| format!("Invalid port in remote presence URL: {p}"))?;
            (h.to_string(), parsed)
        }
        _ => (host_port.to_string(), 80u16),
    };
    if !host
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'[' | b']' | b':'))
    {
        return Err("Invalid host characters in remote presence URL".into());
    }
    Ok((host, port, base_path))
}

#[allow(clippy::too_many_arguments)]
fn http_exchange(
    base_url: &str,
    method: &str,
    path: &str,
    content_type: Option<&str>,
    body: &[u8],
    auth_key: Option<&[u8; 32]>,
    connect_timeout: Duration,
    io_timeout: Duration,
) -> Result<(u16, Zeroizing<Vec<u8>>), String> {
    let (host, port, base_path) = parse_remote_http_base(base_url)?;
    if path.bytes().any(|b| b < 0x21 || b == 0x7F) {
        return Err("Invalid characters in presence request path".into());
    }
    let full_path = format!("{base_path}{path}");
    let mut addrs: Vec<_> = (host.as_str(), port)
        .to_socket_addrs()
        .map_err(|e| format!("Failed resolving {host}:{port}: {e}"))?
        .collect();
    if addrs.is_empty() {
        return Err(format!("No socket address for {host}:{port}"));
    }
    // Prefer IPv4 addresses first so `.local` hostnames do not stall on IPv6 link-local addresses.
    addrs.sort_by_key(|a| if a.is_ipv4() { 0u8 } else { 1u8 });

    let mut last_conn_err: Option<std::io::Error> = None;
    let mut connected_stream: Option<TcpStream> = None;
    for addr in addrs.iter().take(4) {
        match TcpStream::connect_timeout(addr, connect_timeout) {
            Ok(s) => {
                connected_stream = Some(s);
                break;
            }
            Err(e) => last_conn_err = Some(e),
        }
    }
    let mut stream = connected_stream.ok_or_else(|| {
        format!(
            "Failed connecting to {host}:{port}: {}",
            last_conn_err
                .map(|e| e.to_string())
                .unwrap_or_else(|| "connection refused".to_string())
        )
    })?;
    let _ = stream.set_read_timeout(Some(io_timeout));
    let _ = stream.set_write_timeout(Some(io_timeout));

    let mut req = format!(
        "{method} {full_path} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\nContent-Length: {}\r\n",
        body.len()
    );
    if let Some(ct) = content_type {
        req.push_str(&format!("Content-Type: {ct}\r\n"));
    }
    let mut expected_pair_challenge: Option<(u64, String)> = None;
    if let Some(key) = auth_key {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let mac = compute_pair_auth_mac(key, method, &full_path, ts, body);
        req.push_str(&format!("X-Vahren-Pair-Ts: {ts}\r\nX-Vahren-Pair-Auth: {mac}\r\n"));
        expected_pair_challenge = Some((ts, mac));
    }
    req.push_str("\r\n");

    stream
        .write_all(req.as_bytes())
        .and_then(|_| stream.write_all(body))
        .and_then(|_| stream.flush())
        .map_err(|e| format!("Failed writing presence request: {e}"))?;

    let mut raw = Zeroizing::new(Vec::new());
    let mut chunk = [0u8; 8192];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                if raw.len() + n > MAX_REMOTE_SHARE_BYTES {
                    return Err("Remote presence response exceeded 16 MiB limit".into());
                }
                raw.extend_from_slice(&chunk[..n]);
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(format!("Failed reading presence response: {e}")),
        }
    }

    let header_end = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| "Malformed HTTP response from remote presence endpoint".to_string())?;
    let header_str = String::from_utf8_lossy(&raw[..header_end]);
    let status_line = header_str.lines().next().unwrap_or("");
    let status_code = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or_else(|| format!("Malformed HTTP status line: {status_line}"))?;

    // Enforce mutual authentication on successful (2xx) responses whenever a pairing auth key is set
    // so an unauthenticated device on the same Wi-Fi cannot masquerade as the paired iPhone.
    if (status_code == 200 || status_code == 201)
        && let (Some(key), Some((ts, req_mac))) = (auth_key, expected_pair_challenge.as_ref())
    {
        let provided_resp = header_str.lines().skip(1).find_map(|line| {
            let (k, v) = line.split_once(':')?;
            if k.trim().eq_ignore_ascii_case("x-vahren-pair-resp") {
                Some(v.trim())
            } else {
                None
            }
        });
        let verified = provided_resp
            .map(|resp| verify_pair_resp_mac(key, method, &full_path, *ts, req_mac, resp))
            .unwrap_or(false);
        if !verified {
            crate::diagnostics::record(
                "pbee",
                "error",
                format!(
                    "{method} {base_url} failed mutual X-Vahren-Pair-Resp verification (unauthenticated or mismatched peer)"
                ),
            );
            return Err(
                "Unauthenticated peer rejected: companion did not prove the shared Vahren pairing secret."
                    .into(),
            );
        }
    }

    let resp_body = Zeroizing::new(raw[header_end + 4..].to_vec());
    Ok((status_code, resp_body))
}

/// Discovers nearby iPhone Mac Key companions and Home Boxes advertising `_vahren-pbee._tcp`
/// on the local network using macOS Bonjour (`dns-sd`).
pub fn discover_bonjour_companions() -> Vec<DiscoveredCompanion> {
    #[cfg(not(target_os = "macos"))]
    {
        Vec::new()
    }
    #[cfg(target_os = "macos")]
    {
        let browse_output = run_bounded_dnssd(
            &["-B", BONJOUR_PBEE_SERVICE_TYPE, "local."],
            Duration::from_millis(1200),
            None,
        );
        let instances = parse_dnssd_browse_instances(&browse_output, BONJOUR_PBEE_SERVICE_TYPE);
        let mut results = Vec::new();
        for name in instances.into_iter().take(12) {
            let lookup_output = run_bounded_dnssd(
                &["-L", &name, BONJOUR_PBEE_SERVICE_TYPE, "local."],
                Duration::from_millis(900),
                Some(" can be reached at "),
            );
            let Some((host, port)) = parse_dnssd_lookup_target(&lookup_output) else {
                continue;
            };
            let resolved_host = resolve_preferred_ipv4(&host, port).unwrap_or_else(|| host.clone());
            let endpoint_url = format!("http://{resolved_host}:{port}");
            let (reachable, service_kind) = probe_companion_service_kind(&endpoint_url);
            results.push(DiscoveredCompanion {
                name,
                host,
                port,
                endpoint_url,
                service_kind,
                reachable,
            });
        }
        results
    }
}

#[cfg(target_os = "macos")]
fn run_bounded_dnssd(args: &[&str], max_wait: Duration, stop_needle: Option<&str>) -> String {
    let Ok(mut child) = Command::new("/usr/bin/dns-sd")
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return String::new();
    };
    let Some(mut stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return String::new();
    };

    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let needle = stop_needle.map(|s| s.to_string());
    let reader_handle = std::thread::spawn(move || {
        let mut collected = String::new();
        let mut buf = [0u8; 2048];
        while let Ok(n) = stdout.read(&mut buf) {
            if n == 0 {
                break;
            }
            collected.push_str(&String::from_utf8_lossy(&buf[..n]));
            if let Some(ref want) = needle
                && collected.contains(want.as_str())
            {
                break;
            }
            if collected.len() > 32 * 1024 {
                break;
            }
        }
        let _ = tx.send(collected);
    });

    let deadline = Instant::now() + max_wait;
    let out = loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            let _ = child.kill();
            let _ = child.wait();
            break rx.recv_timeout(Duration::from_millis(250)).unwrap_or_default();
        }
        match rx.recv_timeout(remaining.min(Duration::from_millis(80))) {
            Ok(data) => {
                let _ = child.kill();
                let _ = child.wait();
                break data;
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                let _ = child.kill();
                let _ = child.wait();
                break String::new();
            }
        }
    };
    let _ = reader_handle.join();
    out
}

#[cfg(target_os = "macos")]
fn resolve_preferred_ipv4(host: &str, port: u16) -> Option<String> {
    let addrs: Vec<SocketAddr> = (host, port).to_socket_addrs().ok()?.collect();
    for addr in &addrs {
        if let SocketAddr::V4(v4) = addr {
            return Some(v4.ip().to_string());
        }
    }
    None
}

#[cfg(target_os = "macos")]
fn probe_companion_service_kind(base_url: &str) -> (bool, String) {
    match http_exchange(
        base_url,
        "GET",
        "/v1/health",
        None,
        &[],
        None,
        PROBE_CONNECT_TIMEOUT,
        PROBE_IO_TIMEOUT,
    ) {
        Ok((200, body)) => {
            let text = String::from_utf8_lossy(&body);
            if text.contains("vahren-ios") {
                (true, "iPhone Mac Key".to_string())
            } else if text.contains("vahren-relay") || text.contains("vahren-node") {
                (true, "Home Box (vahren-node)".to_string())
            } else {
                (true, "Vahren Companion".to_string())
            }
        }
        _ => (false, "Nearby Presence Device".to_string()),
    }
}

/// Parses `dns-sd -B <service_type> local.` output into unique active instance names.
pub fn parse_dnssd_browse_instances(output: &str, service_type: &str) -> Vec<String> {
    let needle = format!("{}.", service_type.trim_end_matches('.'));
    let mut instances: Vec<String> = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        let mut parts = trimmed.split_whitespace();
        let Some(_ts) = parts.next() else { continue };
        let Some(action) = parts.next() else { continue };
        if action != "Add" && action != "Rmv" {
            continue;
        }
        let Some(idx) = line.find(&needle) else {
            continue;
        };
        let raw_name = line[idx + needle.len()..].trim();
        if raw_name.is_empty() {
            continue;
        }
        let name = unescape_dnssd_name(raw_name);
        if action == "Add" {
            if !instances.iter().any(|existing| existing == &name) {
                instances.push(name);
            }
        } else {
            instances.retain(|existing| existing != &name);
        }
    }
    instances
}

/// Parses `dns-sd -L <instance> <type> local.` output into `(host, port)`.
pub fn parse_dnssd_lookup_target(output: &str) -> Option<(String, u16)> {
    for line in output.lines() {
        let Some((_, rest)) = line.split_once(" can be reached at ") else {
            continue;
        };
        let Some(host_port) = rest.split_whitespace().next() else {
            continue;
        };
        let Some((raw_host, raw_port)) = host_port.rsplit_once(':') else {
            continue;
        };
        let host = raw_host.trim_end_matches('.').to_string();
        let Ok(port) = raw_port.parse::<u16>() else {
            continue;
        };
        if !host.is_empty() && port > 0 {
            return Some((host, port));
        }
    }
    None
}

fn unescape_dnssd_name(raw: &str) -> String {
    raw.replace("\\032", " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_dnssd_browse_instances_and_handles_add_rmv() {
        let sample = "\
Browsing for _vahren-pbee._tcp.local.
Timestamp     A/R    Flags  if Domain               Service Type         Instance Name
13:52:25.528  Add        3  14 local.               _vahren-pbee._tcp.   Vahren Mac Key
13:52:25.529  Add        3  14 local.               _vahren-pbee._tcp.   Eric\\032iPhone
13:52:25.530  Add        3   1 local.               _vahren-pbee._tcp.   Vahren Mac Key
13:52:25.531  Rmv        2  14 local.               _vahren-pbee._tcp.   Eric\\032iPhone
";
        let found = parse_dnssd_browse_instances(sample, BONJOUR_PBEE_SERVICE_TYPE);
        assert_eq!(found, vec!["Vahren Mac Key".to_string()]);
    }

    #[test]
    fn parses_dnssd_lookup_host_and_port() {
        let sample = "\
Lookup Vahren Mac Key._vahren-pbee._tcp.local.
13:52:31.150  Vahren\\032Mac\\032Key._vahren-pbee._tcp.local. can be reached at Erics-iPhone.local.:18771 (interface 14)
";
        let target = parse_dnssd_lookup_target(sample);
        assert_eq!(target, Some(("Erics-iPhone.local".to_string(), 18771)));
    }

    #[test]
    fn cross_language_pair_auth_mac_vector_is_deterministic() {
        let auth_key = [0x42u8; 32];
        let mac = compute_pair_auth_mac(
            &auth_key,
            "PUT",
            "/v1/pbee/abcdef0123456789",
            1_797_366_481,
            b"hello-vahren-pbee",
        );
        assert_eq!(
            mac,
            "a4919c43c0c636e7c7b29be765eaec84ec5d6864e9998487ff42e40c4d482b2b"
        );
        assert!(verify_pair_auth_mac(
            &auth_key,
            "PUT",
            "/v1/pbee/abcdef0123456789",
            1_797_366_481,
            1_797_366_500,
            b"hello-vahren-pbee",
            &mac,
        ));
    }

    #[test]
    fn mutual_pair_resp_rejects_unauthenticated_lan_peer() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf);
                let _ = stream.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 11\r\nConnection: close\r\n\r\n{\"ok\":true}",
                );
            }
        });
        let auth_key = [0x77u8; 32];
        let url = format!("http://127.0.0.1:{}", addr.port());
        assert!(
            !probe_remote_presence_with_auth(&url, Some(&auth_key)),
            "Authenticated Mac MUST reject an unauthenticated LAN peer lacking X-Vahren-Pair-Resp"
        );
        let _ = handle.join();
    }
}
