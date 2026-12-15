//! Confidence-inspiring Zero-Trust Backup Key envelope (`VHRNICBK1`) and self-contained offline
//! Trust & Recovery Card (`Vahren-Backup-Key.html`) for `iCloud Drive / Vahren/` (`v0.10.0`).
//!
//! Security & sovereignty invariants:
//! - Wraps the Real vault's 64-byte root key bundle (`primary_root || secondary_root`) independently
//!   of Header Slot 0 (Vault Backup Password) and Header Slot 2 (24-word Paper Backup Key), so
//!   enabling, switching, or revoking a cloud Backup Key never invalidates existing passwords or
//!   printed recovery sheets.
//! - **Mode A (`IcloudKeychainE2ee`):** Random 256-bit wrapping key `K_kc` lives strictly inside
//!   Apple's end-to-end encrypted iCloud Keychain (`kSecAttrSynchronizable = YES`), never in
//!   iCloud Drive. Standard iCloud Drive holds zero readable key material.
//! - **Mode B (`Split2Of2ZeroApple`):** Zero Apple Keychain dependency. Derives the wrapping key
//!   from a 256-bit CSPRNG Cloud Half (stored in `Vahren-Backup-Key.vahren-key`) combined via
//!   `BLAKE3` keyed hash with a 160-bit CSPRNG Personal Half (`VHRN-K2-...` in Crockford Base32
//!   with a 16-bit BLAKE3 typo checksum) saved by the user in a password manager or wallet card.
//! - **Offline Trust Card (`Vahren-Backup-Key.html`):** Zero plaintext secrets, strict
//!   `default-src 'none'` CSP, zero external network loads.
//! - Travel Decoy vaults are structurally barred (`VaultMode::Real` only).

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rand::RngCore;
use rand_core::OsRng;
use serde::{Deserialize, Serialize};
use vahren_vault::SanctuaryVault;
use vahren_vault::crypto::{VaultMode, format_iso_utc};
use vahren_vault::store::CloudBackupKeyMode;
use zeroize::{Zeroize, Zeroizing};

/// Encrypted Backup Key envelope filename stored inside `iCloud Drive / Vahren/`.
pub const BACKUP_KEY_FILENAME: &str = "Vahren-Backup-Key.vahren-key";

/// Self-contained offline Trust & Recovery Card filename stored inside `iCloud Drive / Vahren/`.
pub const TRUST_CARD_FILENAME: &str = "Vahren-Backup-Key.html";

/// Envelope version magic bound into AEAD AAD.
pub const BACKUP_KEY_FORMAT_V1: &str = "VHRNICBK1";

/// Human-friendly prefix for Mode B Personal Half recovery codes.
pub const SPLIT_CODE_PREFIX: &str = "VHRN-K2-";

const MAX_KEY_FILE_BYTES: usize = 64 * 1024;
const CROCKFORD_ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudBackupKeyEnvelope {
    pub format: String,
    pub mode: CloudBackupKeyMode,
    pub key_id: String,
    pub vault_fingerprint: String,
    pub created_at_utc: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cloud_half_hex: Option<String>,
    pub nonce_hex: String,
    pub wrapped_roots_hex: String,
}

fn mode_tag(mode: CloudBackupKeyMode) -> &'static str {
    match mode {
        CloudBackupKeyMode::IcloudKeychainE2ee => "icloud_keychain_e2ee",
        CloudBackupKeyMode::Split2Of2ZeroApple => "split_2_of_2_zero_apple",
    }
}

fn build_envelope_aad(mode: CloudBackupKeyMode, key_id: &str, vault_fingerprint: &str) -> Vec<u8> {
    format!(
        "vahren-cloud-backup-key-v1|{}|{}|{}",
        mode_tag(mode),
        key_id,
        vault_fingerprint
    )
    .into_bytes()
}

fn compute_vault_fingerprint(primary_root: &[u8; 32], secondary_root: &[u8; 32]) -> String {
    let mut h = blake3::Hasher::new();
    h.update(b"VAHREN-VAULT-FP-v1|");
    h.update(primary_root);
    h.update(secondary_root);
    hex::encode(&h.finalize().as_bytes()[..6])
}

fn now_iso_utc() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format_iso_utc(secs)
}

fn compute_split_checksum(personal_half: &[u8; 20]) -> [u8; 2] {
    let mut h = blake3::Hasher::new();
    h.update(b"VAHREN-SPLIT-HALF-CHK-v1|");
    h.update(personal_half);
    let out = h.finalize();
    [out.as_bytes()[0], out.as_bytes()[1]]
}

fn derive_split_wrapping_key(cloud_half: &[u8; 32], personal_half: &[u8; 20]) -> Zeroizing<[u8; 32]> {
    let mut h = blake3::Hasher::new_keyed(cloud_half);
    h.update(b"VAHREN-SPLIT-BACKUP-KEY-v1|");
    h.update(personal_half);
    Zeroizing::new(*h.finalize().as_bytes())
}

