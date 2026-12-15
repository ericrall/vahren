# Vahren `v0.6.0` Native Desktop Sanctuary (`vahren-app`)

A local-first, zero-Node, zero-RSA native desktop application built in Rust (`Tauri v2` + `vahren-vault` + `vahren-core` + bundled SQLite), distributed as a Developer ID-signed and Apple-notarized `.dmg` and via Homebrew (`brew install --cask ericrall/vahren/vahren`).

## What Runs on Disk Today (`v0.6.0`)

| Capability | Shipped Implementation |
| :--- | :--- |
| **Argon2id + 3-Slot Plausible Deniability & Recovery Sheet** | Memory-hard **Argon2id** (`64 MiB`, `t=3`, `p=1`) sealing three identical-length header slots (`slot_id = 0` Real, `slot_id = 1` Travel Decoy or chaff, `slot_id = 2` 24-word checksummed Personal Backup Key or chaff), plus `change_passphrase`, Re-Key & Compact crypto-shredding, and printable 1-page HTML Backup Key. |
| **Forensically Hardened Zero-Plaintext SQLite + `VACUUM` Backups** | `PRAGMA secure_delete = ON`, `wal_checkpoint(TRUNCATE)` on lock, zero plaintext `settings` table, zero plaintext PBEE columns, 8 uniform chaff rows, keyed `BLAKE3` `bucket_tag`s, 512 B / 4 KiB padded `XChaCha20-Poly1305`, and 1-click atomic `VACUUM INTO` encrypted vault snapshots. |
| **In-Process Hardware Touch ID + Emergency Lockdown (`⌘⇧L`)** | In-process Apple Data Protection Keychain (`vahren-macos-keychain` using `kSecUseDataProtectionKeychain` + `.biometryCurrentSet`) wrapping vault roots under a random 32-byte KEK (raw passphrase is never written to Keychain). Pressing `⌘⇧L` locks immediately and deletes the Keychain KEK (`SecItemDelete`) and sidecar wrap file. |
| **Assume-Spyware Mode (Blast-Radius Containment)** | Optional High-Isolation Mode keeps at most 1 decrypted note body in UI memory at a time, defers all PBEE split-note materialization until a user clicks 1 specific note (requiring 1 physical tap on iPhone Mac Key), clears editor state on switch/blur, pauses bulk in-RAM memory indexing, and sets OS window capture protection (`setContentProtected`, with honest documentation that macOS 15+ `ScreenCaptureKit` bypasses app-level capture flags). |
| **Zero-Dongle Two-Half Splitting + Bonjour Discovery** | Auto-discovers nearby iPhone Mac Key companions (`_vahren-pbee._tcp`) or connects to a self-hosted `vahren-node` Home Box over LAN/Tailscale (plus optional USB folder fallback). Sealed entries XOR-split ciphertext (`S_node` in `vault.db`, `S_token` on iPhone/Home Box/USB) so disconnected Mac storage holds mathematically 0 bits. |
| **Zero-Cloud Transfer & Bidirectional Optical Air-Gap QR (`VUR1`)** | Single-use 120s local Wi-Fi QR transfer (`transfer.rs`) plus bidirectional pure-Rust rateless fountain-coded `VUR1` animated optical QR streaming and Mac webcam scanning (`ur_qr.rs` + `rqrr`) for both single notes (`VHRNNT01`, zero password prompt) and passphrase-sealed `.vahren-backup` (`VHRNBK01`) archives wire-compatible with `vahren-ios`. |
| **Encrypted Attachments, Voice Memos & 3-of-5 Recovery Envelopes** | Attach encrypted PDFs, photos, or offline voice memos (optional local `whisper-cli` transcription). Export 5 separate recovery envelopes (`.vahren-shard` + printable `VHRN-1-...` paper codes) for a secondary shared folder without exposing your primary vault. |
| **Streaming `127.0.0.1` Local AI** | WebView CSP enforces `connect-src 'none'`. Rust `local_ai.rs` binds raw IPv4 `[127, 0, 0, 1]` to stream tokens from managed `llama-server` or Ollama/LM Studio with `.sha256` sidecar verification. |
| **Standalone Zero-GUI CLI (`vahren-cli`) & Home Box (`vahren-node`)** | Pure-Rust, zero-RSA CLI ([crates/vahren-cli/src/main.rs](./crates/vahren-cli/src/main.rs)) for passphrase-free forensic `inspect`, shard verification, recovery, and `.vahren-counsel` letters; plus self-hosted blind sync & presence server ([crates/vahren-node](./crates/vahren-node)). |

---

## Run & Verify Locally (Zero Node / Zero npm Required)

```bash
cd vahren-app
cargo test --release --workspace
cargo clippy --workspace --all-targets -- -D warnings

# Build and launch Vahren.app locally
./scripts/bundle-macos.sh
open ./Vahren.app
```

For production Developer ID signing and Apple notarization, see [scripts/build-dmg.sh](./scripts/build-dmg.sh) and [security/REPRODUCIBLE-BUILDS.md](../security/REPRODUCIBLE-BUILDS.md).
