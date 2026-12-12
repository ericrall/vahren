//! IND-CCA `X-Wing`-Style Triple-Hybrid KEM (`X25519 + ML-KEM-1024 + Physical PSK`)
//! with a pluggable non-lattice `PostQuantumKem` agility slot (`HQC-256` / `FrodoKEM-1344`).
//!
//! Per Giacon–Heuer–Poettering (`ePrint 2018/024`) and Barbosa–Connolly–Duarte–Kaiser–Schwabe–
//! Varner–Westerbaan (`X-Wing`, `ePrint 2024/039`), naive secret concatenation can lose IND-CCA2
//! security. Our combiner explicitly binds:
//! `SHA3-256(DOMAIN || ss_pq || ss_x25519 || ct_x25519 || pk_x25519 || ct_pq || pk_pq || psk)`
//! ensuring full ciphertext/public-key binding plus survival even if BOTH X25519 and ML-KEM fall.

use fips203::ml_kem_1024;
use fips203::traits::{Decaps, Encaps, KeyGen, SerDes};
use rand_core::OsRng;
use sha3::{Digest, Sha3_256};
use x25519_dalek::{PublicKey as X25519PublicKey, StaticSecret as X25519Secret};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

const VAHREN_XWING_LABEL: &[u8] = b"VAHREN-XWING-TRIPLE-HYBRID-v1\x00";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KemError {
    KeyGenFailed,
    EncapsFailed,
    DecapsFailed,
    InvalidEncoding,
}

/// 256-bit derived session key scrubbed automatically on drop.
#[derive(Clone, PartialEq, Eq, Zeroize, ZeroizeOnDrop)]
pub struct SessionKey(pub [u8; 32]);

/// Physically-paired 256-bit Pre-Shared Key exchanged solely over NFC / UWB / USB-C proximity.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct PhysicalPsk(pub [u8; 32]);

/// Pluggable Post-Quantum KEM trait enabling clean cryptographic agility off structured lattices
/// (e.g., swapping `MlKem1024` for NIST IR 8545 `HQC-256` or ISO/IEC `FrodoKEM-1344`).
pub trait PostQuantumKem {
    type PublicKey: Clone;
    type SecretKey;
    type Ciphertext: Clone;

    fn algorithm_id() -> &'static str;
    fn keygen() -> Result<(Self::PublicKey, Self::SecretKey), KemError>;
    fn pk_to_bytes(pk: &Self::PublicKey) -> Vec<u8>;
    fn ct_to_bytes(ct: &Self::Ciphertext) -> Vec<u8>;
    fn encaps(pk: &Self::PublicKey) -> Result<(Vec<u8>, Self::Ciphertext), KemError>;
    fn decaps(sk: &Self::SecretKey, ct: &Self::Ciphertext) -> Result<Vec<u8>, KemError>;
}

/// Production NIST FIPS 203 `ML-KEM-1024` (Category 5) implementation via constant-time `fips203`.
#[derive(Clone, Copy)]
pub struct MlKem1024Backend;

impl PostQuantumKem for MlKem1024Backend {
    type PublicKey = ml_kem_1024::EncapsKey;
    type SecretKey = ml_kem_1024::DecapsKey;
    type Ciphertext = ml_kem_1024::CipherText;

    fn algorithm_id() -> &'static str {
        "FIPS-203-ML-KEM-1024"
    }

    fn keygen() -> Result<(Self::PublicKey, Self::SecretKey), KemError> {
        ml_kem_1024::KG::try_keygen().map_err(|_| KemError::KeyGenFailed)
    }

    fn pk_to_bytes(pk: &Self::PublicKey) -> Vec<u8> {
        pk.clone().into_bytes().to_vec()
    }

    fn ct_to_bytes(ct: &Self::Ciphertext) -> Vec<u8> {
        ct.clone().into_bytes().to_vec()
    }

    fn encaps(pk: &Self::PublicKey) -> Result<(Vec<u8>, Self::Ciphertext), KemError> {
        let (ssk, ct) = pk.try_encaps().map_err(|_| KemError::EncapsFailed)?;
        Ok((ssk.into_bytes().to_vec(), ct))
    }

    fn decaps(sk: &Self::SecretKey, ct: &Self::Ciphertext) -> Result<Vec<u8>, KemError> {
        let ssk = sk.try_decaps(ct).map_err(|_| KemError::DecapsFailed)?;
        Ok(ssk.into_bytes().to_vec())
    }
}

/// Responder long-term or ephemeral Triple-Hybrid public key bundle.
#[derive(Clone)]
pub struct TripleHybridPublicKey<PQ: PostQuantumKem> {
    pub x25519_pk: [u8; 32],
    pub pq_pk: PQ::PublicKey,
}

/// Responder secret key bundle.
pub struct TripleHybridSecretKey<PQ: PostQuantumKem> {
    x25519_sk: X25519Secret,
    x25519_pk: [u8; 32],
    pq_sk: PQ::SecretKey,
    pq_pk: PQ::PublicKey,
}

