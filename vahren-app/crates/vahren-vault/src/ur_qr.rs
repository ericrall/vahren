//! Zero-radio rateless fountain-coded animated optical QR bridge (`VUR1`) and cross-platform
//! encrypted transfer archive (`VHRNBK01`).
//!
//! Byte-for-byte wire-compatible with iOS `AnimatedURBridge.swift` and `VaultTransferService.swift`:
//! - `VHRNBK01` archive: `b"VHRNBK01"` + JSON envelope (`PBKDF2-HMAC-SHA256` 310,000 iters +
//!   `XChaCha20-Poly1305` with AAD `"VAHREN-TRANSFER-ARCHIVE-v1"`).
//! - `VUR1` fountain frames (100% uppercase QR Alphanumeric Mode):
//!   `VUR1/<SEQ>/<K>/<TOTAL_LEN>/<BLAKE3_8HEX>/<UPPER_BASE32_CHUNK>`
//! - Frames `1..=K` are systematic source blocks; frames `> K` are deterministic BLAKE3-seeded
//!   Luby/XOR mixtures so an Airplane-Mode camera recovers the full encrypted archive even when
//!   arbitrary frames are missed.
//! - Zero third-party radio, zero unsafe code (`#![forbid(unsafe_code)]`), zero RSA, zero new crates.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use qrcode::{Color, EcLevel, QrCode};
use rand::RngCore;
use rand_core::OsRng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::transfer::{TransferredEntry, TransferredVaultBundle};

const VHRNBK01_MAGIC: &[u8; 8] = b"VHRNBK01";
const VHRNBK01_AAD: &[u8] = b"VAHREN-TRANSFER-ARCHIVE-v1";
const VHRNNT01_MAGIC: &[u8; 8] = b"VHRNNT01";
const VHRNNT01_AAD: &[u8] = b"VAHREN-OPTICAL-NOTE-v1";
const VHRNNT01_KEY_DOMAIN: &[u8] = b"VAHREN-OPTICAL-NOTE-KEY-v1";
pub const DEFAULT_PBKDF2_ITERATIONS: u32 = 310_000;
pub const MAX_OPTICAL_PAYLOAD_BYTES: usize = 2 * 1024 * 1024;
const BASE32_ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// Discriminator for decoded `VUR1` optical air-gap payloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpticalPayloadKind {
    SingleNote,
    FullBackup,
    Unknown,
}

pub fn detect_optical_payload_kind(data: &[u8]) -> OpticalPayloadKind {
    if data.starts_with(VHRNNT01_MAGIC) {
        OpticalPayloadKind::SingleNote
    } else if data.starts_with(VHRNBK01_MAGIC) {
        OpticalPayloadKind::FullBackup
    } else {
        OpticalPayloadKind::Unknown
    }
}

/// Derives the 32-byte single-note optical AEAD key from `primary_root` (wire-compatible with
/// Swift `OpticalNoteEnvelope.deriveKey(primaryRoot:)`).
pub fn derive_optical_note_key(primary_root: &[u8; 32]) -> Zeroizing<[u8; 32]> {
    Zeroizing::new(*blake3::keyed_hash(primary_root, VHRNNT01_KEY_DOMAIN).as_bytes())
}

/// Seals a single `TransferredEntry` into a vault-root-authenticated `VHRNNT01` optical envelope
/// (`b"VHRNNT01" || nonce_24 || XChaCha20-Poly1305(json, aad="VAHREN-OPTICAL-NOTE-v1")`).
pub fn seal_vhrnnt01_note(
    entry: &TransferredEntry,
    primary_root: &[u8; 32],
) -> Result<Vec<u8>, String> {
    let mut nonce = [0u8; 24];
    OsRng.fill_bytes(&mut nonce);
    let key = derive_optical_note_key(primary_root);
    let plaintext = Zeroizing::new(
        serde_json::to_vec(entry).map_err(|e| format!("Failed encoding optical note JSON: {e}"))?,
    );
    let cipher = XChaCha20Poly1305::new((&*key).into());
    let ct = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: &plaintext,
                aad: VHRNNT01_AAD,
            },
        )
        .map_err(|_| "Failed encrypting VHRNNT01 optical note".to_string())?;
    let mut out = Vec::with_capacity(VHRNNT01_MAGIC.len() + 24 + ct.len());
    out.extend_from_slice(VHRNNT01_MAGIC);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    Ok(out)
}

