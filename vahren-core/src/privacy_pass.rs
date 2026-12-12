//! Post-Quantum RFC 9576 Split-Attester Blinded Token (PoC)
//! (`FIPS 203 ML-KEM-1024` blinded relay + `FIPS 205 SLH-DSA` Epoch Merkle Root + `BLAKE3` epoch MAC).
//!
//! ## Security Properties & Explicit Limitations (PoC)
//! This module implements a **split-attester blinded token** prototype inspired by the IETF
//! **RFC 9576** Attester–Issuer separation model (using no legacy RSA dependencies):
//!
//! 1. **Client Blinding (Relative to Payment Attester):** Client generates random `(token_secret, salt)`,
//!    computes a hiding commitment `C = SHA3-256("VAHREN-SPLIT-TOKEN-COMMIT-v1\0" || token_secret || salt)`,
//!    and seals `C` to the Epoch Mint using **`FIPS 203 ML-KEM-1024` + `XChaCha20-Poly1305`**.
//! 2. **Payment Attester:** Confirms fiat payment and signs ONLY the opaque `ML-KEM-1024` envelope
//!    with `FIPS 205 SLH-DSA`. The Attester never sees `C`, `token_secret`, or the redemption nullifier.
//! 3. **Epoch Mint (over OHTTP):** Verifies the Attester's signature, decrypts `C`, collects all
//!    commitments in the epoch, **sorts them lexicographically** to break arrival-time ordering across
//!    the batch, signs the **Epoch Merkle Root** with **`FIPS 205 SLH-DSA-SHAKE-256f`**, and computes
//!    a 256-bit `BLAKE3` epoch MAC + Merkle inclusion proof.
//! 4. **Origin Redemption:** Verifies the `SLH-DSA` epoch root, Merkle inclusion of `C`, `BLAKE3`
//!    epoch MAC, and enforces a **`SHA3-256` spent nullifier set**.
//!
//! ### Explicit Limitations (Why This Is NOT a True KVAC)
//! - **Not issuer-blind:** The Epoch Mint decrypts `C` (blindness holds against the *Payment Attester*,
//!   not against a Mint that colludes with the Attester or Origin).
//! - **Origin-linkable across colluding origins:** Because `epoch_mac` and `C` are deterministic per
//!   token, two colluding origins observing the same credential can link them.
//! - **Single-verifier nullifier scope:** Each `SwissOriginVerifier` holds a local nullifier set;
//!   preventing cross-origin double-spend in production requires a shared nullifier log or
//!   origin-scoped tokens.
//!
//! A pluggable [`PqAnonymousCredentialScheme`] trait is provided so a true issuer-blind post-quantum
//! credential or algebraic KVAC scheme can drop in once audited and standardized.

use std::collections::HashSet;

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use fips203::ml_kem_1024;
use fips203::traits::{Decaps, Encaps, KeyGen, SerDes};
use rand::RngCore;
use rand_core::OsRng;
use sha3::{Digest, Sha3_256};
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::root_trust::{BinaryTransparencyLog, MerkleInclusionProof, RootAuthority, verify_merkle_inclusion};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BillingError {
    KeyGenFailed,
    EncapsulationFailed,
    DecapsulationFailed,
    AttestationFailed,
    InvalidAttestation,
    EpochClosed,
    CommitmentNotAdmitted,
    InvalidCredential,
    TokenAlreadySpent,
}

/// Forward-compatible trait for swapping in a true issuer-blind PQ credential / KVAC scheme
/// alongside this RFC 9576 Split-Attester Blinded Token PoC.
pub trait PqAnonymousCredentialScheme {
    fn scheme_id(&self) -> &'static str;
    fn is_post_quantum(&self) -> bool;
}

/// Opaque `ML-KEM-1024` + `XChaCha20-Poly1305` sealed commitment transmitted through the US Payment Attester.
/// Statistically indistinguishable from random noise to `Vahren Operations PBC`.
#[derive(Clone)]
pub struct BlindedCommitmentEnvelope {
    pub epoch_id: u64,
    pub mlkem_ciphertext: Vec<u8>,
    pub aead_nonce: [u8; 24],
    pub encrypted_commitment: Vec<u8>,
}

