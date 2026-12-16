use std::fs;
use std::path::PathBuf;

use tempfile::tempdir;
use vahren_core::heirloom::shamir_reconstruct;
use vahren_relay::start_relay_server;
use vahren_sync::client::{
    HsmRegisterRequest, backup_vault_to_relay, check_relay_health, derive_estate_backup_id_hex,
    download_encrypted_backup, hsm_initiate, hsm_register, hsm_status, hsm_submit_owner_action,
    hsm_try_release, sync_vault_with_relay,
};
use vahren_sync::hsm_gate::OwnerLivenessSigner;
use vahren_vault::SanctuaryVault;
use vahren_vault::crypto::{CHAMBER_FAMILY_ESTATE, CHAMBER_INNER_HEARTH, KdfParams};
use vahren_vault::heirloom::decode_shard_paper_code;

#[test]
fn live_tcp_relay_multi_device_sync_zero_plaintext_backup_recovery_and_hsm_gate() {
    let dir = tempdir().unwrap();
    let relay_db = dir.path().join("relay.db");
    let mut server = start_relay_server("127.0.0.1:0", &relay_db, "vahren-relay-test").unwrap();
    let url = server.base_url();

    // 1. Health endpoint works
    let health = check_relay_health(&url).unwrap();
    assert_eq!(health.service, "vahren-relay-test");
    assert_eq!(health.frames_count, 0);

    // 2. Create Mac vault (Real + Travel Decoy) and clone encrypted DB to simulate a 2nd synced device (iPhone)
    let mac_db = dir.path().join("mac.db");
    let iphone_db = dir.path().join("iphone.db");
    let mut mac = SanctuaryVault::open_with_kdf(&mac_db, KdfParams::fast_for_tests()).unwrap();
    mac.create_sanctuary("real-sync-pass-2026", Some("decoy-sync-pass-2026"))
        .unwrap();
    let shared_entry = mac
        .save_entry(
            CHAMBER_INNER_HEARTH,
            None,
            "Midnight Thought".into(),
            "SHARED_SECRET_ORIGIN_TEXT".into(),
            false,
        )
        .unwrap();
    mac.save_entry(
        CHAMBER_FAMILY_ESTATE,
        None,
        "Life Insurance & Will".into(),
        "Policy #88421 at Mutual Life.".into(),
        false,
    )
    .unwrap();
    mac.backup_encrypted_vault(&iphone_db).unwrap();

    // Verify Travel Decoy is structurally barred from syncing or uploading backups
    let mut decoy = SanctuaryVault::open_with_kdf(&iphone_db, KdfParams::fast_for_tests()).unwrap();
    decoy.unlock("decoy-sync-pass-2026").unwrap();
    assert!(sync_vault_with_relay(&mut decoy, &url).is_err());
    assert!(backup_vault_to_relay(&mut decoy, &url).is_err());
    decoy.lock().unwrap();

    // Unlock iPhone in Real mode
    let mut iphone = SanctuaryVault::open_with_kdf(&iphone_db, KdfParams::fast_for_tests()).unwrap();
    iphone.unlock("real-sync-pass-2026").unwrap();

    // Initial Mac sync pushes both chambers
    let r1 = sync_vault_with_relay(&mut mac, &url).unwrap();
    assert_eq!(r1.pushed_inner_frames, 1);
    assert_eq!(r1.pushed_family_frames, 1);

    // Simulate concurrent offline edits on BOTH Mac and iPhone to the same entry!
    mac.save_entry(
        CHAMBER_INNER_HEARTH,
        Some(&shared_entry.id),
        "Midnight Thought".into(),
        "MAC_OFFLINE_FLIGHT_EDIT".into(),
        false,
    )
    .unwrap();
    iphone
        .save_entry(
            CHAMBER_INNER_HEARTH,
            Some(&shared_entry.id),
            "Midnight Thought".into(),
            "IPHONE_BEDTIME_EDIT".into(),
            false,
        )
        .unwrap();

    // Sync Mac -> sync iPhone -> sync Mac: BOTH edits survive with ZERO data loss!
    let _ = sync_vault_with_relay(&mut mac, &url).unwrap();
    let r_ios = sync_vault_with_relay(&mut iphone, &url).unwrap();
    assert!(r_ios.pulled_inner_frames >= 1);
    let _ = sync_vault_with_relay(&mut mac, &url).unwrap();

    let mac_notes = mac.list_chamber(CHAMBER_INNER_HEARTH).unwrap().records;
    let ios_notes = iphone.list_chamber(CHAMBER_INNER_HEARTH).unwrap().records;
    let mac_bodies: Vec<&str> = mac_notes.iter().map(|r| r.body.as_str()).collect();
    let ios_bodies: Vec<&str> = ios_notes.iter().map(|r| r.body.as_str()).collect();
    assert!(mac_bodies.contains(&"MAC_OFFLINE_FLIGHT_EDIT"));
    assert!(mac_bodies.contains(&"IPHONE_BEDTIME_EDIT"));
    assert!(ios_bodies.contains(&"MAC_OFFLINE_FLIGHT_EDIT"));
    assert!(ios_bodies.contains(&"IPHONE_BEDTIME_EDIT"));

    // 3. Verify relay.db contains ZERO plaintext strings!
    let raw_relay_bytes = fs::read(&relay_db).unwrap();
    for secret in [
        b"MAC_OFFLINE_FLIGHT_EDIT".as_slice(),
        b"IPHONE_BEDTIME_EDIT".as_slice(),
        b"Policy #88421".as_slice(),
        b"Midnight Thought".as_slice(),
    ] {
        assert!(!raw_relay_bytes.windows(secret.len()).any(|w| w == secret));
    }

    // 4. Encrypted backup upload -> simulated destroyed laptop -> family recovers ONLY Family Folder
    let shards_dir = dir.path().join("envelopes");
    let envelopes = mac.generate_heirloom_shards(&shards_dir).unwrap();
    let backup_receipt = backup_vault_to_relay(&mut mac, &url).unwrap();
    assert!(backup_receipt.bytes > 0);

    // Heirs reconstruct EstateRoot from 3 printed paper codes -> derive backup_id -> pull vault.db!
    let parsed_shards: Vec<_> = envelopes[..3]
        .iter()
        .map(|s| decode_shard_paper_code(&s.paper_code).unwrap())
        .collect();
    let recovered_estate: [u8; 32] = shamir_reconstruct(&parsed_shards, 3)
        .unwrap()
        .try_into()
        .unwrap();
    let heir_backup_id = derive_estate_backup_id_hex(&recovered_estate);
    assert_eq!(heir_backup_id, backup_receipt.backup_id_hex);

    let pulled_db_bytes = download_encrypted_backup(&url, &heir_backup_id).unwrap();
    let recovered_db_path = dir.path().join("pulled-from-relay.db");
    fs::write(&recovered_db_path, &pulled_db_bytes).unwrap();
    let heir_vault =
        SanctuaryVault::open_with_kdf(&recovered_db_path, KdfParams::fast_for_tests()).unwrap();
    let shard_paths: Vec<PathBuf> = envelopes[..3].iter().map(|s| PathBuf::from(&s.path)).collect();
    let report = heir_vault.verify_heir_recovery(&shard_paths).unwrap();
    assert_eq!(report.recovered_bequeath_records.len(), 1);
    assert!(report.recovered_bequeath_records[0].body.contains("Policy #88421"));
    assert!(report.unreadable_private_records_count >= 1);

    // 5. Live HTTP SLH-DSA 30-day Check-In Gate (authoritative server clock; client clock ignored!)
    server.set_test_clock_day(Some(20_000));
    let signer = OwnerLivenessSigner::generate("vault-family-test").unwrap();
    let shard5 = decode_shard_paper_code(&envelopes[4].paper_code).unwrap();
    let reg = hsm_register(
        &url,
        &HsmRegisterRequest {
            vault_id: "vault-family-test".into(),
            owner_slh_dsa_pk_hex: hex::encode(signer.public_key_bytes()),
            shard_5_index: shard5.index,
            shard_5_bytes_hex: hex::encode(&shard5.bytes),
            required_delay_days: 30,
            initial_day: 20_000,
        },
    )
    .unwrap();
    assert_eq!(reg.state, "idle");

    // Duplicate registration MUST fail (409 Conflict)
    assert!(
        hsm_register(
            &url,
            &HsmRegisterRequest {
                vault_id: "vault-family-test".into(),
                owner_slh_dsa_pk_hex: hex::encode(signer.public_key_bytes()),
                shard_5_index: shard5.index,
                shard_5_bytes_hex: hex::encode(&shard5.bytes),
                required_delay_days: 0,
                initial_day: 20_000,
            },
        )
        .is_err()
    );

    server.set_test_clock_day(Some(20_010));
    let alert = hsm_initiate(&url, "vault-family-test", 0, "family check-in").unwrap();
    assert_eq!(alert.earliest_release_day, 20_040);
    // Client trying to lie about current_day = 99_999 MUST STILL BE BLOCKED by server clock!
    assert!(hsm_try_release(&url, "vault-family-test", 99_999).is_err());

    // Forged abort rejected (403)
    let mut forged = signer.sign_abort(20_015, 1, "forged").unwrap();
    forged.slh_dsa_signature[0] ^= 0xFF;
    assert!(hsm_submit_owner_action(&url, &forged).is_err());

    // Valid SLH-DSA owner abort permanently blocks Shard 5 release & rejects re-initiation
    let abort = signer.sign_abort(20_016, 1, "I am alive").unwrap();
    let st = hsm_submit_owner_action(&url, &abort).unwrap();
    assert_eq!(st.state, "aborted_by_living_owner");
    assert!(hsm_initiate(&url, "vault-family-test", 20_020, "re-trigger").is_err());
    server.set_test_clock_day(Some(20_500));
    assert!(hsm_try_release(&url, "vault-family-test", 20_500).is_err());

    // Separate uncontested vault expires after 30 authoritative server days and releases Shard 5
    server.set_test_clock_day(Some(20_000));
    hsm_register(
        &url,
        &HsmRegisterRequest {
            vault_id: "vault-expiry-test".into(),
            owner_slh_dsa_pk_hex: hex::encode(signer.public_key_bytes()),
            shard_5_index: shard5.index,
            shard_5_bytes_hex: hex::encode(&shard5.bytes),
            required_delay_days: 30,
            initial_day: 20_000,
        },
    )
    .unwrap();
    server.set_test_clock_day(Some(20_100));
    hsm_initiate(&url, "vault-expiry-test", 20_100, "uncontested claim").unwrap();
    server.set_test_clock_day(Some(20_130));
    let released = hsm_try_release(&url, "vault-expiry-test", 20_130).unwrap();
    assert_eq!(released.index, shard5.index);
    assert_eq!(released.bytes, shard5.bytes);
    assert_eq!(hsm_status(&url, "vault-expiry-test").unwrap().state, "released");

    server.stop();
}

