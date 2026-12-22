# Vahren `v0.17.2` Native Desktop Sanctuary (`vahren-app`)

A sovereign, local-first, zero-Node, zero-RSA native desktop application built in Rust (`Tauri v2` + `vahren-vault` + `vahren-core` + bundled SQLite), distributed as a Developer ID-signed and Apple-notarized `.dmg`, Sparkle 2 EdDSA-verified auto-updates, Homebrew (`brew install --cask ericrall/vahren/vahren`), and cross-platform Linux CLI/Home Box/desktop targets.

## What Runs on Disk Today (`v0.17.2`)

| Capability | Shipped Implementation |
| :--- | :--- |
| **Private Encrypted AI Chat (`VHRNCHAT1`) + True Ephemeral Chat** | Multi-turn AI conversations stored uniformly inside 512 B padded `XChaCha20-Poly1305` SQLite rows, plus a 1-click **Ephemeral Chat** toggle that runs strictly in volatile RAM (zero SQLite writes, zero iCloud sync frames, instant burn or auto-wipe on lock/close). Bundles Apple-notarized Metal `llama-server`, macOS 26+ 0-byte `vahren-apple-ai`, 8-way parallel resumable downloads pinned to immutable Hugging Face commit SHAs + compiled-in SHA-256 hashes, Load Custom `.gguf`, volatile in-RAM Vault/PDF RAG, offline ChatGPT/Claude import, and Private Home Server LAN GPU offload. |
| **Argon2id + 3-Slot Plausible Deniability & Recovery Sheet** | Memory-hard **Argon2id** (`64 MiB`, `t=3`, `p=1`) sealing three identical-length header slots (`slot_id = 0` Real, `slot_id = 1` Travel Decoy or chaff, `slot_id = 2` 24-word checksummed Personal Backup Key or chaff), plus `change_passphrase`, Refresh Vault Encryption (Re-Key & Compact crypto-shredding), and printable 1-page HTML Backup Key. |
| **Forensically Hardened Zero-Plaintext SQLite + Auto-Backup** | `PRAGMA secure_delete = ON`, `wal_checkpoint(TRUNCATE)` on lock, zero plaintext `settings` table, 8 uniform chaff rows, keyed `BLAKE3` `bucket_tag`s, 512 B / 4 KiB padded `XChaCha20-Poly1305`, permanent-delete sync tombstones, optional client-side E2EE **Mac <-> iPhone iCloud Drive sync** (`iCloud.digital.rall.vahren`, plus Zero-Apple 2-of-2 Split Key), and optional **Local Folder Auto-Backup** (rolling encrypted snapshots to any local/external drive with zero cloud dependency). |
| **In-Process Hardware Touch ID + Emergency Lockdown (`⌘⇧L`)** | In-process Apple Data Protection Keychain (`vahren-macos-keychain` using `kSecUseDataProtectionKeychain` + `.biometryCurrentSet`) wrapping vault roots under a random 32-byte KEK (raw passphrase is never written to Keychain), with structured cancel/fallback/lockout handling. Pressing `⌘⇧L` locks immediately and deletes the Keychain KEK (`SecItemDelete`) and sidecar wrap file. |
| **3-Level Protection & Optical Air-Gap QR (`VUR1`)** | Everyday, Paired Phone (Assume-Spyware 1-note-at-a-time memory ceiling + per-note physical tap approval on iPhone `_vahren-pbee._tcp` with `HTTP 429` flood blocking), and Offline Phone (bidirectional rateless fountain-coded `VUR1` animated optical QR + pure-Rust `rqrr` webcam scanner). |
| **Encrypted Attachments, Voice Memos & 3-of-5 Recovery Envelopes** | Attach encrypted PDFs, photos, or offline voice memos (optional local `whisper-cli` transcription). Export 5 separate recovery envelopes (`.vahren-shard` + printable `VHRN-1-...` paper codes) for a secondary shared folder without exposing your primary vault. |
| **WebView Containment & Disclosed Network Paths** | WebView CSP enforces `connect-src 'none'`. Native code has exactly 4 bounded outbound paths (EdDSA Sparkle `appcast.xml` toggleable off, user-clicked pinned Hugging Face downloads, opt-in iCloud Drive E2EE, and opt-in LAN sync). See [vahren.rall.digital/security/](https://vahren.rall.digital/security/). |
| **Standalone Zero-GUI CLI (`vahren-cli`) & Home Box (`vahren-node`)** | Pure-Rust, zero-RSA CLI ([crates/vahren-cli/src/main.rs](./crates/vahren-cli/src/main.rs)) for passphrase-free forensic `inspect`, shard verification, recovery, and `.vahren-counsel` letters; plus self-hosted blind sync, presence, and LAN GPU proxy server ([crates/vahren-node](./crates/vahren-node)). |

---

## Run & Verify Locally (Zero Node / Zero npm Required)

```bash
cd vahren-app
cargo test --release --workspace
cargo clippy --workspace --all-targets -- -D warnings

# Build and launch Vahren.app locally on macOS
./scripts/bundle-macos.sh
open ./Vahren.app
```

For production Developer ID signing, Apple notarization, and reproducible verification, see [scripts/build-dmg.sh](./scripts/build-dmg.sh) and [security/REPRODUCIBLE-BUILDS.md](../security/REPRODUCIBLE-BUILDS.md).
