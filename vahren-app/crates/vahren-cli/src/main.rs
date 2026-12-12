//! `vahren-cli` — Standalone zero-GUI, zero-network, zero-RSA Heir Recovery & Forensic Verifier.
//!
//! Designed so heirs, estate attorneys, and independent cryptographic auditors can inspect any
//! `vault.db`, verify `.vahren-shard` integrity, reconstruct `Family & Life` (`BEQUEATH`) estate
//! packs from 3-of-5 `GF(256)` Shamir shards, or perform full 24-word Emergency Recovery decades
//! from now with zero GUI, zero account, and zero network dependencies.

#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;
use std::process::ExitCode;

use vahren_vault::counsel::open_counsel_packet_file_to_dir;
use vahren_vault::heirloom::{
    export_heir_recovery_pack, verify_heir_recovery_from_files, verify_shard_file,
};
use vahren_vault::recovery_kit::export_emergency_recovery_pack;
use vahren_vault::store::EncryptedStore;
use zeroize::Zeroize;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || matches!(args[0].as_str(), "-h" | "--help" | "help") {
        print_usage();
        return ExitCode::SUCCESS;
    }
    if matches!(args[0].as_str(), "-V" | "--version" | "version") {
        println!("vahren-cli {VERSION} (zero-GUI · zero-network · zero-RSA · pre-audit alpha)");
        return ExitCode::SUCCESS;
    }

    let result = match args[0].as_str() {
        "inspect" => cmd_inspect(&args[1..]),
        "verify-shard" => cmd_verify_shard(&args[1..]),
        "heirloom-recover" => cmd_heirloom_recover(&args[1..]),
        "emergency-recover" => cmd_emergency_recover(&args[1..]),
        "counsel-open" => cmd_counsel_open(&args[1..]),
        other => Err(CliError::usage(format!(
            "Unknown subcommand '{other}'. Run `vahren-cli --help` for usage."
        ))),
    };

    match result {
        Ok(code) => code,
        Err(err) => {
            eprintln!("error: {}", err.message);
            err.code
        }
    }
}

struct CliError {
    message: String,
    code: ExitCode,
}

impl CliError {
    fn usage(msg: impl Into<String>) -> Self {
        Self {
            message: msg.into(),
            code: ExitCode::from(64),
        }
    }

    fn runtime(msg: impl Into<String>) -> Self {
        Self {
            message: msg.into(),
            code: ExitCode::FAILURE,
        }
    }
}

fn print_usage() {
    println!(
        r#"vahren-cli {VERSION} — Standalone Heir Recovery & Forensic Vault Verifier
Zero GUI · Zero Network · Zero RSA · Apache-2.0 (Pre-Audit Local Alpha)

USAGE:
  vahren-cli inspect <vault.db> [--json]
      Forensically audit a vault.db read-only without any passphrase (verifies schema,
      uniform 3-slot header sizing, 512B record buckets, 32B aux_tag, and 4 KiB attachments).
      Exits 0 if all forensic invariants pass, 2 if any invariant fails.

  vahren-cli verify-shard <file.vahren-shard> [--json]
      Verify a single 3-of-5 Family Handoff shard file's format and BLAKE3 integrity checksum.

  vahren-cli heirloom-recover <vault.db> --shards <s1> <s2> <s3> [s4 s5] [--out <dir>] [--json]
      Reconstruct EstateRoot from 3+ .vahren-shard files (no passphrase required).
      Without --out: verifies recovery and proves Inner Hearth (INCINERATE) unreadability.
      With --out <dir>: exports recovered-family-pack.md + decrypted PDF/photo attachments.

  vahren-cli emergency-recover <vault.db> (--stdin | --words-file <file> | --words "<24 words>") --out <dir> [--json]
      Non-destructively recover an entire sanctuary (Inner Hearth + Family & Life + attachments)
      from a 24-word Emergency Recovery Sheet (Header Slot 2) without modifying vault.db.
      Prefer --stdin or --words-file over --words to avoid shell history exposure.

  vahren-cli counsel-open <packet.vahren-counsel> --out <dir> (--stdin | --passphrase "<pass>") [--json]
      Verify integrity and decrypt a confidential Attorney/Clinician handoff packet offline into
      Counsel-Handoff.html + attachments with the embedded Legal Reality Notice."#
    );
}

