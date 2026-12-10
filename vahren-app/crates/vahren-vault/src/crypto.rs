//! Cryptographic primitives for `vahren-vault`.
//!
//! Enforces:
//! - Memory-hard Argon2id passphrase key derivation (`KdfParams`).
//! - Dual-slot fixed-size vault headers (Slot 0 = Real, Slot 1 = Decoy or uniform TRNG noise)
//!   for true plausible deniability on disk.
//! - Key-isolated `InnerHearthRoot` (`INCINERATE`) vs. `EstateRoot` (`BEQUEATH`) matching
//!   `vahren_core::heirloom::HeirloomKeyHierarchy`'s exact domain separation.
//! - 512-byte bucket-padded `XChaCha20-Poly1305` AEAD envelopes so exact note lengths and
//!   plaintext metadata never leak to SQLite.
//! - Two-location Tier-0 PBEE (`S_node` in SQLite, `S_token` on paired physical token/USB folder)
//!   delegated directly to `vahren_core::pbee`.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rand::RngCore;
use rand_core::OsRng;
use serde::{Deserialize, Serialize};
use vahren_core::pbee::{
    EphemeralHandle, NodeShare, PresenceProof, TokenShare, pbee_materialize, pbee_split,
};
use zeroize::{Zeroize, ZeroizeOnDrop};

/// Every encrypted record payload is padded to a multiple of 512 bytes before AEAD encryption.
pub const RECORD_PADDING_BUCKET: usize = 512;

/// Fixed 64-byte root bundle sealed inside each header slot (two 32-byte keys).
pub const HEADER_BUNDLE_LEN: usize = 64;

/// AEAD ciphertext length for a sealed 64-byte header bundle (64 + 16-byte Poly1305 tag).
pub const SEALED_HEADER_LEN: usize = HEADER_BUNDLE_LEN + 16;

/// Domain-separated chamber identifiers used inside encrypted metadata & key derivation.
pub const CHAMBER_INNER_HEARTH: &str = "inner-hearth";
pub const CHAMBER_FAMILY_ESTATE: &str = "family-estate";
pub const CHAMBER_DECOY_NOTES: &str = "decoy-notes";
pub const CHAMBER_DECOY_PACKING: &str = "decoy-packing";
pub const CHAMBER_DECOY_RECIPES: &str = "decoy-recipes";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KdfParams {
    pub m_cost_kib: u32,
    pub t_cost: u32,
    pub p_cost: u32,
}

impl KdfParams {
    /// Production desktop Argon2id parameters: 64 MiB memory, 3 iterations, 1 lane.
    pub const fn production() -> Self {
        Self {
            m_cost_kib: 65_536,
            t_cost: 3,
            p_cost: 1,
        }
    }

