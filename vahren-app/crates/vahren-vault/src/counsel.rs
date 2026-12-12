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
use zeroize::Zeroize;

use crate::crypto::{KdfParams, format_iso_utc};
use crate::store::{EncryptedAttachmentPayload, JournalRecord};

pub const COUNSEL_PACKET_MAGIC: &str = "VHRNCNS1";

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

fn derive_handoff_key(passphrase: &str, salt: &[u8; 16], kdf: KdfParams) -> Result<[u8; 32], String> {
    let params = Params::new(kdf.m_cost_kib, kdf.t_cost, kdf.p_cost, Some(32))
        .map_err(|e| format!("Invalid Argon2id parameters: {e}"))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut out = [0u8; 32];
    argon2
        .hash_password_into(passphrase.as_bytes(), salt, &mut out)
        .map_err(|e| format!("Argon2id derivation failed: {e}"))?;
    Ok(out)
}

fn compute_packet_digest(
    version: u32,
    created_at_utc: &str,
    role: CounselRecipientRole,
    salt: &[u8],
    nonce: &[u8],
    ciphertext: &[u8],
) -> String {
    let mut h = blake3::Hasher::new();
    h.update(b"VAHREN-COUNSEL-DIGEST-v1|");
    h.update(&version.to_be_bytes());
    h.update(created_at_utc.as_bytes());
    h.update(b"|");
    h.update(role.as_str().as_bytes());
    h.update(salt);
    h.update(nonce);
    h.update(ciphertext);
    hex::encode(h.finalize().as_bytes())
}

fn build_counsel_aad(created_at_utc: &str, role: CounselRecipientRole) -> Vec<u8> {
    format!("vahren-counsel-v1|{}|{}", role.as_str(), created_at_utc).into_bytes()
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
            .map(|r| CounselHandoffEntry {
                id: r.id.clone(),
                chamber: r.chamber.clone(),
                title: r.title.clone(),
                body: r.body.clone(),
                created_utc: format_iso_utc(r.created_at),
                updated_utc: format_iso_utc(r.updated_at),
                tags: r.tags.clone(),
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

    let mut plain_json = serde_json::to_vec(&payload)
        .map_err(|e| format!("Failed serializing counsel payload: {e}"))?;

    let mut salt = [0u8; 16];
    OsRng.fill_bytes(&mut salt);
    let mut nonce = [0u8; 24];
    OsRng.fill_bytes(&mut nonce);

    let mut key = derive_handoff_key(handoff_passphrase, &salt, kdf)?;
    let aad = build_counsel_aad(&created_at_utc, recipient_role);
    let cipher = XChaCha20Poly1305::new((&key).into());
    let ciphertext = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: &plain_json,
                aad: &aad,
            },
        )
        .map_err(|_| "Counsel packet encryption failed".to_string())?;
    plain_json.zeroize();
    key.zeroize();

    let packet_digest_hex =
        compute_packet_digest(1, &created_at_utc, recipient_role, &salt, &nonce, &ciphertext);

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
        &salt,
        &nonce,
        &ciphertext,
    );
    if expected_digest != env.packet_digest_hex {
        return Err("Packet integrity digest mismatch — file may have been tampered with".into());
    }

    let mut key = derive_handoff_key(handoff_passphrase, &salt, env.kdf)?;
    let aad = build_counsel_aad(&env.created_at_utc, env.recipient_role);
    let cipher = XChaCha20Poly1305::new((&key).into());
    let mut plain = cipher
        .decrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: &ciphertext,
                aad: &aad,
            },
        )
        .map_err(|_| "Incorrect handoff passphrase or tampered packet".to_string())?;
    key.zeroize();

    let payload: CounselHandoffPayload = serde_json::from_slice(&plain)
        .map_err(|e| format!("Corrupt counsel payload JSON: {e}"))?;
    plain.zeroize();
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
         <title>Vahren — Confidential {} Handoff</title></head>\
         <body style=\"max-width:780px;margin:32px auto;padding:0 20px;font-family:-apple-system,BlinkMacSystemFont,sans-serif;color:#1f1c18;background:#faf7f2;\">\
         <h1>Confidential {} Handoff Packet</h1>\
         <p style=\"font-size:13px;color:#5f584f;\">Sealed: {} · BLAKE3 Digest: <code>{}</code></p>\
         <div style=\"padding:12px 14px;border:1px solid #cbbda6;border-radius:8px;background:#f5efe4;font-size:12.5px;line-height:1.55;\">{}</div>\
         {}{}\
         </body></html>",
        escape_html(env.recipient_role.as_str()),
        escape_html(env.recipient_role.as_str()),
        escape_html(&env.created_at_utc),
        escape_html(&env.packet_digest_hex),
        escape_html(&env.legal_reality_notice),
        sender_block,
        entries_html
    );

    let html_path = dest_dir.join("Counsel-Handoff.html");
    fs::write(&html_path, html)
        .map_err(|e| format!("Failed writing Counsel-Handoff.html: {e}"))?;

    Ok(CounselOpenReport {
        created_at_utc: env.created_at_utc,
        recipient_role: env.recipient_role,
        legal_reality_notice: env.legal_reality_notice,
        sender_note: payload.sender_note,
        entry_count: payload.entries.len(),
        attachment_count: payload.attachments.len(),
        output_html_path: html_path.display().to_string(),
        packet_digest_hex: env.packet_digest_hex,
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
}
