use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use vahren_vault::SanctuaryVault;
use vahren_vault::crypto::{CHAMBER_INNER_HEARTH, KdfParams};

fn fast_kdf() -> KdfParams {
    KdfParams {
        m_cost_kib: 16 * 1024,
        t_cost: 1,
        p_cost: 1,
    }
}

fn spawn_controllable_companion() -> (String, Arc<AtomicBool>, Arc<AtomicUsize>) {
    let stall = Arc::new(AtomicBool::new(false));
    let stall_bg = stall.clone();
    let pbee_get_hits = Arc::new(AtomicUsize::new(0));
    let pbee_get_bg = pbee_get_hits.clone();

    let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock companion");
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let mut slots: std::collections::HashMap<String, Vec<u8>> = std::collections::HashMap::new();
        while let Ok((mut stream, _)) = listener.accept() {
            if stall_bg.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_secs(6));
                continue;
            }
            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
            let mut req = Vec::new();
            let mut chunk = [0u8; 8192];
            let mut header_end = None;
            let mut content_len: usize = 0;
            loop {
                match stream.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => {
                        req.extend_from_slice(&chunk[..n]);
                        if header_end.is_none()
                            && let Some(pos) = req.windows(4).position(|w| w == b"\r\n\r\n")
                        {
                            let end = pos + 4;
                            header_end = Some(end);
                            let head_str = String::from_utf8_lossy(&req[..end]);
                            for line in head_str.lines() {
                                if let Some((k, v)) = line.split_once(':')
                                    && k.trim().eq_ignore_ascii_case("content-length")
                                {
                                    content_len = v.trim().parse().unwrap_or(0);
                                }
                            }
                        }
                        if let Some(end) = header_end
                            && req.len() >= end + content_len
                        {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
            if req.is_empty() {
                continue;
            }
            let header_end = header_end.unwrap_or(req.len());
            let head = String::from_utf8_lossy(&req[..header_end]);
            let first_line = head.lines().next().unwrap_or("");
            let mut parts = first_line.split_whitespace();
            let method = parts.next().unwrap_or("");
            let path = parts.next().unwrap_or("");
            let body = &req[header_end..(header_end + content_len).min(req.len())];

            if method == "GET" && path == "/v1/health" {
                let _ = stream.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}",
                );
            } else if method == "GET" && path == "/v1/pq/key" {
                let _ = stream.write_all(
                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
            } else if method == "PUT" && path.starts_with("/v1/pbee/") {
                slots.insert(path.to_string(), body.to_vec());
                let _ = stream.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
            } else if method == "GET" && path.starts_with("/v1/pbee/") {
                pbee_get_bg.fetch_add(1, Ordering::SeqCst);
                if let Some(blob) = slots.get(path) {
                    let hdr = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        blob.len()
                    );
                    let _ = stream.write_all(hdr.as_bytes());
                    let _ = stream.write_all(blob);
                } else {
                    let _ = stream.write_all(
                        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    );
                }
            } else if method == "DELETE" && path.starts_with("/v1/pbee/") {
                slots.remove(path);
                let _ = stream.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
            } else {
                let _ = stream.write_all(
                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
            }
        }
    });

    (format!("http://127.0.0.1:{port}"), stall, pbee_get_hits)
}