fn cmd_inspect(args: &[String]) -> Result<ExitCode, CliError> {
    let mut db_path: Option<PathBuf> = None;
    let mut json_mode = false;

    for arg in args {
        match arg.as_str() {
            "--json" => json_mode = true,
            "-h" | "--help" => {
                print_usage();
                return Ok(ExitCode::SUCCESS);
            }
            s if s.starts_with('-') => {
                return Err(CliError::usage(format!("Unknown flag for inspect: {s}")));
            }
            path => {
                if db_path.is_some() {
                    return Err(CliError::usage(
                        "inspect accepts exactly one <vault.db> path",
                    ));
                }
                db_path = Some(PathBuf::from(path));
            }
        }
    }

    let db_path = db_path.ok_or_else(|| CliError::usage("Missing <vault.db> path"))?;
    let store = EncryptedStore::open_readonly(&db_path).map_err(CliError::runtime)?;
    let audit = store.forensic_audit().map_err(CliError::runtime)?;

    if json_mode {
        println!(
            "{}",
            serde_json::to_string_pretty(&audit).map_err(|e| CliError::runtime(e.to_string()))?
        );
    } else {
        println!("Vahren Forensic Vault Audit (Read-Only, Passphrase-Free)");
        println!("========================================================");
        println!("Vault path:               {}", audit.db_path);
        println!("File size:                {} bytes", audit.file_bytes);
        println!("SQLite tables:            {}", audit.tables.join(", "));
        println!(
            "No legacy settings table: {}",
            yes_no(!audit.has_legacy_plaintext_settings)
        );
        println!(
            "No plaintext PBEE cols:   {}",
            yes_no(!audit.has_plaintext_pbee_column)
        );
        println!(
            "Header slots (0, 1, 2):   {} slots (uniform 80B AEAD: {})",
            audit.header_slots.len(),
            yes_no(audit.all_header_slots_uniform)
        );
        for slot in &audit.header_slots {
            println!(
                "  - Slot {}: salt={}B nonce={}B wrapped={}B Argon2id({} MiB, t={}, p={})",
                slot.slot_id,
                slot.salt_bytes,
                slot.nonce_bytes,
                slot.wrapped_root_bytes,
                slot.kdf_m_kib / 1024,
                slot.kdf_t_cost,
                slot.kdf_p_cost
            );
        }
        println!(
            "Encrypted record rows:    {} (512B+16B aligned: {}, 32B aux_tag: {})",
            audit.total_record_rows,
            yes_no(audit.all_record_blobs_512b_aligned),
            yes_no(audit.all_record_aux_tags_32b)
        );
        println!(
            "Encrypted attachments:    {} (4KiB+16B aligned: {})",
            audit.total_attachment_rows,
            yes_no(audit.all_attachment_blobs_4k_aligned)
        );
        println!(
            "Verdict:                  {}",
            if audit.passed_all_forensic_checks {
                "PASS — all zero-plaintext & uniform-container checks passed"
            } else {
                "FAIL — one or more forensic invariants violated"
            }
        );
    }

    if audit.passed_all_forensic_checks {
        Ok(ExitCode::SUCCESS)
    } else {
        Ok(ExitCode::from(2))
    }
}

fn cmd_verify_shard(args: &[String]) -> Result<ExitCode, CliError> {
    let mut shard_path: Option<PathBuf> = None;
    let mut json_mode = false;

    for arg in args {
        match arg.as_str() {
            "--json" => json_mode = true,
            "-h" | "--help" => {
                print_usage();
                return Ok(ExitCode::SUCCESS);
            }
            s if s.starts_with('-') => {
                return Err(CliError::usage(format!(
                    "Unknown flag for verify-shard: {s}"
                )));
            }
            path => {
                if shard_path.is_some() {
                    return Err(CliError::usage(
                        "verify-shard accepts exactly one <.vahren-shard> path",
                    ));
                }
                shard_path = Some(PathBuf::from(path));
            }
        }
    }

    let shard_path =
        shard_path.ok_or_else(|| CliError::usage("Missing <.vahren-shard> file path"))?;
    let report = verify_shard_file(&shard_path).map_err(CliError::runtime)?;

    if json_mode {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).map_err(|e| CliError::runtime(e.to_string()))?
        );
    } else {
        println!("Vahren Heirloom Shard Verification: PASS");
        println!("  File:       {}", report.path);
        println!("  Format:     {}", report.format);
        println!("  Label:      {}", report.label);
        println!(
            "  Share:      #{} ({}-of-{} GF(256) Shamir, {} bytes)",
            report.index, report.threshold, report.total_shares, report.shard_bytes
        );
        println!("  Created:    {}", report.created_utc);
        println!("  BLAKE3:     {}", report.checksum_blake3);
    }

    Ok(ExitCode::SUCCESS)
}

