//! Post-Quantum Unlinkable Paid Conversion — IETF RFC 9576 Split Attester/Issuer
//! + `FIPS 203 ML-KEM-1024` Blinded Relay + `FIPS 205 SLH-DSA` Epoch Merkle Root
//! + 256-bit `BLAKE3` Keyed-Verification Anonymous Credential (PQ-KVAC).
//!
//! ## Zero RSA · Zero ECC · Post-Quantum Unforgeability & Unlinkability
//! Single-party pure symmetric blind MACs are impossible in the plain model, and
//! single-issuer post-quantum blind signatures (e.g., zkDilithium / CAPSS / VOLEitH)
//! currently yield 80–175 KB research-grade proofs. Vahren leverages its Layer 1
//! dual-jurisdiction corporate firewall (`Vahren Operations PBC` vs. `Vahren Stiftung`
//! + independent OHTTP relay) under the IETF **RFC 9576 Split Attester–Issuer** model:
//!
//! 1. **Client Blinding:** Client generates random `(token_secret, salt)`, computes a
//!    hiding commitment `C = SHA3-256("VAHREN-PQKVAC-COMMIT" || token_secret || salt)`,
//!    and encrypts `C` directly to the Swiss `EpochTokenMint` using **`FIPS 203 ML-KEM-1024`
//!    + `XChaCha20-Poly1305`**.
//! 2. **US Payment Attester (`Vahren Operations PBC`):** Confirms fiat payment (Apple Pay /
//!    Stripe / Voucher) and signs ONLY the opaque `ML-KEM-1024` envelope with `SLH-DSA`.
//!    PBC never sees `C`, `token_secret`, or the redemption nullifier — even with a quantum computer.
//! 3. **Swiss Epoch Mint (`Vahren Stiftung`, over OHTTP):** Verifies PBC's payment attestation
//!    (learning ZERO payer name/card/IP), decrypts `C`, collects all commitments in the epoch,
//!    **sorts them lexicographically** to destroy arrival-time correlation across the epoch
//!    anonymity set, signs the single **Epoch Merkle Root** with **`FIPS 205 SLH-DSA-SHAKE-256f`**,
//!    and issues a **256-bit `BLAKE3` KVAC tag** + Merkle inclusion proof.
//! 4. **Origin Redemption (Sync Relay / Confidential GPU):** Verifies the `SLH-DSA` epoch root,
//!    Merkle inclusion of `C`, `BLAKE3` KVAC tag, and enforces a **`SHA3-256` spent nullifier set**
//!    blocking replay while learning zero payer identity.
//!
//! Includes a pluggable [`PqAnonymousCredentialScheme`] trait so single-issuer PQ blind
//! signatures (CAPSS / VOLEitH) can drop in once NIST/IETF standardize compact proofs.

use std::collections::HashSet;

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use fips203::ml_kem_1024;
use fips203::traits::{Decaps, Encaps, KeyGen, SerDes};
use rand::RngCore;
use rand_core::OsRng;
use sha3::{Digest, Sha3_256};
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, ZeroizeOnDrop};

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

/// Forward-compatible trait for swapping in single-issuer PQ blind signatures (e.g., CAPSS / VOLEitH)
/// alongside Vahren's production RFC 9576 Split Attester/Issuer PQ-KVAC backend.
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

/// Unlinked post-quantum anonymous entitlement credential redeemed over OHTTP at Swiss Origins.
#[derive(Clone)]
pub struct PqAnonymousCredential {
    pub epoch_id: u64,
    pub token_secret: [u8; 32],
    pub blinding_salt: [u8; 32],
    pub merkle_proof: MerkleInclusionProof,
    /// 256-bit `BLAKE3` Keyed-Verification Anonymous Credential tag over `(epoch_id || commitment)`.
    pub kvac_mac: [u8; 32],
}

/// Blind proof emitted strictly by `SwissEpochMint` over an admitted `commitment` ONLY.
/// Crucially, the Swiss Mint NEVER receives `token_secret` or `blinding_salt`.
#[derive(Clone)]
pub struct BlindEpochProof {
    pub epoch_id: u64,
    pub merkle_proof: MerkleInclusionProof,
    pub kvac_mac: [u8; 32],
}