/// Signed admission ticket issued by `Vahren Operations PBC` strictly after verifying payment.
/// Contains ZERO payer name, ZERO card last-4, and ZERO plaintext commitment.
#[derive(Clone)]
pub struct PaymentAttestation {
    pub envelope: BlindedCommitmentEnvelope,
    pub pbc_slh_dsa_sig: Vec<u8>,
}

/// US Billing Attester (`Vahren Operations PBC`) — sees fiat payment + opaque `ML-KEM-1024` envelope ONLY.
pub struct PaymentAttester {
    authority: RootAuthority,
    /// Audit transcript proving PBC only ever handled opaque encrypted envelopes.
    pub attested_envelopes: Vec<Vec<u8>>,
}

impl PaymentAttester {
    pub fn generate() -> Result<Self, BillingError> {
        let authority = RootAuthority::generate().map_err(|_| BillingError::KeyGenFailed)?;
        Ok(Self {
            authority,
            attested_envelopes: Vec::new(),
        })
    }

    pub fn public_key_bytes(&self) -> Vec<u8> {
        self.authority.public_key_bytes()
    }

    /// Signs the opaque blinded commitment envelope after verifying Apple Pay / Card / Voucher payment.
    pub fn attest_payment(
        &mut self,
        envelope: BlindedCommitmentEnvelope,
    ) -> Result<PaymentAttestation, BillingError> {
        let digest = envelope_digest(&envelope);
        self.attested_envelopes.push(envelope.encrypted_commitment.clone());
        let sig = self
            .authority
            .sign(&digest, b"vahren-pbc-payment-attest")
            .map_err(|_| BillingError::AttestationFailed)?;
        Ok(PaymentAttestation {
            envelope,
            pbc_slh_dsa_sig: sig,
        })
    }
}

/// Client-side ephemeral secret state kept strictly on-device until redemption.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct ClientTokenSecret {
    pub token_secret: [u8; 32],
    pub blinding_salt: [u8; 32],
    pub commitment: [u8; 32],
}

impl ClientTokenSecret {
    /// Generates a fresh post-quantum commitment and seals it to the Swiss Mint's `ML-KEM-1024` key.
    pub fn prepare(
        epoch_id: u64,
        swiss_mint_ek: &ml_kem_1024::EncapsKey,
    ) -> Result<(Self, BlindedCommitmentEnvelope), BillingError> {
        let mut token_secret = [0u8; 32];
        let mut blinding_salt = [0u8; 32];
        OsRng.fill_bytes(&mut token_secret);
        OsRng.fill_bytes(&mut blinding_salt);

        let commitment = compute_commitment(&token_secret, &blinding_salt);

        let (ssk, ct) = swiss_mint_ek
            .try_encaps()
            .map_err(|_| BillingError::EncapsulationFailed)?;
        let mut ssk_bytes = ssk.into_bytes();

        let mut nonce_bytes = [0u8; 24];
        OsRng.fill_bytes(&mut nonce_bytes);

        let cipher = XChaCha20Poly1305::new((&ssk_bytes).into());
        let nonce = XNonce::from_slice(&nonce_bytes);
        let aad = epoch_id.to_be_bytes();
        let encrypted_commitment = cipher
            .encrypt(
                nonce,
                chacha20poly1305::aead::Payload {
                    msg: &commitment,
                    aad: &aad,
                },
            )
            .map_err(|_| BillingError::EncapsulationFailed)?;
        ssk_bytes.zeroize();

        let envelope = BlindedCommitmentEnvelope {
            epoch_id,
            mlkem_ciphertext: ct.into_bytes().to_vec(),
            aead_nonce: nonce_bytes,
            encrypted_commitment,
        };

        Ok((
            Self {
                token_secret,
                blinding_salt,
                commitment,
            },
            envelope,
        ))
    }
}