fn cmd_heirloom_recover(args: &[String]) -> Result<ExitCode, CliError> {
    let mut db_path: Option<PathBuf> = None;
    let mut shard_paths: Vec<PathBuf> = Vec::new();
    let mut out_dir: Option<PathBuf> = None;
    let mut json_mode = false;
    let mut i = 0usize;

    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                json_mode = true;
                i += 1;
            }
            "-h" | "--help" => {
                print_usage();
                return Ok(ExitCode::SUCCESS);
            }
            "--out" | "-o" => {
                i += 1;
                let dir = args
                    .get(i)
                    .ok_or_else(|| CliError::usage("--out requires a directory path"))?;
                out_dir = Some(PathBuf::from(dir));
                i += 1;
            }
            "--shards" | "-s" => {
                i += 1;
                while i < args.len() && !args[i].starts_with('-') {
                    shard_paths.push(PathBuf::from(&args[i]));
                    i += 1;
                }
            }
            s if s.starts_with('-') => {
                return Err(CliError::usage(format!(
                    "Unknown flag for heirloom-recover: {s}"
                )));
            }
            path => {
                if db_path.is_some() {
                    return Err(CliError::usage(
                        "Unexpected extra positional argument (pass shard files after --shards)",
                    ));
                }
                db_path = Some(PathBuf::from(path));
                i += 1;
            }
        }
    }

    let db_path = db_path.ok_or_else(|| CliError::usage("Missing <vault.db> path"))?;
    if shard_paths.is_empty() {
        return Err(CliError::usage(
            "Missing --shards <s1> <s2> <s3> (at least 3 .vahren-shard files required)",
        ));
    }

    let store = EncryptedStore::open_readonly(&db_path).map_err(CliError::runtime)?;
    let report =
        verify_heir_recovery_from_files(&store, &shard_paths).map_err(CliError::runtime)?;

    let export_summary = if let Some(dest) = out_dir.as_deref() {
        Some(export_heir_recovery_pack(&store, &shard_paths, dest).map_err(CliError::runtime)?)
    } else {
        None
    };

    if json_mode {
        let payload = serde_json::json!({
            "verification": report,
            "export": export_summary,
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&payload).map_err(|e| CliError::runtime(e.to_string()))?
        );
    } else {
        println!("Vahren 3-of-5 GF(256) Heirloom Recovery");
        println!("=======================================");
        println!("Shards used:             {}", report.shards_used.join(" · "));
        println!("EstateRoot fingerprint:  {}", report.estate_root_fingerprint);
        println!(
            "BEQUEATH entries:        {} unlocked",
            report.recovered_bequeath_records.len()
        );
        println!(
            "BEQUEATH attachments:    {} unlocked",
            report.recovered_attachments.len()
        );
        println!(
            "INCINERATE isolation:    {} non-estate rows + {} private attachments failed Poly1305 authentication (unreadable)",
            report.unreadable_private_records_count, report.unreadable_private_attachments_count
        );
        if let Some(exp) = export_summary {
            println!("Exported family pack:    {}", exp.markdown_path);
            println!(
                "Exported counts:         {} entries, {} attachments -> {}",
                exp.records_written, exp.attachments_written, exp.output_dir
            );
        } else {
            println!("Tip: re-run with `--out <dir>` to write recovered-family-pack.md & attachments.");
        }
    }

    Ok(ExitCode::SUCCESS)
}

