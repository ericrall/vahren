//! Strictly Opt-In Attested Confidential Burst AI Envelope (`X-Wing` + `SLH-DSA` Merkle Attestation).
//!
//! **Default Posture:** Vahren desktop runs 100% locally (`127.0.0.1` only) and NEVER calls remote
//! AI endpoints by default. This module implements the client-side cryptographic envelope for a
//! future opt-in Confidential GPU Burst endpoint:
//! 1. Verifies the remote enclave's `FIPS 205 SLH-DSA` Binary Transparency Log inclusion proof
//!    against a pinned root key before encrypting a single byte.
//! 2. Binds the enclave's `X-Wing` public key (`X25519 + FIPS 203 ML-KEM-1024`) to the attested
//!    image digest so an OHTTP relay or MITM cannot substitute keys or inspect the prompt.
//! 3. Seals the prompt and an ephemeral response key under `X-Wing` + `XChaCha20-Poly1305` and
//!    requires an explicit per-request `ExplicitBurstConsent` marker.
//!
//! **Honest Status:** Protocol and local verification tests are complete; no hosted confidential
//! GPU burst service is deployed yet.

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rand::RngCore;
use rand_core::OsRng;
use serde::{Deserialize, Serialize};
use vahren_core::hybrid_kem::{
    MlKem1024Backend, PhysicalPsk, PostQuantumKem, TripleHybridCiphertext, TripleHybridPublicKey,
    TripleHybridSecretKey, triple_hybrid_decaps, triple_hybrid_encaps, triple_hybrid_keygen,
};
use vahren_core::root_trust::{MerkleInclusionProof, verify_merkle_inclusion};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

/// Explicit per-prompt consent guard — prevents silent accidental fallback to remote AI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExplicitBurstConsent {
    pub user_confirmed_single_prompt: bool,
}

/// Public attestation bundle advertised by a confidential GPU enclave.
#[derive(Clone)]
pub struct EnclaveAttestationBundle {
    pub image_digest_hex: String,
    pub enclave_public_key: TripleHybridPublicKey<MlKem1024Backend>,
    pub transparency_proof: MerkleInclusionProof,
}

/// Sealed prompt transmitted through an OHTTP relay to the attested enclave.
#[derive(Clone)]
pub struct SealedBurstRequest {
    pub request_id: String,
    pub image_digest_hex: String,
    pub kem_ciphertext: TripleHybridCiphertext<MlKem1024Backend>,
    pub nonce: [u8; 24],
    pub ciphertext: Vec<u8>,
}

/// Sealed response returned by the enclave under the client's ephemeral response key.
#[derive(Clone, Serialize, Deserialize)]
pub struct SealedBurstResponse {
    pub request_id: String,
    pub nonce: [u8; 24],
    pub ciphertext: Vec<u8>,
}

#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
struct BurstPromptPayload {
    prompt: String,
    context_summary: String,
    response_key_hex: String,
}

/// Computes the canonical Binary Transparency leaf binding an enclave image digest to its
/// `X-Wing` (`X25519 + ML-KEM-1024`) public key.
pub fn compute_enclave_attestation_leaf(
    image_digest_hex: &str,
    enclave_pk: &TripleHybridPublicKey<MlKem1024Backend>,
) -> Vec<u8> {
    let mut h = blake3::Hasher::new();
    h.update(b"VAHREN-ENCLAVE-LEAF-v1|");
    h.update(image_digest_hex.as_bytes());
    h.update(b"|");
    h.update(&enclave_pk.x25519_pk);
    h.update(&MlKem1024Backend::pk_to_bytes(&enclave_pk.pq_pk));
    h.finalize().as_bytes().to_vec()
}

/// Verifies that `bundle.enclave_public_key` and `bundle.image_digest_hex` are cryptographically
/// bound to a valid `FIPS 205 SLH-DSA` Binary Transparency Log Merkle inclusion proof under
/// `pinned_root_pk_bytes`.
pub fn verify_enclave_attestation(
    bundle: &EnclaveAttestationBundle,
    pinned_root_pk_bytes: &[u8],
) -> Result<(), String> {
    let expected_leaf =
        compute_enclave_attestation_leaf(&bundle.image_digest_hex, &bundle.enclave_public_key);
    if bundle.transparency_proof.leaf_data != expected_leaf {
        return Err("Enclave public key does not match attested Binary Transparency leaf".into());
    }
    if !verify_merkle_inclusion(&bundle.transparency_proof, pinned_root_pk_bytes) {
        return Err("Enclave SLH-DSA Binary Transparency inclusion proof failed verification".into());
    }
    Ok(())
}