/// Opens and authenticates a `VHRNNT01` single-note optical envelope using `primary_root`.
pub fn open_vhrnnt01_note(
    data: &[u8],
    primary_root: &[u8; 32],
) -> Result<TransferredEntry, String> {
    if data.len() <= VHRNNT01_MAGIC.len() + 24 + 16 || !data.starts_with(VHRNNT01_MAGIC) {
        return Err("Not a valid Vahren encrypted optical note (VHRNNT01).".into());
    }
    let nonce = &data[VHRNNT01_MAGIC.len()..VHRNNT01_MAGIC.len() + 24];
    let ct = &data[VHRNNT01_MAGIC.len() + 24..];
    let key = derive_optical_note_key(primary_root);
    let cipher = XChaCha20Poly1305::new((&*key).into());
    let plaintext = Zeroizing::new(
        cipher
            .decrypt(
                XNonce::from_slice(nonce),
                Payload {
                    msg: ct,
                    aad: VHRNNT01_AAD,
                },
            )
            .map_err(|_| {
                "Encrypted optical note did not match this vault's root key. Link both devices onto the same vault first."
                    .to_string()
            })?,
    );
    serde_json::from_slice(&plaintext)
        .map_err(|_| "Corrupt note JSON inside VHRNNT01 optical envelope.".to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct EncryptedArchiveEnvelope {
    version: u32,
    salt_b64: String,
    iterations: u32,
    nonce_b64: String,
    ciphertext_b64: String,
}

/// Complete animated optical QR stream ready for looping playback in the desktop UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AirGapQrStream {
    pub part_count: usize,
    pub total_bytes: usize,
    pub entry_count: usize,
    pub digest_hex: String,
    pub frames: Vec<String>,
    pub svg_frames: Vec<String>,
}

/// Seals a `TransferredVaultBundle` into the cross-platform `.vahren-backup` (`VHRNBK01`) binary
/// format understood by iOS `EncryptedBackupArchive.open`.
pub fn seal_vhrnbk01_archive(
    bundle: &TransferredVaultBundle,
    passphrase: &str,
    iterations: u32,
) -> Result<Vec<u8>, String> {
    if passphrase.trim().len() < 8 {
        return Err("Choose a backup passphrase of at least 8 characters.".into());
    }
    if !(1_000..=2_000_000).contains(&iterations) {
        return Err("Backup KDF iterations out of safe bounds.".into());
    }

    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 24];
    OsRng.fill_bytes(&mut salt);
    OsRng.fill_bytes(&mut nonce);

    let key = pbkdf2_hmac_sha256_32(passphrase.as_bytes(), &salt, iterations);
    let plaintext = Zeroizing::new(
        serde_json::to_vec(bundle)
            .map_err(|e| format!("Failed encoding transfer bundle JSON: {e}"))?,
    );

    let cipher = XChaCha20Poly1305::new((&*key).into());
    let ciphertext = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: &plaintext,
                aad: VHRNBK01_AAD,
            },
        )
        .map_err(|_| "Failed encrypting VHRNBK01 backup archive".to_string())?;

    let env = EncryptedArchiveEnvelope {
        version: 1,
        salt_b64: base64_encode_std(&salt),
        iterations,
        nonce_b64: base64_encode_std(&nonce),
        ciphertext_b64: base64_encode_std(&ciphertext),
    };
    let env_json = serde_json::to_vec(&env)
        .map_err(|e| format!("Failed serializing VHRNBK01 envelope: {e}"))?;

    let mut out = Vec::with_capacity(VHRNBK01_MAGIC.len() + env_json.len());
    out.extend_from_slice(VHRNBK01_MAGIC);
    out.extend_from_slice(&env_json);
    Ok(out)
}

/// Opens and authenticates a cross-platform `.vahren-backup` (`VHRNBK01`) binary archive produced
/// by either macOS or iOS.
pub fn open_vhrnbk01_archive(
    data: &[u8],
    passphrase: &str,
) -> Result<TransferredVaultBundle, String> {
    if data.len() <= VHRNBK01_MAGIC.len() || &data[..VHRNBK01_MAGIC.len()] != VHRNBK01_MAGIC {
        return Err("Not a valid Vahren encrypted backup archive (VHRNBK01).".into());
    }
    let env: EncryptedArchiveEnvelope = serde_json::from_slice(&data[VHRNBK01_MAGIC.len()..])
        .map_err(|_| "Corrupt VHRNBK01 archive header.".to_string())?;
    if env.version != 1 || !(1_000..=2_000_000).contains(&env.iterations) {
        return Err("Unsupported VHRNBK01 archive version or iteration count.".into());
    }
    let salt = base64_decode_std(&env.salt_b64)
        .filter(|b| b.len() == 16)
        .ok_or_else(|| "Corrupt salt in VHRNBK01 archive.".to_string())?;
    let nonce = base64_decode_std(&env.nonce_b64)
        .filter(|b| b.len() == 24)
        .ok_or_else(|| "Corrupt nonce in VHRNBK01 archive.".to_string())?;
    let ciphertext = base64_decode_std(&env.ciphertext_b64)
        .ok_or_else(|| "Corrupt ciphertext in VHRNBK01 archive.".to_string())?;

    let key = pbkdf2_hmac_sha256_32(passphrase.as_bytes(), &salt, env.iterations);
    let cipher = XChaCha20Poly1305::new((&*key).into());
    let plaintext = Zeroizing::new(
        cipher
            .decrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: &ciphertext,
                    aad: VHRNBK01_AAD,
                },
            )
            .map_err(|_| "Wrong passphrase or corrupted encrypted backup archive.".to_string())?,
    );
    let bundle: TransferredVaultBundle = serde_json::from_slice(&plaintext)
        .map_err(|_| "Corrupt vault bundle inside VHRNBK01 archive.".to_string())?;
    let root = base64_decode_std(&bundle.primary_root_b64)
        .filter(|b| b.len() == 32)
        .ok_or_else(|| "Invalid primary root key in backup bundle.".to_string())?;
    drop(root);
    Ok(bundle)
}

