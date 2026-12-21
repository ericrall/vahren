//! IND-CCA `X-Wing`-Style Triple-Hybrid KEM (`X25519 + ML-KEM-1024 + Physical PSK`)
//! with a pluggable non-lattice `PostQuantumKem` agility slot (`HQC-256` / `FrodoKEM-1344`).
//!
//! Per Giacon–Heuer–Poettering (`ePrint 2018/024`) and Barbosa–Connolly–Duarte–Kaiser–Schwabe–
//! Varner–Westerbaan (`X-Wing`, `ePrint 2024/039`), naive secret concatenation can lose IND-CCA2
//! security. Our combiner explicitly binds:
//! `SHA3-256(DOMAIN || ss_pq || ss_x25519 || ct_x25519 || pk_x25519 || ct_pq || pk_pq || psk)`
//! ensuring full ciphertext/public-key binding plus survival even if BOTH X25519 and ML-KEM fall.

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use fips203::ml_kem_1024;
use fips203::traits::{Decaps, Encaps, KeyGen, SerDes};
use rand::RngCore;
use rand_core::OsRng;
use sha3::{Digest, Sha3_256};
use x25519_dalek::{PublicKey as X25519PublicKey, StaticSecret as X25519Secret};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

const VAHREN_XWING_LABEL: &[u8] = b"VAHREN-XWING-TRIPLE-HYBRID-v1\x00";
pub const PQ_KEM_ALG_XWING_MLKEM1024: &str = "vahren-xwing-mlkem1024-v1";
pub const PQ_KEM_ALG_X25519_PSK: &str = "vahren-x25519-psk-v1";
pub const MLKEM1024_PK_BYTES: usize = 1568;
pub const MLKEM1024_CT_BYTES: usize = 1568;
pub const MLKEM1024_SK_BYTES: usize = 3168;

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

impl MlKem1024Backend {
    pub fn pk_from_bytes(bytes: &[u8]) -> Result<ml_kem_1024::EncapsKey, KemError> {
        let arr: [u8; MLKEM1024_PK_BYTES] =
            bytes.try_into().map_err(|_| KemError::InvalidEncoding)?;
        ml_kem_1024::EncapsKey::try_from_bytes(arr).map_err(|_| KemError::InvalidEncoding)
    }

    pub fn ct_from_bytes(bytes: &[u8]) -> Result<ml_kem_1024::CipherText, KemError> {
        let arr: [u8; MLKEM1024_CT_BYTES] =
            bytes.try_into().map_err(|_| KemError::InvalidEncoding)?;
        ml_kem_1024::CipherText::try_from_bytes(arr).map_err(|_| KemError::InvalidEncoding)
    }

    pub fn sk_to_bytes(sk: &ml_kem_1024::DecapsKey) -> Zeroizing<Vec<u8>> {
        Zeroizing::new(sk.clone().into_bytes().to_vec())
    }

    pub fn sk_from_bytes(bytes: &[u8]) -> Result<ml_kem_1024::DecapsKey, KemError> {
        let arr: [u8; MLKEM1024_SK_BYTES] =
            bytes.try_into().map_err(|_| KemError::InvalidEncoding)?;
        ml_kem_1024::DecapsKey::try_from_bytes(arr).map_err(|_| KemError::InvalidEncoding)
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

impl TripleHybridPublicKey<MlKem1024Backend> {
    pub fn from_parts(x25519_pk: [u8; 32], mlkem_pk_bytes: &[u8]) -> Result<Self, KemError> {
        let pq_pk = MlKem1024Backend::pk_from_bytes(mlkem_pk_bytes)?;
        Ok(Self { x25519_pk, pq_pk })
    }

    pub fn mlkem_pk_bytes(&self) -> Vec<u8> {
        MlKem1024Backend::pk_to_bytes(&self.pq_pk)
    }

    pub fn to_wire_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(32 + MLKEM1024_PK_BYTES);
        out.extend_from_slice(&self.x25519_pk);
        out.extend_from_slice(&self.mlkem_pk_bytes());
        out
    }

    pub fn from_wire_bytes(bytes: &[u8]) -> Result<Self, KemError> {
        if bytes.len() != 32 + MLKEM1024_PK_BYTES {
            return Err(KemError::InvalidEncoding);
        }
        let mut x25519_pk = [0u8; 32];
        x25519_pk.copy_from_slice(&bytes[..32]);
        Self::from_parts(x25519_pk, &bytes[32..])
    }

    /// Short 16-hex-character BLAKE3 fingerprint for out-of-band safety comparison.
    pub fn fingerprint_hex(&self) -> String {
        let mut h = blake3::Hasher::new();
        h.update(b"VAHREN-PQ-PK-FP-v1|");
        h.update(&self.x25519_pk);
        h.update(&self.mlkem_pk_bytes());
        hex::encode(&h.finalize().as_bytes()[..8])
    }
}

impl TripleHybridCiphertext<MlKem1024Backend> {
    pub fn from_parts(
        x25519_ephemeral_pk: [u8; 32],
        mlkem_ct_bytes: &[u8],
    ) -> Result<Self, KemError> {
        let pq_ciphertext = MlKem1024Backend::ct_from_bytes(mlkem_ct_bytes)?;
        Ok(Self {
            x25519_ephemeral_pk,
            pq_ciphertext,
        })
    }