/// Verifies enclave attestation, requires explicit user consent, and seals a prompt under
/// `X-Wing` (`X25519 + FIPS 203 ML-KEM-1024 + PSK`) + `XChaCha20-Poly1305`.
/// Returns `(SealedBurstRequest, ephemeral_response_key)` so only this client can decrypt the reply.
pub fn seal_burst_prompt(
    consent: ExplicitBurstConsent,
    bundle: &EnclaveAttestationBundle,
    pinned_root_pk_bytes: &[u8],
    psk: &PhysicalPsk,
    prompt: &str,
    context_summary: &str,
) -> Result<(SealedBurstRequest, [u8; 32]), String> {
    if !consent.user_confirmed_single_prompt {
        return Err("Refused: confidential burst AI requires explicit per-prompt confirmation".into());
    }
    verify_enclave_attestation(bundle, pinned_root_pk_bytes)?;

    let mut req_id_bytes = [0u8; 16];
    OsRng.fill_bytes(&mut req_id_bytes);
    let request_id = hex::encode(req_id_bytes);

    let mut response_key = [0u8; 32];
    OsRng.fill_bytes(&mut response_key);

    let payload = BurstPromptPayload {
        prompt: prompt.to_string(),
        context_summary: context_summary.to_string(),
        response_key_hex: hex::encode(response_key),
    };
    let plain = Zeroizing::new(
        serde_json::to_vec(&payload).map_err(|e| format!("Burst serialize error: {e}"))?,
    );

    let (mut session_key, kem_ciphertext) =
        triple_hybrid_encaps::<MlKem1024Backend>(&bundle.enclave_public_key, psk)
            .map_err(|e| format!("X-Wing encaps failed: {e:?}"))?;

    let mut nonce = [0u8; 24];
    OsRng.fill_bytes(&mut nonce);
    let aad = format!("vahren-burst-req-v1|{}|{}", bundle.image_digest_hex, request_id);
    let cipher = XChaCha20Poly1305::new((&session_key.0).into());
    let ciphertext = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: plain.as_slice(),
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| "Burst prompt encryption failed".to_string())?;
    session_key.0.zeroize();

    Ok((
        SealedBurstRequest {
            request_id,
            image_digest_hex: bundle.image_digest_hex.clone(),
            kem_ciphertext,
            nonce,
            ciphertext,
        },
        response_key,
    ))
}

/// Decrypts an enclave's [`SealedBurstResponse`] using the client's ephemeral response key.
pub fn open_burst_response(
    resp: &SealedBurstResponse,
    response_key: &[u8; 32],
) -> Result<String, String> {
    let aad = format!("vahren-burst-resp-v1|{}", resp.request_id);
    let cipher = XChaCha20Poly1305::new(response_key.into());
    let plain = Zeroizing::new(
        cipher
            .decrypt(
                XNonce::from_slice(&resp.nonce),
                Payload {
                    msg: &resp.ciphertext,
                    aad: aad.as_bytes(),
                },
            )
            .map_err(|_| "Burst response authentication failed".to_string())?,
    );
    let text = String::from_utf8(plain.to_vec())
        .map_err(|_| "Invalid UTF-8 in burst response".to_string())?;
    Ok(text)
}

/// Local enclave simulator for offline protocol & adversarial verification tests.
pub struct LocalAttestedEnclave {
    pub image_digest_hex: String,
    pub public_key: TripleHybridPublicKey<MlKem1024Backend>,
    secret_key: TripleHybridSecretKey<MlKem1024Backend>,
}

impl LocalAttestedEnclave {
    pub fn generate(image_digest_hex: &str) -> Result<Self, String> {
        let (public_key, secret_key) = triple_hybrid_keygen::<MlKem1024Backend>()
            .map_err(|e| format!("Enclave X-Wing keygen failed: {e:?}"))?;
        Ok(Self {
            image_digest_hex: image_digest_hex.to_string(),
            public_key,
            secret_key,
        })
    }