/// Rateless fountain-coded animated QR encoder (`VUR1`).
pub struct AnimatedUrEncoder {
    part_count: usize,
    total_length: usize,
    block_length: usize,
    digest_hex: String,
    blocks: Vec<Vec<u8>>,
    next_seq: usize,
}

impl AnimatedUrEncoder {
    pub fn new(payload: &[u8], max_chunk_bytes: usize) -> Result<Self, String> {
        if payload.is_empty() {
            return Err("Cannot encode an empty payload into animated QR frames.".into());
        }
        if payload.len() > MAX_OPTICAL_PAYLOAD_BYTES {
            return Err("Payload exceeds the 2 MiB optical air-gap QR limit.".into());
        }

        let chunk_cap = max_chunk_bytes.clamp(32, 400);
        let k = payload.len().div_ceil(chunk_cap);
        let block_len = payload.len().div_ceil(k);

        let mut blocks = Vec::with_capacity(k);
        for i in 0..k {
            let start = i * block_len;
            let end = payload.len().min(start + block_len);
            let mut chunk = Vec::with_capacity(block_len);
            if start < end {
                chunk.extend_from_slice(&payload[start..end]);
            }
            if chunk.len() < block_len {
                chunk.resize(block_len, 0u8);
            }
            blocks.push(chunk);
        }

        let hash = blake3::hash(payload);
        let d = hash.as_bytes();
        let digest_hex = format!("{:02X}{:02X}{:02X}{:02X}", d[0], d[1], d[2], d[3]);

        Ok(Self {
            part_count: k,
            total_length: payload.len(),
            block_length: block_len,
            digest_hex,
            blocks,
            next_seq: 1,
        })
    }

    pub fn part_count(&self) -> usize {
        self.part_count
    }

    pub fn total_length(&self) -> usize {
        self.total_length
    }

    pub fn digest_hex(&self) -> &str {
        &self.digest_hex
    }

    pub fn next_frame(&mut self) -> String {
        let seq = self.next_seq;
        self.next_seq += 1;
        self.frame_for_seq(seq)
    }

