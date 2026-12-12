//! 2-of-2 XOR Presence Split (PBEE Reference) & Tier-1 Bulk AEAD Vault.
//!
//! Implements the `SovereignVaultBackend` trait specified in the architecture blueprint:
//! - Tier-0 records are split via a 2-of-2 XOR one-time pad (`S_node = M ^ S_token`) with a
//!   fresh-pad keyed `BLAKE3` MAC. Assuming an independent random pad, either share alone reveals
//!   zero mutual information (`I(M; S_node) = 0`, `I(M; S_token) = 0`).
//! - **Software Alpha Limitations:** This software reference uses `OsRng` (CSPRNG, computational),
//!   not hardware TRNG pads. In the desktop alpha, "presence" is a mounted USB/folder path rather
//!   than dedicated UWB/enclave hardware — live OS malware with read access to both mounted paths
//!   simultaneously can read both shares.
//! - Plaintext materializes inside `EphemeralHandle` (`ZeroizeOnDrop`) and is scrubbed from Rust
//!   RAM on drop.
//! - Tier-1 bulk archives are computationally encrypted with 256-bit `XChaCha20-Poly1305` whose
//!   per-object DEKs can be wrapped inside Tier-0.
//! - `certified_delete` performs **in-memory share zeroization + a signed logical deletion receipt**
//!   (it is NOT physical flash erasure on APFS/SSD; physical/copy-on-write media requires
//!   crypto-shredding via key destruction or future quantum certified deletion).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rand::RngCore;
use rand_core::OsRng;
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::root_trust::RootAuthority;

/// Maximum centimeter-level UWB co-presence radius (meters) required for Tier-0 materialization.
pub const MAX_UWB_PRESENCE_METERS: f32 = 2.0;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChamberId(pub String);

#[derive(Debug, Clone, PartialEq)]
pub enum VaultError {
    PresenceAbsent { distance_meters: f32 },
    FuzzyExtractorFailed,
    HardwareTamperTripped,
    ChamberNotFound,
    ChamberAlreadyDeleted,
    ShareLengthMismatch,
    AuthenticationFailed,
    CryptoFailure(String),
}

/// Live co-presence authorization bundle combining UWB time-of-flight ranging,
/// Fuzzy Extractor human authentication, and hardware tamper enclosure integrity.
#[derive(Debug, Clone)]
pub struct PresenceProof {
    pub uwb_distance_meters: f32,
    pub fuzzy_extractor_verified: bool,
    pub tamper_mesh_intact: bool,
}

impl PresenceProof {
    pub fn verify(&self) -> Result<(), VaultError> {
        if !self.tamper_mesh_intact {
            return Err(VaultError::HardwareTamperTripped);
        }
        if !self.fuzzy_extractor_verified {
            return Err(VaultError::FuzzyExtractorFailed);
        }
        if !self.uwb_distance_meters.is_finite()
            || !(0.0..=MAX_UWB_PRESENCE_METERS).contains(&self.uwb_distance_meters)
        {
            return Err(VaultError::PresenceAbsent {
                distance_meters: self.uwb_distance_meters,
            });
        }
        Ok(())
    }
}

/// Volatile materialized plaintext handle.
/// Automatically zeroizes every byte in RAM via compiler-barrier volatile writes on Drop.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct EphemeralHandle {
    plaintext: Vec<u8>,
}

impl EphemeralHandle {
    pub fn as_bytes(&self) -> &[u8] {
        &self.plaintext
    }

    pub fn len(&self) -> usize {
        self.plaintext.len()
    }

    pub fn is_empty(&self) -> bool {
        self.plaintext.is_empty()
    }
}

/// Stationary Home Node share (`S_node`) — statistically indistinguishable from uniform TRNG noise.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct NodeShare {
    pub data_share: Vec<u8>,
    /// Fresh one-time keyed BLAKE3 authentication tag over `data_share` using the token's fresh MAC key.
    pub auth_tag: [u8; 32],
}

/// Physically carried Personal Token share (`S_token`) — paired strictly via proximity (USB-C / UWB / NFC).
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct TokenShare {
    pub pad_share: Vec<u8>,
    pub mac_key: [u8; 32],
}

/// Pure Information-Theoretic Presence Split (`M = S_node XOR S_token`).
pub fn pbee_split(plaintext: &[u8]) -> (NodeShare, TokenShare) {
    let mut pad_share = vec![0u8; plaintext.len()];
    OsRng.fill_bytes(&mut pad_share);

    let mut mac_key = [0u8; 32];
    OsRng.fill_bytes(&mut mac_key);

    let data_share: Vec<u8> = plaintext
        .iter()
        .zip(pad_share.iter())
        .map(|(m, p)| m ^ p)
        .collect();

    let auth_tag = compute_fresh_pad_mac(&mac_key, &data_share);

    (
        NodeShare {
            data_share,
            auth_tag,
        },
        TokenShare { pad_share, mac_key },
    )
}