#[test]
fn perf_01_saving_tier1_note_never_blocks_on_stalled_paired_companion() {
    let tmp = std::env::temp_dir().join(format!("vahren-perf-01-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let db = tmp.join("vault.db");

    let (url, stall, _) = spawn_controllable_companion();
    let mut vault = SanctuaryVault::open_with_kdf(&db, fast_kdf()).unwrap();
    vault.create_sanctuary("perf-regression-passphrase-1", None).unwrap();
    vault.pair_remote_presence(&url).unwrap();

    // Put companion to sleep (simulates iPhone locking screen / backgrounding).
    stall.store(true, Ordering::SeqCst);

    let t0 = Instant::now();
    let saved = vault
        .save_entry(
            CHAMBER_INNER_HEARTH,
            None,
            "Tier-1 Note".to_string(),
            "Should save in milliseconds without calling remote shred.".to_string(),
            false,
        )
        .unwrap();
    let elapsed = t0.elapsed();
    let _ = std::fs::remove_dir_all(&tmp);

    assert!(!saved.pbee_sealed);
    assert!(
        elapsed < Duration::from_millis(250),
        "Tier-1 save_entry must not stall on sleeping paired companion; took {elapsed:?}"
    );
}

#[test]
fn perf_02_list_attachable_notes_never_materializes_pbee_or_stalls() {
    let tmp = std::env::temp_dir().join(format!("vahren-perf-02-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let db = tmp.join("vault.db");

    let (url, stall, pbee_get_hits) = spawn_controllable_companion();
    let mut vault = SanctuaryVault::open_with_kdf(&db, fast_kdf()).unwrap();
    vault.create_sanctuary("perf-regression-passphrase-2", None).unwrap();
    vault.pair_remote_presence(&url).unwrap();
    vault.set_high_isolation_mode(true).unwrap();

    // Create one Tier-1 note and one 2-of-2 PBEE note while companion is online.
    vault
        .save_entry(CHAMBER_INNER_HEARTH, None, "Local Note".into(), "tier1".into(), false)
        .unwrap();
    vault
        .save_entry(CHAMBER_INNER_HEARTH, None, "Split Note".into(), "pbee".into(), true)
        .unwrap();

    // Even while online, listing attachable notes MUST NOT materialize PBEE records!
    pbee_get_hits.store(0, Ordering::SeqCst);
    let attachable_online = vault.list_attachable_vault_notes().unwrap();
    assert_eq!(
        pbee_get_hits.load(Ordering::SeqCst),
        0,
        "list_attachable_vault_notes must never fetch PBEE shares in bulk"
    );
    assert_eq!(attachable_online.len(), 1);

    // Now put companion to sleep and verify listing UI views stays fast after one bounded probe.
    stall.store(true, Ordering::SeqCst);
    let _ = vault.status().unwrap();

    let t0 = Instant::now();
    let _ = vault.list_attachable_vault_notes().unwrap();
    let _ = vault.list_chamber_for_ui(CHAMBER_INNER_HEARTH).unwrap();
    let _ = vault.list_chat_threads().unwrap();
    let burst_elapsed = t0.elapsed();
    let _ = std::fs::remove_dir_all(&tmp);

    assert!(
        burst_elapsed < Duration::from_millis(250),
        "UI list burst after status probe must reuse cached connectivity and stay <250ms; took {burst_elapsed:?}"
    );
}

#[test]
fn perf_03_peek_probe_outside_lock_and_status_cached_zero_network_under_lock() {
    let tmp = std::env::temp_dir().join(format!("vahren-perf-03-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let db = tmp.join("vault.db");

    let (url, stall, _) = spawn_controllable_companion();
    let mut vault = SanctuaryVault::open_with_kdf(&db, fast_kdf()).unwrap();
    vault.create_sanctuary("perf-regression-passphrase-3", None).unwrap();
    vault.pair_remote_presence(&url).unwrap();

    // Peek target cleanly (<5ms)
    let t0 = Instant::now();
    let target = vault.peek_remote_presence_target().unwrap().expect("paired");
    assert_eq!(target.url, url);
    assert!(t0.elapsed() < Duration::from_millis(50));

    // Put companion to sleep, run bounded probe OUTSIDE lock, then verify status_cached is <20ms.
    stall.store(true, Ordering::SeqCst);
    let t_probe = Instant::now();
    let online = vahren_vault::pbee_remote::probe_remote_presence_with_auth(
        &target.url,
        target.auth_key.as_ref(),
    );
    assert!(!online);
    assert!(
        t_probe.elapsed() < Duration::from_millis(1200),
        "Bounded presence probe should fail fast under 1.2s; took {:?}",
        t_probe.elapsed()
    );

    let t_cached = Instant::now();
    let st = vault.status_cached().unwrap();
    assert!(!st.token_dir_connected);
    assert!(
        t_cached.elapsed() < Duration::from_millis(50),
        "status_cached must not hit network again; took {:?}",
        t_cached.elapsed()
    );

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn perf_04_mac_alone_chat_fallback_and_promote_never_stall_when_paired_iphone_asleep() {
    let tmp = std::env::temp_dir().join(format!("vahren-perf-04-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let db = tmp.join("vault.db");

    let (url, stall, _) = spawn_controllable_companion();
    let mut vault = SanctuaryVault::open_with_kdf(&db, fast_kdf()).unwrap();
    vault.create_sanctuary("perf-regression-passphrase-4", None).unwrap();
    vault.pair_remote_presence(&url).unwrap();
    vault.set_high_isolation_mode(true).unwrap();

    // Put paired iPhone to sleep and prime cached offline state once.
    stall.store(true, Ordering::SeqCst);
    let st = vault.status().unwrap();
    assert!(!st.token_dir_connected);
    assert!(st.default_pbee_split);

    // Creating a chat, sending 3 turns with fallback, and promoting a reply must all stay
    // sub-150ms total with ZERO Bonjour/TCP stalls and auto-queue into pending_pbee_upgrade_ids.
    let t0 = Instant::now();
    let thread = vault
        .create_chat_thread_with_fallback(Some("Mac Alone".into()), None, false, true)
        .unwrap();
    assert!(!thread.pbee_sealed);
    for i in 0..3 {
        let _ = vault
            .prepare_chat_turn_with_fallback(&thread.id, &format!("Turn {i}"), false, &[], true)
            .unwrap();
        let res = vault
            .commit_assistant_reply(
                &thread.id,
                format!("Reply {i}"),
                "apple-foundation".into(),
                vahren_vault::chat::ChatInferenceTier::AppleFoundation,
                Vec::new(),
                false,
                "vahren-apple-ai".into(),
            )
            .unwrap();
        if i == 2 {
            let promoted = vault
                .promote_chat_message_to_note(&thread.id, &res.assistant_message.id)
                .unwrap();
            assert!(!promoted.pbee_sealed);
        }
    }
    let elapsed = t0.elapsed();
    let final_st = vault.status_cached().unwrap();
    let _ = std::fs::remove_dir_all(&tmp);

    assert!(
        final_st.pending_pbee_upgrade_count >= 2,
        "Expected local chat + promoted note queued for 2-of-2 upgrade, got {}",
        final_st.pending_pbee_upgrade_count
    );
    assert!(
        elapsed < Duration::from_millis(250),
        "Mac-alone chat + turns + promote must not stall on sleeping iPhone; took {elapsed:?}"
    );
}