    pub fn frame_for_seq(&self, seq: usize) -> String {
        assert!(seq >= 1, "VUR1 sequence numbers start at 1");
        let indices = vur1_indices(seq, self.part_count, &self.digest_hex);
        let mut mixed = vec![0u8; self.block_length];
        for idx in indices {
            xor_in_place(&mut mixed, &self.blocks[idx]);
        }
        let encoded = base32_encode(&mixed);
        format!(
            "VUR1/{}/{}/{}/{}/{}",
            seq, self.part_count, self.total_length, self.digest_hex, encoded
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnimatedUrProgress {
    pub resolved_parts: usize,
    pub total_parts: usize,
    pub received_frames: usize,
    pub is_complete: bool,
}

/// Rateless belief-propagation peeling decoder for `VUR1` optical frames.
#[derive(Default)]
pub struct AnimatedUrDecoder {
    part_count: usize,
    total_length: usize,
    block_length: usize,
    digest_hex: Option<String>,
    received_frames: usize,
    reconstructed_payload: Option<Vec<u8>>,
    known_blocks: BTreeMap<usize, Vec<u8>>,
    mixed_equations: Vec<(BTreeSet<usize>, Vec<u8>)>,
}

impl AnimatedUrDecoder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn progress(&self) -> AnimatedUrProgress {
        AnimatedUrProgress {
            resolved_parts: self.known_blocks.len(),
            total_parts: self.part_count,
            received_frames: self.received_frames,
            is_complete: self.reconstructed_payload.is_some(),
        }
    }

    pub fn reconstructed_payload(&self) -> Option<&[u8]> {
        self.reconstructed_payload.as_deref()
    }

    pub fn reset(&mut self) {
        self.part_count = 0;
        self.total_length = 0;
        self.block_length = 0;
        self.digest_hex = None;
        self.received_frames = 0;
        self.reconstructed_payload = None;
        self.known_blocks.clear();
        self.mixed_equations.clear();
    }

    pub fn receive_frame(&mut self, raw_frame: &str) -> Result<AnimatedUrProgress, String> {
        let trimmed = raw_frame.trim().to_ascii_uppercase();
        let parts: Vec<&str> = trimmed.split('/').collect();
        if parts.len() != 6 || parts[0] != "VUR1" {
            return Err("Invalid VUR1 optical QR frame header.".into());
        }
        let seq: usize = parts[1]
            .parse()
            .map_err(|_| "Invalid VUR1 frame sequence number.".to_string())?;
        let k: usize = parts[2]
            .parse()
            .map_err(|_| "Invalid VUR1 block count.".to_string())?;
        let total_len: usize = parts[3]
            .parse()
            .map_err(|_| "Invalid VUR1 payload length.".to_string())?;
        if seq == 0 || k == 0 || k > 20_000 || total_len == 0 || total_len > MAX_OPTICAL_PAYLOAD_BYTES
        {
            return Err("VUR1 frame parameters out of bounds.".into());
        }
        let d_hex = parts[4];
        if d_hex.len() != 8 || !d_hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("Invalid VUR1 BLAKE3 digest tag.".into());
        }
        let chunk_data = base32_decode(parts[5])
            .ok_or_else(|| "Invalid Base32 payload in VUR1 frame.".to_string())?;
        let expected_block_len = total_len.div_ceil(k);
        if chunk_data.len() != expected_block_len {
            return Err("VUR1 block size mismatch.".into());
        }

        if let Some(ref existing) = self.digest_hex
            && (existing != d_hex || self.part_count != k || self.total_length != total_len)
        {
            self.reset();
        }
        if self.digest_hex.is_none() {
            self.part_count = k;
            self.total_length = total_len;
            self.block_length = expected_block_len;
            self.digest_hex = Some(d_hex.to_string());
        }

        if self.reconstructed_payload.is_some() {
            return Ok(self.progress());
        }

        self.received_frames += 1;
        let mut indices: BTreeSet<usize> = vur1_indices(seq, k, d_hex).into_iter().collect();
        let mut data = chunk_data;

        let initial_indices: Vec<usize> = indices.iter().copied().collect();
        for idx in initial_indices {
            if let Some(resolved) = self.known_blocks.get(&idx) {
                xor_in_place(&mut data, resolved);
                indices.remove(&idx);
            }
        }

        if indices.len() == 1 {
            if let Some(&single_idx) = indices.iter().next() {
                self.resolve_block(single_idx, data);
            }
        } else if indices.len() > 1 && !self.mixed_equations.iter().any(|(s, _)| s == &indices) {
            self.mixed_equations.push((indices, data));
        }

        if self.known_blocks.len() == self.part_count {
            let mut full = Vec::with_capacity(self.part_count * self.block_length);
            for i in 0..self.part_count {
                let Some(block) = self.known_blocks.get(&i) else {
                    return Ok(self.progress());
                };
                full.extend_from_slice(block);
            }
            full.truncate(self.total_length);
            let h = blake3::hash(&full);
            let hb = h.as_bytes();
            let actual_hex = format!("{:02X}{:02X}{:02X}{:02X}", hb[0], hb[1], hb[2], hb[3]);
            if actual_hex != d_hex {
                self.reset();
                return Err("Reconstructed air-gap payload failed BLAKE3 checksum.".into());
            }
            self.reconstructed_payload = Some(full);
        }

        Ok(self.progress())
    }

    fn resolve_block(&mut self, index: usize, data: Vec<u8>) {
        let mut queue = VecDeque::new();
        queue.push_back((index, data));
        while let Some((idx, block_data)) = queue.pop_front() {
            if self.known_blocks.contains_key(&idx) {
                continue;
            }
            self.known_blocks.insert(idx, block_data);
            let resolved_ref = self.known_blocks.get(&idx).expect("just inserted").clone();

            let prev = std::mem::take(&mut self.mixed_equations);
            let mut remaining = Vec::with_capacity(prev.len());
            for (mut eq_set, mut eq_data) in prev {
                if eq_set.remove(&idx) {
                    xor_in_place(&mut eq_data, &resolved_ref);
                }
                if eq_set.len() == 1 {
                    if let Some(&newly_solved) = eq_set.iter().next() {
                        queue.push_back((newly_solved, eq_data));
                    }
                } else if eq_set.len() > 1 {
                    remaining.push((eq_set, eq_data));
                }
            }
            self.mixed_equations = remaining;
        }
    }
}

/// Builds a complete looping `VUR1` optical QR stream (systematic frames `1..=K` plus fountain
/// redundancy frames) from a `TransferredVaultBundle`, encrypted into `VHRNBK01`.
pub fn build_airgap_qr_stream(
    bundle: &TransferredVaultBundle,
    passphrase: &str,
    extra_fountain_frames: usize,
) -> Result<AirGapQrStream, String> {
    let entry_count = bundle.entries.len();
    let archive = seal_vhrnbk01_archive(bundle, passphrase, DEFAULT_PBKDF2_ITERATIONS)?;
    let mut encoder = AnimatedUrEncoder::new(&archive, 160)?;
    let k = encoder.part_count();
    let fountain_extra = if k <= 1 {
        0
    } else {
        extra_fountain_frames.clamp(6, 48)
    };
    let total_frames = k + fountain_extra;
    let mut frames = Vec::with_capacity(total_frames);
    let mut svg_frames = Vec::with_capacity(total_frames);
    for _ in 0..total_frames {
        let frame = encoder.next_frame();
        let svg = render_optical_qr_svg(&frame)?;
        frames.push(frame);
        svg_frames.push(svg);
    }
    Ok(AirGapQrStream {
        part_count: k,
        total_bytes: encoder.total_length(),
        entry_count,
        digest_hex: encoder.digest_hex().to_string(),
        frames,
        svg_frames,
    })
}

/// Decodes a sequence of scanned `VUR1` optical QR frames and decrypts the inner `VHRNBK01` archive.
pub fn decode_airgap_qr_frames(
    frames: &[String],
    passphrase: &str,
) -> Result<TransferredVaultBundle, String> {
    let mut decoder = AnimatedUrDecoder::new();
    for frame in frames {
        let prog = decoder.receive_frame(frame)?;
        if prog.is_complete {
            break;
        }
    }
    let payload = decoder
        .reconstructed_payload()
        .ok_or_else(|| {
            let p = decoder.progress();
            format!(
                "Incomplete optical QR capture ({}/{} blocks resolved). Keep scanning.",
                p.resolved_parts, p.total_parts
            )
        })?;
    open_vhrnbk01_archive(payload, passphrase)
}

/// Builds a looping `VUR1` optical QR stream for 1 single encrypted note (`VHRNNT01`), keyed
/// directly under `primary_root` so zero password typing is required between linked devices.
pub fn build_single_note_airgap_qr_stream(
    entry: &TransferredEntry,
    primary_root: &[u8; 32],
    extra_fountain_frames: usize,
) -> Result<AirGapQrStream, String> {
    let envelope = seal_vhrnnt01_note(entry, primary_root)?;
    let mut encoder = AnimatedUrEncoder::new(&envelope, 150)?;
    let k = encoder.part_count();
    let fountain_extra = if k <= 1 {
        0
    } else {
        extra_fountain_frames.clamp(4, 32)
    };
    let total_frames = k + fountain_extra;
    let mut frames = Vec::with_capacity(total_frames);
    let mut svg_frames = Vec::with_capacity(total_frames);
    for _ in 0..total_frames {
        let frame = encoder.next_frame();
        let svg = render_optical_qr_svg(&frame)?;
        frames.push(frame);
        svg_frames.push(svg);
    }
    Ok(AirGapQrStream {
        part_count: k,
        total_bytes: encoder.total_length(),
        entry_count: 1,
        digest_hex: encoder.digest_hex().to_string(),
        frames,
        svg_frames,
    })
}

/// Convenience wrapper decoding a standard Base64-encoded grayscale luma buffer (`width * height` bytes).
pub fn extract_qr_strings_from_luma_b64(width: usize, height: usize, luma_b64: &str) -> Vec<String> {
    let Some(luma) = base64_decode_std(luma_b64) else {
        return Vec::new();
    };
    extract_qr_strings_from_luma(width, height, &luma)
}

/// Decodes all QR code strings visible in a grayscale webcam frame (`luma.len() == width * height`)
/// using pure-Rust `rqrr` (zero C dependencies, zero unsafe code, zero network).
pub fn extract_qr_strings_from_luma(width: usize, height: usize, luma: &[u8]) -> Vec<String> {
    if width == 0 || height == 0 || width > 4096 || height > 4096 || luma.len() < width * height {
        return Vec::new();
    }
    let mut img = rqrr::PreparedImage::prepare_from_greyscale(width, height, |x, y| {
        luma[y * width + x]
    });
    let grids = img.detect_grids();
    let mut out = Vec::with_capacity(grids.len());
    for grid in grids {
        if let Ok((_meta, content)) = grid.decode()
            && !content.is_empty()
        {
            out.push(content);
        }
    }
    out
}

/// Renders a high-contrast optical QR SVG (`EcLevel::L` for larger camera-friendly modules).
pub fn render_optical_qr_svg(data: &str) -> Result<String, String> {
    let code = QrCode::with_error_correction_level(data.as_bytes(), EcLevel::L)
        .map_err(|e| format!("Optical QR encoding failed: {e}"))?;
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
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {total} {total}\" shape-rendering=\"crispEdges\" role=\"img\" aria-label=\"Vahren optical air-gap QR frame\"><rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/><path d=\"{path}\" fill=\"#0a0b0d\"/></svg>"
    ))
}

