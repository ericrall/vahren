//! Personal Emergency Recovery Sheet (24-word checksummed mnemonic for Slot 2).
//!
//! Security & UX design:
//! - Uses a curated 256-word unambiguous English wordlist (1 byte per word).
//! - Encodes 23 bytes (184 bits) of OS CSPRNG entropy + 1 byte BLAKE3 checksum = 24 words.
//! - Derives a 256-bit `XChaCha20-Poly1305` KEK via `blake3::derive_key` to wrap the living
//!   owner's full `UnlockedKeys` (`InnerHearthRoot` + `EstateRoot`) into header `slot_id = 2`.
//! - Unlike the 3-of-5 Family Handoff shards (which ONLY recover `Family & Life`), this sheet
//!   recovers the living owner's ENTIRE sanctuary if they ever forget their Slot 0 passphrase.

use std::fs;
use std::path::Path;

use rand::RngCore;
use rand_core::OsRng;
use serde::{Deserialize, Serialize};
use zeroize::Zeroize;

use crate::crypto::format_iso_utc;
use crate::export::{export_json_to_path, export_markdown_to_path};
use crate::store::{EncryptedStore, unix_timestamp_secs};

/// 256 distinct, easy-to-read English words (no homophones, no confusing prefixes).
pub const WORDLIST: [&str; 256] = [
    "acorn", "alder", "amber", "anchor", "anise", "apple", "apron", "arbor",
    "arrow", "aspen", "atlas", "attic", "autumn", "badge", "baker", "bamboo",
    "banjo", "barley", "barn", "basil", "basket", "beacon", "beech", "berry",
    "birch", "bison", "bloom", "bluff", "boulder", "branch", "brass", "breeze",
    "bridge", "brook", "brush", "cabin", "cairn", "camel", "canal", "candle",
    "canopy", "canyon", "cape", "cardinal", "cargo", "carve", "castle", "cedar",
    "chalk", "chapel", "charm", "chestnut", "chime", "cider", "cinder", "citrus",
    "cliff", "cloak", "clock", "cloud", "clover", "coach", "coast", "cobble",
    "cobalt", "comet", "compass", "copper", "coral", "cotton", "cove", "cradle",
    "crane", "creek", "crest", "cricket", "crocus", "crown", "crystal", "cypress",
    "dahlia", "daisy", "dawn", "delta", "desert", "dewdrop", "diner", "dolphin",
    "dome", "dove", "drift", "drum", "dune", "dusk", "eagle", "earth",
    "easel", "echo", "elm", "ember", "emerald", "engine", "ermine", "estuary",
    "fable", "falcon", "feather", "fennel", "fern", "ferry", "fiddle", "field",
    "finch", "fjord", "flame", "flannel", "flint", "flock", "flora", "flute",
    "forest", "forge", "fossil", "fountain", "fox", "frost", "gable", "galley",
    "garden", "garnet", "gate", "gazelle", "geyser", "ginger", "glacier", "glade",
    "glass", "glider", "globe", "gold", "goose", "gorge", "grain", "granite",
    "gravel", "grove", "gull", "harbor", "harp", "harvest", "hawk", "hazel",
    "hearth", "heather", "helm", "hemlock", "heron", "hickory", "hill", "hollow",
    "honey", "horizon", "horn", "hound", "humble", "hyacinth", "ibis", "icicle",
    "indigo", "inlet", "iron", "island", "ivory", "ivy", "jade", "jasmine",
    "jasper", "jay", "jet", "jewel", "juniper", "kayak", "keel", "kelp",
    "kernel", "kestrel", "kettle", "key", "kiln", "kindle", "king", "kite",
    "knoll", "knot", "lagoon", "lake", "lamp", "lance", "lantern", "larch",
    "lark", "latch", "laurel", "lava", "lavender", "leaf", "ledge", "lemon",
    "lens", "lichen", "light", "lilac", "lily", "lime", "linden", "linen",
    "linnet", "lion", "lizard", "loam", "locket", "lodge", "loft", "lotus",
    "lute", "lynx", "maple", "marble", "marsh", "marten", "mast", "meadow",
    "melon", "mercury", "mesa", "mill", "mineral", "mint", "mirror", "mist",
    "monarch", "moon", "moor", "morning", "moss", "moth", "mountain", "mulberry",
    "myrtle", "nebula", "nectar", "needle", "nest", "nettle", "newt", "nimbus",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedRecoveryKit {
    pub words: Vec<String>,
    pub fingerprint: String,
    pub saved_sheet_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmergencyPackExportSummary {
    pub output_dir: String,
    pub markdown_path: String,
    pub json_path: String,
    pub records_exported: usize,
    pub detached_pbee_skipped: usize,
    pub attachments_written: usize,
}

/// Deterministic encoder from 23 bytes (184 bits) of entropy to 24 checksummed words + 32-byte KEK.
pub fn encode_entropy_to_mnemonic(entropy: &[u8; 23]) -> (Vec<String>, [u8; 32], String) {
    let checksum = compute_checksum_byte(entropy);

    let mut raw24 = [0u8; 24];
    raw24[..23].copy_from_slice(entropy);
    raw24[23] = checksum;

    let words: Vec<String> = raw24.iter().map(|&b| WORDLIST[b as usize].to_string()).collect();
    let kek = derive_recovery_kek(entropy);
    let fp = hex::encode(&blake3::hash(&kek).as_bytes()[..6]);

    raw24.zeroize();
    (words, kek, fp)
}

/// Generates a fresh 24-word checksummed mnemonic and derives its 32-byte wrapping KEK.
pub fn generate_recovery_mnemonic() -> (Vec<String>, [u8; 32], String) {
    let mut entropy = [0u8; 23];
    OsRng.fill_bytes(&mut entropy);
    let out = encode_entropy_to_mnemonic(&entropy);
    entropy.zeroize();
    out
}

/// Non-destructively recovers an entire Sanctuary (`Inner Hearth` + `Family & Life` + attachments)
/// from Header Slot 2 using a 24-word Emergency Recovery Sheet, exporting open Markdown, JSON,
/// and decrypted attachments into `dest_dir` without modifying `vault.db`.
pub fn export_emergency_recovery_pack(
    store: &EncryptedStore,
    mnemonic_input: &str,
    dest_dir: &Path,
) -> Result<EmergencyPackExportSummary, String> {
    let mut kek = parse_recovery_mnemonic(mnemonic_input)?;
    let keys_res = store.unseal_recovery_slot_readonly(&kek);
    kek.zeroize();
    let keys = keys_res?;

    fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Failed creating emergency recovery directory: {e}"))?;

    let markdown_path = dest_dir.join("emergency-recovered-sanctuary.md");
    let json_path = dest_dir.join("emergency-recovered-sanctuary.json");

    let md_summary = export_markdown_to_path(store, &keys, &markdown_path)?;
    let _json_summary = export_json_to_path(store, &keys, &json_path)?;

    let attachments = store.list_all_decrypted_attachments(&keys)?;
    let mut attachments_written = 0usize;
    if !attachments.is_empty() {
        let att_dir = dest_dir.join("attachments");
        fs::create_dir_all(&att_dir)
            .map_err(|e| format!("Failed creating attachments directory: {e}"))?;
        for att in &attachments {
            let safe_name: String = att
                .meta
                .filename
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            let safe_prefix: String = att
                .meta
                .id
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .take(8)
                .collect();
            let prefix = if safe_prefix.is_empty() {
                "att".to_string()
            } else {
                safe_prefix
            };
            let dest = att_dir.join(format!("{prefix}_{safe_name}"));
            if dest.parent() != Some(att_dir.as_path()) {
                return Err("Refused unsafe attachment extraction path".into());
            }
            crate::crypto::write_private_file(&dest, &att.data)?;
            attachments_written += 1;
        }
    }

    Ok(EmergencyPackExportSummary {
        output_dir: dest_dir.display().to_string(),
        markdown_path: markdown_path.display().to_string(),
        json_path: json_path.display().to_string(),
        records_exported: md_summary.records_exported,
        detached_pbee_skipped: md_summary.detached_pbee_skipped,
        attachments_written,
    })
}

/// Validates a 24-word recovery phrase (case-insensitive, flexible whitespace/commas/numbers)
/// and derives the exact 32-byte wrapping KEK.
pub fn parse_recovery_mnemonic(input: &str) -> Result<[u8; 32], String> {
    let tokens: Vec<String> = input
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | '-' | ';' | '.'))
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty() && !s.chars().all(|c| c.is_ascii_digit()))
        .collect();

    if tokens.len() != 24 {
        return Err(format!(
            "Expected exactly 24 recovery words (received {}).",
            tokens.len()
        ));
    }

    let mut raw24 = [0u8; 24];
    for (idx, word) in tokens.iter().enumerate() {
        let pos = WORDLIST
            .iter()
            .position(|&w| w == word.as_str())
            .ok_or_else(|| format!("Unrecognized recovery word #{}: \"{word}\"", idx + 1))?;
        raw24[idx] = pos as u8;
    }

    let expected = compute_checksum_byte(&raw24[..23]);
    if raw24[23] != expected {
        raw24.zeroize();
        return Err(
            "Recovery phrase checksum mismatch — please double-check word order and spelling."
                .into(),
        );
    }

    let kek = derive_recovery_kek(&raw24[..23]);
    raw24.zeroize();
    Ok(kek)
}