/// Reconstructs `M = S_node XOR S_token` into a volatile `ZeroizeOnDrop` handle
/// only after verifying live co-presence AND constant-time fresh-pad authenticity.
pub fn pbee_materialize(
    node: &NodeShare,
    token: &TokenShare,
    proof: &PresenceProof,
) -> Result<EphemeralHandle, VaultError> {
    proof.verify()?;

    if node.data_share.len() != token.pad_share.len() {
        return Err(VaultError::ShareLengthMismatch);
    }

    let expected_tag = compute_fresh_pad_mac(&token.mac_key, &node.data_share);
    if expected_tag.ct_eq(&node.auth_tag).unwrap_u8() != 1 {
        return Err(VaultError::AuthenticationFailed);
    }

    let plaintext: Vec<u8> = node
        .data_share
        .iter()
        .zip(token.pad_share.iter())
        .map(|(s, p)| s ^ p)
        .collect();

    Ok(EphemeralHandle { plaintext })
}

fn compute_fresh_pad_mac(mac_key: &[u8; 32], ciphertext_share: &[u8]) -> [u8; 32] {
    *blake3::keyed_hash(mac_key, ciphertext_share).as_bytes()
}

/// Signed logical deletion receipt emitted after in-memory zeroization of both shares
/// (logical receipt only — not physical SSD/APFS erasure).
#[derive(Debug, Clone)]
pub struct DeletionReceipt {
    pub chamber_id: ChamberId,
    pub shredded_bytes: usize,
    pub receipt_digest: [u8; 32],
    pub slh_dsa_signature: Vec<u8>,
}

/// Hardware-monotonic single-use authorization capability (forward-compatible with One-Shot Signatures).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OneShotCapability {
    pub scope: String,
    pub monotonic_counter: u64,
    pub nonce: [u8; 16],
}

/// Forward-compatible Layer 3 Vault Sovereignty Trait.
///
/// Phase 1–2 Backend: Classical ITPS + Fuzzy Extractor + UWB + SRAM PUF + FIPS-4 Zeroization.
/// Future Quantum Backend: Broadbent–Islam Certified Deletion + Shmueli–Zhandry One-Shot Sigs + QPV.
pub trait SovereignVaultBackend {
    fn seal_chamber(&mut self, chamber_id: ChamberId, plaintext: &[u8]) -> Result<(), VaultError>;
    fn materialize(
        &self,
        chamber_id: &ChamberId,
        proof: &PresenceProof,
    ) -> Result<EphemeralHandle, VaultError>;
    fn certified_delete(
        &mut self,
        chamber_id: &ChamberId,
        root_authority: &RootAuthority,
    ) -> Result<DeletionReceipt, VaultError>;
    fn issue_one_shot_capability(&self, scope: &str) -> OneShotCapability;
    fn consume_one_shot_capability(&mut self, cap: &OneShotCapability) -> bool;
}

/// Reference classical PBEE vault implementing `SovereignVaultBackend`.
pub struct ClassicalPbeeVault {
    node_shares: HashMap<ChamberId, NodeShare>,
    token_shares: HashMap<ChamberId, TokenShare>,
    monotonic_counter: AtomicU64,
    consumed_counters: HashMap<u64, bool>,
}

impl ClassicalPbeeVault {
    pub fn new() -> Self {
        Self {
            node_shares: HashMap::new(),
            token_shares: HashMap::new(),
            monotonic_counter: AtomicU64::new(1),
            consumed_counters: HashMap::new(),
        }
    }

    /// Exposes the raw stationary Home Node share (`S_node`) for adversarial inspection/backup.
    pub fn raw_node_share(&self, chamber_id: &ChamberId) -> Option<&NodeShare> {
        self.node_shares.get(chamber_id)
    }

    /// Exposes the raw carried Personal Token share (`S_token`).
    pub fn raw_token_share(&self, chamber_id: &ChamberId) -> Option<&TokenShare> {
        self.token_shares.get(chamber_id)
    }

    /// Simulates FIPS 140-3 Level 4 enclosure tamper: immediately scrubs and drops all node shares.
    pub fn trigger_tamper_zeroization(&mut self) {
        for (_, mut share) in self.node_shares.drain() {
            share.zeroize();
        }
    }
}

impl Default for ClassicalPbeeVault {
    fn default() -> Self {
        Self::new()
    }
}

