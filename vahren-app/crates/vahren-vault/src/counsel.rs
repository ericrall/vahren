//! Honest Counsel & Clinician Encrypted Handoff Packet (`*.vahren-counsel`).
//!
//! Lets an individual selectively export specific journal entries and attachments into a single
//! Argon2id + `XChaCha20-Poly1305` encrypted handoff file for a licensed attorney or therapist —
//! while embedding an explicit post-*U.S. v. Heppner* Legal Reality Notice clarifying that software
//! encryption protects transit and storage, whereas evidentiary privilege exists ONLY through a
//! genuine attorney-client or clinician-patient relationship.

use std::fs;
use std::path::Path;

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rand::RngCore;
use rand_core::OsRng;
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;
use vahren_core::hybrid_kem::{
    MlKem1024Backend, PhysicalPsk, TripleHybridCiphertext, TripleHybridPublicKey,
    TripleHybridSecretKey, PQ_KEM_ALG_XWING_MLKEM1024, triple_hybrid_decaps, triple_hybrid_encaps,
    triple_hybrid_keygen,
};
use zeroize::Zeroizing;

use crate::crypto::{KdfParams, format_iso_utc};
use crate::store::{EncryptedAttachmentPayload, JournalRecord};
use crate::transfer::{
    base64_decode_std, base64_decode_url_nopad, base64_encode_std, base64_encode_url_nopad,
};

pub const COUNSEL_PACKET_MAGIC: &str = "VHRNCNS1";
pub const COUNSEL_PQ_PACKET_MAGIC: &str = "VHRNCNS2";
pub const COUNSEL_PQ_PUBLIC_CARD_PREFIX: &str = "vahren-pk1:";

pub const LEGAL_REALITY_NOTICE: &str = "LEGAL REALITY NOTICE (post-U.S. v. Heppner, S.D.N.Y. 2026): \
Encryption protects this file in transit and at rest, but software alone NEVER creates attorney-client \
or doctor-patient privilege. Statutory privilege depends strictly on sharing this packet directly with \
your retained licensed legal counsel or healthcare clinician (or a Kovel-engaged specialist working \
under counsel's direction) and keeping the passphrase confidential.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CounselRecipientRole {
    Attorney,
    Clinician,
    Advisor,
}