/// Encodes 20 random bytes (160 bits) + 2-byte BLAKE3 checksum into a typo-resistant Crockford
/// Base32 code (`VHRN-K2-XXXXXX-XXXXXX-XXXXXX-XXXXXX-XXXXXX-XXXXXX`).
pub fn encode_personal_half_code(personal_half: &[u8; 20]) -> Zeroizing<String> {
    let chk = compute_split_checksum(personal_half);
    let mut raw22 = [0u8; 22];
    raw22[..20].copy_from_slice(personal_half);
    raw22[20..22].copy_from_slice(&chk);

    // 22 bytes = 176 bits -> 36 x 5-bit symbols (180 bits; bottom 4 bits zero-padded)
    let mut chars = Vec::with_capacity(36);
    let mut bit_buf: u32 = 0;
    let mut bits_in_buf: u32 = 0;
    for &b in &raw22 {
        bit_buf = (bit_buf << 8) | (b as u32);
        bits_in_buf += 8;
        while bits_in_buf >= 5 {
            bits_in_buf -= 5;
            let idx = ((bit_buf >> bits_in_buf) & 0x1F) as usize;
            chars.push(CROCKFORD_ALPHABET[idx] as char);
        }
    }
    if bits_in_buf > 0 {
        let idx = ((bit_buf << (5 - bits_in_buf)) & 0x1F) as usize;
        chars.push(CROCKFORD_ALPHABET[idx] as char);
    }
    raw22.zeroize();
    debug_assert_eq!(chars.len(), 36);

    let mut out = String::with_capacity(SPLIT_CODE_PREFIX.len() + 36 + 5);
    out.push_str(SPLIT_CODE_PREFIX);
    for (i, ch) in chars.iter().enumerate() {
        if i > 0 && i % 6 == 0 {
            out.push('-');
        }
        out.push(*ch);
    }
    Zeroizing::new(out)
}

fn crockford_decode_char(ch: char) -> Option<u8> {
    let upper = ch.to_ascii_uppercase();
    let norm = match upper {
        'O' => '0',
        'I' | 'L' => '1',
        other => other,
    };
    CROCKFORD_ALPHABET
        .iter()
        .position(|&b| b as char == norm)
        .map(|i| i as u8)
}

/// Validates and decodes a `VHRN-K2-...` Personal Half code, rejecting typos via 16-bit BLAKE3 checksum.
pub fn parse_personal_half_code(input: &str) -> Result<Zeroizing<[u8; 20]>, String> {
    let alnum: String = input
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '-' | '_' | ':'))
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let stripped = alnum.strip_prefix("VHRNK2").unwrap_or(&alnum);
    let clean: Vec<char> = stripped.chars().collect();

    if clean.len() != 36 {
        return Err(format!(
            "Personal Half code should have 36 characters after VHRN-K2- (received {}).",
            clean.len()
        ));
    }

    let mut raw22 = [0u8; 22];
    let mut bit_buf: u32 = 0;
    let mut bits_in_buf: u32 = 0;
    let mut byte_idx = 0usize;

    for (pos, &ch) in clean.iter().enumerate() {
        let val = crockford_decode_char(ch).ok_or_else(|| {
            format!(
                "Unrecognized character '{}' at position {} of Personal Half code.",
                ch,
                pos + 1
            )
        })?;
        bit_buf = (bit_buf << 5) | (val as u32);
        bits_in_buf += 5;
        if bits_in_buf >= 8 {
            bits_in_buf -= 8;
            if byte_idx < 22 {
                raw22[byte_idx] = ((bit_buf >> bits_in_buf) & 0xFF) as u8;
                byte_idx += 1;
            }
        }
    }

    // Verify remaining 4 trailing pad bits are strictly zero
    let pad_mask = (1u32 << bits_in_buf) - 1;
    if byte_idx != 22 || (bit_buf & pad_mask) != 0 {
        raw22.zeroize();
        return Err("Personal Half code framing is invalid. Please double-check every character.".into());
    }

    let mut personal_half = Zeroizing::new([0u8; 20]);
    personal_half.copy_from_slice(&raw22[..20]);
    let expected_chk = compute_split_checksum(&personal_half);
    let got_chk = [raw22[20], raw22[21]];
    raw22.zeroize();

    if got_chk != expected_chk {
        return Err(
            "Personal Half checksum mismatch. Please double-check for a typo in your VHRN-K2 code."
                .into(),
        );
    }
    Ok(personal_half)
}

