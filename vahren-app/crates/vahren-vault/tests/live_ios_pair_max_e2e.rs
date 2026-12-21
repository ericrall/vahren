use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use tempfile::tempdir;
use vahren_vault::SanctuaryVault;
use vahren_vault::crypto::{CHAMBER_INNER_HEARTH, KdfParams};
use vahren_vault::transfer::start_onboarding_phone_link_server;

fn wait_for_file(dir: &Path, name: &str, timeout: Duration) -> Result<String, String> {
    let target = dir.join(name);
    let start = Instant::now();
    while start.elapsed() < timeout {
        if target.exists() {
            return fs::read_to_string(&target)
                .map_err(|e| format!("Failed reading {}: {e}", target.display()));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err(format!("Timed out waiting for {}", target.display()))
}

#[test]
fn live_rust_mac_to_swift_iphone_pair_max_split_relaunch_and_relink_e2e() {
    if !cfg!(target_os = "macos") {
        // VahrenMobileKit uses Apple CryptoKit/Network.framework (macOS/iOS only).
        return;
    }
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let ios_dir = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
        .expect("workspace parent")
        .join("vahren-ios");
    if !ios_dir.join("Package.swift").exists() {
        return;
    }

    let tmp = tempdir().expect("tempdir");
    let db_path = tmp.path().join("mac-vault.db");
    let ios_state_dir = tmp.path().join("Application Support").join("Vahren");
    let control_dir = tmp.path().join("control");
    fs::create_dir_all(&ios_state_dir).expect("create spaced ios state dir");
    fs::create_dir_all(&control_dir).expect("create control dir");

    vahren_vault::diagnostics::clear();

    let mut vault = SanctuaryVault::open_with_kdf(&db_path, KdfParams::fast_for_tests()).unwrap();
    vault
        .create_sanctuary("mac-master-e2e-pass", None)
        .expect("create mac vault");

    // Pick a free ephemeral port for iOS LocalPresenceServer so parallel tests never collide
    let probe_listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    let ios_port = probe_listener.local_addr().unwrap().port();
    drop(probe_listener);

    // Phase 1: Start Mac onboarding Max Security server (`vahren://pair-max?...`)
    let bundle1 = vault.build_local_transfer_bundle().expect("bundle1");
    let handle1 =
        start_onboarding_phone_link_server(bundle1, 180, Some("127.0.0.1")).expect("start server1");
    let step1_uri = handle1.offer.uri.clone();
    let auth_hex1 = handle1
        .pairing_auth_key_hex()
        .expect("auth hex1")
        .to_string();

    let mut swift_child = Command::new("swift")
        .args([
            "test",
            "--package-path",
            ios_dir.to_str().unwrap(),
            "--filter",
            "liveRustMacToSwiftIphonePairMaxEndToEnd",
        ])
        .env("VAHREN_LIVE_PAIRMAX_STEP1_URI", &step1_uri)
        .env("VAHREN_LIVE_PAIRMAX_STATE_DIR", &ios_state_dir)
        .env("VAHREN_LIVE_PAIRMAX_CONTROL_DIR", &control_dir)
        .env("VAHREN_LIVE_PAIRMAX_PORT", ios_port.to_string())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn swift live e2e");

    // Wait for iOS Swift process to claim step1_uri (allow cold SwiftPM build on CI runners)
    let wait_start = Instant::now();
    let companion1 = loop {
        let st = handle1.status();
        if st.claimed {
            break st.claimed_companion.expect("claimed companion1");
        }
        if let Ok(Some(exit_status)) = swift_child.try_wait() {
            let out = swift_child.wait_with_output().expect("read swift output");
            panic!(
                "Swift live e2e exited early ({exit_status}) before claiming step1 URI.\nSTDOUT:\n{}\nSTDERR:\n{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
        }
        assert!(
            wait_start.elapsed() < Duration::from_secs(180),
            "Timed out waiting for Swift iOS to claim step1 pair-max URI"
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    let negotiated_kem1 = handle1.negotiated_kem_alg();
    handle1.stop();
    assert_eq!(
        negotiated_kem1.as_deref(),
        Some(vahren_core::hybrid_kem::PQ_KEM_ALG_XWING_MLKEM1024),
        "Expected Swift iOS <-> Rust Mac QR pairing to negotiate live FIPS 203 ML-KEM-1024 X-Wing"
    );

    let linked_status = vault
        .complete_onboarding_phone_link(
            &companion1.companion_id,
            &companion1.companion_name,
            &companion1.presence_url,
            &auth_hex1,
        )
        .expect("Mac complete_onboarding_phone_link phase 1");
    assert!(linked_status.token_dir_connected);
    assert!(linked_status.default_pbee_split);
    assert!(linked_status.high_isolation_mode);
    assert!(linked_status.pairing_authenticated);

    // Save 1 2-of-2 split Vault Note AND 1 2-of-2 split Saved AI Chat
    let secret_body = "CONFIDENTIAL-2OF2-TOKEN-991-DO-NOT-LOG";
    let saved_note = vault
        .save_entry(
            CHAMBER_INNER_HEARTH,
            None,
            "Secret Board Plan".to_string(),
            secret_body.to_string(),
            true,
        )
        .expect("save 2-of-2 split note");
    assert!(saved_note.pbee_sealed);

    let saved_chat = vault
        .create_chat_thread(Some("Split Private Chat".to_string()), None, false)
        .expect("create 2-of-2 split chat");
    assert!(saved_chat.pbee_sealed);

    let listed = vault
        .list_chamber_for_ui(CHAMBER_INNER_HEARTH)
        .expect("list ui");
    assert!(
        listed
            .detached_pbee_records
            .iter()
            .any(|s| s.id == saved_note.id)
    );
    assert!(
        listed
            .detached_pbee_records
            .iter()
            .any(|s| s.id == saved_chat.id)
    );

    // Phase 2: Tell iOS to lock, tear down, relaunch from "Application Support/Vahren", unlock, restart bridge
    fs::write(control_dir.join("phase2_lock_relaunch_unlock.flag"), "go").unwrap();
    wait_for_file(&control_dir, "phase2_ready.flag", Duration::from_secs(20))
        .expect("phase2 ready");

    // Mac verifies connection and opens the 2-of-2 split note (triggers live iOS per-note approval!)
    assert!(vault.status().unwrap().token_dir_connected);
    let opened_phase2 = vault
        .open_record(CHAMBER_INNER_HEARTH, &saved_note.id)
        .expect("Phase 2 open 2-of-2 note after iOS relaunch + approval");
    assert_eq!(opened_phase2.body, secret_body);

    // Phase 3: Tell iOS to lock, start a 2nd Mac QR link, iOS re-links WHILE LOCKED!
    fs::write(control_dir.join("phase3_lock.flag"), "go").unwrap();
    wait_for_file(&control_dir, "phase3_locked.flag", Duration::from_secs(15))
        .expect("phase3 locked");

    let bundle2 = vault.build_local_transfer_bundle().expect("bundle2");
    let handle2 =
        start_onboarding_phone_link_server(bundle2, 60, Some("127.0.0.1")).expect("start server2");
    let auth_hex2 = handle2
        .pairing_auth_key_hex()
        .expect("auth hex2")
        .to_string();
    fs::write(control_dir.join("phase3_relink_uri.txt"), &handle2.offer.uri).unwrap();

    let wait_start2 = Instant::now();
    let companion2 = loop {
        let st = handle2.status();
        if st.claimed {
            break st.claimed_companion.expect("claimed companion2");
        }
        assert!(
            wait_start2.elapsed() < Duration::from_secs(25),
            "Timed out waiting for Swift iOS to claim phase 3 re-link URI"
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    let negotiated_kem2 = handle2.negotiated_kem_alg();
    handle2.stop();
    assert_eq!(
        negotiated_kem2.as_deref(),
        Some(vahren_core::hybrid_kem::PQ_KEM_ALG_XWING_MLKEM1024),
        "Expected locked re-link QR pairing to negotiate live FIPS 203 ML-KEM-1024 X-Wing"
    );

    let relinked_status = vault
        .complete_onboarding_phone_link(
            &companion2.companion_id,
            &companion2.companion_name,
            &companion2.presence_url,
            &auth_hex2,
        )
        .expect("Mac complete_onboarding_phone_link phase 3");
    assert!(relinked_status.token_dir_connected);

    // THE CRITICAL ASSERTION: original 2-of-2 split note MUST STILL OPEN cleanly after locked re-link!
    let reopened_phase3 = vault
        .open_record(CHAMBER_INNER_HEARTH, &saved_note.id)
        .expect("Phase 3 open ORIGINAL 2-of-2 note after locked re-link");
    assert_eq!(reopened_phase3.body, secret_body);

    fs::write(control_dir.join("done.flag"), "ok").unwrap();
    let output = swift_child.wait_with_output().expect("wait swift");
    assert!(
        output.status.success(),
        "Swift live E2E failed:\nSTDOUT:\n{}\nSTDERR:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    // Verify live PQ transport status AND zero-plaintext diagnostics on BOTH Mac and iOS!
    let final_status = vault.status().unwrap();
    assert!(
        final_status
            .pq_transport_summary
            .as_deref()
            .unwrap_or("")
            .contains("ML-KEM-1024"),
        "Expected VaultStatus.pq_transport_summary to reflect live ML-KEM-1024, got: {:?}",
        final_status.pq_transport_summary
    );
    let mac_diag = vahren_vault::diagnostics::format_safe_report(None);
    let ios_diag = fs::read_to_string(control_dir.join("ios_diagnostics.txt")).unwrap();
    assert!(mac_diag.contains("PUT"));
    assert!(mac_diag.contains("GET"));
    assert!(mac_diag.contains("HTTP 200"));
    assert!(mac_diag.contains("pq_handshake"));
    assert!(mac_diag.contains("vahren-xwing-mlkem1024-v1"));
    assert!(ios_diag.contains("pair-max complete"));
    assert!(ios_diag.contains("approved 200"));
    assert!(ios_diag.contains("POST /v1/pq/handshake alg=vahren-xwing-mlkem1024-v1 psk=true -> 200"));
    assert!(ios_diag.contains("pq=vahren-xwing-mlkem1024-v1"));
    assert!(!mac_diag.contains(secret_body));
    assert!(!mac_diag.contains("Secret Board Plan"));
    assert!(!ios_diag.contains(secret_body));
    assert!(!ios_diag.contains("Secret Board Plan"));
}