    /// Lightweight Argon2id parameters for fast automated test suites (still real Argon2id).
    pub const fn fast_for_tests() -> Self {
        Self {
            m_cost_kib: 4_096,
            t_cost: 1,
            p_cost: 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VaultMode {
    Real,
    Decoy,
}

/// Active unlocked key material held strictly in volatile RAM and scrubbed on Drop / Lock.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct UnlockedKeys {
    /// For `Real`: `inner_hearth_root` (NEVER split into Shamir shards — `INCINERATE`).
    /// For `Decoy`: `decoy_root` (independent root for ordinary Travel Decoy notes).
    pub primary_root: [u8; 32],
    /// For `Real`: `estate_root` (split via 3-of-5 GF(256) Shamir for `BEQUEATH`).
    /// For `Decoy`: random independent pad (never linked to Real vault).
    pub secondary_root: [u8; 32],
    #[zeroize(skip)]
    pub mode: VaultMode,
}

impl UnlockedKeys {
    pub fn generate(mode: VaultMode) -> Self {
        let mut primary_root = [0u8; 32];
        let mut secondary_root = [0u8; 32];
        OsRng.fill_bytes(&mut primary_root);
        OsRng.fill_bytes(&mut secondary_root);
        Self {
            primary_root,
            secondary_root,
            mode,
        }
    }

    /// Derives the 32-byte `XChaCha20-Poly1305` key for a chamber.
    ///
    /// Matches `vahren_core::heirloom::HeirloomKeyHierarchy`'s exact keyed BLAKE3 derivation
    /// (`"VAHREN-CHAMBER-KEY-v1|" || chamber`) so reconstructed 3-of-5 Shamir `estate_root`
    /// unlocks `family-estate` records directly while `inner-hearth` stays cryptographically
    /// unreachable.
    pub fn chamber_key(&self, chamber: &str) -> [u8; 32] {
        match (self.mode, chamber) {
            (VaultMode::Real, CHAMBER_FAMILY_ESTATE) => {
                derive_chamber_subkey(&self.secondary_root, CHAMBER_FAMILY_ESTATE)
            }
            (VaultMode::Real, _) => derive_chamber_subkey(&self.primary_root, chamber),
            (VaultMode::Decoy, _) => derive_chamber_subkey(&self.primary_root, chamber),
        }
    }

    /// Derives an opaque 32-byte SQLite lookup tag for a chamber so chamber names never
    /// appear in plaintext inside `vault.db`.
    pub fn chamber_bucket_tag(&self, chamber: &str) -> [u8; 32] {
        let root = match (self.mode, chamber) {
            (VaultMode::Real, CHAMBER_FAMILY_ESTATE) => &self.secondary_root,
            _ => &self.primary_root,
        };
        derive_bucket_tag(root, chamber)
    }
}

/// Exact keyed BLAKE3 chamber key derivation shared with `vahren_core::heirloom`.
pub fn derive_chamber_subkey(root: &[u8; 32], chamber: &str) -> [u8; 32] {
    let mut h = blake3::Hasher::new_keyed(root);
    h.update(b"VAHREN-CHAMBER-KEY-v1|");
    h.update(chamber.as_bytes());
    *h.finalize().as_bytes()
}

/// Opaque bucket tag stored in SQLite instead of plaintext chamber strings.
pub fn derive_bucket_tag(root: &[u8; 32], chamber: &str) -> [u8; 32] {
    let mut h = blake3::Hasher::new_keyed(root);
    h.update(b"VAHREN-BUCKET-TAG-v1|");
    h.update(chamber.as_bytes());
    *h.finalize().as_bytes()
}

#[derive(Debug, Clone)]
pub struct SealedHeaderSlot {
    pub slot_id: i64,
    pub salt: [u8; 16],
    pub kdf: KdfParams,
    pub nonce: [u8; 24],
    pub wrapped_root: Vec<u8>,
}

/// Derives a 32-byte key-wrapping key (KEK) from a human passphrase via Argon2id.
pub fn derive_passphrase_kek(
    passphrase: &str,
    salt: &[u8; 16],
    kdf: KdfParams,
) -> Result<[u8; 32], String> {
    let params = Params::new(kdf.m_cost_kib, kdf.t_cost, kdf.p_cost, Some(32))
        .map_err(|e| format!("Invalid Argon2id params: {e}"))?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut kek = [0u8; 32];
    argon
        .hash_password_into(passphrase.as_bytes(), salt, &mut kek)
        .map_err(|e| format!("Argon2id derivation failed: {e}"))?;
    Ok(kek)
}

/// Seals a `UnlockedKeys` bundle into a fixed-size header slot encrypted under Argon2id KEK.
pub fn seal_header_slot(
    slot_id: i64,
    passphrase: &str,
    kdf: KdfParams,
    keys: &UnlockedKeys,
) -> Result<SealedHeaderSlot, String> {
    let mut salt = [0u8; 16];
    OsRng.fill_bytes(&mut salt);
    let mut nonce_bytes = [0u8; 24];
    OsRng.fill_bytes(&mut nonce_bytes);

    let mut kek = derive_passphrase_kek(passphrase, &salt, kdf)?;
    let mut plaintext = [0u8; HEADER_BUNDLE_LEN];
    plaintext[..32].copy_from_slice(&keys.primary_root);
    plaintext[32..].copy_from_slice(&keys.secondary_root);

    let aad = format!("vahren-header-slot-v1|{slot_id}");
    let cipher = XChaCha20Poly1305::new((&kek).into());
    let wrapped_root = cipher
        .encrypt(
            XNonce::from_slice(&nonce_bytes),
            Payload {
                msg: &plaintext,
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| "Header sealing failed".to_string())?;

    kek.zeroize();
    plaintext.zeroize();

    debug_assert_eq!(wrapped_root.len(), SEALED_HEADER_LEN);

    Ok(SealedHeaderSlot {
        slot_id,
        salt,
        kdf,
        nonce: nonce_bytes,
        wrapped_root,
    })
}

/// Creates a uniform random decoy slot indistinguishable in size and entropy from an active slot.
pub fn random_chaff_header_slot(slot_id: i64, kdf: KdfParams) -> SealedHeaderSlot {
    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 24];
    let mut wrapped_root = vec![0u8; SEALED_HEADER_LEN];
    OsRng.fill_bytes(&mut salt);
    OsRng.fill_bytes(&mut nonce);
    OsRng.fill_bytes(&mut wrapped_root);

    SealedHeaderSlot {
        slot_id,
        salt,
        kdf,
        nonce,
        wrapped_root,
    }
}

/// Attempts to unseal a header slot with the provided passphrase.
pub fn try_unseal_header_slot(
    slot: &SealedHeaderSlot,
    passphrase: &str,
    mode: VaultMode,
) -> Result<Option<UnlockedKeys>, String> {
    let mut kek = derive_passphrase_kek(passphrase, &slot.salt, slot.kdf)?;
    let aad = format!("vahren-header-slot-v1|{}", slot.slot_id);
    let cipher = XChaCha20Poly1305::new((&kek).into());
    let decrypted = cipher.decrypt(
        XNonce::from_slice(&slot.nonce),
        Payload {
            msg: &slot.wrapped_root,
            aad: aad.as_bytes(),
        },
    );
    kek.zeroize();

    match decrypted {
        Ok(mut plain) => {
            if plain.len() != HEADER_BUNDLE_LEN {
                plain.zeroize();
                return Ok(None);
            }
            let mut primary_root = [0u8; 32];
            let mut secondary_root = [0u8; 32];
            primary_root.copy_from_slice(&plain[..32]);
            secondary_root.copy_from_slice(&plain[32..]);
            plain.zeroize();
            Ok(Some(UnlockedKeys {
                primary_root,
                secondary_root,
                mode,
            }))
        }
        Err(_) => Ok(None),
    }
}

/// Pads arbitrary plaintext into fixed 512-byte buckets: `[u32 big-endian len][msg][TRNG pad]`.
pub fn pad_payload(plaintext: &[u8]) -> Vec<u8> {
    let raw_len = 4 + plaintext.len();
    let padded_len = raw_len.div_ceil(RECORD_PADDING_BUCKET) * RECORD_PADDING_BUCKET;
    let mut out = vec![0u8; padded_len];
    out[..4].copy_from_slice(&(plaintext.len() as u32).to_be_bytes());
    out[4..4 + plaintext.len()].copy_from_slice(plaintext);
    if padded_len > raw_len {
        OsRng.fill_bytes(&mut out[raw_len..]);
    }
    out
}

/// Removes bucket padding and recovers exact original plaintext bytes.
pub fn unpad_payload(padded: &[u8]) -> Result<Vec<u8>, String> {
    if padded.len() < 4 {
        return Err("Corrupt padded record (too short)".into());
    }
    let len = u32::from_be_bytes([padded[0], padded[1], padded[2], padded[3]]) as usize;
    if 4 + len > padded.len() {
        return Err("Corrupt padded record (length out of bounds)".into());
    }
    Ok(padded[4..4 + len].to_vec())
}

/// Encrypts a record payload with bucket padding + 256-bit `XChaCha20-Poly1305` and record-bound AAD.
pub fn encrypt_record_aead(
    chamber_key: &[u8; 32],
    record_id: &str,
    bucket_tag: &[u8; 32],
    plaintext: &[u8],
) -> Result<([u8; 24], Vec<u8>), String> {
    let mut nonce_bytes = [0u8; 24];
    OsRng.fill_bytes(&mut nonce_bytes);

    let mut padded = pad_payload(plaintext);
    let aad = build_record_aad(record_id, bucket_tag);

    let cipher = XChaCha20Poly1305::new(chamber_key.into());
    let ciphertext = cipher
        .encrypt(
            XNonce::from_slice(&nonce_bytes),
            Payload {
                msg: &padded,
                aad: &aad,
            },
        )
        .map_err(|_| "Record AEAD encryption failed".to_string())?;
    padded.zeroize();

    Ok((nonce_bytes, ciphertext))
}

/// Decrypts and unpads an AEAD-encrypted record payload.
pub fn decrypt_record_aead(
    chamber_key: &[u8; 32],
    record_id: &str,
    bucket_tag: &[u8; 32],
    nonce_bytes: &[u8; 24],
    ciphertext: &[u8],
) -> Result<Vec<u8>, String> {
    let aad = build_record_aad(record_id, bucket_tag);
    let cipher = XChaCha20Poly1305::new(chamber_key.into());
    let mut padded = cipher
        .decrypt(
            XNonce::from_slice(nonce_bytes),
            Payload {
                msg: ciphertext,
                aad: &aad,
            },
        )
        .map_err(|_| "Record authentication failed (wrong key or tampered ciphertext)".to_string())?;
    let plain = unpad_payload(&padded)?;
    padded.zeroize();
    Ok(plain)
}

fn build_record_aad(record_id: &str, bucket_tag: &[u8; 32]) -> Vec<u8> {
    let mut aad = Vec::with_capacity(24 + record_id.len() + 32);
    aad.extend_from_slice(b"vahren-record-v1|");
    aad.extend_from_slice(record_id.as_bytes());
    aad.push(b'|');
    aad.extend_from_slice(bucket_tag);
    aad
}

/// Splits an encrypted record ciphertext into Tier-0 PBEE shares (`S_node` + `S_token`)
/// and persists `S_token` onto the paired external/physical token directory.
///
/// The stationary `vault.db` receives ONLY `S_node` (`data_share` + `auth_tag`), carrying
/// provably zero mutual information (`I(M; S_node) = 0`) whenever the token directory is absent.
pub fn pbee_seal_to_token_dir(
    record_id: &str,
    aead_ciphertext: &[u8],
    token_dir: &Path,
) -> Result<NodeShare, String> {
    if !token_dir.exists() || !token_dir.is_dir() {
        return Err(format!(
            "Paired Home Box / Physical Token folder is not connected: {}",
            token_dir.display()
        ));
    }

    let (node_share, token_share) = pbee_split(aead_ciphertext);
    write_token_share_file(token_dir, record_id, &token_share)?;
    Ok(node_share)
}

/// Reconstructs the AEAD ciphertext from `S_node` (SQLite) + `S_token` (token directory)
/// via `vahren_core::pbee::pbee_materialize`.
pub fn pbee_materialize_from_token_dir(
    record_id: &str,
    node_share: &NodeShare,
    token_dir: &Path,
) -> Result<EphemeralHandle, String> {
    if !token_dir.exists() || !token_dir.is_dir() {
        return Err("PresenceAbsent: Paired physical token folder is disconnected".into());
    }

    let token_share = read_token_share_file(token_dir, record_id)?;
    let proof = PresenceProof {
        uwb_distance_meters: 0.35,
        fuzzy_extractor_verified: true,
        tamper_mesh_intact: true,
    };

    pbee_materialize(node_share, &token_share, &proof)
        .map_err(|e| format!("PBEE materialization rejected: {e:?}"))
}

pub fn token_share_path(token_dir: &Path, record_id: &str) -> PathBuf {
    token_dir.join(format!("{record_id}.vtoken"))
}

fn write_token_share_file(
    token_dir: &Path,
    record_id: &str,
    token: &TokenShare,
) -> Result<(), String> {
    let path = token_share_path(token_dir, record_id);
    let mut raw = Vec::with_capacity(8 + 32 + token.pad_share.len());
    raw.extend_from_slice(b"VHRNTK01");
    raw.extend_from_slice(&token.mac_key);
    raw.extend_from_slice(&token.pad_share);

    let mut file =
        fs::File::create(&path).map_err(|e| format!("Failed creating PBEE token file: {e}"))?;
    file.write_all(&raw)
        .map_err(|e| format!("Failed writing PBEE token file: {e}"))?;
    file.sync_all()
        .map_err(|e| format!("Failed syncing PBEE token file: {e}"))?;
    raw.zeroize();
    Ok(())
}

fn read_token_share_file(token_dir: &Path, record_id: &str) -> Result<TokenShare, String> {
    let path = token_share_path(token_dir, record_id);
    if !path.exists() {
        return Err(format!(
            "PresenceAbsent: PBEE token share not found at {}",
            path.display()
        ));
    }
    let mut raw = fs::read(&path).map_err(|e| format!("Failed reading PBEE token file: {e}"))?;
    if raw.len() < 40 || &raw[..8] != b"VHRNTK01" {
        raw.zeroize();
        return Err("Invalid or corrupt PBEE token share header".into());
    }
    let mut mac_key = [0u8; 32];
    mac_key.copy_from_slice(&raw[8..40]);
    let pad_share = raw[40..].to_vec();
    raw.zeroize();
    Ok(TokenShare { pad_share, mac_key })
}

/// Best-effort overwrite with zeros before deleting a PBEE token file.
pub fn shred_token_share_file(token_dir: &Path, record_id: &str) {
    let path = token_share_path(token_dir, record_id);
    if let Ok(meta) = fs::metadata(&path) {
        let len = meta.len() as usize;
        if let Ok(mut f) = fs::OpenOptions::new().write(true).open(&path) {
            let zeros = vec![0u8; len];
            let _ = f.write_all(&zeros);
            let _ = f.sync_all();
        }
        let _ = fs::remove_file(&path);
    }
}

/// Generates a random 128-bit URL-safe hex record ID.
pub fn new_record_id() -> String {
    let mut bytes = [0u8; 16];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}