/// Split-attester blinded entitlement token redeemed over OHTTP at an Origin verifier.
#[derive(Clone)]
pub struct PqAnonymousCredential {
    pub epoch_id: u64,
    pub token_secret: [u8; 32],
    pub blinding_salt: [u8; 32],
    pub merkle_proof: MerkleInclusionProof,
    /// 256-bit `BLAKE3` keyed epoch MAC over `(epoch_id || commitment)` (deterministic per token).
    pub epoch_mac: [u8; 32],
}

impl Drop for PqAnonymousCredential {
    fn drop(&mut self) {
        self.token_secret.zeroize();
        self.blinding_salt.zeroize();
        self.epoch_mac.zeroize();
    }
}

/// Epoch inclusion proof emitted by `SwissEpochMint` over an admitted `commitment`.
/// The Mint never receives `token_secret` or `blinding_salt` (though it does observe `commitment`).
#[derive(Clone)]
pub struct BlindEpochProof {
    pub epoch_id: u64,
    pub merkle_proof: MerkleInclusionProof,
    pub epoch_mac: [u8; 32],
}

impl ClientTokenSecret {
    /// Finalizes the client-side blinded token locally by combining the client's own
    /// `(token_secret, blinding_salt)` with the epoch proof returned by `SwissEpochMint`.
    pub fn finalize_credential(&self, proof: BlindEpochProof) -> PqAnonymousCredential {
        PqAnonymousCredential {
            epoch_id: proof.epoch_id,
            token_secret: self.token_secret,
            blinding_salt: self.blinding_salt,
            merkle_proof: proof.merkle_proof,
            epoch_mac: proof.epoch_mac,
        }
    }
}

/// Sealed epoch state emitted after batch lexicographic shuffling, ready for credential issuance.
pub struct SealedEpochBatch {
    pub epoch_id: u64,
    sorted_commitments: Vec<[u8; 32]>,
    log: BinaryTransparencyLog,
}

/// Swiss Epoch Token Mint (`Vahren Stiftung`) — never sees payer identity, card, or IP.
pub struct SwissEpochMint {
    pub epoch_id: u64,
    pub mlkem_ek: ml_kem_1024::EncapsKey,
    mlkem_dk: ml_kem_1024::DecapsKey,
    mint_authority: RootAuthority,
    pbc_pk_bytes: Vec<u8>,
    mint_mac_key: [u8; 32],
    admitted_commitments: Vec<[u8; 32]>,
    seen_attestation_digests: HashSet<[u8; 32]>,
}

impl SwissEpochMint {
    pub fn new(epoch_id: u64, pbc_pk_bytes: Vec<u8>) -> Result<Self, BillingError> {
        let (mlkem_ek, mlkem_dk) =
            ml_kem_1024::KG::try_keygen().map_err(|_| BillingError::KeyGenFailed)?;
        let mint_authority = RootAuthority::generate().map_err(|_| BillingError::KeyGenFailed)?;
        let mut mint_mac_key = [0u8; 32];
        OsRng.fill_bytes(&mut mint_mac_key);

        Ok(Self {
            epoch_id,
            mlkem_ek,
            mlkem_dk,
            mint_authority,
            pbc_pk_bytes,
            mint_mac_key,
            admitted_commitments: Vec::new(),
            seen_attestation_digests: HashSet::new(),
        })
    }

    pub fn mint_public_key_bytes(&self) -> Vec<u8> {
        self.mint_authority.public_key_bytes()
    }

    /// Exports the shared symmetric epoch MAC verifier key to Origin verifiers.
    pub fn epoch_mac_verifier_key(&self) -> [u8; 32] {
        self.mint_mac_key
    }