impl CounselRecipientRole {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Attorney => "attorney",
            Self::Clinician => "clinician",
            Self::Advisor => "advisor",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CounselHandoffEntry {
    pub id: String,
    pub chamber: String,
    pub title: String,
    pub body: String,
    pub created_utc: String,
    pub updated_utc: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CounselHandoffAttachment {
    pub record_id: String,
    pub filename: String,
    pub mime_type: String,
    pub data_hex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CounselHandoffPayload {
    pub sender_note: String,
    pub entries: Vec<CounselHandoffEntry>,
    pub attachments: Vec<CounselHandoffAttachment>,
}

/// On-disk JSON envelope for a `*.vahren-counsel` encrypted handoff file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CounselHandoffEnvelope {
    pub magic: String,
    pub version: u32,
    pub created_at_utc: String,
    pub recipient_role: CounselRecipientRole,
    pub legal_reality_notice: String,
    pub kdf: KdfParams,
    pub salt_hex: String,
    pub nonce_hex: String,
    pub ciphertext_hex: String,
    /// Public BLAKE3 integrity digest over `(version | created_at_utc | role | salt | nonce | ciphertext)`
    /// so sender & counsel can confirm the packet out-of-band.
    pub packet_digest_hex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CounselExportSummary {
    pub packet_path: String,
    pub recipient_role: CounselRecipientRole,
    pub entry_count: usize,
    pub attachment_count: usize,
    pub packet_digest_hex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CounselOpenReport {
    pub created_at_utc: String,
    pub recipient_role: CounselRecipientRole,
    pub legal_reality_notice: String,
    pub sender_note: String,
    pub entry_count: usize,
    pub attachment_count: usize,
    pub output_html_path: String,
    pub packet_digest_hex: String,
}

fn derive_handoff_key(
    passphrase: &str,
    salt: &[u8; 16],
    kdf: KdfParams,
) -> Result<Zeroizing<[u8; 32]>, String> {
    crate::crypto::validate_kdf_params(kdf)?;
    let params = Params::new(kdf.m_cost_kib, kdf.t_cost, kdf.p_cost, Some(32))
        .map_err(|e| format!("Invalid Argon2id parameters: {e}"))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut out = Zeroizing::new([0u8; 32]);
    argon2
        .hash_password_into(passphrase.as_bytes(), salt, &mut *out)
        .map_err(|e| format!("Argon2id derivation failed: {e}"))?;
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn compute_packet_digest(
    version: u32,
    created_at_utc: &str,
    role: CounselRecipientRole,
    legal_reality_notice: &str,
    kdf: KdfParams,
    salt: &[u8],
    nonce: &[u8],
    ciphertext: &[u8],
) -> String {
    let mut h = blake3::Hasher::new();
    h.update(b"VAHREN-COUNSEL-DIGEST-v2|");
    h.update(&version.to_be_bytes());
    h.update(&(created_at_utc.len() as u32).to_be_bytes());
    h.update(created_at_utc.as_bytes());
    h.update(&(role.as_str().len() as u32).to_be_bytes());
    h.update(role.as_str().as_bytes());
    h.update(&(legal_reality_notice.len() as u32).to_be_bytes());
    h.update(legal_reality_notice.as_bytes());
    h.update(&kdf.m_cost_kib.to_be_bytes());
    h.update(&kdf.t_cost.to_be_bytes());
    h.update(&kdf.p_cost.to_be_bytes());
    h.update(salt);
    h.update(nonce);
    h.update(ciphertext);
    hex::encode(h.finalize().as_bytes())
}

fn build_counsel_aad(
    version: u32,
    created_at_utc: &str,
    role: CounselRecipientRole,
    legal_reality_notice: &str,
    kdf: KdfParams,
) -> Vec<u8> {
    let mut aad = Vec::with_capacity(64 + created_at_utc.len() + legal_reality_notice.len());
    aad.extend_from_slice(b"vahren-counsel-v2|");
    aad.extend_from_slice(&version.to_be_bytes());
    aad.extend_from_slice(&(role.as_str().len() as u32).to_be_bytes());
    aad.extend_from_slice(role.as_str().as_bytes());
    aad.extend_from_slice(&(created_at_utc.len() as u32).to_be_bytes());
    aad.extend_from_slice(created_at_utc.as_bytes());
    aad.extend_from_slice(&(legal_reality_notice.len() as u32).to_be_bytes());
    aad.extend_from_slice(legal_reality_notice.as_bytes());
    aad.extend_from_slice(&kdf.m_cost_kib.to_be_bytes());
    aad.extend_from_slice(&kdf.t_cost.to_be_bytes());
    aad.extend_from_slice(&kdf.p_cost.to_be_bytes());
    aad
}

/// Seals selected entries and attachments into a standalone Argon2id + `XChaCha20-Poly1305`
/// encrypted `*.vahren-counsel` envelope.
pub fn seal_counsel_handoff(
    entries: &[JournalRecord],
    attachments: &[EncryptedAttachmentPayload],
    recipient_role: CounselRecipientRole,
    sender_note: &str,
    handoff_passphrase: &str,
    kdf: KdfParams,
    created_at_unix: u64,
) -> Result<CounselHandoffEnvelope, String> {
    if handoff_passphrase.trim().len() < 8 {
        return Err("Handoff passphrase must be at least 8 characters (share it separately by phone or in person).".into());
    }
    if entries.is_empty() {
        return Err("Select at least one entry to include in the counsel handoff packet.".into());
    }

    let created_at_utc = format_iso_utc(created_at_unix);
    let payload = CounselHandoffPayload {
        sender_note: sender_note.trim().to_string(),
        entries: entries
            .iter()
            .map(|r| {
                let rendered_body = crate::chat::decode_chat_thread_body(&r.body)
                    .map(|p| crate::chat::render_chat_thread_markdown(&r.title, &p))
                    .unwrap_or_else(|| r.body.clone());
                let clean_tags: Vec<String> = r
                    .tags
                    .iter()
                    .filter(|t| t.as_str() != crate::chat::CHAT_THREAD_TAG)
                    .cloned()
                    .collect();
                CounselHandoffEntry {
                    id: r.id.clone(),
                    chamber: r.chamber.clone(),
                    title: r.title.clone(),
                    body: rendered_body,
                    created_utc: format_iso_utc(r.created_at),
                    updated_utc: format_iso_utc(r.updated_at),
                    tags: clean_tags,
                }
            })
            .collect(),
        attachments: attachments
            .iter()
            .map(|a| CounselHandoffAttachment {
                record_id: a.meta.record_id.clone(),
                filename: a.meta.filename.clone(),
                mime_type: a.meta.mime_type.clone(),
                data_hex: hex::encode(&a.data),
            })
            .collect(),
    };

    let plain_json = Zeroizing::new(
        serde_json::to_vec(&payload)
            .map_err(|e| format!("Failed serializing counsel payload: {e}"))?,
    );

    let mut salt = [0u8; 16];
    OsRng.fill_bytes(&mut salt);
    let mut nonce = [0u8; 24];
    OsRng.fill_bytes(&mut nonce);

    let key = derive_handoff_key(handoff_passphrase, &salt, kdf)?;
    let aad = build_counsel_aad(1, &created_at_utc, recipient_role, LEGAL_REALITY_NOTICE, kdf);
    let cipher = XChaCha20Poly1305::new((&*key).into());
    let ciphertext = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: plain_json.as_slice(),
                aad: &aad,
            },
        )
        .map_err(|_| "Counsel packet encryption failed".to_string())?;

    let packet_digest_hex = compute_packet_digest(
        1,
        &created_at_utc,
        recipient_role,
        LEGAL_REALITY_NOTICE,
        kdf,
        &salt,
        &nonce,
        &ciphertext,
    );

    Ok(CounselHandoffEnvelope {
        magic: COUNSEL_PACKET_MAGIC.to_string(),
        version: 1,
        created_at_utc,
        recipient_role,
        legal_reality_notice: LEGAL_REALITY_NOTICE.to_string(),
        kdf,
        salt_hex: hex::encode(salt),
        nonce_hex: hex::encode(nonce),
        ciphertext_hex: hex::encode(ciphertext),
        packet_digest_hex,
    })
}

/// Verifies integrity digest and decrypts a `*.vahren-counsel` envelope using the out-of-band passphrase.
pub fn open_counsel_handoff(
    env: &CounselHandoffEnvelope,
    handoff_passphrase: &str,
) -> Result<CounselHandoffPayload, String> {
    if env.magic != COUNSEL_PACKET_MAGIC || env.version != 1 {
        return Err("Unrecognized or unsupported Vahren counsel handoff packet".into());
    }
    let salt_vec = hex::decode(&env.salt_hex).map_err(|_| "Corrupt salt hex".to_string())?;
    let salt: [u8; 16] = salt_vec
        .try_into()
        .map_err(|_| "Invalid salt length".to_string())?;
    let nonce_vec = hex::decode(&env.nonce_hex).map_err(|_| "Corrupt nonce hex".to_string())?;
    let nonce: [u8; 24] = nonce_vec
        .try_into()
        .map_err(|_| "Invalid nonce length".to_string())?;
    let ciphertext =
        hex::decode(&env.ciphertext_hex).map_err(|_| "Corrupt ciphertext hex".to_string())?;

    let expected_digest = compute_packet_digest(
        env.version,
        &env.created_at_utc,
        env.recipient_role,
        &env.legal_reality_notice,
        env.kdf,
        &salt,
        &nonce,
        &ciphertext,
    );
    if expected_digest != env.packet_digest_hex {
        return Err("Packet integrity digest mismatch — file may have been tampered with".into());
    }

    let key = derive_handoff_key(handoff_passphrase, &salt, env.kdf)?;
    let aad = build_counsel_aad(
        env.version,
        &env.created_at_utc,
        env.recipient_role,
        &env.legal_reality_notice,
        env.kdf,
    );
    let cipher = XChaCha20Poly1305::new((&*key).into());
    let plain = Zeroizing::new(
        cipher
            .decrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: &ciphertext,
                    aad: &aad,
                },
            )
            .map_err(|_| "Incorrect handoff passphrase or tampered packet".to_string())?,
    );

    let payload: CounselHandoffPayload = serde_json::from_slice(&plain)
        .map_err(|e| format!("Corrupt counsel payload JSON: {e}"))?;
    Ok(payload)
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Decrypts a `*.vahren-counsel` packet file on disk and renders a self-contained printable HTML
/// reader + extracted attachments folder for the recipient attorney or clinician.
pub fn open_counsel_packet_file_to_dir(
    packet_path: &Path,
    handoff_passphrase: &str,
    dest_dir: &Path,
) -> Result<CounselOpenReport, String> {
    let raw = fs::read_to_string(packet_path)
        .map_err(|e| format!("Failed reading counsel packet: {e}"))?;
    let env: CounselHandoffEnvelope =
        serde_json::from_str(&raw).map_err(|e| format!("Invalid counsel packet JSON: {e}"))?;
    let payload = open_counsel_handoff(&env, handoff_passphrase)?;
    render_counsel_payload_to_dir(
        &payload,
        &env.created_at_utc,
        env.recipient_role,
        &env.legal_reality_notice,
        &env.packet_digest_hex,
        dest_dir,
    )
}

/// Recipient post-quantum public-key identity (`X-Wing`: `FIPS 203 ML-KEM-1024 + X25519`)
/// enabling passphrase-free `VHRNCNS2` `*.vahren-counsel` handoffs.
pub struct CounselPqIdentity {
    secret_key: TripleHybridSecretKey<MlKem1024Backend>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CounselPqIdentityCard {
    pub public_key_card: String,
    pub fingerprint_hex: String,
    pub algorithm: String,
}

impl CounselPqIdentity {
    pub fn generate() -> Result<Self, String> {
        let (_, secret_key) = triple_hybrid_keygen::<MlKem1024Backend>()
            .map_err(|_| "Failed generating post-quantum Counsel identity keypair".to_string())?;
        Ok(Self { secret_key })
    }

    pub fn public_key_card(&self) -> String {
        let wire = self.secret_key.public_key().to_wire_bytes();
        format!("{COUNSEL_PQ_PUBLIC_CARD_PREFIX}{}", base64_encode_url_nopad(&wire))
    }

    pub fn fingerprint_hex(&self) -> String {
        self.secret_key.public_key().fingerprint_hex()
    }

    pub fn card(&self) -> CounselPqIdentityCard {
        CounselPqIdentityCard {
            public_key_card: self.public_key_card(),
            fingerprint_hex: self.fingerprint_hex(),
            algorithm: "X-Wing (FIPS 203 ML-KEM-1024 + X25519)".to_string(),
        }
    }

    pub fn to_secret_b64(&self) -> Zeroizing<String> {
        let raw = self.secret_key.to_secret_bytes();
        Zeroizing::new(base64_encode_std(&raw))
    }

    pub fn from_secret_b64(b64: &str) -> Result<Self, String> {
        let raw = Zeroizing::new(
            base64_decode_std(b64)
                .map_err(|_| "Corrupt stored post-quantum Counsel identity key".to_string())?,
        );
        let secret_key = TripleHybridSecretKey::<MlKem1024Backend>::from_secret_bytes(&raw)
            .map_err(|_| "Invalid post-quantum Counsel identity key bytes".to_string())?;
        Ok(Self { secret_key })
    }

    pub fn parse_public_key_card(
        card: &str,
    ) -> Result<(TripleHybridPublicKey<MlKem1024Backend>, String), String> {
        let trimmed: String = card.chars().filter(|c| !c.is_whitespace()).collect();
        let encoded = trimmed
            .strip_prefix(COUNSEL_PQ_PUBLIC_CARD_PREFIX)
            .ok_or_else(|| {
                format!(
                    "Recipient public key card must start with '{COUNSEL_PQ_PUBLIC_CARD_PREFIX}'."
                )
            })?;
        let raw = base64_decode_url_nopad(encoded)
            .map_err(|_| "Recipient public key card has invalid base64url encoding.".to_string())?;
        let pk = TripleHybridPublicKey::<MlKem1024Backend>::from_wire_bytes(&raw)
            .map_err(|_| "Recipient public key card is not a valid ML-KEM-1024 + X25519 key.".to_string())?;
        let fp = pk.fingerprint_hex();
        Ok((pk, fp))
    }
}

/// On-disk JSON envelope for a passphrase-free post-quantum public-key `VHRNCNS2` `*.vahren-counsel`
/// handoff sealed directly to the recipient's `ML-KEM-1024 + X25519` Public Key Card.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CounselPqHandoffEnvelope {
    pub magic: String,
    pub version: u32,
    pub created_at_utc: String,
    pub recipient_role: CounselRecipientRole,
    pub legal_reality_notice: String,
    pub kem_alg: String,
    pub recipient_fingerprint_hex: String,
    pub x25519_ephemeral_pk_b64: String,
    pub mlkem1024_ct_b64: String,
    pub nonce_hex: String,
    pub ciphertext_hex: String,
    pub packet_digest_hex: String,
}

#[allow(clippy::too_many_arguments)]
fn build_counsel_pq_aad(
    version: u32,
    created_at_utc: &str,
    role: CounselRecipientRole,
    legal_reality_notice: &str,
    kem_alg: &str,
    recipient_fp: &str,
    x25519_eph_pk: &[u8; 32],
    mlkem_ct: &[u8],
) -> Vec<u8> {
    let mut aad = Vec::with_capacity(128 + created_at_utc.len() + legal_reality_notice.len() + mlkem_ct.len());
    aad.extend_from_slice(b"vahren-counsel-pq-v3|");
    aad.extend_from_slice(&version.to_be_bytes());
    aad.extend_from_slice(&(role.as_str().len() as u32).to_be_bytes());
    aad.extend_from_slice(role.as_str().as_bytes());
    aad.extend_from_slice(&(created_at_utc.len() as u32).to_be_bytes());
    aad.extend_from_slice(created_at_utc.as_bytes());
    aad.extend_from_slice(&(legal_reality_notice.len() as u32).to_be_bytes());
    aad.extend_from_slice(legal_reality_notice.as_bytes());
    aad.extend_from_slice(&(kem_alg.len() as u32).to_be_bytes());
    aad.extend_from_slice(kem_alg.as_bytes());
    aad.extend_from_slice(&(recipient_fp.len() as u32).to_be_bytes());
    aad.extend_from_slice(recipient_fp.as_bytes());
    aad.extend_from_slice(x25519_eph_pk);
    aad.extend_from_slice(&(mlkem_ct.len() as u32).to_be_bytes());
    aad.extend_from_slice(mlkem_ct);
    aad
}

#[allow(clippy::too_many_arguments)]
fn compute_pq_packet_digest(
    aad: &[u8],
    nonce: &[u8; 24],
    ciphertext: &[u8],
) -> String {
    let mut h = blake3::Hasher::new();
    h.update(b"VAHREN-COUNSEL-PQ-DIGEST-v3|");
    h.update(&(aad.len() as u32).to_be_bytes());
    h.update(aad);
    h.update(nonce);
    h.update(ciphertext);
    hex::encode(h.finalize().as_bytes())
}

fn build_counsel_payload(
    entries: &[JournalRecord],
    attachments: &[EncryptedAttachmentPayload],
    sender_note: &str,
) -> CounselHandoffPayload {
    CounselHandoffPayload {
        sender_note: sender_note.trim().to_string(),
        entries: entries
            .iter()
            .map(|r| {
                let rendered_body = crate::chat::decode_chat_thread_body(&r.body)
                    .map(|p| crate::chat::render_chat_thread_markdown(&r.title, &p))
                    .unwrap_or_else(|| r.body.clone());
                let clean_tags: Vec<String> = r
                    .tags
                    .iter()
                    .filter(|t| t.as_str() != crate::chat::CHAT_THREAD_TAG)
                    .cloned()
                    .collect();
                CounselHandoffEntry {
                    id: r.id.clone(),
                    chamber: r.chamber.clone(),
                    title: r.title.clone(),
                    body: rendered_body,
                    created_utc: format_iso_utc(r.created_at),
                    updated_utc: format_iso_utc(r.updated_at),
                    tags: clean_tags,
                }
            })
            .collect(),
        attachments: attachments
            .iter()
            .map(|a| CounselHandoffAttachment {
                record_id: a.meta.record_id.clone(),
                filename: a.meta.filename.clone(),
                mime_type: a.meta.mime_type.clone(),
                data_hex: hex::encode(&a.data),
            })
            .collect(),
    }
}

/// Seals selected entries and attachments directly to a recipient's post-quantum `vahren-pk1:...`
/// Public Key Card (`X-Wing`: `FIPS 203 ML-KEM-1024 + X25519` + `XChaCha20-Poly1305`) with zero
/// shared passphrase required.
pub fn seal_counsel_handoff_to_public_key(
    entries: &[JournalRecord],
    attachments: &[EncryptedAttachmentPayload],
    recipient_role: CounselRecipientRole,
    sender_note: &str,
    recipient_public_key_card: &str,
    created_at_unix: u64,
) -> Result<CounselPqHandoffEnvelope, String> {
    if entries.is_empty() {
        return Err("Select at least one entry to include in the counsel handoff packet.".into());
    }
    let (recipient_pk, recipient_fp) =
        CounselPqIdentity::parse_public_key_card(recipient_public_key_card)?;

    let created_at_utc = format_iso_utc(created_at_unix);
    let payload = build_counsel_payload(entries, attachments, sender_note);
    let plain_json = Zeroizing::new(
        serde_json::to_vec(&payload)
            .map_err(|e| format!("Failed serializing counsel payload: {e}"))?,
    );

    let psk = PhysicalPsk([0u8; 32]);
    let (session_key, kem_ct) = triple_hybrid_encaps::<MlKem1024Backend>(&recipient_pk, &psk)
        .map_err(|_| "Post-quantum ML-KEM-1024 encapsulation failed".to_string())?;
    let mlkem_ct_bytes = kem_ct.mlkem_ct_bytes();

    let mut nonce = [0u8; 24];
    OsRng.fill_bytes(&mut nonce);
    let aad = build_counsel_pq_aad(
        3,
        &created_at_utc,
        recipient_role,
        LEGAL_REALITY_NOTICE,
        PQ_KEM_ALG_XWING_MLKEM1024,
        &recipient_fp,
        &kem_ct.x25519_ephemeral_pk,
        &mlkem_ct_bytes,
    );
    let cipher = XChaCha20Poly1305::new((&session_key.0).into());
    let ciphertext = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: plain_json.as_slice(),
                aad: &aad,
            },
        )
        .map_err(|_| "Post-quantum counsel packet encryption failed".to_string())?;
    let packet_digest_hex = compute_pq_packet_digest(&aad, &nonce, &ciphertext);

