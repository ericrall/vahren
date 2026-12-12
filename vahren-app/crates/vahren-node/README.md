# `vahren-node` — Self-Hosted Home Sanctuary Box Daemon

A single, zero-plaintext Rust binary (`#![forbid(unsafe_code)]`, no legacy RSA crates) that turns a Mac Mini, Raspberry Pi, or private Linux machine into your personal **Vahren Home Sanctuary Box**.

## What It Stores (Opaque Ciphertext Only)
- **Blind E2EE Sync Streams (`/v1/streams/{stream_id}/frames`):** 4 KiB-padded, hash-chained `XChaCha20-Poly1305` frames isolating `My Journal` and `Family Folder` streams.
- **Encrypted `vault.db` Backups (`/v1/backups/{backup_id}`):** Keyed by an `EstateRoot`-derived opaque ID so your family can recover the encrypted vault and open *only* your Family Folder with 3 printed envelopes even if your laptop is destroyed.
- **LAN PBEE Presence Slots (`/v1/pbee/{slot_id}`):** Optional home-box share storage (`S_node`).
- **30-Day Family Check-In Gate (`/v1/hsm/...`):** `FIPS 205 SLH-DSA` authenticated owner abort / heartbeat gate for Shard 5.

## Quick Run (macOS or Linux)
```bash
cd vahren-app
cargo run --release -p vahren-node -- --bind 127.0.0.1:18770 --data-dir ./my-home-node
```

Then open `Vahren.app` → **Settings → Sync & Backup**, enter `http://127.0.0.1:18770` (or your private Tailscale/LAN address), and click **Sync Now** or **Upload Encrypted Backup**.

## Deploy on Linux / Raspberry Pi / Docker
- **systemd (hardened sandbox):** `./deploy/install-home-node.sh` (installs [vahren-node.service](./deploy/vahren-node.service))
- **Docker:** `docker build -f vahren-app/crates/vahren-node/deploy/Dockerfile -t vahren-node .`

> **Transport Security Note:** `vahren-node` serves plain HTTP to avoid bundling TLS/RSA stacks inside the core node binary. For access outside `localhost`, bind exclusively to a **Tailscale** or **WireGuard** interface or place behind a TLS-terminating reverse proxy (e.g. Caddy).
