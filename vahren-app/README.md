# Vahren `v0.1` — Native Desktop Sanctuary (`Inner Hearth` + `Heirloom Vault`)

A real, local-first, zero-Node, zero-RSA native desktop application built in Rust (`Tauri v2` + `vahren-vault` + `vahren-core` + bundled SQLite).

## What Actually Runs on Disk (Zero Mocks)

| Capability | Real Implementation |
| :--- | :--- |
| **Passphrase KDF & Plausible Deniability** | Memory-hard **Argon2id** (`64 MiB`, `t=3`, `p=1`) sealing **two identical-size slots** (`slot_id = 0` Real, `slot_id = 1` Travel Decoy or uniform random chaff) in `vault.db`. |
| **Zero-Plaintext SQLite Storage** | `PRAGMA secure_delete = ON`, keyed `BLAKE3` `bucket_tag`s (zero plaintext chamber names), 512-byte random-padded payloads, and 256-bit `XChaCha20-Poly1305` AEAD with record-bound AAD. Timestamps are sorted strictly in RAM after decryption. |
| **Two-Location Tier-0 PBEE** | Pair any external USB drive, SD card, or folder via native Finder dialog. Sealed `Inner Hearth` entries split ciphertext via `vahren-core::pbee::pbee_split` (`S_node` in `vault.db`, `S_token` in `<usb>/<id>.vtoken`). Unplugging the drive collapses records into `I(M; S_node) = 0` noise. |
| **Cryptographic `INCINERATE` vs `BEQUEATH`** | `Inner Hearth` keys derive from `InnerHearthRoot` (never split). `Family & Life` keys derive from `EstateRoot`, split into 5 checksummed `.vahren-shard` files over `GF(256)` via `vahren-core::heirloom`. Any 3 shards recover `Family & Life` straight from a locked vault while proving `Inner Hearth` stays unreadable. |
| **Strictly `127.0.0.1` Local AI** | WebView CSP enforces `connect-src 'none'`. Rust `local_ai.rs` binds raw IPv4 `[127, 0, 0, 1]` with zero DNS and zero TLS, auto-detecting local Ollama (`11434`) or OpenAI-compatible servers (`8080`, `1234`), with transparent offline prompts when no daemon runs. |
| **1-Click Sovereign Exit** | Native macOS/Linux/Windows Save dialogs export decrypted open Markdown (`.md`) or JSON (`.json`) strictly for the active session mode. |

---

## Run Locally (Zero Node / Zero npm Required)

```bash
cd vahren-app
cargo run --release -p vahren-desktop
```

By default, your encrypted sanctuary is stored at:
- **macOS:** `~/Library/Application Support/digital.rall.Vahren/vault.db`
- **Linux:** `~/.local/share/vahren/vault.db`
- **Override path (e.g., for testing):** `VAHREN_VAULT_PATH=/tmp/test-vault.db cargo run --release -p vahren-desktop`

## Run Cryptographic & Zero-Plaintext Verification Tests

```bash
cd vahren-app
cargo test --release -p vahren-vault -- --nocapture
cargo clippy -p vahren-vault --all-targets -- -D warnings
```

## Optional: Enable Local Neural Reflections (100% Offline)

```bash
brew install ollama
ollama serve
ollama pull llama3.2
```

Then open **Local AI → Re-Scan 127.0.0.1 Now** inside Vahren and click **Reflect Quietly** on any Inner Hearth entry.
