# Vahren `v0.2.0` — Native Desktop Sanctuary (`Inner Hearth` + `Heirloom Vault`)

> **Pre-Audit Local Alpha Warning:** `vahren-core`, `vahren-vault`, `vahren-cli`, and `Vahren.app` compile and pass automated integration + `proptest` cryptographic invariant suites, **but have not yet completed an independent third-party security audit**. Do not rely on alpha builds for life-critical secrets prior to Audit #1.

A real, local-first, zero-Node, zero-RSA native desktop application built in Rust (`Tauri v2` + `vahren-vault` + `vahren-core` + bundled SQLite).

## What Runs on Disk Today (`v0.2.0`)

| Capability | Shipped Implementation |
| :--- | :--- |
| **Argon2id + 3-Slot Plausible Deniability & Recovery Sheet** | Memory-hard **Argon2id** (`64 MiB`, `t=3`, `p=1`) sealing **three identical-length header slots** (`slot_id = 0` Real, `slot_id = 1` Travel Decoy or chaff, `slot_id = 2` 24-word checksummed Personal Emergency Recovery Sheet or chaff) + `change_passphrase`, note-preserving Decoy rotation, and printable 1-page HTML Recovery Sheet. |
| **Forensically Hardened Zero-Plaintext SQLite + `VACUUM` Backups** | `PRAGMA secure_delete = ON`, `wal_checkpoint(TRUNCATE)` on lock, **zero plaintext `settings` table**, zero plaintext `pbee_sealed` or nullable tag columns, 8 uniform chaff rows, keyed `BLAKE3` `bucket_tag`s, 512 B / 4 KiB padded `XChaCha20-Poly1305`, and 1-click atomic `VACUUM INTO` encrypted vault snapshots. |
| **macOS Touch ID + Constitutional Lockdown (`⌘⇧L`)** | Native Swift `LocalAuthentication` + Keychain helper (`vahren-touchid`) bundled inside `Vahren.app` for 2-second daily unlock — **immediately hardware-purged via `SecItemDelete`** when you press `⌘⇧L` (Constitutional Lockdown) so memorized-passphrase protection holds. |
| **Two-Location USB PBEE Splitting** | Pair any external USB drive or folder via native Finder dialog. Sealed `Inner Hearth` entries XOR-split ciphertext (`S_node` in `vault.db`, `S_token` in `<usb>/<id>.vtoken` using `OsRng` CSPRNG pads in software alpha; hardware UWB + TRNG arrive in future hardware). Live 3s presence polling + safe convert-to-standard unpair. |
| **Encrypted Attachments, Voice Memos & Personalized 3-of-5 Guardian Packets** | Attach encrypted PDF wills, deeds, photos, or offline in-RAM recorded voice memos (playable offline via CSP `media-src 'self' blob:`). Name your 5 guardians and export 5 separate packet folders (`.vahren-shard` + printable `INSTRUCTIONS-FOR-GUARDIAN.html`). From a locked vault, select any 3 shards to verify & export a complete **Recovered Family Pack** (`.md` + decrypted PDFs/photos) while proving `Inner Hearth` stays unreadable. |
| **Streaming `127.0.0.1` Local AI (3 Lenses + Weekly Thread)** | WebView CSP enforces `connect-src 'none'`. Rust `local_ai.rs` binds raw IPv4 `[127, 0, 0, 1]` (zero DNS/TLS) to stream tokens live from Ollama (`11434`) or llama.cpp/LM Studio (`8080`/`1234`) with instant Stop/Cancel, embedding-model filtering, 3 lenses (*Quiet Mirror*, *Clarify Decision*, *Socratic*), and Sunday **Weekly Thread** synthesis. |
| **Standalone Zero-GUI Verifier (`vahren-cli`)** | Pure-Rust, zero-network, zero-RSA CLI ([crates/vahren-cli/src/main.rs](./crates/vahren-cli/src/main.rs)) for passphrase-free read-only forensic audits (`inspect`), single-shard checksum checks (`verify-shard`), 3-of-5 `GF(256)` estate recovery (`heirloom-recover`), and non-destructive 24-word sanctuary recovery (`emergency-recover`) decades from now without a GUI. |
| **`v0.2a` Zero-Knowledge Sync & HSM Gate (`vahren-sync`)** | Pure-Rust transport-agnostic protocol crate ([crates/vahren-sync/src/lib.rs](./crates/vahren-sync/src/lib.rs)) with 4 KiB hash-chained encrypted delta frames, Decoy sync prohibition, fork-preserving conflict-free journal merge, and `FIPS 205 SLH-DSA` authenticated Swiss HSM Shard 5 liveness gate. |
| **Auditor Readiness & Reproducible Builds** | Line-by-line cryptographic invariant & threat model pack ([security/AUDIT-SCOPE.md](../security/AUDIT-SCOPE.md)) + cross-platform deterministic CLI build spec ([security/REPRODUCIBLE-BUILDS.md](../security/REPRODUCIBLE-BUILDS.md)). |
| **Calm Writing Room, Soft Trash & Offline Importers** | Write / Markdown Preview toggle, `#tags`, entry date backdating, Global `⌘K` Command Palette, 1.5s debounced auto-save, encrypted Soft Trash with Undo/Restore & Shred confirmation, local-only Sanctuary Pulse stats, ISO-8601 Markdown/JSON export, plus offline importers for Vahren JSON, Markdown/Obsidian folders, and ChatGPT `conversations.json`. |

---

## Run Locally (Zero Node / Zero npm Required)

```bash
cd vahren-app
cargo run --release -p vahren-desktop
```

Or build the clickable macOS `.app` bundle:
```bash
./vahren-app/scripts/bundle-macos.sh
open ./vahren-app/Vahren.app
```

Default encrypted vault location:
- **macOS:** `~/Library/Application Support/digital.rall.Vahren/vault.db`
- **Linux:** `~/.local/share/vahren/vault.db`
- **Custom path override:** `VAHREN_VAULT_PATH=/tmp/test-vault.db cargo run --release -p vahren-desktop`

## Standalone Zero-GUI Heir & Forensic Verifier (`vahren-cli`)

```bash
cd vahren-app
cargo build --release -p vahren-cli

# 1. Passphrase-free read-only forensic container & padding audit
./target/release/vahren-cli inspect /path/to/vault.db

# 2. Verify any single 3-of-5 guardian shard checksum offline
./target/release/vahren-cli verify-shard /path/to/shard-3.vahren-shard

# 3. Reconstruct Family & Life estate pack from 3 shards (zero passphrase, zero GUI)
./target/release/vahren-cli heirloom-recover /path/to/vault.db \
  --shards shard1.vahren-shard shard3.vahren-shard shard5.vahren-shard \
  --out ./recovered-family-pack

# 4. Non-destructive full recovery from a 24-word Emergency Recovery Sheet (via stdin)
cat recovery-words.txt | ./target/release/vahren-cli emergency-recover /path/to/vault.db \
  --stdin --out ./emergency-export
```

## Run Cryptographic, Proptest & CLI Verification Tests

```bash
cd vahren-app
cargo test --release -p vahren-vault -p vahren-cli -- --nocapture
cargo clippy --workspace --all-targets -- -D warnings
```

## Optional: Enable Local Neural Reflections (100% Offline)

```bash
brew install ollama
ollama serve
ollama pull llama3.2
```

Then open **Private Reflection (Local AI) → Re-Scan 127.0.0.1 Now** inside Vahren and choose your preferred local chat model.