/// Writes a calm, standalone, zero-network printable HTML Recovery Sheet to `dest`.
pub fn write_printable_recovery_sheet(
    words: &[String],
    fingerprint: &str,
    vault_path: &str,
    dest: &Path,
) -> Result<(), String> {
    let created = format_iso_utc(unix_timestamp_secs());
    let mut cells = String::new();
    for (idx, w) in words.iter().enumerate() {
        cells.push_str(&format!(
            "<div class=\"cell\"><span class=\"num\">{}</span><span class=\"word\">{}</span></div>\n",
            idx + 1,
            html_esc(w)
        ));
    }

    let html = format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8" />
<title>Vahren — Personal Emergency Recovery Sheet</title>
<style>
  body {{ font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", Georgia, sans-serif; color: #111; max-width: 740px; margin: 32px auto; padding: 0 24px; line-height: 1.5; }}
  .head {{ border-bottom: 2px solid #111; padding-bottom: 14px; margin-bottom: 20px; display: flex; justify-content: space-between; align-items: baseline; }}
  h1 {{ font-family: Georgia, serif; margin: 0; font-size: 26px; }}
  .warn {{ background: #fff7ed; border: 1.5px solid #c2410c; border-radius: 10px; padding: 14px 16px; margin-bottom: 20px; font-size: 13.5px; }}
  .grid {{ display: grid; grid-template-columns: repeat(4, 1fr); gap: 10px; margin: 20px 0; }}
  .cell {{ border: 1px solid #cbd5e1; border-radius: 8px; padding: 10px 12px; display: flex; align-items: center; gap: 8px; background: #f8fafc; }}
  .num {{ font-family: ui-monospace, monospace; font-size: 11px; color: #64748b; width: 20px; }}
  .word {{ font-family: ui-monospace, monospace; font-size: 15px; font-weight: 700; color: #0f172a; }}
  .meta {{ font-family: ui-monospace, monospace; font-size: 11.5px; color: #475569; margin-top: 20px; border-top: 1px solid #e2e8f0; padding-top: 12px; }}
  @media print {{ body {{ margin: 10mm; }} }}
</style>
</head>
<body>
  <div class="head">
    <h1>Vahren — Personal Recovery Sheet</h1>
    <span style="font-family:ui-monospace,monospace;font-size:12px;">KEY FP: {fp}</span>
  </div>
  <div class="warn">
    <strong>KEEP THIS SHEET PRIVATE (FIREPROOF SAFE / PERSONAL LOCKBOX):</strong><br/>
    Unlike your 3-of-5 Family Handoff shards (which unlock ONLY <em>Family &amp; Life</em>), these 24 words unlock your <strong>ENTIRE Sanctuary including private Inner Hearth entries</strong> and let you reset a forgotten passphrase. Print this page, store it offline, and delete this HTML file from your Downloads folder.
  </div>
  <div class="grid">
    {cells}
  </div>
  <h3>How to Recover Your Sanctuary</h3>
  <ol>
    <li>Open <strong>Vahren</strong> on your computer and click <strong>Forgot Passphrase? Use 24-Word Recovery…</strong> on the lock screen.</li>
    <li>Enter all 24 words above in order and choose a brand-new Sanctuary passphrase.</li>
    <li>Your encrypted entries, attachments, and Family Handoff shards remain intact.</li>
  </ol>
  <div class="meta">
    Generated (UTC): {created}<br/>
    Vault path at creation: {vault_path}<br/>
    Security: 184-bit CSPRNG entropy + 8-bit BLAKE3 checksum · XChaCha20-Poly1305 Slot 2
  </div>
</body>
</html>
"#,
        fp = html_esc(fingerprint),
        cells = cells,
        created = html_esc(&created),
        vault_path = html_esc(vault_path),
    );

    fs::write(dest, html.as_bytes())
        .map_err(|e| format!("Failed writing printable Recovery Sheet {}: {e}", dest.display()))?;
    Ok(())
}

fn compute_checksum_byte(entropy: &[u8]) -> u8 {
    let mut h = blake3::Hasher::new();
    h.update(b"VAHREN-RECOVERY-CHECKSUM-v1|");
    h.update(entropy);
    h.finalize().as_bytes()[0]
}

fn derive_recovery_kek(entropy: &[u8]) -> [u8; 32] {
    blake3::derive_key("VAHREN-RECOVERY-KIT-KEK-v1", entropy)
}

fn html_esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