impl SovereignVaultBackend for ClassicalPbeeVault {
    fn seal_chamber(&mut self, chamber_id: ChamberId, plaintext: &[u8]) -> Result<(), VaultError> {
        let (node, token) = pbee_split(plaintext);
        self.node_shares.insert(chamber_id.clone(), node);
        self.token_shares.insert(chamber_id, token);
        Ok(())
    }

    fn materialize(
        &self,
        chamber_id: &ChamberId,
        proof: &PresenceProof,
    ) -> Result<EphemeralHandle, VaultError> {
        let node = self
            .node_shares
            .get(chamber_id)
            .ok_or(VaultError::ChamberNotFound)?;
        let token = self
            .token_shares
            .get(chamber_id)
            .ok_or(VaultError::ChamberNotFound)?;
        pbee_materialize(node, token, proof)
    }

    fn certified_delete(
        &mut self,
        chamber_id: &ChamberId,
        root_authority: &RootAuthority,
    ) -> Result<DeletionReceipt, VaultError> {
        let mut node = self
            .node_shares
            .remove(chamber_id)
            .ok_or(VaultError::ChamberAlreadyDeleted)?;
        let mut token = self
            .token_shares
            .remove(chamber_id)
            .ok_or(VaultError::ChamberAlreadyDeleted)?;

        let shredded_bytes = node.data_share.len() + token.pad_share.len();
        node.zeroize();
        token.zeroize();

        let mut hasher = blake3::Hasher::new();
        hasher.update(b"VAHREN-CERTIFIED-DELETE-v1");
        hasher.update(chamber_id.0.as_bytes());
        hasher.update(&(shredded_bytes as u64).to_be_bytes());
        let receipt_digest = *hasher.finalize().as_bytes();

        let slh_dsa_signature = root_authority
            .sign(&receipt_digest, b"vahren-certified-delete")
            .map_err(VaultError::CryptoFailure)?;

        Ok(DeletionReceipt {
            chamber_id: chamber_id.clone(),
            shredded_bytes,
            receipt_digest,
            slh_dsa_signature,
        })
    }

    fn issue_one_shot_capability(&self, scope: &str) -> OneShotCapability {
        let counter = self.monotonic_counter.fetch_add(1, Ordering::SeqCst);
        let mut nonce = [0u8; 16];
        OsRng.fill_bytes(&mut nonce);
        OneShotCapability {
            scope: scope.to_string(),
            monotonic_counter: counter,
            nonce,
        }
    }

    fn consume_one_shot_capability(&mut self, cap: &OneShotCapability) -> bool {
        if self.consumed_counters.contains_key(&cap.monotonic_counter) {
            return false;
        }
        self.consumed_counters.insert(cap.monotonic_counter, true);
        true
    }
}

/// Tier-1 High-Muddle Symmetric Bulk Vault (`XChaCha20-Poly1305`) for multi-TB archives.
/// Per-object DEKs are sealed inside the Tier-0 PBEE Soul Vault.
#[derive(Clone)]
pub struct Tier1EncryptedObject {
    pub nonce: [u8; 24],
    pub ciphertext: Vec<u8>,
}

#[derive(Zeroize, ZeroizeOnDrop)]
pub struct ObjectDek(pub [u8; 32]);

pub fn tier1_encrypt_object(
    plaintext: &[u8],
    aad: &[u8],
) -> Result<(Tier1EncryptedObject, ObjectDek), VaultError> {
    let mut dek = [0u8; 32];
    OsRng.fill_bytes(&mut dek);

    let mut nonce_bytes = [0u8; 24];
    OsRng.fill_bytes(&mut nonce_bytes);

    let cipher = XChaCha20Poly1305::new((&dek).into());
    let nonce = XNonce::from_slice(&nonce_bytes);

    let payload = chacha20poly1305::aead::Payload {
        msg: plaintext,
        aad,
    };
    let ciphertext = cipher
        .encrypt(nonce, payload)
        .map_err(|_| VaultError::CryptoFailure("XChaCha20-Poly1305 encrypt failed".into()))?;

    Ok((
        Tier1EncryptedObject {
            nonce: nonce_bytes,
            ciphertext,
        },
        ObjectDek(dek),
    ))
}

pub fn tier1_decrypt_object(
    obj: &Tier1EncryptedObject,
    dek: &ObjectDek,
    aad: &[u8],
) -> Result<EphemeralHandle, VaultError> {
    let cipher = XChaCha20Poly1305::new((&dek.0).into());
    let nonce = XNonce::from_slice(&obj.nonce);
    let payload = chacha20poly1305::aead::Payload {
        msg: &obj.ciphertext,
        aad,
    };
    let plaintext = cipher
        .decrypt(nonce, payload)
        .map_err(|_| VaultError::AuthenticationFailed)?;
    Ok(EphemeralHandle { plaintext })
}