    pub fn mlkem_ct_bytes(&self) -> Vec<u8> {
        MlKem1024Backend::ct_to_bytes(&self.pq_ciphertext)
    }
}

impl TripleHybridSecretKey<MlKem1024Backend> {
    pub fn public_key(&self) -> TripleHybridPublicKey<MlKem1024Backend> {
        TripleHybridPublicKey {
            x25519_pk: self.x25519_pk,
            pq_pk: self.pq_pk.clone(),
        }
    }

    /// Serializes `(x25519_sk [32] || mlkem_pk [1568] || mlkem_sk [3168])` for encrypted vault storage.
    pub fn to_secret_bytes(&self) -> Zeroizing<Vec<u8>> {
        let pk_bytes = MlKem1024Backend::pk_to_bytes(&self.pq_pk);
        let sk_bytes = MlKem1024Backend::sk_to_bytes(&self.pq_sk);
        let mut out = Zeroizing::new(Vec::with_capacity(32 + MLKEM1024_PK_BYTES + MLKEM1024_SK_BYTES));
        out.extend_from_slice(&self.x25519_sk.to_bytes());
        out.extend_from_slice(&pk_bytes);
        out.extend_from_slice(&sk_bytes);
        out
    }

    pub fn from_secret_bytes(bytes: &[u8]) -> Result<Self, KemError> {
        if bytes.len() != 32 + MLKEM1024_PK_BYTES + MLKEM1024_SK_BYTES {
            return Err(KemError::InvalidEncoding);
        }
        let mut x_sk_arr = [0u8; 32];
        x_sk_arr.copy_from_slice(&bytes[..32]);
        let x25519_sk = X25519Secret::from(x_sk_arr);
        let x25519_pk = X25519PublicKey::from(&x25519_sk).to_bytes();
        let pq_pk = MlKem1024Backend::pk_from_bytes(&bytes[32..32 + MLKEM1024_PK_BYTES])?;
        let pq_sk = MlKem1024Backend::sk_from_bytes(&bytes[32 + MLKEM1024_PK_BYTES..])?;
        Ok(Self {
            x25519_sk,
            x25519_pk,
            pq_sk,
            pq_pk,
        })
    }
}

/// Negotiated legacy iOS 18-25 fallback (`X25519 + 256-bit PSK`) using the exact same
/// transcript-bound SHA3-256 combiner (`pq_alg_id = "X25519-PSK-ONLY"`, empty PQ slices).
pub fn x25519_psk_encaps(
    responder_x25519_pk: &[u8; 32],
    physical_psk: &PhysicalPsk,
) -> Result<(SessionKey, [u8; 32]), KemError> {
    let eph_sk = X25519Secret::random_from_rng(OsRng);
    let ct_x25519 = X25519PublicKey::from(&eph_sk).to_bytes();
    let resp_x_pk = X25519PublicKey::from(*responder_x25519_pk);
    let dh = eph_sk.diffie_hellman(&resp_x_pk);
    if !dh.was_contributory() {
        return Err(KemError::InvalidEncoding);
    }
    let ss_x25519 = Zeroizing::new(dh.to_bytes());
    let key = xwing_triple_combine(
        "X25519-PSK-ONLY",
        &[],
        &ss_x25519,
        &ct_x25519,
        responder_x25519_pk,
        &[],
        &[],
        &physical_psk.0,
    );
    Ok((key, ct_x25519))
}

pub fn x25519_psk_decaps(
    responder_sk: &TripleHybridSecretKey<MlKem1024Backend>,
    init_eph_pk: &[u8; 32],
    physical_psk: &PhysicalPsk,
) -> Result<SessionKey, KemError> {
    let init_pk = X25519PublicKey::from(*init_eph_pk);
    let dh = responder_sk.x25519_sk.diffie_hellman(&init_pk);
    if !dh.was_contributory() {
        return Err(KemError::InvalidEncoding);
    }
    let ss_x25519 = Zeroizing::new(dh.to_bytes());
    Ok(xwing_triple_combine(
        "X25519-PSK-ONLY",
        &[],
        &ss_x25519,
        init_eph_pk,
        &responder_sk.x25519_pk,
        &[],
        &[],
        &physical_psk.0,
    ))
}

/// Directional 256-bit `XChaCha20-Poly1305` channel keys derived from an `X-Wing` `SessionKey`.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct PqChannelKeys {
    pub session_id: String,
    pub c2s_key: [u8; 32],
    pub s2c_key: [u8; 32],
    pub confirm_mac_hex: String,
}