/// Exact index-mixing schedule shared with Swift `AnimatedURProtocol.indices(forSeq:partCount:digestHex:)`.
pub fn vur1_indices(seq: usize, k: usize, digest_hex: &str) -> Vec<usize> {
    if seq <= k {
        return vec![seq - 1];
    }
    if k == 1 {
        return vec![0];
    }
    if k == 2 {
        return vec![0, 1];
    }

    let seed_input = format!(
        "VAHREN-VUR1-MIX|{}|{}|{}",
        digest_hex.to_ascii_uppercase(),
        seq,
        k
    );
    let hash = blake3::hash(seed_input.as_bytes());
    let seed = hash.as_bytes();
    let max_extra = 3usize.min(k - 1);
    let degree = 2 + (seed[0] as usize) % max_extra;

    let mut chosen = BTreeSet::new();
    let mut cursor = 1usize;
    while chosen.len() < degree {
        let hi = seed[cursor % seed.len()] as u16;
        let lo = seed[(cursor + 1) % seed.len()] as u16;
        cursor += 2;
        let mut candidate = (((hi << 8) | lo) as usize) % k;
        while chosen.contains(&candidate) {
            candidate = (candidate + 1) % k;
        }
        chosen.insert(candidate);
    }
    chosen.into_iter().collect()
}

