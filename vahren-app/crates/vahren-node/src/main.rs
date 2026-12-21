//! `vahren-node` — Plug-and-Play Home Sanctuary Box Daemon (Phase 4 Open Reference).
//!
//! Runs on a Raspberry Pi, Mac Mini, or home Linux box on your private LAN / Tailscale tailnet:
//! - Blind E2EE sync relay (`POST/GET /v1/streams/{stream_id}/frames`) for Mac + iPhone
//! - Encrypted `vault.db` backup store (`PUT/GET /v1/backups/{backup_id}`) for disaster & family recovery
//! - LAN PBEE presence share storage (`PUT/GET/DELETE /v1/pbee/{slot_id}`)
//! - `FIPS 205 SLH-DSA` 30-day Family Check-In gate (`/v1/hsm/...`)
//! - Health endpoint (`GET /v1/health`) reporting local AI reachability (`127.0.0.1:18434`/`11434`)
//!
//! Zero accounts, zero plaintext, zero telemetry, zero RSA, `#![forbid(unsafe_code)]`.

#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::time::Duration;

use vahren_relay::start_relay_server;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut bind = std::env::var("VAHREN_NODE_BIND").unwrap_or_else(|_| "127.0.0.1:18770".into());
    let mut data_dir = std::env::var("VAHREN_NODE_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("./vahren-node-data"));
    let mut require_pq = matches!(
        std::env::var("VAHREN_NODE_REQUIRE_PQ").as_deref(),
        Ok("1" | "true" | "TRUE" | "yes")
    );

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--bind" if i + 1 < args.len() => {
                bind = args[i + 1].clone();
                i += 2;
            }
            "--data-dir" if i + 1 < args.len() => {
                data_dir = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--require-pq" => {
                require_pq = true;
                i += 1;
            }
            "--help" | "-h" => {
                println!(
                    "vahren-node: Vahren Home Sanctuary Box Daemon\n\
                     \n\
                     Usage: vahren-node [--bind 127.0.0.1:18770] [--data-dir ./vahren-node-data] [--require-pq]\n\
                     \n\
                     Env vars:\n\
                       VAHREN_NODE_BIND        Bind address (default 127.0.0.1:18770; use Tailscale/LAN IP for phone sync)\n\
                       VAHREN_NODE_DATA_DIR    Directory for opaque SQLite store (default ./vahren-node-data)\n\
                       VAHREN_NODE_REQUIRE_PQ  Set to 1 to reject unencrypted LAN AI chat and PBEE requests\n\
                     \n\
                     Security note: vahren-node never holds decryption keys or plaintext. LAN GPU AI chat and\n\
                     PBEE endpoints negotiate live X-Wing (FIPS 203 ML-KEM-1024 + X25519) session encryption."
                );
                return;
            }
            _ => i += 1,
        }
    }

    let db_path = data_dir.join("home-node.db");
    let server = match start_relay_server(&bind, &db_path, "vahren-node") {
        Ok(s) => s,
        Err(e) => {
            eprintln!("ERROR starting vahren-node: {e}");
            std::process::exit(1);
        }
    };
    if require_pq {
        server.set_require_pq(true);
    }

    println!("===========================================================");
    println!("  Vahren Home Sanctuary Box (vahren-node v{})", env!("CARGO_PKG_VERSION"));
    println!("===========================================================");
    println!("  Listening : {}", server.base_url());
    println!("  Data DB   : {} (opaque ciphertext only)", db_path.display());
    println!("  Health    : {}/v1/health", server.base_url());
    println!(
        "  PQ KEM    : X-Wing (FIPS 203 ML-KEM-1024 + X25519){}",
        if require_pq { " [STRICT --require-pq]" } else { "" }
    );
    println!();
    println!("  Paste {} into Vahren -> Settings -> Sync & Backup.", server.base_url());
    println!("  Press Ctrl-C to stop.");

    loop {
        std::thread::sleep(Duration::from_secs(60));
    }
}