impl PqChannelKeys {
    pub fn derive(session_key: &SessionKey, session_id: &str) -> Self {
        let c2s = blake3::keyed_hash(
            &session_key.0,
            format!("VAHREN-PQ-CH-C2S-v1|{session_id}").as_bytes(),
        );
        let s2c = blake3::keyed_hash(
            &session_key.0,
            format!("VAHREN-PQ-CH-S2C-v1|{session_id}").as_bytes(),
        );
        let ack = blake3::keyed_hash(
            &session_key.0,
            format!("VAHREN-PQ-CH-ACK-v1|{session_id}").as_bytes(),
        );
        Self {
            session_id: session_id.to_string(),
            c2s_key: *c2s.as_bytes(),
            s2c_key: *s2c.as_bytes(),
            confirm_mac_hex: hex::encode(ack.as_bytes()),
        }
    }

    fn frame_aad(&self, dir: &str, seq: u64, context: &str) -> Vec<u8> {
        format!("VAHREN-PQ-FRAME-v1|{}|{dir}|{seq}|{context}", self.session_id).into_bytes()
    }

    pub fn seal_c2s(
        &self,
        seq: u64,
        context: &str,
        plaintext: &[u8],
    ) -> Result<([u8; 24], Vec<u8>), KemError> {
        Self::seal_with_key(&self.c2s_key, &self.frame_aad("c2s", seq, context), plaintext)
    }

    pub fn open_c2s(
        &self,
        seq: u64,
        context: &str,
        nonce: &[u8; 24],
        ciphertext: &[u8],
    ) -> Result<Zeroizing<Vec<u8>>, KemError> {
        Self::open_with_key(
            &self.c2s_key,
            &self.frame_aad("c2s", seq, context),
            nonce,
            ciphertext,
        )
    }

    pub fn seal_s2c(
        &self,
        seq: u64,
        context: &str,
        plaintext: &[u8],
    ) -> Result<([u8; 24], Vec<u8>), KemError> {
        Self::seal_with_key(&self.s2c_key, &self.frame_aad("s2c", seq, context), plaintext)
    }

    pub fn open_s2c(
        &self,
        seq: u64,
        context: &str,
        nonce: &[u8; 24],
        ciphertext: &[u8],
    ) -> Result<Zeroizing<Vec<u8>>, KemError> {
        Self::open_with_key(
            &self.s2c_key,
            &self.frame_aad("s2c", seq, context),
            nonce,
            ciphertext,
        )
    }