fn extract_real_roots(vault: &SanctuaryVault) -> Result<(Zeroizing<[u8; 64]>, String), String> {
    vault.with_unlocked_keys(|keys| {
        if keys.mode != VaultMode::Real {
            return Err("iCloud Backup Key is structurally disabled in Travel Decoy mode.".into());
        }
        let mut bundle = Zeroizing::new([0u8; 64]);
        bundle[..32].copy_from_slice(&keys.primary_root);
        bundle[32..].copy_from_slice(&keys.secondary_root);
        let fp = compute_vault_fingerprint(&keys.primary_root, &keys.secondary_root);
        Ok((bundle, fp))
    })
}

fn seal_envelope_with_key(
    mode: CloudBackupKeyMode,
    vault_fingerprint: String,
    cloud_half_hex: Option<String>,
    wrapping_key: &[u8; 32],
    roots_64: &[u8; 64],
) -> Result<CloudBackupKeyEnvelope, String> {
    let mut id_bytes = [0u8; 8];
    OsRng.fill_bytes(&mut id_bytes);
    let key_id = hex::encode(id_bytes);

    let mut nonce = [0u8; 24];
    OsRng.fill_bytes(&mut nonce);

    let aad = build_envelope_aad(mode, &key_id, &vault_fingerprint);
    let cipher = XChaCha20Poly1305::new(wrapping_key.into());
    let wrapped = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: roots_64.as_slice(),
                aad: &aad,
            },
        )
        .map_err(|_| "Failed encrypting cloud Backup Key envelope".to_string())?;

    Ok(CloudBackupKeyEnvelope {
        format: BACKUP_KEY_FORMAT_V1.to_string(),
        mode,
        key_id,
        vault_fingerprint,
        created_at_utc: now_iso_utc(),
        cloud_half_hex,
        nonce_hex: hex::encode(nonce),
        wrapped_roots_hex: hex::encode(wrapped),
    })
}

fn open_envelope_with_key(
    env: &CloudBackupKeyEnvelope,
    expected_mode: CloudBackupKeyMode,
    wrapping_key: &[u8; 32],
) -> Result<Zeroizing<[u8; 64]>, String> {
    if env.format != BACKUP_KEY_FORMAT_V1 {
        return Err(format!("Unsupported Backup Key envelope format: {}", env.format));
    }
    if env.mode != expected_mode {
        return Err("Backup Key mode mismatch.".into());
    }
    let nonce_vec =
        hex::decode(&env.nonce_hex).map_err(|_| "Corrupt Backup Key nonce hex".to_string())?;
    let nonce: [u8; 24] = nonce_vec
        .try_into()
        .map_err(|_| "Invalid Backup Key nonce length".to_string())?;
    let ct = hex::decode(&env.wrapped_roots_hex)
        .map_err(|_| "Corrupt Backup Key ciphertext hex".to_string())?;
    if ct.len() != 64 + 16 {
        return Err("Invalid Backup Key ciphertext length".into());
    }

    let aad = build_envelope_aad(env.mode, &env.key_id, &env.vault_fingerprint);
    let cipher = XChaCha20Poly1305::new(wrapping_key.into());
    let mut plain = cipher
        .decrypt(XNonce::from_slice(&nonce), Payload { msg: &ct, aad: &aad })
        .map_err(|_| {
            "Backup Key authentication failed (wrong unlock key or tampered key file).".to_string()
        })?;

    if plain.len() != 64 {
        plain.zeroize();
        return Err("Corrupt unwrapped root length".into());
    }
    let mut out = Zeroizing::new([0u8; 64]);
    out.copy_from_slice(&plain);
    plain.zeroize();

    // Verify unwrapped roots match the envelope's vault fingerprint
    let mut p = [0u8; 32];
    let mut s = [0u8; 32];
    p.copy_from_slice(&out[..32]);
    s.copy_from_slice(&out[32..]);
    let actual_fp = compute_vault_fingerprint(&p, &s);
    p.zeroize();
    s.zeroize();
    if actual_fp != env.vault_fingerprint {
        return Err("Backup Key vault fingerprint verification failed.".into());
    }
    Ok(out)
}

/// Mode A (`IcloudKeychainE2ee`): seals the Real vault's 64-byte roots under a fresh random 32B
/// `K_kc` (to be stored exclusively in Apple E2EE iCloud Keychain, never inside iCloud Drive).
pub fn seal_keychain_backup_key(
    vault: &SanctuaryVault,
) -> Result<(CloudBackupKeyEnvelope, Zeroizing<[u8; 32]>), String> {
    let (roots, fp) = extract_real_roots(vault)?;
    let mut kek = Zeroizing::new([0u8; 32]);
    OsRng.fill_bytes(&mut *kek);
    let env = seal_envelope_with_key(
        CloudBackupKeyMode::IcloudKeychainE2ee,
        fp,
        None,
        &kek,
        &roots,
    )?;
    Ok((env, kek))
}

