# Vahren `v0.1.1` — Native Desktop Sanctuary (`Inner Hearth` + `Heirloom Vault`)

> **Pre-Audit Local Alpha Warning:** `vahren-core` and `vahren-app` compile and pass automated cryptographic and persistence tests, **but have not yet completed an independent third-party security audit**. Do not rely on alpha builds for life-critical secrets prior to Audit #1.

A real, local-first, zero-Node, zero-RSA native desktop application built in Rust (`Tauri v2` + `vahren-vault` + `vahren-core` + bundled SQLite).

## What Runs on Disk Today

| Capability | Shipped Implementation |
| :--- | :--- |
| **Passphrase KDF & Dual-Slot Plausible Deniability** | Memory-hard **Argon2id** (`64 MiB`, `t=3`, `p=1`) sealing **two identical-length slots** (`slot_id = 0` Real, `slot_id = 1` Travel Decoy or uniform CSPRNG chaff) plus `change_passphrase` and note-preserving Decoy rotation. |
| **Forensically Hardened Zero-Plaintext SQLite** | `PRAGMA secure_delete = ON`, `wal_checkpoint(TRUNCATE)` on lock, **zero plaintext `settings` table** (Real config stored AEAD-encrypted inside `records`), zero plaintext `pbee_sealed` or nullable tag columns, 8 random chaff rows, keyed `BLAKE3` `bucket_tag`s, and 512 B / 4 KiB padded `XChaCha20-Poly1305` AEAD. |
| **Two-Location USB PBEE Splitting** | Pair any external USB drive, SD card, or folder via native Finder dialog. Sealed `Inner Hearth` entries XOR-split ciphertext (`S_node` in `vault.db`, `S_token` in `<usb>/<id>.vtoken` using `OsRng` CSPRNG pads in software alpha; hardware UWB + TRNG arrive in future hardware). Includes live 3s connection polling and safe convert-to-standard unpair. |
| **Encrypted Estate Attachments & 3-of-5 Heirloom Pack** | Attach encrypted PDF wills, home deeds, and photos (up to 25 MiB each, 4 KiB padded). Export 5 checksummed `.vahren-shard` files over `GF(256)` derived strictly from `EstateRoot` (never `InnerHearthRoot`). From a locked vault, select any 3 shards to verify & export a complete **Recovered Family Pack** (`.md` + decrypted PDFs/photos) while proving `Inner Hearth` stays unreadable. |
| **Strictly `127.0.0.1` Local AI** | WebView CSP enforces `connect-src 'none'`. Rust `local_ai.rs` binds raw IPv4 `[127, 0, 0, 1]` with zero DNS/TLS, auto-detects Ollama (`11434`) or OpenAI-compatible servers (`8080`/`1234`), filters out embedding models, supports model selection, and keeps offline prompts transient so journals are never polluted. |
| **Zero-Data-Loss UX, Soft Trash & Offline Importers** | 1.5s debounced auto-save, dirty-draft flush guards, configurable idle auto-lock, encrypted Soft Trash with Undo/Restore & permanent Shred confirmation, guided `Family & Life` starter cards, 1-click ISO-8601 Markdown/JSON export, plus offline importers for Vahren JSON, Markdown/Obsidian folders, and ChatGPT `conversations.json`. |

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

## Run Cryptographic & Zero-Plaintext Verification Tests

```bash
cd vahren-app
cargo test --release -p vahren-vault -- --nocapture
cargo clippy --workspace --all-targets -- -D warnings
```

## Optional: Enable Local Neural Reflections (100% Offline)

```bash
brew install ollama
ollama serve
ollama pull llama3.2
```

Then open **Private Reflection (Local AI) → Re-Scan 127.0.0.1 Now** inside Vahren and choose your preferred local chat model.