    fn seal_with_key(
        key: &[u8; 32],
        aad: &[u8],
        plaintext: &[u8],
    ) -> Result<([u8; 24], Vec<u8>), KemError> {
        let mut nonce = [0u8; 24];
        OsRng.fill_bytes(&mut nonce);
        let cipher = XChaCha20Poly1305::new(key.into());
        let ct = cipher
            .encrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: plaintext,
                    aad,
                },
            )
            .map_err(|_| KemError::EncapsFailed)?;
        Ok((nonce, ct))
    }

    fn open_with_key(
        key: &[u8; 32],
        aad: &[u8],
        nonce: &[u8; 24],
        ciphertext: &[u8],
    ) -> Result<Zeroizing<Vec<u8>>, KemError> {
        let cipher = XChaCha20Poly1305::new(key.into());
        let pt = cipher
            .decrypt(
                XNonce::from_slice(nonce),
                Payload {
                    msg: ciphertext,
                    aad,
                },
            )
            .map_err(|_| KemError::DecapsFailed)?;
        Ok(Zeroizing::new(pt))
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn pq_wire_serdes_and_channel_keys_roundtrip() {
        let (pk, sk) = triple_hybrid_keygen::<MlKem1024Backend>().unwrap();
        let wire_pk = pk.to_wire_bytes();
        assert_eq!(wire_pk.len(), 32 + MLKEM1024_PK_BYTES);
        let pk2 = TripleHybridPublicKey::<MlKem1024Backend>::from_wire_bytes(&wire_pk).unwrap();
        assert_eq!(pk.fingerprint_hex(), pk2.fingerprint_hex());

        let sk_bytes = sk.to_secret_bytes();
        let sk2 = TripleHybridSecretKey::<MlKem1024Backend>::from_secret_bytes(&sk_bytes).unwrap();
        assert_eq!(sk.public_key().fingerprint_hex(), sk2.public_key().fingerprint_hex());

        let psk = PhysicalPsk([0x77u8; 32]);
        let (k_init, ct) = triple_hybrid_encaps::<MlKem1024Backend>(&pk2, &psk).unwrap();
        let ct2 = TripleHybridCiphertext::<MlKem1024Backend>::from_parts(
            ct.x25519_ephemeral_pk,
            &ct.mlkem_ct_bytes(),
        )
        .unwrap();
        let k_resp = triple_hybrid_decaps::<MlKem1024Backend>(&sk2, &ct2, &psk).unwrap();
        assert_eq!(k_init.0, k_resp.0);

        let ch = PqChannelKeys::derive(&k_init, "sess-test-01");
        let (n, sealed) = ch.seal_c2s(0, "POST /v1/ai/chat", b"hello pq world").unwrap();
        let opened = ch.open_c2s(0, "POST /v1/ai/chat", &n, &sealed).unwrap();
        assert_eq!(opened.as_slice(), b"hello pq world");
        // Cross-direction and wrong-seq MUST fail
        assert!(ch.open_s2c(0, "POST /v1/ai/chat", &n, &sealed).is_err());
        assert!(ch.open_c2s(1, "POST /v1/ai/chat", &n, &sealed).is_err());
        assert!(ch.open_c2s(0, "PUT /v1/pbee/ab", &n, &sealed).is_err());
    }

    #[test]
    fn xwing_cross_language_reference_vector() {
        let k = xwing_triple_combine(
            "FIPS-203-ML-KEM-1024",
            &[0x11u8; 32],
            &[0x22u8; 32],
            &[0x33u8; 32],
            &[0x44u8; 32],
            &[0x55u8; 64],
            &[0x66u8; 64],
            &[0x77u8; 32],
        );
        let ch = PqChannelKeys::derive(&k, "vec-01");
        assert_eq!(
            hex::encode(k.0),
            "f6ab0c425ed34a5bf49fac8c65751ae8a0513bde10ecd333ae550d08b2c92629"
        );
        assert_eq!(
            hex::encode(ch.c2s_key),
            "150d5b262847b9f8fe9a52c866f241aa1dcfc0d3114030186c57db5c741fbe45"
        );
        assert_eq!(
            ch.confirm_mac_hex,
            "1fe523e20464e0e900992140209d105597c71b180a90a1a6c07136858aec2e80"
        );
    }
}