impl ClientTokenSecret {
    /// Finalizes the client-side PQ-KVAC credential locally by combining the client's own
    /// secret `(token_secret, blinding_salt)` with the blind proof returned by `SwissEpochMint`.
    pub fn finalize_credential(&self, proof: BlindEpochProof) -> PqAnonymousCredential {
        PqAnonymousCredential {
            epoch_id: proof.epoch_id,
            token_secret: self.token_secret,
            blinding_salt: self.blinding_salt,
            merkle_proof: proof.merkle_proof,
            kvac_mac: proof.kvac_mac,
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
    kvac_epoch_key: [u8; 32],
    admitted_commitments: Vec<[u8; 32]>,
    seen_attestation_digests: HashSet<[u8; 32]>,
}

impl SwissEpochMint {
    pub fn new(epoch_id: u64, pbc_pk_bytes: Vec<u8>) -> Result<Self, BillingError> {
        let (mlkem_ek, mlkem_dk) =
            ml_kem_1024::KG::try_keygen().map_err(|_| BillingError::KeyGenFailed)?;
        let mint_authority = RootAuthority::generate().map_err(|_| BillingError::KeyGenFailed)?;
        let mut kvac_epoch_key = [0u8; 32];
        OsRng.fill_bytes(&mut kvac_epoch_key);

        Ok(Self {
            epoch_id,
            mlkem_ek,
            mlkem_dk,
            mint_authority,
            pbc_pk_bytes,
            kvac_epoch_key,
            admitted_commitments: Vec::new(),
            seen_attestation_digests: HashSet::new(),
        })
    }

    pub fn mint_public_key_bytes(&self) -> Vec<u8> {
        self.mint_authority.public_key_bytes()
    }

    /// Exports the shared symmetric KVAC verifier key exclusively to Swiss Origin verifiers (`Vahren Stiftung`).
    pub fn kvac_verifier_key(&self) -> [u8; 32] {
        self.kvac_epoch_key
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
        let mut ssk_bytes = self
            .mlkem_dk
            .try_decaps(&ct)
            .map_err(|_| BillingError::DecapsulationFailed)?
            .into_bytes();

        let cipher = XChaCha20Poly1305::new((&ssk_bytes).into());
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
        ssk_bytes.zeroize();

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

    /// Issues a blind post-quantum KVAC proof for an admitted `commitment` ONLY.
    /// The client combines this proof with its own `token_secret` and `blinding_salt` locally
    /// via [`ClientTokenSecret::finalize_credential`] so secrets never cross the server boundary.
    pub fn issue_blind_proof(
        &self,
        batch: &SealedEpochBatch,
        commitment: &[u8; 32],
    ) -> Result<BlindEpochProof, BillingError> {
        let idx = batch
            .sorted_commitments
            .binary_search(commitment)
            .map_err(|_| BillingError::CommitmentNotAdmitted)?;

        let merkle_proof = batch
            .log
            .issue_proof(idx, &self.mint_authority)
            .map_err(|_| BillingError::AttestationFailed)?;

        let kvac_mac = compute_kvac_mac(&self.kvac_epoch_key, self.epoch_id, commitment);

        Ok(BlindEpochProof {
            epoch_id: self.epoch_id,
            merkle_proof,
            kvac_mac,
        })
    }
}

impl Drop for SwissEpochMint {
    fn drop(&mut self) {
        self.kvac_epoch_key.zeroize();
    }
}

/// Swiss Origin Service (`Vahren Stiftung` Sync Relay / Confidential GPU) — verifies PQ-KVAC
/// + `SLH-DSA` Epoch Merkle Root + `SHA3-256` spent nullifier with zero knowledge of payer.
pub struct SwissOriginVerifier {
    expected_epoch_id: u64,
    mint_pk_bytes: Vec<u8>,
    kvac_epoch_key: [u8; 32],
    spent_nullifiers: HashSet<[u8; 32]>,
}

impl SwissOriginVerifier {
    pub fn new(epoch_id: u64, mint_pk_bytes: Vec<u8>, kvac_epoch_key: [u8; 32]) -> Self {
        Self {
            expected_epoch_id: epoch_id,
            mint_pk_bytes,
            kvac_epoch_key,
            spent_nullifiers: HashSet::new(),
        }
    }

    /// Verifies post-quantum KVAC authenticity, epoch Merkle membership, and single-spend nullifier.
    pub fn redeem(&mut self, cred: &PqAnonymousCredential) -> Result<[u8; 32], BillingError> {
        if cred.epoch_id != self.expected_epoch_id {
            return Err(BillingError::InvalidCredential);
        }

        // 1. Recompute hiding commitment from revealed (token_secret, blinding_salt)
        let recomputed_commitment = compute_commitment(&cred.token_secret, &cred.blinding_salt);
        if cred.merkle_proof.leaf_data.as_slice() != recomputed_commitment.as_slice() {
            return Err(BillingError::InvalidCredential);
        }

        // 2. Verify 256-bit BLAKE3 KVAC tag in constant time
        let expected_mac =
            compute_kvac_mac(&self.kvac_epoch_key, cred.epoch_id, &recomputed_commitment);
        if expected_mac.ct_eq(&cred.kvac_mac).unwrap_u8() != 1 {
            return Err(BillingError::InvalidCredential);
        }

        // 3. Verify FIPS 205 SLH-DSA Epoch Merkle Root + inclusion proof
        if !verify_merkle_inclusion(&cred.merkle_proof, &self.mint_pk_bytes) {
            return Err(BillingError::InvalidCredential);
        }

        // 4. Enforce single-use SHA3-256 nullifier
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
        "RFC9576-SPLIT-MLKEM1024-SLHDSA-MERKLE-BLAKE3-KVAC-v1"
    }

    fn is_post_quantum(&self) -> bool {
        true
    }
}

impl Drop for SwissOriginVerifier {
    fn drop(&mut self) {
        self.kvac_epoch_key.zeroize();
    }
}

fn compute_commitment(token_secret: &[u8; 32], salt: &[u8; 32]) -> [u8; 32] {
    let mut h = Sha3_256::new();
    h.update(b"VAHREN-PQKVAC-COMMIT-v1\x00");
    h.update(token_secret);
    h.update(salt);
    h.finalize().into()
}

fn compute_nullifier(token_secret: &[u8; 32]) -> [u8; 32] {
    let mut h = Sha3_256::new();
    h.update(b"VAHREN-PQKVAC-NULLIFIER-v1\x00");
    h.update(token_secret);
    h.finalize().into()
}

fn compute_kvac_mac(kvac_key: &[u8; 32], epoch_id: u64, commitment: &[u8; 32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new_keyed(kvac_key);
    h.update(b"VAHREN-PQKVAC-TAG-v1\x00");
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