fn xor_in_place(lhs: &mut [u8], rhs: &[u8]) {
    let n = lhs.len().min(rhs.len());
    for i in 0..n {
        lhs[i] ^= rhs[i];
    }
}

pub fn base32_encode(data: &[u8]) -> String {
    let mut out = Vec::with_capacity((data.len() * 8).div_ceil(5));
    let mut buffer: u32 = 0;
    let mut bits_left = 0u32;
    for &byte in data {
        buffer = (buffer << 8) | (byte as u32);
        bits_left += 8;
        while bits_left >= 5 {
            bits_left -= 5;
            let idx = ((buffer >> bits_left) & 0x1F) as usize;
            out.push(BASE32_ALPHABET[idx]);
        }
    }
    if bits_left > 0 {
        let idx = ((buffer << (5 - bits_left)) & 0x1F) as usize;
        out.push(BASE32_ALPHABET[idx]);
    }
    String::from_utf8(out).expect("ASCII Base32 output")
}

pub fn base32_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity((text.len() * 5) / 8);
    let mut buffer: u32 = 0;
    let mut bits_left = 0u32;
    for ch in text.bytes() {
        let val: u32 = match ch {
            b'A'..=b'Z' => (ch - b'A') as u32,
            b'2'..=b'7' => (ch - b'2' + 26) as u32,
            _ => return None,
        };
        buffer = (buffer << 5) | val;
        bits_left += 5;
        if bits_left >= 8 {
            bits_left -= 8;
            out.push(((buffer >> bits_left) & 0xFF) as u8);
        }
    }
    Some(out)
}

fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut k_block = [0u8; 64];
    if key.len() > 64 {
        let digest = Sha256::digest(key);
        k_block[..32].copy_from_slice(&digest);
    } else {
        k_block[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5Cu8; 64];
    for i in 0..64 {
        ipad[i] ^= k_block[i];
        opad[i] ^= k_block[i];
    }

    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(msg);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    let outer_hash = outer.finalize();

    let mut out = [0u8; 32];
    out.copy_from_slice(&outer_hash);
    out
}

/// Pure-Rust RFC 2898 PBKDF2-HMAC-SHA256 producing a 32-byte key (`dkLen = 32`, block `1`).
fn pbkdf2_hmac_sha256_32(password: &[u8], salt: &[u8], iterations: u32) -> Zeroizing<[u8; 32]> {
    let mut salt_block = Vec::with_capacity(salt.len() + 4);
    salt_block.extend_from_slice(salt);
    salt_block.extend_from_slice(&1u32.to_be_bytes());

    let mut u = hmac_sha256(password, &salt_block);
    let mut t = u;
    for _ in 1..iterations {
        u = hmac_sha256(password, &u);
        for i in 0..32 {
            t[i] ^= u[i];
        }
    }
    Zeroizing::new(t)
}

