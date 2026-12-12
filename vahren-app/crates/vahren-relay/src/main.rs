#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::time::Duration;

use vahren_relay::start_relay_server;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut bind = "127.0.0.1:18770".to_string();
    let mut db = PathBuf::from("./vahren-relay.db");

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--bind" if i + 1 < args.len() => {
                bind = args[i + 1].clone();
                i += 2;
            }
            "--db" if i + 1 < args.len() => {
                db = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--help" | "-h" => {
                println!(
                    "vahren-relay — Zero-plaintext blind E2EE sync & backup relay\n\
                     Usage: vahren-relay [--bind 127.0.0.1:18770] [--db ./vahren-relay.db]"
                );
                return;
            }
            _ => i += 1,
        }
    }

    let server = match start_relay_server(&bind, &db, "vahren-relay") {
        Ok(s) => s,
        Err(e) => {
            eprintln!("ERROR: {e}");
            std::process::exit(1);
        }
    };
    println!(
        "vahren-relay listening on {} (zero-plaintext SQLite: {})",
        server.base_url(),
        db.display()
    );
    loop {
        std::thread::sleep(Duration::from_secs(60));
    }
}