    Ok(CounselPqHandoffEnvelope {
        magic: COUNSEL_PQ_PACKET_MAGIC.to_string(),
        version: 3,
        created_at_utc,
        recipient_role,
        legal_reality_notice: LEGAL_REALITY_NOTICE.to_string(),
        kem_alg: PQ_KEM_ALG_XWING_MLKEM1024.to_string(),
        recipient_fingerprint_hex: recipient_fp,
        x25519_ephemeral_pk_b64: base64_encode_std(&kem_ct.x25519_ephemeral_pk),
        mlkem1024_ct_b64: base64_encode_std(&mlkem_ct_bytes),
        nonce_hex: hex::encode(nonce),
        ciphertext_hex: hex::encode(ciphertext),
        packet_digest_hex,
    })
}

/// Verifies integrity digest and decapsulates a `VHRNCNS2` post-quantum Counsel handoff packet
/// using the recipient's vault-held `CounselPqIdentity`.
pub fn open_counsel_handoff_with_identity(
    env: &CounselPqHandoffEnvelope,
    identity: &CounselPqIdentity,
) -> Result<CounselHandoffPayload, String> {
    if env.magic != COUNSEL_PQ_PACKET_MAGIC
        || env.version != 3
        || env.kem_alg != PQ_KEM_ALG_XWING_MLKEM1024
    {
        return Err("Unrecognized or unsupported VHRNCNS2 post-quantum counsel handoff packet".into());
    }
    let eph_x: [u8; 32] = base64_decode_std(&env.x25519_ephemeral_pk_b64)
        .ok()
        .and_then(|v| v.try_into().ok())
        .ok_or_else(|| "Corrupt ephemeral X25519 key in counsel packet".to_string())?;
    let mlkem_ct = base64_decode_std(&env.mlkem1024_ct_b64)
        .map_err(|_| "Corrupt ML-KEM-1024 ciphertext base64 in counsel packet".to_string())?;
    let nonce: [u8; 24] = hex::decode(&env.nonce_hex)
        .ok()
        .and_then(|v| v.try_into().ok())
        .ok_or_else(|| "Corrupt nonce hex in counsel packet".to_string())?;
    let ciphertext =
        hex::decode(&env.ciphertext_hex).map_err(|_| "Corrupt ciphertext hex".to_string())?;

    let aad = build_counsel_pq_aad(
        env.version,
        &env.created_at_utc,
        env.recipient_role,
        &env.legal_reality_notice,
        &env.kem_alg,
        &env.recipient_fingerprint_hex,
        &eph_x,
        &mlkem_ct,
    );
    let expected_digest = compute_pq_packet_digest(&aad, &nonce, &ciphertext);
    let provided_digest = env.packet_digest_hex.trim().to_ascii_lowercase();
    let digest_ok = expected_digest.len() == provided_digest.len()
        && bool::from(expected_digest.as_bytes().ct_eq(provided_digest.as_bytes()));
    if !digest_ok {
        return Err("Packet integrity digest mismatch: file may have been tampered with".into());
    }

    let kem_ct = TripleHybridCiphertext::<MlKem1024Backend>::from_parts(eph_x, &mlkem_ct)
        .map_err(|_| "Invalid ML-KEM-1024 ciphertext bytes".to_string())?;
    let session_key =
        triple_hybrid_decaps::<MlKem1024Backend>(&identity.secret_key, &kem_ct, &PhysicalPsk([0u8; 32]))
            .map_err(|_| "Post-quantum decapsulation failed for this recipient identity".to_string())?;

    let cipher = XChaCha20Poly1305::new((&session_key.0).into());
    let plain = Zeroizing::new(
        cipher
            .decrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: &ciphertext,
                    aad: &aad,
                },
            )
            .map_err(|_| {
                "Packet was sealed to a different recipient PQ Public Key Card or has been tampered with."
                    .to_string()
            })?,
    );
    serde_json::from_slice::<CounselHandoffPayload>(&plain)
        .map_err(|e| format!("Corrupt counsel payload JSON: {e}"))
}