fn base64_encode_std(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn base64_decode_std(input: &str) -> Option<Vec<u8>> {
    let cleaned: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if !cleaned.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity((cleaned.len() / 4) * 3);
    for chunk in cleaned.as_chunks::<4>().0 {
        let mut vals = [0u32; 4];
        let mut pad = 0usize;
        for (i, &c) in chunk.iter().enumerate() {
            if c == b'=' {
                if i < 2 {
                    return None;
                }
                pad += 1;
                vals[i] = 0;
            } else {
                if pad > 0 {
                    return None;
                }
                vals[i] = match c {
                    b'A'..=b'Z' => (c - b'A') as u32,
                    b'a'..=b'z' => (c - b'a' + 26) as u32,
                    b'0'..=b'9' => (c - b'0' + 52) as u32,
                    b'+' => 62,
                    b'/' => 63,
                    _ => return None,
                };
            }
        }
        let n = (vals[0] << 18) | (vals[1] << 12) | (vals[2] << 6) | vals[3];
        out.push(((n >> 16) & 0xFF) as u8);
        if pad < 2 {
            out.push(((n >> 8) & 0xFF) as u8);
        }
        if pad == 0 {
            out.push((n & 0xFF) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transfer::TransferredEntry;

    #[test]
    fn pbkdf2_hmac_sha256_matches_standard_test_vector() {
        // Standard PBKDF2-HMAC-SHA256 vector: password="password", salt="salt", c=2, dkLen=32
        let dk = pbkdf2_hmac_sha256_32(b"password", b"salt", 2);
        assert_eq!(
            hex::encode(*dk),
            "ae4d0c95af6b46d32d0adff928f06dd02a303f8ef3c251dfd6e2d85a95474c43"
        );
    }

    #[test]
    fn vur1_fountain_recovers_vhrnbk01_archive_with_dropped_systematic_frames() {
        let root = [0xABu8; 32];
        let secondary = [0xCDu8; 32];
        let entries: Vec<TransferredEntry> = (0..6)
            .map(|i| TransferredEntry {
                id: format!("airgap-note-{i}"),
                title: format!("Zero-Radio Optical Note #{i}"),
                body: format!(
                    "Transferred strictly over camera frames with zero Wi-Fi, Bluetooth, or USB. Payload index {i} padding data."
                ),
                tags: vec!["airgap".into(), "optical".into()],
                created_at: 1_796_900_000 + i as u64,
                updated_at: 1_796_900_100 + i as u64,
            })
            .collect();
        let bundle = TransferredVaultBundle::from_raw(
            &root,
            Some(&secondary),
            Some("http://192.168.1.50:18770".into()),
            entries,
        );

        let archive = seal_vhrnbk01_archive(&bundle, "harbor-lantern-cedar", 1_000).unwrap();
        assert!(archive.starts_with(b"VHRNBK01"));

        let mut enc = AnimatedUrEncoder::new(&archive, 120).unwrap();
        let k = enc.part_count();
        assert!(k >= 6, "expected multi-frame archive, got K={k}");

        // Generate K systematic frames + 28 fountain frames, then drop systematic frames #2, #4, #6!
        let mut emitted = Vec::new();
        for seq in 1..=(k + 28) {
            let f = enc.next_frame();
            assert!(f.starts_with(&format!("VUR1/{seq}/{k}/")));
            if seq != 2 && seq != 4 && seq != 6 {
                emitted.push(f);
            }
        }

        let restored = decode_airgap_qr_frames(&emitted, "harbor-lantern-cedar").unwrap();
        assert_eq!(restored, bundle);

        // Wrong passphrase cleanly rejected
        assert!(decode_airgap_qr_frames(&emitted, "wrong-passphrase").is_err());
    }

    #[test]
    fn airgap_qr_stream_renders_valid_svgs() {
        let root = [0x11u8; 32];
        let bundle = TransferredVaultBundle::from_raw(&root, None, None, vec![]);
        let stream = build_airgap_qr_stream(&bundle, "copper-river-lantern", 8).unwrap();
        assert_eq!(stream.frames.len(), stream.svg_frames.len());
        assert!(stream.svg_frames.iter().all(|s| s.starts_with("<svg ")));
        let restored = decode_airgap_qr_frames(&stream.frames, "copper-river-lantern").unwrap();
        assert_eq!(restored, bundle);
    }

    #[test]
    fn vur1_live_bidirectional_rust_swift_interop() {
        // Deterministic wire-vector invariant verified identically in Swift SanctuaryStoreTests
        let det_payload: Vec<u8> = (0u32..500).map(|i| ((i * 37 + 13) & 0xFF) as u8).collect();
        let enc = AnimatedUrEncoder::new(&det_payload, 100).unwrap();
        assert_eq!(enc.part_count(), 5);
        assert_eq!(enc.digest_hex(), "A3996F5B");
        let f1 = enc.frame_for_seq(1);
        let f6 = enc.frame_for_seq(6);
        assert!(f1.starts_with("VUR1/1/5/500/A3996F5B/"));
        assert!(f6.starts_with("VUR1/6/5/500/A3996F5B/"));
        assert!(!vur1_indices(6, 5, "A3996F5B").is_empty());

        // Optional live Rust <-> Swift bidirectional VHRNBK01 + VUR1 drop-recovery exchange
        let Ok(interop_dir) = std::env::var("VAHREN_INTEROP_DIR") else {
            return;
        };
        let dir = std::path::PathBuf::from(interop_dir);
        let out_file = dir.join("rust_to_swift_vur1.txt");
        if !out_file.exists() {
            let root = [0x5Au8; 32];
            let bundle = TransferredVaultBundle::from_raw(
                &root,
                None,
                Some("http://192.168.1.77:18770".into()),
                vec![
                    TransferredEntry {
                        id: "rust-note-1".into(),
                        title: "Rust Optical Export".into(),
                        body: "Sealed in Rust VHRNBK01 and encoded into VUR1 fountain frames with dropped systematic frames!".into(),
                        tags: vec!["rust".into(), "airgap".into()],
                        created_at: 1_796_901_000,
                        updated_at: 1_796_901_000,
                    },
                    TransferredEntry {
                        id: "rust-note-2".into(),
                        title: "Second Air-Gap Note".into(),
                        body: "Extra payload bytes to guarantee multi-block Luby XOR fountain peeling across Swift and Rust.".into(),
                        tags: vec!["optical".into()],
                        created_at: 1_796_901_100,
                        updated_at: 1_796_901_100,
                    },
                ],
            );
            let archive = seal_vhrnbk01_archive(&bundle, "rust-swift-airgap-2026", 2_000).unwrap();
            let mut e = AnimatedUrEncoder::new(&archive, 100).unwrap();
            let k = e.part_count();
            let mut lines = Vec::new();
            for seq in 1..=(k + 25) {
                let frame = e.next_frame();
                // Deliberately drop systematic frames 1, 3, and 5!
                if seq != 1 && seq != 3 && seq != 5 {
                    lines.push(frame);
                }
            }
            std::fs::write(&out_file, lines.join("\n")).unwrap();

            // Also emit a vault-root-authenticated single-note VHRNNT01 optical QR stream (dropping frame #1)
            let single = TransferredEntry {
                id: "rust-cold-note-1".into(),
                title: "Rust Single-Note Optical".into(),
                body: "Sent from Mac to Cold iPhone via VHRNNT01 + VUR1 with zero password prompt and zero radios.".into(),
                tags: vec!["mac".into(), "coldphone".into()],
                created_at: 1_796_902_000,
                updated_at: 1_796_902_000,
            };
            let note_stream = build_single_note_airgap_qr_stream(&single, &root, 8).unwrap();
            let dropped_note: Vec<String> = note_stream
                .frames
                .into_iter()
                .enumerate()
                .filter(|(i, _)| *i != 0)
                .map(|(_, f)| f)
                .collect();
            std::fs::write(dir.join("rust_to_swift_note_vur1.txt"), dropped_note.join("\n"))
                .unwrap();
        }

        let in_file = dir.join("swift_to_rust_vur1.txt");
        if in_file.exists() {
            let raw = std::fs::read_to_string(&in_file).unwrap();
            let frames: Vec<String> = raw
                .lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect();
            let decoded = decode_airgap_qr_frames(&frames, "swift-rust-airgap-2026").unwrap();
            assert_eq!(decoded.entries.len(), 2);
            assert_eq!(decoded.entries[0].title, "Swift Optical Export");
            assert_eq!(
                decoded.relay_url.as_deref(),
                Some("http://192.168.1.88:18770")
            );
        }

        let in_note = dir.join("swift_to_rust_note_vur1.txt");
        if in_note.exists() {
            let root = [0x5Au8; 32];
            let raw = std::fs::read_to_string(&in_note).unwrap();
            let mut dec = AnimatedUrDecoder::new();
            for line in raw.lines().map(str::trim).filter(|l| !l.is_empty()) {
                let p = dec.receive_frame(line).unwrap();
                if p.is_complete {
                    break;
                }
            }
            let payload = dec.reconstructed_payload().expect("complete swift note");
            assert_eq!(detect_optical_payload_kind(payload), OpticalPayloadKind::SingleNote);
            let note = open_vhrnnt01_note(payload, &root).unwrap();
            assert_eq!(note.id, "swift-cold-note-1");
            assert_eq!(note.title, "Swift Cold Phone Edit");
        }
    }

    #[test]
    fn webcam_luma_rqrr_decodes_rendered_vur1_pixels_into_vhrnnt01_note() {
        let root = [0x33u8; 32];
        let entry = TransferredEntry {
            id: "webcam-note-99".into(),
            title: "Cold Phone Round-Trip".into(),
            body: "Rendered to real QR pixels, decoded by pure-Rust rqrr from grayscale luma, peeled by VUR1, and authenticated by VHRNNT01!".into(),
            tags: vec!["coldphone".into(), "airgap".into()],
            created_at: 1_796_905_000,
            updated_at: 1_796_905_100,
        };
        let stream = build_single_note_airgap_qr_stream(&entry, &root, 6).unwrap();
        assert!(stream.part_count >= 2);

        let mut decoder = AnimatedUrDecoder::new();
        for (idx, frame_str) in stream.frames.iter().enumerate() {
            // Skip frame #1 to prove fountain recovery works on real rasterized pixels too
            if idx == 0 {
                continue;
            }
            let code = QrCode::with_error_correction_level(frame_str.as_bytes(), EcLevel::L).unwrap();
            let w = code.width();
            let scale = 4usize;
            let quiet = 4usize;
            let img_dim = (w + quiet * 2) * scale;
            let mut luma = vec![255u8; img_dim * img_dim];
            for qy in 0..w {
                for qx in 0..w {
                    if code[(qx, qy)] == Color::Dark {
                        for dy in 0..scale {
                            for dx in 0..scale {
                                let px = (qx + quiet) * scale + dx;
                                let py = (qy + quiet) * scale + dy;
                                luma[py * img_dim + px] = 0u8;
                            }
                        }
                    }
                }
            }
            let found = extract_qr_strings_from_luma(img_dim, img_dim, &luma);
            assert_eq!(found.len(), 1, "rqrr must detect rendered VUR1 QR cleanly");
            assert_eq!(found[0], *frame_str);
            let prog = decoder.receive_frame(&found[0]).unwrap();
            if prog.is_complete {
                break;
            }
        }
        let payload = decoder.reconstructed_payload().expect("must reconstruct payload");
        assert_eq!(detect_optical_payload_kind(payload), OpticalPayloadKind::SingleNote);
        let decoded = open_vhrnnt01_note(payload, &root).unwrap();
        assert_eq!(decoded, entry);

        // Wrong vault root MUST be rejected
        let wrong_root = [0x99u8; 32];
        assert!(open_vhrnnt01_note(payload, &wrong_root).is_err());
    }
}