/// Mode A unwrap: authenticates & decrypts the 64-byte vault roots using `K_kc` read from Apple
/// E2EE iCloud Keychain.
pub fn open_keychain_backup_key(
    env: &CloudBackupKeyEnvelope,
    kek: &[u8; 32],
) -> Result<Zeroizing<[u8; 64]>, String> {
    open_envelope_with_key(env, CloudBackupKeyMode::IcloudKeychainE2ee, kek)
}

/// Mode B (`Split2Of2ZeroApple`): seals the Real vault's 64-byte roots using a 256-bit CSPRNG
/// Cloud Half (stored in `Vahren-Backup-Key.vahren-key`) + 160-bit CSPRNG Personal Half
/// (`VHRN-K2-...`) held separately by the user. Zero Apple Keychain dependency.
pub fn seal_split_backup_key(
    vault: &SanctuaryVault,
) -> Result<(CloudBackupKeyEnvelope, Zeroizing<String>), String> {
    let (roots, fp) = extract_real_roots(vault)?;
    let mut cloud_half = Zeroizing::new([0u8; 32]);
    OsRng.fill_bytes(&mut *cloud_half);
    let mut personal_half = Zeroizing::new([0u8; 20]);
    OsRng.fill_bytes(&mut *personal_half);

    let wrap_key = derive_split_wrapping_key(&cloud_half, &personal_half);
    let code = encode_personal_half_code(&personal_half);
    let env = seal_envelope_with_key(
        CloudBackupKeyMode::Split2Of2ZeroApple,
        fp,
        Some(hex::encode(*cloud_half)),
        &wrap_key,
        &roots,
    )?;
    Ok((env, code))
}

/// Mode B unwrap: combines the Cloud Half inside `Vahren-Backup-Key.vahren-key` with the user's
/// `VHRN-K2-...` Personal Half to authenticate & unwrap the 64-byte vault roots.
pub fn open_split_backup_key(
    env: &CloudBackupKeyEnvelope,
    personal_half_code: &str,
) -> Result<Zeroizing<[u8; 64]>, String> {
    if env.mode != CloudBackupKeyMode::Split2Of2ZeroApple {
        return Err("This Backup Key is protected by Apple iCloud Keychain, not a 2-of-2 Split Code.".into());
    }
    let cloud_hex = env
        .cloud_half_hex
        .as_deref()
        .ok_or_else(|| "Split Backup Key envelope is missing its Cloud Half.".to_string())?;
    let cloud_vec =
        hex::decode(cloud_hex).map_err(|_| "Corrupt Cloud Half hex in Backup Key.".to_string())?;
    let cloud_half: [u8; 32] = cloud_vec
        .try_into()
        .map_err(|_| "Invalid Cloud Half length in Backup Key.".to_string())?;
    let personal_half = parse_personal_half_code(personal_half_code)?;
    let wrap_key = derive_split_wrapping_key(&cloud_half, &personal_half);
    open_envelope_with_key(env, CloudBackupKeyMode::Split2Of2ZeroApple, &wrap_key)
}

fn write_atomic_private(dest: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = dest
        .parent()
        .ok_or_else(|| format!("Destination missing parent folder: {}", dest.display()))?;
    fs::create_dir_all(parent)
        .map_err(|e| format!("Failed creating folder {}: {e}", parent.display()))?;
    let name = dest
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("backup-key");
    let mut rand_bytes = [0u8; 8];
    OsRng.fill_bytes(&mut rand_bytes);
    let tmp = parent.join(format!(".{name}.tmp-{}", hex::encode(rand_bytes)));

    let res = (|| -> Result<(), String> {
        let mut f = File::create(&tmp)
            .map_err(|e| format!("Failed creating temp file {}: {e}", tmp.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = f.set_permissions(fs::Permissions::from_mode(0o600));
        }
        f.write_all(bytes)
            .map_err(|e| format!("Failed writing temp file {}: {e}", tmp.display()))?;
        f.sync_all()
            .map_err(|e| format!("Failed flushing temp file {}: {e}", tmp.display()))?;
        Ok(())
    })();
    if let Err(err) = res {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    if let Err(e) = fs::rename(&tmp, dest) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("Failed atomically writing {}: {e}", dest.display()));
    }
    Ok(())
}