fn cmd_emergency_recover(args: &[String]) -> Result<ExitCode, CliError> {
    let mut db_path: Option<PathBuf> = None;
    let mut out_dir: Option<PathBuf> = None;
    let mut words_inline: Option<String> = None;
    let mut words_file: Option<PathBuf> = None;
    let mut read_stdin = false;
    let mut json_mode = false;
    let mut i = 0usize;

    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                json_mode = true;
                i += 1;
            }
            "--stdin" => {
                read_stdin = true;
                i += 1;
            }
            "-h" | "--help" => {
                print_usage();
                return Ok(ExitCode::SUCCESS);
            }
            "--out" | "-o" => {
                i += 1;
                let dir = args
                    .get(i)
                    .ok_or_else(|| CliError::usage("--out requires a directory path"))?;
                out_dir = Some(PathBuf::from(dir));
                i += 1;
            }
            "--words" => {
                i += 1;
                let w = args
                    .get(i)
                    .ok_or_else(|| CliError::usage("--words requires a quoted 24-word string"))?;
                words_inline = Some(w.clone());
                i += 1;
            }
            "--words-file" => {
                i += 1;
                let p = args
                    .get(i)
                    .ok_or_else(|| CliError::usage("--words-file requires a file path"))?;
                words_file = Some(PathBuf::from(p));
                i += 1;
            }
            s if s.starts_with('-') => {
                return Err(CliError::usage(format!(
                    "Unknown flag for emergency-recover: {s}"
                )));
            }
            path => {
                if db_path.is_some() {
                    return Err(CliError::usage(
                        "emergency-recover accepts exactly one <vault.db> path",
                    ));
                }
                db_path = Some(PathBuf::from(path));
                i += 1;
            }
        }
    }

    let db_path = db_path.ok_or_else(|| CliError::usage("Missing <vault.db> path"))?;
    let out_dir =
        out_dir.ok_or_else(|| CliError::usage("Missing --out <dir> destination directory"))?;

    let mut phrase = if read_stdin {
        let mut buf = String::new();
        io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| CliError::runtime(format!("Failed reading recovery words from stdin: {e}")))?;
        buf
    } else if let Some(path) = words_file {
        fs::read_to_string(&path).map_err(|e| {
            CliError::runtime(format!(
                "Failed reading recovery words file {}: {e}",
                path.display()
            ))
        })?
    } else if let Some(inline) = words_inline {
        inline
    } else {
        return Err(CliError::usage(
            "Provide 24 recovery words via --stdin, --words-file <file>, or --words \"...\"",
        ));
    };

    let store = EncryptedStore::open_readonly(&db_path).map_err(CliError::runtime)?;
    let summary_res = export_emergency_recovery_pack(&store, &phrase, &out_dir);
    phrase.zeroize();
    let summary = summary_res.map_err(CliError::runtime)?;

    if json_mode {
        println!(
            "{}",
            serde_json::to_string_pretty(&summary).map_err(|e| CliError::runtime(e.to_string()))?
        );
    } else {
        println!("Vahren 24-Word Emergency Sanctuary Recovery (Non-Destructive)");
        println!("=============================================================");
        println!("Vault inspected:         {} (read-only)", db_path.display());
        println!("Markdown export:         {}", summary.markdown_path);
        println!("JSON export:             {}", summary.json_path);
        println!("Entries recovered:       {}", summary.records_exported);
        println!("Attachments recovered:   {}", summary.attachments_written);
        if summary.detached_pbee_skipped > 0 {
            println!(
                "Detached PBEE skipped:   {} (reconnect USB Safety Key to decrypt Tier-0 PBEE rows)",
                summary.detached_pbee_skipped
            );
        }
    }

    Ok(ExitCode::SUCCESS)
}

fn cmd_counsel_open(args: &[String]) -> Result<ExitCode, CliError> {
    if args.is_empty() {
        return Err(CliError::usage(
            "Usage: vahren-cli counsel-open <packet.vahren-counsel> --out <dir> (--stdin | --passphrase \"...\") [--json]",
        ));
    }
    let packet_path = PathBuf::from(&args[0]);
    let mut out_dir: Option<PathBuf> = None;
    let mut pass_inline: Option<String> = None;
    let mut read_stdin = false;
    let mut json_mode = false;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--out" => {
                i += 1;
                if i >= args.len() {
                    return Err(CliError::usage("Expected directory path after --out"));
                }
                out_dir = Some(PathBuf::from(&args[i]));
                i += 1;
            }
            "--passphrase" => {
                i += 1;
                if i >= args.len() {
                    return Err(CliError::usage("Expected passphrase after --passphrase"));
                }
                pass_inline = Some(args[i].clone());
                i += 1;
            }
            "--stdin" => {
                read_stdin = true;
                i += 1;
            }
            "--json" => {
                json_mode = true;
                i += 1;
            }
            other => {
                return Err(CliError::usage(format!("Unknown argument: {other}")));
            }
        }
    }

    let out_dir =
        out_dir.ok_or_else(|| CliError::usage("Provide an output directory with --out <dir>"))?;
    let mut passphrase = if read_stdin {
        let mut buf = String::new();
        io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| CliError::runtime(format!("Failed reading passphrase from stdin: {e}")))?;
        buf.trim_end_matches(&['\r', '\n'][..]).to_string()
    } else if let Some(p) = pass_inline {
        p
    } else {
        return Err(CliError::usage(
            "Provide the handoff passphrase via --stdin or --passphrase \"...\"",
        ));
    };

    let report_res = open_counsel_packet_file_to_dir(&packet_path, &passphrase, &out_dir);
    passphrase.zeroize();
    let report = report_res.map_err(CliError::runtime)?;

    if json_mode {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).map_err(|e| CliError::runtime(e.to_string()))?
        );
    } else {
        println!("Vahren Confidential Counsel / Clinician Handoff Opened");
        println!("======================================================");
        println!("Recipient role:   {}", report.recipient_role.as_str());
        println!("Sealed (UTC):     {}", report.created_at_utc);
        println!("BLAKE3 digest:    {}", report.packet_digest_hex);
        println!("Entries:          {}", report.entry_count);
        println!("Attachments:      {}", report.attachment_count);
        println!("HTML reader:      {}", report.output_html_path);
    }

    Ok(ExitCode::SUCCESS)
}

fn yes_no(b: bool) -> &'static str {
    if b { "YES" } else { "NO" }
}