/// Opens a `VHRNCNS2` post-quantum `*.vahren-counsel` file using `identity` and renders a
/// self-contained printable HTML reader + extracted attachments directory.
pub fn open_counsel_pq_packet_file_to_dir(
    packet_path: &Path,
    identity: &CounselPqIdentity,
    dest_dir: &Path,
) -> Result<CounselOpenReport, String> {
    let raw = fs::read_to_string(packet_path)
        .map_err(|e| format!("Failed reading counsel packet: {e}"))?;
    let env: CounselPqHandoffEnvelope = serde_json::from_str(&raw)
        .map_err(|e| format!("Invalid VHRNCNS2 counsel packet JSON: {e}"))?;
    let payload = open_counsel_handoff_with_identity(&env, identity)?;
    render_counsel_payload_to_dir(
        &payload,
        &env.created_at_utc,
        env.recipient_role,
        &env.legal_reality_notice,
        &env.packet_digest_hex,
        dest_dir,
    )
}

fn render_counsel_payload_to_dir(
    payload: &CounselHandoffPayload,
    created_at_utc: &str,
    recipient_role: CounselRecipientRole,
    legal_reality_notice: &str,
    packet_digest_hex: &str,
    dest_dir: &Path,
) -> Result<CounselOpenReport, String> {
    fs::create_dir_all(dest_dir).map_err(|e| format!("Failed creating output dir: {e}"))?;
    let att_dir = dest_dir.join("attachments");
    if !payload.attachments.is_empty() {
        fs::create_dir_all(&att_dir)
            .map_err(|e| format!("Failed creating attachments dir: {e}"))?;
    }

    let mut att_links = Vec::new();
    for (idx, att) in payload.attachments.iter().enumerate() {
        let safe_name: String = att
            .filename
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || matches!(c, '.' | '-' | '_') {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let out_name = format!("{:02}_{}", idx + 1, safe_name);
        let bytes = hex::decode(&att.data_hex)
            .map_err(|_| format!("Corrupt attachment bytes for {}", att.filename))?;
        fs::write(att_dir.join(&out_name), &bytes)
            .map_err(|e| format!("Failed writing attachment {out_name}: {e}"))?;
        att_links.push((att.record_id.clone(), out_name, att.filename.clone(), bytes.len()));
    }

    let mut entries_html = String::new();
    for e in &payload.entries {
        let mut att_html = String::new();
        for (rid, disk_name, orig_name, sz) in &att_links {
            if rid == &e.id {
                att_html.push_str(&format!(
                    "<li><a href=\"attachments/{}\">{}</a> ({} bytes)</li>",
                    escape_html(disk_name),
                    escape_html(orig_name),
                    sz
                ));
            }
        }
        let att_block = if att_html.is_empty() {
            String::new()
        } else {
            format!("<h4>Attached Files</h4><ul>{att_html}</ul>")
        };
        entries_html.push_str(&format!(
            "<article style=\"margin:20px 0;padding:18px;border:1px solid #d7cfc2;border-radius:10px;background:#fffdf9;\">\
             <h2 style=\"margin:0 0 6px;\">{}</h2>\
             <div style=\"font-size:12px;color:#665e54;margin-bottom:12px;\">Created: {} · Updated: {}</div>\
             <pre style=\"white-space:pre-wrap;font-family:Georgia,serif;font-size:15px;line-height:1.65;margin:0;\">{}</pre>\
             {}\
             </article>",
            escape_html(&e.title),
            escape_html(&e.created_utc),
            escape_html(&e.updated_utc),
            escape_html(&e.body),
            att_block
        ));
    }

    let sender_block = if payload.sender_note.is_empty() {
        String::new()
    } else {
        format!(
            "<div style=\"margin:14px 0;padding:14px;background:#f4efe6;border-left:4px solid #9a7438;\"><strong>Note from sender:</strong> {}</div>",
            escape_html(&payload.sender_note)
        )
    };

    let html = format!(
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <title>Vahren: Confidential {} Handoff</title></head>\
         <body style=\"max-width:780px;margin:32px auto;padding:0 20px;font-family:-apple-system,BlinkMacSystemFont,sans-serif;color:#1f1c18;background:#faf7f2;\">\
         <h1>Confidential {} Handoff Packet</h1>\
         <p style=\"font-size:13px;color:#5f584f;\">Sealed: {} · BLAKE3 Digest: <code>{}</code></p>\
         <div style=\"padding:12px 14px;border:1px solid #cbbda6;border-radius:8px;background:#f5efe4;font-size:12.5px;line-height:1.55;\">{}</div>\
         {}{}\
         </body></html>",
        escape_html(recipient_role.as_str()),
        escape_html(recipient_role.as_str()),
        escape_html(created_at_utc),
        escape_html(packet_digest_hex),
        escape_html(legal_reality_notice),
        sender_block,
        entries_html
    );

    let html_path = dest_dir.join("Counsel-Handoff.html");
    fs::write(&html_path, html)
        .map_err(|e| format!("Failed writing Counsel-Handoff.html: {e}"))?;

    Ok(CounselOpenReport {
        created_at_utc: created_at_utc.to_string(),
        recipient_role,
        legal_reality_notice: legal_reality_notice.to_string(),
        sender_note: payload.sender_note.clone(),
        entry_count: payload.entries.len(),
        attachment_count: payload.attachments.len(),
        output_html_path: html_path.display().to_string(),
        packet_digest_hex: packet_digest_hex.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{AttachmentMeta, RecordFate};
    use tempfile::tempdir;

    #[test]
    fn counsel_packet_roundtrips_attachments_and_rejects_tampering() {
        let rec = JournalRecord {
            id: "rec-1".into(),
            chamber: "inner-hearth".into(),
            title: "Timeline for Counsel".into(),
            body: "Factual sequence of events prepared strictly for my attorney.".into(),
            created_at: 1_796_900_000,
            updated_at: 1_796_900_100,
            fate: RecordFate::Incinerate,
            pbee_sealed: false,
            reflections: vec![],
            tags: vec!["legal".into()],
            trashed_at: None,
        };
        let att = EncryptedAttachmentPayload {
            meta: AttachmentMeta {
                id: "att-1".into(),
                record_id: "rec-1".into(),
                chamber: "inner-hearth".into(),
                filename: "contract.pdf".into(),
                mime_type: "application/pdf".into(),
                size_bytes: 16,
                created_at: 1_796_900_050,
            },
            data: b"%PDF-1.4\nEXHIBIT".to_vec(),
        };

        let env = seal_counsel_handoff(
            &[rec],
            &[att],
            CounselRecipientRole::Attorney,
            "Prepared at your request under our engagement letter.",
            "shared-by-phone-2026",
            KdfParams::fast_for_tests(),
            1_796_900_200,
        )
        .expect("seal counsel packet");

        assert!(env.legal_reality_notice.contains("Heppner"));
        assert!(open_counsel_handoff(&env, "wrong-passphrase").is_err());

        let mut tampered = env.clone();
        let flipped = if tampered.ciphertext_hex.starts_with("ff") {
            "00"
        } else {
            "ff"
        };
        tampered.ciphertext_hex.replace_range(0..2, flipped);
        assert!(open_counsel_handoff(&tampered, "shared-by-phone-2026").is_err());

        let dir = tempdir().unwrap();
        let pkt = dir.path().join("handoff.vahren-counsel");
        fs::write(&pkt, serde_json::to_string_pretty(&env).unwrap()).unwrap();
        let out_dir = dir.path().join("opened");
        let report =
            open_counsel_packet_file_to_dir(&pkt, "shared-by-phone-2026", &out_dir).unwrap();
        assert_eq!(report.entry_count, 1);
        assert_eq!(report.attachment_count, 1);
        let html = fs::read_to_string(&report.output_html_path).unwrap();
        assert!(html.contains("Timeline for Counsel"));
        assert!(html.contains("Heppner"));
        assert_eq!(
            fs::read(out_dir.join("attachments/01_contract.pdf")).unwrap(),
            b"%PDF-1.4\nEXHIBIT"
        );
    }

    #[test]
    fn counsel_pq_vhrncns2_public_key_handoff_roundtrips_and_rejects_wrong_identity_or_tamper() {
        let attorney_id = CounselPqIdentity::generate().unwrap();
        let wrong_attorney_id = CounselPqIdentity::generate().unwrap();
        let pub_card = attorney_id.public_key_card();
        assert!(pub_card.starts_with(COUNSEL_PQ_PUBLIC_CARD_PREFIX));
        assert_eq!(attorney_id.fingerprint_hex().len(), 16);

        // Secret serialization roundtrip (for encrypted vault config persistence)
        let restored = CounselPqIdentity::from_secret_b64(&attorney_id.to_secret_b64()).unwrap();
        assert_eq!(restored.fingerprint_hex(), attorney_id.fingerprint_hex());
        assert_eq!(restored.public_key_card(), pub_card);

        let rec = JournalRecord {
            id: "rec-pq-1".into(),
            chamber: "inner-hearth".into(),
            title: "Privileged Legal Memo".into(),
            body: "No shared SMS passphrase needed; sealed directly to counsel's ML-KEM-1024 + X25519 key.".into(),
            created_at: 1_797_900_000,
            updated_at: 1_797_900_100,
            fate: RecordFate::Incinerate,
            pbee_sealed: false,
            reflections: vec![],
            tags: vec!["counsel".into()],
            trashed_at: None,
        };
        let env = seal_counsel_handoff_to_public_key(
            &[rec],
            &[],
            CounselRecipientRole::Attorney,
            "Sealed to your verified Vahren PQ card.",
            &pub_card,
            1_797_900_200,
        )
        .expect("seal VHRNCNS2 PQ counsel packet");

        assert_eq!(env.magic, COUNSEL_PQ_PACKET_MAGIC);
        assert_eq!(env.version, 3);
        assert_eq!(env.recipient_fingerprint_hex, attorney_id.fingerprint_hex());
        assert!(env.legal_reality_notice.contains("Heppner"));

        // Wrong recipient identity MUST fail cleanly
        assert!(open_counsel_handoff_with_identity(&env, &wrong_attorney_id).is_err());

        // Tampered ciphertext MUST fail digest/AEAD check
        let mut tampered = env.clone();
        let flip = if tampered.ciphertext_hex.starts_with("aa") { "bb" } else { "aa" };
        tampered.ciphertext_hex.replace_range(0..2, flip);
        assert!(open_counsel_handoff_with_identity(&tampered, &restored).is_err());

        // Intended recipient opens file to self-contained HTML cleanly
        let dir = tempdir().unwrap();
        let pkt = dir.path().join("handoff-pq.vahren-counsel");
        fs::write(&pkt, serde_json::to_string_pretty(&env).unwrap()).unwrap();
        let out_dir = dir.path().join("opened-pq");
        let report = open_counsel_pq_packet_file_to_dir(&pkt, &restored, &out_dir).unwrap();
        assert_eq!(report.entry_count, 1);
        let html = fs::read_to_string(&report.output_html_path).unwrap();
        assert!(html.contains("Privileged Legal Memo"));
        assert!(html.contains("ML-KEM-1024 + X25519"));
    }
}