    /// Admits a blinded payment attestation received over an independent OHTTP relay.
    pub fn admit_attested_commitment(
        &mut self,
        attestation: &PaymentAttestation,
    ) -> Result<[u8; 32], BillingError> {
        if attestation.envelope.epoch_id != self.epoch_id {
            return Err(BillingError::InvalidAttestation);
        }

        let digest = envelope_digest(&attestation.envelope);
        if !RootAuthority::verify_with_pk_bytes(
            &self.pbc_pk_bytes,
            &digest,
            &attestation.pbc_slh_dsa_sig,
            b"vahren-pbc-payment-attest",
        ) {
            return Err(BillingError::InvalidAttestation);
        }

        if !self.seen_attestation_digests.insert(digest) {
            return Err(BillingError::TokenAlreadySpent);
        }

        let ct_arr: [u8; ml_kem_1024::CT_LEN] = attestation
            .envelope
            .mlkem_ciphertext
            .as_slice()
            .try_into()
            .map_err(|_| BillingError::DecapsulationFailed)?;
        let ct = ml_kem_1024::CipherText::try_from_bytes(ct_arr)
            .map_err(|_| BillingError::DecapsulationFailed)?;
        let ssk_bytes = Zeroizing::new(
            self.mlkem_dk
                .try_decaps(&ct)
                .map_err(|_| BillingError::DecapsulationFailed)?
                .into_bytes(),
        );

        let cipher = XChaCha20Poly1305::new((&*ssk_bytes).into());
        let nonce = XNonce::from_slice(&attestation.envelope.aead_nonce);
        let aad = self.epoch_id.to_be_bytes();
        let plaintext = cipher
            .decrypt(
                nonce,
                chacha20poly1305::aead::Payload {
                    msg: &attestation.envelope.encrypted_commitment,
                    aad: &aad,
                },
            )
            .map_err(|_| BillingError::DecapsulationFailed)?;

        let commitment: [u8; 32] = plaintext
            .try_into()
            .map_err(|_| BillingError::DecapsulationFailed)?;
        self.admitted_commitments.push(commitment);
        Ok(commitment)
    }

    /// Closes the epoch, sorts all admitted commitments lexicographically (destroying arrival-time
    /// correlation across the epoch batch), and builds the signed `SLH-DSA` Merkle batch.
    pub fn seal_epoch(&self) -> SealedEpochBatch {
        let mut sorted = self.admitted_commitments.clone();
        sorted.sort_unstable();

        let mut log = BinaryTransparencyLog::new();
        for c in &sorted {
            log.append(c.to_vec());
        }

        SealedEpochBatch {
            epoch_id: self.epoch_id,
            sorted_commitments: sorted,
            log,
        }
    }

    /// Issues an epoch inclusion proof and keyed MAC for an admitted `commitment`.
    /// The client combines this proof with its own `token_secret` and `blinding_salt` locally
    /// via [`ClientTokenSecret::finalize_credential`].
    pub fn issue_blind_proof(
        &self,
        batch: &SealedEpochBatch,
        commitment: &[u8; 32],
    ) -> Result<BlindEpochProof, BillingError> {
        if batch.epoch_id != self.epoch_id {
            return Err(BillingError::InvalidAttestation);
        }
        let idx = batch
            .sorted_commitments
            .binary_search(commitment)
            .map_err(|_| BillingError::CommitmentNotAdmitted)?;

        let merkle_proof = batch
            .log
            .issue_proof(idx, &self.mint_authority)
            .map_err(|_| BillingError::AttestationFailed)?;

        let epoch_mac = compute_epoch_mac(&self.mint_mac_key, self.epoch_id, commitment);

        Ok(BlindEpochProof {
            epoch_id: self.epoch_id,
            merkle_proof,
            epoch_mac,
        })
    }
}

impl Drop for SwissEpochMint {
    fn drop(&mut self) {
        self.mint_mac_key.zeroize();
    }
}

/// Origin verifier — checks the `BLAKE3` epoch MAC, `SLH-DSA` Epoch Merkle Root, and a local
/// `SHA3-256` spent nullifier set. (See module docs for cross-origin correlation/double-spend limits.)
pub struct SwissOriginVerifier {
    expected_epoch_id: u64,
    mint_pk_bytes: Vec<u8>,
    mint_mac_key: [u8; 32],
    spent_nullifiers: HashSet<[u8; 32]>,
}