fn html_esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Renders the self-contained, zero-network, zero-secret offline Trust & Recovery Card
/// (`Vahren-Backup-Key.html`) that sits visibly in `iCloud Drive / Vahren/`.
pub fn render_backup_trust_card_html(
    env: &CloudBackupKeyEnvelope,
    last_verified_utc: &str,
) -> String {
    let (badge_class, badge_label, mode_title, mode_desc, step3_html) = match env.mode {
        CloudBackupKeyMode::IcloudKeychainE2ee => (
            "badge-emerald",
            "iCloud Keychain E2EE · Verified",
            "Locked with Apple iCloud Keychain (End-to-End Encrypted)",
            "This folder holds your encrypted vault (<code>vahren-vault-snapshot.db</code>) and your locked Backup Key (<code>Vahren-Backup-Key.vahren-key</code>). Standard iCloud Drive holds zero readable notes and zero unlock keys. Your random 256-bit unlock key lives separately in Apple's end-to-end encrypted iCloud Keychain, protected by your Mac or iPhone passcode.",
            "Click <strong>Restore &amp; Unlock with iCloud Keychain</strong> and confirm with Touch ID or your Mac password. Make sure <strong>System Settings &rarr; Apple Account &rarr; iCloud &rarr; Passwords &amp; Keychain</strong> is turned on. Your Vault Backup Password or 24-word printed Backup Key also unlock this vault anytime.",
        ),
        CloudBackupKeyMode::Split2Of2ZeroApple => (
            "badge-gold",
            "2-of-2 Split Key · Zero Apple Keychain",
            "Locked with 2-of-2 Split Key (Zero Apple Keychain Dependency)",
            "This folder holds your encrypted vault (<code>vahren-vault-snapshot.db</code>) and only the 256-bit Cloud Half inside <code>Vahren-Backup-Key.vahren-key</code>. By itself, this folder reveals zero readable notes and is missing your 160-bit Personal Half (<code>VHRN-K2-...</code>).",
            "Click <strong>Restore from iCloud Drive (2-of-2 Split Key)</strong> and paste your saved <code>VHRN-K2-...</code> Personal Half from Apple Passwords, 1Password, or your printed wallet card. Your Vault Backup Password or 24-word printed Backup Key also unlock this vault anytime.",
        ),
    };

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8" />
<meta name="viewport" content="width=device-width, initial-scale=1.0" />
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; img-src data:;" />
<title>Vahren Backup Key · Trust &amp; Recovery Card</title>
<style>
  :root {{
    --bg: #f6f2ea;
    --surface: #ffffff;
    --surface-soft: #faf7f1;
    --border: #dfd6c7;
    --ink: #1a1815;
    --ink-soft: #4c463d;
    --muted: #6e665a;
    --gold: #9a6b16;
    --gold-bg: #fdf6e4;
    --emerald: #0f766e;
    --emerald-bg: #ecfdf5;
    --mono: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    --sans: -apple-system, BlinkMacSystemFont, "SF Pro Text", "Helvetica Neue", sans-serif;
    --serif: "New York", "Iowan Old Style", Georgia, serif;
  }}
  * {{ box-sizing: border-box; }}
  body {{
    margin: 0;
    background: var(--bg);
    color: var(--ink);
    font-family: var(--sans);
    line-height: 1.6;
    padding: 36px 20px 64px;
    -webkit-font-smoothing: antialiased;
  }}
  .card {{
    max-width: 740px;
    margin: 0 auto;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 18px;
    padding: 32px 34px;
    box-shadow: 0 14px 36px rgba(26, 24, 21, 0.06);
  }}
  .top-row {{
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    padding-bottom: 20px;
    border-bottom: 1px solid var(--border);
    margin-bottom: 22px;
  }}
  .brand {{
    display: flex;
    align-items: center;
    gap: 12px;
  }}
  .crest {{
    width: 40px;
    height: 40px;
    border-radius: 11px;
    background: #1a1815;
    color: #f6f2ea;
    display: flex;
    align-items: center;
    justify-content: center;
    font-weight: 700;
    font-family: var(--serif);
    font-size: 20px;
  }}
  h1 {{
    margin: 0;
    font-family: var(--serif);
    font-size: 24px;
    line-height: 1.2;
  }}
  .sub {{
    margin: 2px 0 0;
    font-size: 13px;
    color: var(--muted);
  }}
  .badge {{
    display: inline-block;
    padding: 6px 12px;
    border-radius: 999px;
    font-size: 12.5px;
    font-weight: 600;
  }}
  .badge-emerald {{
    background: var(--emerald-bg);
    color: var(--emerald);
    border: 1px solid rgba(15, 118, 110, 0.25);
  }}
  .badge-gold {{
    background: var(--gold-bg);
    color: var(--gold);
    border: 1px solid rgba(154, 107, 22, 0.28);
  }}
  .shield-box {{
    background: var(--surface-soft);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 18px 20px;
    margin-bottom: 22px;
  }}
  .shield-box h2 {{
    margin: 0 0 8px;
    font-size: 16px;
    color: var(--ink);
  }}
  .shield-box p {{
    margin: 0;
    font-size: 14px;
    color: var(--ink-soft);
  }}
  .meta-grid {{
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(190px, 1fr));
    gap: 12px;
    margin-bottom: 24px;
  }}
  .meta-cell {{
    background: var(--surface-soft);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 12px 14px;
  }}
  .meta-label {{
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--muted);
    margin-bottom: 4px;
  }}
  .meta-val {{
    font-family: var(--mono);
    font-size: 13.5px;
    font-weight: 600;
    color: var(--ink);
    word-break: break-all;
  }}
  h3 {{
    margin: 0 0 12px;
    font-family: var(--serif);
    font-size: 19px;
  }}
  ol.steps {{
    margin: 0 0 24px;
    padding-left: 22px;
    color: var(--ink-soft);
    font-size: 14.5px;
  }}
  ol.steps li {{
    margin-bottom: 10px;
  }}
  code {{
    font-family: var(--mono);
    font-size: 12.5px;
    background: #efeae0;
    padding: 2px 6px;
    border-radius: 5px;
  }}
  .notice {{
    font-size: 13px;
    color: var(--muted);
    border-top: 1px solid var(--border);
    padding-top: 16px;
  }}
  .notice strong {{ color: var(--ink-soft); }}
  a {{ color: var(--gold); }}
  @media print {{
    body {{ background: #fff; padding: 0; }}
    .card {{ box-shadow: none; border: 1px solid #bbb; }}
  }}
</style>
</head>
<body>
  <main class="card">
    <div class="top-row">
      <div class="brand">
        <div class="crest" aria-hidden="true">V</div>
        <div>
          <h1>Vahren Backup Key</h1>
          <p class="sub">Zero-Trust Offline Trust &amp; Recovery Card</p>
        </div>
      </div>
      <span class="badge {badge_class}">{badge_label}</span>
    </div>

    <section class="shield-box">
      <h2>{mode_title}</h2>
      <p>{mode_desc}</p>
    </section>

    <div class="meta-grid">
      <div class="meta-cell">
        <div class="meta-label">Vault Fingerprint</div>
        <div class="meta-val">{vault_fp}</div>
      </div>
      <div class="meta-cell">
        <div class="meta-label">Backup Key ID</div>
        <div class="meta-val">{key_id}</div>
      </div>
      <div class="meta-cell">
        <div class="meta-label">Last Verified Sync (UTC)</div>
        <div class="meta-val">{last_verified}</div>
      </div>
    </div>

    <h3>How to Restore on a New or Wiped Mac</h3>
    <ol class="steps">
      <li><strong>Install Vahren</strong> on your Mac from <a href="https://vahren.rall.digital">vahren.rall.digital</a> (or run <code>brew install --cask ericrall/vahren/vahren</code>).</li>
      <li><strong>Open Vahren</strong> while signed into iCloud Drive. Vahren automatically detects this folder (<code>vahren-vault-snapshot.db</code> and <code>Vahren-Backup-Key.vahren-key</code>) on the welcome screen.</li>
      <li>{step3_html}</li>
    </ol>

    <div class="notice">
      <strong>Zero Plaintext Secrets in This File:</strong> This HTML card contains no passwords, no recovery words, and no decryption keys. It makes zero network requests. Do not delete or edit <code>Vahren-Backup-Key.vahren-key</code> or <code>vahren-vault-snapshot.db</code> in this folder.<br/>
      Envelope: <code>{format_tag}</code> · Cipher: <code>XChaCha20-Poly1305</code> + <code>BLAKE3</code> AAD · Key Created: <code>{created}</code> · Open Source (Apache-2.0): <a href="https://github.com/ericrall/vahren">github.com/ericrall/vahren</a>
    </div>
  </main>
</body>
</html>
"#,
        badge_class = badge_class,
        badge_label = badge_label,
        mode_title = mode_title,
        mode_desc = mode_desc,
        vault_fp = html_esc(&env.vault_fingerprint),
        key_id = html_esc(&env.key_id),
        last_verified = html_esc(last_verified_utc),
        step3_html = step3_html,
        format_tag = html_esc(&env.format),
        created = html_esc(&env.created_at_utc),
    )
}

/// Atomically writes both `Vahren-Backup-Key.vahren-key` and `Vahren-Backup-Key.html` into `folder`.
pub fn write_backup_key_and_trust_card(
    folder: &Path,
    env: &CloudBackupKeyEnvelope,
    last_verified_utc: &str,
) -> Result<(), String> {
    let json = serde_json::to_vec_pretty(env)
        .map_err(|e| format!("Failed serializing Backup Key envelope: {e}"))?;
    write_atomic_private(&folder.join(BACKUP_KEY_FILENAME), &json)?;
    let html = render_backup_trust_card_html(env, last_verified_utc);
    write_atomic_private(&folder.join(TRUST_CARD_FILENAME), html.as_bytes())?;
    Ok(())
}

/// Reads and parses `Vahren-Backup-Key.vahren-key` inside `folder` if present.
pub fn read_backup_key_envelope(folder: &Path) -> Result<Option<CloudBackupKeyEnvelope>, String> {
    let path = folder.join(BACKUP_KEY_FILENAME);
    if !path.is_file() {
        return Ok(None);
    }
    let meta =
        fs::metadata(&path).map_err(|e| format!("Failed inspecting Backup Key file: {e}"))?;
    if meta.len() as usize > MAX_KEY_FILE_BYTES {
        return Err("Backup Key file exceeds maximum allowed size.".into());
    }
    let raw = fs::read(&path).map_err(|e| format!("Failed reading Backup Key file: {e}"))?;
    let env: CloudBackupKeyEnvelope = serde_json::from_slice(&raw)
        .map_err(|e| format!("Corrupt Backup Key file JSON: {e}"))?;
    if env.format != BACKUP_KEY_FORMAT_V1 {
        return Err(format!("Unsupported Backup Key format: {}", env.format));
    }
    Ok(Some(env))
}

/// Refreshes the last-verified timestamp inside `Vahren-Backup-Key.html` if a valid
/// `Vahren-Backup-Key.vahren-key` exists in `folder`.
pub fn refresh_trust_card_if_present(folder: &Path, last_verified_utc: &str) {
    if let Ok(Some(env)) = read_backup_key_envelope(folder) {
        let html = render_backup_trust_card_html(&env, last_verified_utc);
        let _ = write_atomic_private(&folder.join(TRUST_CARD_FILENAME), html.as_bytes());
    }
}

/// Removes both `Vahren-Backup-Key.vahren-key` and `Vahren-Backup-Key.html` from `folder`.
pub fn remove_backup_key_and_trust_card(folder: &Path) -> Result<(), String> {
    for name in [BACKUP_KEY_FILENAME, TRUST_CARD_FILENAME] {
        let p = folder.join(name);
        match fs::remove_file(&p) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Failed removing {}: {e}", p.display())),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use vahren_vault::crypto::{CHAMBER_INNER_HEARTH, KdfParams};

    #[test]
    fn keychain_backup_key_roundtrip_aad_and_tamper_rejection() {
        let dir = tempfile::tempdir().unwrap();
        let folder = tempfile::tempdir().unwrap();
        let db = dir.path().join("vault.db");

        let mut vault = SanctuaryVault::open_with_kdf(&db, KdfParams::fast_for_tests()).unwrap();
        vault.create_sanctuary("amber cedar harbor", None).unwrap();
        vault
            .save_entry(
                CHAMBER_INNER_HEARTH,
                None,
                "My Note".into(),
                "Top secret body".into(),
                false,
            )
            .unwrap();

        let (env, kek) = seal_keychain_backup_key(&vault).unwrap();
        assert_eq!(env.format, BACKUP_KEY_FORMAT_V1);
        assert_eq!(env.mode, CloudBackupKeyMode::IcloudKeychainE2ee);
        assert!(env.cloud_half_hex.is_none());

        write_backup_key_and_trust_card(folder.path(), &env, "2026-12-15T21:00:00Z").unwrap();
        let loaded = read_backup_key_envelope(folder.path()).unwrap().unwrap();
        let roots = open_keychain_backup_key(&loaded, &kek).unwrap();

        // Zero raw root or KEK bytes in serialized JSON or HTML trust card
        let raw_json = fs::read(folder.path().join(BACKUP_KEY_FILENAME)).unwrap();
        let raw_html = fs::read_to_string(folder.path().join(TRUST_CARD_FILENAME)).unwrap();
        let kek_hex = hex::encode(*kek);
        assert!(!String::from_utf8_lossy(&raw_json).contains(&kek_hex));
        assert!(!raw_html.contains(&kek_hex));
        assert!(!raw_html.contains(&hex::encode(&roots[..32])));

        // Tampering with AAD-bound fields must fail Poly1305 authentication
        let mut tampered_id = loaded.clone();
        tampered_id.key_id = "0000000000000000".into();
        assert!(open_keychain_backup_key(&tampered_id, &kek).is_err());

        let mut tampered_fp = loaded.clone();
        tampered_fp.vault_fingerprint = "ffffffffffff".into();
        assert!(open_keychain_backup_key(&tampered_fp, &kek).is_err());

        let mut wrong_kek = [0u8; 32];
        wrong_kek.copy_from_slice(&*kek);
        wrong_kek[0] ^= 0x01;
        assert!(open_keychain_backup_key(&loaded, &wrong_kek).is_err());

        // Lock & unlock purely via verified roots (without needing Slot 0 passphrase!)
        vault.lock().unwrap();
        let mut p = [0u8; 32];
        let mut s = [0u8; 32];
        p.copy_from_slice(&roots[..32]);
        s.copy_from_slice(&roots[32..]);
        let st = vault.unlock_with_verified_roots(p, s).unwrap();
        assert!(st.unlocked);
        let list = vault.list_chamber(CHAMBER_INNER_HEARTH).unwrap();
        assert_eq!(list.records[0].body, "Top secret body");
    }

    #[test]
    fn split_2of2_backup_key_roundtrip_checksum_and_isolation() {
        let dir = tempfile::tempdir().unwrap();
        let folder = tempfile::tempdir().unwrap();
        let db = dir.path().join("vault.db");

        let mut vault = SanctuaryVault::open_with_kdf(&db, KdfParams::fast_for_tests()).unwrap();
        vault.create_sanctuary("amber cedar harbor", None).unwrap();
        let kit = vault.generate_recovery_kit(None).unwrap();
        assert_eq!(kit.words.len(), 24);

        let (env, code) = seal_split_backup_key(&vault).unwrap();
        assert!(code.starts_with(SPLIT_CODE_PREFIX));
        assert!(env.cloud_half_hex.is_some());
        write_backup_key_and_trust_card(folder.path(), &env, "2026-12-15T21:00:00Z").unwrap();

        // Personal Half must NEVER appear in iCloud Drive files
        let raw_json = fs::read_to_string(folder.path().join(BACKUP_KEY_FILENAME)).unwrap();
        let raw_html = fs::read_to_string(folder.path().join(TRUST_CARD_FILENAME)).unwrap();
        assert!(!raw_json.contains(code.as_str()));
        assert!(!raw_html.contains(code.as_str()));

        // 1-character typo triggers immediate checksum rejection
        let mut typo = code.as_str().to_string();
        let last = typo.pop().unwrap();
        typo.push(if last == 'A' { 'B' } else { 'A' });
        assert!(parse_personal_half_code(&typo).is_err());
        assert!(open_split_backup_key(&env, &typo).is_err());

        // Case-insensitive & whitespace-tolerant recovery succeeds
        let messy = code.to_lowercase().replace('-', "  ");
        let roots = open_split_backup_key(&env, &messy).unwrap();
        vault.lock().unwrap();
        let mut p = [0u8; 32];
        let mut s = [0u8; 32];
        p.copy_from_slice(&roots[..32]);
        s.copy_from_slice(&roots[32..]);
        vault.unlock_with_verified_roots(p, s).unwrap();

        // Confirm Slot 2 (24-word Paper Backup Key) was NOT invalidated!
        vault.lock().unwrap();
        let joined_words = kit.words.join(" ");
        let recovered = vault
            .recover_with_mnemonic(&joined_words, "brand new password 2026")
            .unwrap();
        assert!(recovered.unlocked);
    }

    #[test]
    fn trust_card_html_contains_zero_secrets_zero_external_loads_and_strict_csp() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("vault.db");
        let mut vault = SanctuaryVault::open_with_kdf(&db, KdfParams::fast_for_tests()).unwrap();
        vault.create_sanctuary("amber cedar harbor", None).unwrap();

        let (env_kc, _) = seal_keychain_backup_key(&vault).unwrap();
        let (env_sp, _) = seal_split_backup_key(&vault).unwrap();

        for html in [
            render_backup_trust_card_html(&env_kc, "2026-12-15T21:00:00Z"),
            render_backup_trust_card_html(&env_sp, "2026-12-15T21:00:00Z"),
        ] {
            assert!(html.contains("default-src 'none'"));
            assert!(!html.contains("<script"));
            assert!(!html.contains("—"));
            assert!(!html.contains("&mdash;"));
            let lower = html.to_ascii_lowercase();
            for banned in ["calm", "thoughts", "gentle", "quiet", "fortress", "uncrackable"] {
                assert!(!lower.contains(banned), "Banned term {banned} in Trust Card HTML");
            }
        }
    }

    #[test]
    fn rekey_invalidates_old_cloud_backup_key() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("vault.db");
        let mut vault = SanctuaryVault::open_with_kdf(&db, KdfParams::fast_for_tests()).unwrap();
        vault.create_sanctuary("amber cedar harbor", None).unwrap();

        let (old_env, old_kek) = seal_keychain_backup_key(&vault).unwrap();
        let old_roots = open_keychain_backup_key(&old_env, &old_kek).unwrap();

        // Rotate vault roots (Re-Key & Compact)
        vault.rotate_vault_roots("amber cedar harbor").unwrap();
        vault.lock().unwrap();

        // Old roots MUST fail strict config verification!
        let mut p = [0u8; 32];
        let mut s = [0u8; 32];
        p.copy_from_slice(&old_roots[..32]);
        s.copy_from_slice(&old_roots[32..]);
        assert!(vault.unlock_with_verified_roots(p, s).is_err());
    }
}
