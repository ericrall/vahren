use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use tempfile::tempdir;
use vahren_vault::SanctuaryVault;
use vahren_vault::crypto::{CHAMBER_FAMILY_ESTATE, CHAMBER_INNER_HEARTH, KdfParams};

fn cli_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_vahren-cli"))
}

#[test]
fn cli_inspect_verify_shard_heirloom_and_emergency_recovery_end_to_end() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("vault.db");
    let shards_dir = dir.path().join("shards");
    let heir_out = dir.path().join("heir-pack");
    let emerg_out = dir.path().join("emergency-pack");
    let sample_pdf = dir.path().join("family-deed.pdf");
    fs::write(&sample_pdf, b"%PDF-1.4\nFAKE_HOME_DEED_BYTES\n%%EOF").unwrap();

    // 1. Create a real vault with Inner Hearth + Family & Life + attachment + shards + recovery kit
    let mut vault = SanctuaryVault::open_with_kdf(&db_path, KdfParams::fast_for_tests()).unwrap();
    vault
        .create_sanctuary("cli-test-passphrase-2026", Some("cli-decoy-pass-2026"))
        .unwrap();

    vault
        .save_entry(
            CHAMBER_INNER_HEARTH,
            None,
            "My Secret Journal Entry".into(),
            "PRIVATE_THOUGHT_MUST_INCINERATE_ON_DEATH".into(),
            false,
        )
        .unwrap();

    let estate = vault
        .save_entry(
            CHAMBER_FAMILY_ESTATE,
            None,
            "House Deed & Instructions".into(),
            "Call our estate attorney on Monday.".into(),
            false,
        )
        .unwrap();
    vault
        .add_attachment(CHAMBER_FAMILY_ESTATE, &estate.id, &sample_pdf)
        .unwrap();

    let shards = vault
        .generate_heirloom_shards_named(
            &shards_dir,
            Some([
                "Personal Safe".into(),
                "Home Box".into(),
                "Maya Chen".into(),
                "David Okafor".into(),
                "Offsite Safe".into(),
            ]),
        )
        .unwrap();
    let kit = vault.generate_recovery_kit(None).unwrap();
    vault.lock().unwrap();
    drop(vault);

    // 2. `vahren-cli inspect <vault.db> --json` must PASS with zero plaintext leaks
    let inspect_out = Command::new(cli_bin())
        .args(["inspect", db_path.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    assert!(
        inspect_out.status.success(),
        "inspect failed: {}",
        String::from_utf8_lossy(&inspect_out.stderr)
    );
    let inspect_json: serde_json::Value = serde_json::from_slice(&inspect_out.stdout).unwrap();
    assert_eq!(inspect_json["passed_all_forensic_checks"], true);
    assert_eq!(inspect_json["all_header_slots_uniform"], true);
    assert_eq!(inspect_json["has_legacy_plaintext_settings"], false);
    assert_eq!(inspect_json["has_plaintext_pbee_column"], false);

    // 3. `vahren-cli verify-shard <shard>` must PASS
    let verify_out = Command::new(cli_bin())
        .args(["verify-shard", &shards[2].path, "--json"])
        .output()
        .unwrap();
    assert!(verify_out.status.success());
    let verify_json: serde_json::Value = serde_json::from_slice(&verify_out.stdout).unwrap();
    assert_eq!(verify_json["checksum_valid"], true);
    assert_eq!(verify_json["index"], 3);

    // 4. `vahren-cli heirloom-recover` with 2 shards MUST fail (threshold 3-of-5)
    let two_shards_out = Command::new(cli_bin())
        .args([
            "heirloom-recover",
            db_path.to_str().unwrap(),
            "--shards",
            &shards[0].path,
            &shards[1].path,
        ])
        .output()
        .unwrap();
    assert!(!two_shards_out.status.success());

    // 5. `vahren-cli heirloom-recover` with 3 shards exports Family & Life + PDF, excludes Inner Hearth
    let heir_cmd = Command::new(cli_bin())
        .args([
            "heirloom-recover",
            db_path.to_str().unwrap(),
            "--shards",
            &shards[0].path,
            &shards[2].path,
            &shards[4].path,
            "--out",
            heir_out.to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        heir_cmd.status.success(),
        "heirloom-recover failed: {}",
        String::from_utf8_lossy(&heir_cmd.stderr)
    );
    let heir_json: serde_json::Value = serde_json::from_slice(&heir_cmd.stdout).unwrap();
    assert_eq!(heir_json["export"]["records_written"], 1);
    assert_eq!(heir_json["export"]["attachments_written"], 1);
    assert!(
        heir_json["verification"]["unreadable_private_records_count"]
            .as_u64()
            .unwrap()
            >= 1
    );

    let heir_md = fs::read_to_string(heir_out.join("recovered-family-pack.md")).unwrap();
    assert!(heir_md.contains("House Deed & Instructions"));
    assert!(!heir_md.contains("PRIVATE_THOUGHT_MUST_INCINERATE_ON_DEATH"));

    // 6. `vahren-cli emergency-recover --stdin` recovers ENTIRE sanctuary read-only!
    let mut child = Command::new(cli_bin())
        .args([
            "emergency-recover",
            db_path.to_str().unwrap(),
            "--stdin",
            "--out",
            emerg_out.to_str().unwrap(),
            "--json",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(kit.words.join(" ").as_bytes())
        .unwrap();
    let emerg_cmd = child.wait_with_output().unwrap();
    assert!(
        emerg_cmd.status.success(),
        "emergency-recover failed: {}",
        String::from_utf8_lossy(&emerg_cmd.stderr)
    );
    let emerg_json: serde_json::Value = serde_json::from_slice(&emerg_cmd.stdout).unwrap();
    assert_eq!(emerg_json["records_exported"], 2);
    assert_eq!(emerg_json["attachments_written"], 1);

    let emerg_md = fs::read_to_string(emerg_out.join("emergency-recovered-sanctuary.md")).unwrap();
    assert!(emerg_md.contains("PRIVATE_THOUGHT_MUST_INCINERATE_ON_DEATH"));
    assert!(emerg_md.contains("House Deed & Instructions"));

    // 7. `vahren-cli counsel-open --stdin` decrypts an encrypted attorney handoff packet offline!
    let counsel_pkt = dir.path().join("attorney-handoff.vahren-counsel");
    let counsel_out = dir.path().join("counsel-opened");
    let mut vault = SanctuaryVault::open_with_kdf(&db_path, KdfParams::fast_for_tests()).unwrap();
    vault.unlock("cli-test-passphrase-2026").unwrap();
    let fam_records = vault.list_chamber(CHAMBER_FAMILY_ESTATE).unwrap().records;
    vault
        .export_counsel_handoff(
            CHAMBER_FAMILY_ESTATE,
            &[fam_records[0].id.clone()],
            vahren_vault::counsel::CounselRecipientRole::Attorney,
            "Prepared for counsel review.",
            "counsel-phone-pass-2026",
            &counsel_pkt,
        )
        .unwrap();
    vault.lock().unwrap();

    let mut c_child = Command::new(cli_bin())
        .args([
            "counsel-open",
            counsel_pkt.to_str().unwrap(),
            "--out",
            counsel_out.to_str().unwrap(),
            "--stdin",
            "--json",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    c_child
        .stdin
        .take()
        .unwrap()
        .write_all(b"counsel-phone-pass-2026\n")
        .unwrap();
    let c_out = c_child.wait_with_output().unwrap();
    assert!(
        c_out.status.success(),
        "counsel-open failed: {}",
        String::from_utf8_lossy(&c_out.stderr)
    );
    let c_json: serde_json::Value = serde_json::from_slice(&c_out.stdout).unwrap();
    assert_eq!(c_json["entry_count"], 1);
    assert_eq!(c_json["attachment_count"], 1);
    let c_html = fs::read_to_string(counsel_out.join("Counsel-Handoff.html")).unwrap();
    assert!(c_html.contains("House Deed &amp; Instructions"));
    assert!(c_html.contains("Heppner"));
}