#[test]
fn zero_dongle_home_box_two_half_presence_end_to_end() {
    let dir = tempdir().unwrap();
    let relay_db = dir.path().join("homebox.db");
    let vault_db = dir.path().join("mac-vault.db");

    // 1. Start live Home Box (vahren-node / vahren-relay)
    let mut server = start_relay_server("127.0.0.1:0", &relay_db, "vahren-node-homebox").unwrap();
    let bind_addr = server.addr.to_string();
    let url = server.base_url();

    // 2. Pair Mac vault with zero-dongle remote presence endpoint (no USB folder)
    let mut vault = SanctuaryVault::open_with_kdf(&vault_db, KdfParams::fast_for_tests()).unwrap();
    vault.create_sanctuary("zero-dongle-real-pass", None).unwrap();
    let st = vault.pair_remote_presence(&url).unwrap();
    assert_eq!(st.presence_kind.as_deref(), Some("remote"));
    assert!(st.token_dir_connected);

    // 3. Seal sensitive entry across Mac SQLite (S_node) + Home Box (S_token)
    let secret_body = "ZERO_DONGLE_CONFIDENTIAL_BOARD_MEMO_9941";
    let rec = vault
        .save_entry(
            CHAMBER_INNER_HEARTH,
            None,
            "Board Memo".into(),
            secret_body.into(),
            true,
        )
        .unwrap();
    assert!(rec.pbee_sealed);
    assert_eq!(vault.status().unwrap().pbee_record_count, 1);
    assert_eq!(check_relay_health(&url).unwrap().pbee_slots_count, 1);

    // Verify neither Mac SQLite nor Home Box SQLite contains plaintext
    let mac_bytes = std::fs::read(&vault_db).unwrap();
    let box_bytes = std::fs::read(&relay_db).unwrap();
    assert!(!mac_bytes.windows(secret_body.len()).any(|w| w == secret_body.as_bytes()));
    assert!(!box_bytes.windows(secret_body.len()).any(|w| w == secret_body.as_bytes()));

    let proof = vault
        .inspect_disk_proof(CHAMBER_INNER_HEARTH, &rec.id)
        .unwrap();
    assert!(proof.pbee_sealed);
    assert!(proof.token_file_present);
    assert!(
        proof
            .token_file_path
            .as_deref()
            .unwrap_or("")
            .contains("/v1/pbee/")
    );

    // Reads cleanly while Home Box is reachable
    let online_list = vault.list_chamber(CHAMBER_INNER_HEARTH).unwrap();
    assert_eq!(online_list.records.len(), 1);
    assert_eq!(online_list.records[0].body, secret_body);
    assert!(online_list.detached_pbee_records.is_empty());

    // 4. Disconnect Home Box (e.g., tunnel off while traveling) -> Mac alone yields 0 readable entries
    server.stop();
    let offline_st = vault.status().unwrap();
    assert!(!offline_st.token_dir_connected);
    let offline_list = vault.list_chamber(CHAMBER_INNER_HEARTH).unwrap();
    assert!(offline_list.records.is_empty());
    assert_eq!(offline_list.detached_pbee_records.len(), 1);
    assert_eq!(offline_list.detached_pbee_records[0].id, rec.id);

    // 5. Reconnect Home Box on same address & SQLite -> entry immediately materializes whole in RAM
    let mut server2 = start_relay_server(&bind_addr, &relay_db, "vahren-node-homebox").unwrap();
    let reconnected_list = vault.list_chamber(CHAMBER_INNER_HEARTH).unwrap();
    assert_eq!(reconnected_list.records.len(), 1);
    assert_eq!(reconnected_list.records[0].body, secret_body);
    assert!(reconnected_list.detached_pbee_records.is_empty());

    // 6. Safely convert back to standard single-Mac Tier-1 AEAD & delete remote slot
    let after_detach = vault.detach_token_dir(true).unwrap();
    assert!(after_detach.paired_token_dir.is_none());
    assert!(after_detach.presence_kind.is_none());
    assert_eq!(after_detach.pbee_record_count, 0);
    assert_eq!(check_relay_health(&url).unwrap().pbee_slots_count, 0);

    server2.stop();
    let standard_list = vault.list_chamber(CHAMBER_INNER_HEARTH).unwrap();
    assert_eq!(standard_list.records.len(), 1);
    assert_eq!(standard_list.records[0].body, secret_body);
    assert!(!standard_list.records[0].pbee_sealed);
}