/// Wire ciphertext emitted by initiator encapsulating to responder's `TripleHybridPublicKey`.
#[derive(Clone)]
pub struct TripleHybridCiphertext<PQ: PostQuantumKem> {
    pub x25519_ephemeral_pk: [u8; 32],
    pub pq_ciphertext: PQ::Ciphertext,
}

/// Generate a fresh Triple-Hybrid keypair for any pluggable `PostQuantumKem` backend.
pub fn triple_hybrid_keygen<PQ: PostQuantumKem>(
) -> Result<(TripleHybridPublicKey<PQ>, TripleHybridSecretKey<PQ>), KemError> {
    let x25519_sk = X25519Secret::random_from_rng(OsRng);
    let x25519_pk = X25519PublicKey::from(&x25519_sk).to_bytes();
    let (pq_pk, pq_sk) = PQ::keygen()?;

    Ok((
        TripleHybridPublicKey {
            x25519_pk,
            pq_pk: pq_pk.clone(),
        },
        TripleHybridSecretKey {
            x25519_sk,
            x25519_pk,
            pq_sk,
            pq_pk,
        },
    ))
}

/// Initiator encapsulation using the IND-CCA `X-Wing`-style triple combiner.
pub fn triple_hybrid_encaps<PQ: PostQuantumKem>(
    responder_pk: &TripleHybridPublicKey<PQ>,
    physical_psk: &PhysicalPsk,
) -> Result<(SessionKey, TripleHybridCiphertext<PQ>), KemError> {
    let eph_sk = X25519Secret::random_from_rng(OsRng);
    let ct_x25519 = X25519PublicKey::from(&eph_sk).to_bytes();
    let resp_x_pk = X25519PublicKey::from(responder_pk.x25519_pk);
    let dh = eph_sk.diffie_hellman(&resp_x_pk);
    if !dh.was_contributory() {
        return Err(KemError::InvalidEncoding);
    }
    let ss_x25519 = Zeroizing::new(dh.to_bytes());

    let (ss_pq_raw, pq_ciphertext) = PQ::encaps(&responder_pk.pq_pk)?;
    let ss_pq = Zeroizing::new(ss_pq_raw);

    let session_key = xwing_triple_combine(
        PQ::algorithm_id(),
        &ss_pq,
        &ss_x25519,
        &ct_x25519,
        &responder_pk.x25519_pk,
        &PQ::ct_to_bytes(&pq_ciphertext),
        &PQ::pk_to_bytes(&responder_pk.pq_pk),
        &physical_psk.0,
    );

    Ok((
        session_key,
        TripleHybridCiphertext {
            x25519_ephemeral_pk: ct_x25519,
            pq_ciphertext,
        },
    ))
}

/// Responder decapsulation using the identical IND-CCA `X-Wing`-style triple combiner.
pub fn triple_hybrid_decaps<PQ: PostQuantumKem>(
    responder_sk: &TripleHybridSecretKey<PQ>,
    ct: &TripleHybridCiphertext<PQ>,
    physical_psk: &PhysicalPsk,
) -> Result<SessionKey, KemError> {
    let init_eph_pk = X25519PublicKey::from(ct.x25519_ephemeral_pk);
    let dh = responder_sk.x25519_sk.diffie_hellman(&init_eph_pk);
    if !dh.was_contributory() {
        return Err(KemError::InvalidEncoding);
    }
    let ss_x25519 = Zeroizing::new(dh.to_bytes());

    let ss_pq = Zeroizing::new(PQ::decaps(&responder_sk.pq_sk, &ct.pq_ciphertext)?);

    let session_key = xwing_triple_combine(
        PQ::algorithm_id(),
        &ss_pq,
        &ss_x25519,
        &ct.x25519_ephemeral_pk,
        &responder_sk.x25519_pk,
        &PQ::ct_to_bytes(&ct.pq_ciphertext),
        &PQ::pk_to_bytes(&responder_sk.pq_pk),
        &physical_psk.0,
    );

    Ok(session_key)
}

/// Exact `X-Wing`-inspired IND-CCA combiner with explicit length-prefixed transcript binding.
#[allow(clippy::too_many_arguments)]
pub fn xwing_triple_combine(
    pq_alg_id: &str,
    ss_pq: &[u8],
    ss_x25519: &[u8; 32],
    ct_x25519: &[u8; 32],
    pk_x25519: &[u8; 32],
    ct_pq: &[u8],
    pk_pq: &[u8],
    psk: &[u8; 32],
) -> SessionKey {
    let mut h = Sha3_256::new();
    h.update(VAHREN_XWING_LABEL);
    h.update((pq_alg_id.len() as u32).to_be_bytes());
    h.update(pq_alg_id.as_bytes());
    h.update((ss_pq.len() as u32).to_be_bytes());
    h.update(ss_pq);
    h.update(ss_x25519);
    h.update(ct_x25519);
    h.update(pk_x25519);
    h.update((ct_pq.len() as u32).to_be_bytes());
    h.update(ct_pq);
    h.update((pk_pq.len() as u32).to_be_bytes());
    h.update(pk_pq);
    h.update(psk);

    let out: [u8; 32] = h.finalize().into();
    SessionKey(out)
}