    pub fn process_sealed_request<F>(
        &self,
        req: &SealedBurstRequest,
        psk: &PhysicalPsk,
        responder: F,
    ) -> Result<SealedBurstResponse, String>
    where
        F: FnOnce(&str, &str) -> String,
    {
        if req.image_digest_hex != self.image_digest_hex {
            return Err("Image digest mismatch".into());
        }
        let mut session_key =
            triple_hybrid_decaps::<MlKem1024Backend>(&self.secret_key, &req.kem_ciphertext, psk)
                .map_err(|e| format!("Enclave X-Wing decaps failed: {e:?}"))?;
        let aad = format!("vahren-burst-req-v1|{}|{}", req.image_digest_hex, req.request_id);
        let cipher = XChaCha20Poly1305::new((&session_key.0).into());
        let plain = Zeroizing::new(
            cipher
                .decrypt(
                    XNonce::from_slice(&req.nonce),
                    Payload {
                        msg: &req.ciphertext,
                        aad: aad.as_bytes(),
                    },
                )
                .map_err(|_| "Enclave prompt decryption failed".to_string())?,
        );
        session_key.0.zeroize();

        let parsed: BurstPromptPayload = serde_json::from_slice(&plain)
            .map_err(|e| format!("Corrupt burst payload: {e}"))?;

        let resp_key_vec = Zeroizing::new(
            hex::decode(&parsed.response_key_hex).map_err(|_| "Invalid response key hex")?,
        );
        let resp_key_arr: [u8; 32] = resp_key_vec
            .as_slice()
            .try_into()
            .map_err(|_| "Invalid response key length")?;
        let resp_key = Zeroizing::new(resp_key_arr);

        let reply_text = responder(&parsed.prompt, &parsed.context_summary);
        let mut nonce = [0u8; 24];
        OsRng.fill_bytes(&mut nonce);
        let resp_aad = format!("vahren-burst-resp-v1|{}", req.request_id);
        let resp_cipher = XChaCha20Poly1305::new((&*resp_key).into());
        let ciphertext = resp_cipher
            .encrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: reply_text.as_bytes(),
                    aad: resp_aad.as_bytes(),
                },
            )
            .map_err(|_| "Enclave response encryption failed".to_string())?;

        Ok(SealedBurstResponse {
            request_id: req.request_id.clone(),
            nonce,
            ciphertext,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vahren_core::root_trust::{BinaryTransparencyLog, RootAuthority};

    #[test]
    fn burst_ai_enforces_consent_slh_dsa_attestation_and_xwing_confidentiality() {
        let root = RootAuthority::generate().unwrap();
        let root_pk = root.public_key_bytes();
        let enclave = LocalAttestedEnclave::generate("sha256:enclave-v0.4-reproducible").unwrap();
        let leaf = compute_enclave_attestation_leaf(&enclave.image_digest_hex, &enclave.public_key);

        let mut bt_log = BinaryTransparencyLog::new();
        let idx = bt_log.append(leaf);
        let proof = bt_log.issue_proof(idx, &root).unwrap();

        let bundle = EnclaveAttestationBundle {
            image_digest_hex: enclave.image_digest_hex.clone(),
            enclave_public_key: enclave.public_key.clone(),
            transparency_proof: proof,
        };
        let psk = PhysicalPsk([0x5Au8; 32]);

        // 1. Missing explicit per-prompt consent MUST fail before encrypting anything
        assert!(
            seal_burst_prompt(
                ExplicitBurstConsent {
                    user_confirmed_single_prompt: false
                },
                &bundle,
                &root_pk,
                &psk,
                "PRIVATE_PROMPT_NEVER_SENT",
                ""
            )
            .is_err()
        );

        // 2. Forged/swapped enclave public key MUST fail attestation check
        let attacker = LocalAttestedEnclave::generate("sha256:enclave-v0.4-reproducible").unwrap();
        let mut swapped = bundle.clone();
        swapped.enclave_public_key = attacker.public_key;
        assert!(
            seal_burst_prompt(
                ExplicitBurstConsent {
                    user_confirmed_single_prompt: true
                },
                &swapped,
                &root_pk,
                &psk,
                "PRIVATE_PROMPT",
                ""
            )
            .is_err()
        );

        // 3. Valid attested burst round-trip hides prompt completely from relay
        let (req, resp_key) = seal_burst_prompt(
            ExplicitBurstConsent {
                user_confirmed_single_prompt: true,
            },
            &bundle,
            &root_pk,
            &psk,
            "SUPER_PRIVATE_MEDICAL_QUESTION",
            "2024 context",
        )
        .unwrap();
        assert!(
            !req.ciphertext
                .windows(b"SUPER_PRIVATE".len())
                .any(|w| w == b"SUPER_PRIVATE")
        );

        let resp = enclave
            .process_sealed_request(&req, &psk, |p, ctx| {
                format!("Private reflection on ({}) with context [{}]", p.len(), ctx)
            })
            .unwrap();
        let opened = open_burst_response(&resp, &resp_key).unwrap();
        assert!(opened.contains("Private reflection"));
        assert!(opened.contains("2024 context"));
    }
}