#[test]
fn home_box_lan_gpu_streaming_chat_leaves_zero_plaintext_in_db() {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::AtomicBool;
    use vahren_vault::local_ai::{
        ChatTurn, probe_home_box_ai, stream_home_box_chat_messages,
    };

    let dir = tempdir().unwrap();
    let relay_db = dir.path().join("homebox-ai.db");

    // 1. Mock local GPU llama-server on Home Box loopback
    let mock_gpu = TcpListener::bind("127.0.0.1:0").unwrap();
    let gpu_port = mock_gpu.local_addr().unwrap().port();
    let gpu_thread = std::thread::spawn(move || {
        // Expect 3 connections: GET /v1/models (probe), GET /v1/models (chat probe), POST /v1/chat/completions
        for _ in 0..3 {
            let (mut s, _) = mock_gpu.accept().unwrap();
            let mut buf = [0u8; 8192];
            let n = s.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            if req.starts_with("GET /v1/models") {
                let body = r#"{"data":[{"id":"qwen3-32b-home-gpu"}]}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = s.write_all(resp.as_bytes());
            } else {
                let sse = "data: {\"choices\":[{\"delta\":{\"content\":\"Home Box GPU \"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"answered privately.\"}}]}\n\ndata: [DONE]\n\n";
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    sse.len(),
                    sse
                );
                let _ = s.write_all(resp.as_bytes());
            }
        }
    });

    let mut server = start_relay_server("127.0.0.1:0", &relay_db, "vahren-node").unwrap();
    server.set_test_ai_port(Some(gpu_port));
    let url = server.base_url();

    // 2. Client probes Home Box models & streams a multi-turn LAN GPU chat
    let st = probe_home_box_ai(&url).unwrap();
    assert!(st.available);
    assert_eq!(st.active_model.as_deref(), Some("qwen3-32b-home-gpu"));

    let cancel = AtomicBool::new(false);
    let mut streamed = String::new();
    let res = stream_home_box_chat_messages(
        &url,
        "You are private.",
        &[ChatTurn {
            role: "user".into(),
            content: "UNIQUE_SENSITIVE_PROMPT_LAN_7731".into(),
        }],
        Some("qwen3-32b-home-gpu"),
        &cancel,
        |tok| streamed.push_str(tok),
    )
    .unwrap();
    gpu_thread.join().unwrap();
    server.stop();

    assert_eq!(streamed, "Home Box GPU answered privately.");
    assert_eq!(res.model, "qwen3-32b-home-gpu");
    assert!(res.engine.contains("home-box"));

    // 3. Zero prompt or reply plaintext ever written to Home Box SQLite DB
    let raw_db = std::fs::read(&relay_db).unwrap();
    let raw_str = String::from_utf8_lossy(&raw_db);
    assert!(!raw_str.contains("UNIQUE_SENSITIVE_PROMPT_LAN_7731"));
    assert!(!raw_str.contains("answered privately"));
}