impl SwissOriginVerifier {
    pub fn new(epoch_id: u64, mint_pk_bytes: Vec<u8>, mint_mac_key: [u8; 32]) -> Self {
        Self {
            expected_epoch_id: epoch_id,
            mint_pk_bytes,
            mint_mac_key,
            spent_nullifiers: HashSet::new(),
        }
    }

    /// Verifies epoch MAC authenticity, epoch Merkle membership, and local single-spend nullifier.
    pub fn redeem(&mut self, cred: &PqAnonymousCredential) -> Result<[u8; 32], BillingError> {
        if cred.epoch_id != self.expected_epoch_id {
            return Err(BillingError::InvalidCredential);
        }

        // 1. Recompute hiding commitment from revealed (token_secret, blinding_salt)
        let recomputed_commitment = compute_commitment(&cred.token_secret, &cred.blinding_salt);
        if cred.merkle_proof.leaf_data.as_slice() != recomputed_commitment.as_slice() {
            return Err(BillingError::InvalidCredential);
        }

        // 2. Verify 256-bit BLAKE3 epoch MAC in constant time
        let expected_mac =
            compute_epoch_mac(&self.mint_mac_key, cred.epoch_id, &recomputed_commitment);
        if expected_mac.ct_eq(&cred.epoch_mac).unwrap_u8() != 1 {
            return Err(BillingError::InvalidCredential);
        }

        // 3. Verify FIPS 205 SLH-DSA Epoch Merkle Root + inclusion proof
        if !verify_merkle_inclusion(&cred.merkle_proof, &self.mint_pk_bytes) {
            return Err(BillingError::InvalidCredential);
        }

        // 4. Enforce single-use SHA3-256 nullifier (local to this verifier instance)
        let nullifier = compute_nullifier(&cred.token_secret);
        if !self.spent_nullifiers.insert(nullifier) {
            return Err(BillingError::TokenAlreadySpent);
        }

        Ok(nullifier)
    }

    pub fn spent_count(&self) -> usize {
        self.spent_nullifiers.len()
    }
}

impl PqAnonymousCredentialScheme for SwissOriginVerifier {
    fn scheme_id(&self) -> &'static str {
        "RFC9576-SPLIT-ATTESTER-MLKEM1024-SLHDSA-MERKLE-MAC-POC-v1"
    }

    fn is_post_quantum(&self) -> bool {
        true
    }
}

impl Drop for SwissOriginVerifier {
    fn drop(&mut self) {
        self.mint_mac_key.zeroize();
    }
}

fn compute_commitment(token_secret: &[u8; 32], salt: &[u8; 32]) -> [u8; 32] {
    let mut h = Sha3_256::new();
    h.update(b"VAHREN-SPLIT-TOKEN-COMMIT-v1\x00");
    h.update(token_secret);
    h.update(salt);
    h.finalize().into()
}

fn compute_nullifier(token_secret: &[u8; 32]) -> [u8; 32] {
    let mut h = Sha3_256::new();
    h.update(b"VAHREN-SPLIT-TOKEN-NULLIFIER-v1\x00");
    h.update(token_secret);
    h.finalize().into()
}

fn compute_epoch_mac(mac_key: &[u8; 32], epoch_id: u64, commitment: &[u8; 32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new_keyed(mac_key);
    h.update(b"VAHREN-SPLIT-TOKEN-MAC-v1\x00");
    h.update(&epoch_id.to_be_bytes());
    h.update(commitment);
    *h.finalize().as_bytes()
}

fn envelope_digest(env: &BlindedCommitmentEnvelope) -> [u8; 32] {
    let mut h = Sha3_256::new();
    h.update(b"VAHREN-PBC-ENVELOPE-v1\x00");
    h.update(env.epoch_id.to_be_bytes());
    h.update((env.mlkem_ciphertext.len() as u32).to_be_bytes());
    h.update(&env.mlkem_ciphertext);
    h.update(env.aead_nonce);
    h.update((env.encrypted_commitment.len() as u32).to_be_bytes());
    h.update(&env.encrypted_commitment);
    h.finalize().into()
}
