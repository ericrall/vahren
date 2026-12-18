# Vahren: Audit #1 Scope, Threat Model & Cryptographic Invariant Specification

**Target Audit Version:** `v0.15.0` (macOS / Linux Rust workspace) + `v1.8.0` (`vahren-ios` Swift 6.2)  
**Components in Scope:** `vahren-core`, `vahren-vault`, `vahren-cli`, `vahren-sync`, `vahren-relay`, `vahren-node`, `vahren-ffi`, `vahren-macos-keychain`, `vahren-macos-updater`, `vahren-apple-ai`, `vahren-desktop`, and `vahren-ios` (`VahrenMobileKit`)  
**Target Auditors:** Radically Open Security (via [NLnet NGI0 Commons proposal](../launch/NLNET-NGI0-PROPOSAL.md)) / Least Authority / Cure53  
**Status:** Pre-External-Audit Open-Source Release (Updated December 2026)  
**License:** Apache-2.0

---

## 1. Executive Summary & Audit Objective

Vahren is a sovereign, local-first, zero-account Private AI Chat and encrypted personal vault for macOS, iOS, and Linux where private conversations, notes, PDFs, and voice memos (`My Vault` / `InnerHearthRoot`) are cryptographically separated from optional shared recovery documents (`Shared Folder` / `EstateRoot`). Before launching any hosted multi-tenant sync relay, Tier 3 Confidential Cloud Burst, or paid subscriptions, we target an independent, public, unredacted security audit of the local vault engine, key hierarchy, macOS/iOS Keychain bridges, cross-language Rust <-> Swift wire cryptography, forensic container uniformity, standalone CLI verifier, and Tauri IPC boundary.

**Engineering Constraints Verified in CI:**
- **`#![forbid(unsafe_code)]`** on `vahren-core`, `vahren-vault`, `vahren-cli`, `vahren-sync`, `vahren-relay`, `vahren-node`, and `vahren-desktop`.
- **Isolated FFI surface:** Only `vahren-macos-keychain` (`#![deny(unsafe_code)]`, Apple Security/LocalAuthentication), `vahren-macos-updater` (Sparkle 2 bridge), and `vahren-ffi` (C-ABI boundary) contain `unsafe`.
- **Zero legacy RSA dependencies** in `vahren-core/Cargo.lock` and `vahren-app/Cargo.lock` (enforced via `cargo tree` CI gate).
- **WebView containment + explicit native network paths:** The Tauri WebView enforces `connect-src 'none'; base-uri 'none'; form-action 'none'; object-src 'none'; frame-src 'none'`. Native code exposes exactly 4 bounded outbound paths: (1) Sparkle 2 static EdDSA `appcast.xml` (`SUEnableSystemProfiling = false`, toggleable off), (2) user-clicked Hugging Face model downloads pinned to immutable 40-char commit SHAs + compiled-in SHA-256 digests, (3) opt-in client-side E2EE iCloud Drive sync (`iCloud.digital.rall.vahren`), and (4) opt-in local LAN/Tailscale Paired Phone or Home Server sync.

---

## 2. Exact Files in Scope

| Component | Entry Files | Role & Security Boundary |
| :--- | :--- | :--- |
| **`vahren-core`** (PQ Protocol Reference Primitives) | [pbee.rs](../vahren-core/src/pbee.rs), [hybrid_kem.rs](../vahren-core/src/hybrid_kem.rs), [root_trust.rs](../vahren-core/src/root_trust.rs), [heirloom.rs](../vahren-core/src/heirloom.rs), [privacy_pass.rs](../vahren-core/src/privacy_pass.rs) | 2-of-2 XOR split reference, IND-CCA `X-Wing` (`X25519 + FIPS 203 ML-KEM-1024 + PSK`), hash-based `FIPS 205 SLH-DSA-SHAKE-256f` + Merkle logs, `GF(256)` 3-of-5 Shamir, RFC 9576 Split-Attester Blinded Token PoC. |
| **`vahren-vault`** (Encrypted Local Engine, Chat & Local AI) | [crypto.rs](../vahren-app/crates/vahren-vault/src/crypto.rs), [store.rs](../vahren-app/crates/vahren-vault/src/store.rs), [chat.rs](../vahren-app/crates/vahren-vault/src/chat.rs), [heirloom.rs](../vahren-app/crates/vahren-vault/src/heirloom.rs), [recovery_kit.rs](../vahren-app/crates/vahren-vault/src/recovery_kit.rs), [memory.rs](../vahren-app/crates/vahren-vault/src/memory.rs), [counsel.rs](../vahren-app/crates/vahren-vault/src/counsel.rs), [burst_ai.rs](../vahren-app/crates/vahren-vault/src/burst_ai.rs), [local_ai.rs](../vahren-app/crates/vahren-vault/src/local_ai.rs), [local_models.rs](../vahren-app/crates/vahren-vault/src/local_models.rs), [ur_qr.rs](../vahren-app/crates/vahren-vault/src/ur_qr.rs), [transfer.rs](../vahren-app/crates/vahren-vault/src/transfer.rs), [export.rs](../vahren-app/crates/vahren-vault/src/export.rs), [import.rs](../vahren-app/crates/vahren-vault/src/import.rs), [lib.rs](../vahren-app/crates/vahren-vault/src/lib.rs) | Argon2id 3-slot uniform headers, zero-plaintext SQLite container, 512B/4KiB bucket AEAD, `VHRNCHAT1` chat codec + RAM-only Ephemeral Chat, Local Folder Auto-Backup, Touch ID KEK root wrap (`VHRNTID1`), Re-Key & Compact crypto-shredding, volatile in-RAM PDF/Vault RAG, `*.vahren-counsel`, `VUR1` optical QR (`rqrr`), immutable commit-pinned + SHA-256-verified model downloader, and raw `127.0.0.1` AI loopback. |
| **`vahren-cli`** (Standalone Heir & Forensic Verifier) | [main.rs](../vahren-app/crates/vahren-cli/src/main.rs), [cli_integration.rs](../vahren-app/crates/vahren-cli/tests/cli_integration.rs) | Read-only forensic `inspect`, offline `verify-shard`, zero-GUI 3-of-5 `heirloom-recover`, non-destructive 24-word `emergency-recover`, and offline `counsel-open`. |
| **`vahren-sync`, `vahren-relay` & `vahren-node`** (E2EE Folder/Relay Sync & Home Box) | [envelope.rs](../vahren-app/crates/vahren-sync/src/envelope.rs), [folder.rs](../vahren-app/crates/vahren-sync/src/folder.rs), [backup_key.rs](../vahren-app/crates/vahren-sync/src/backup_key.rs), [hsm_gate.rs](../vahren-app/crates/vahren-sync/src/hsm_gate.rs), [client.rs](../vahren-app/crates/vahren-sync/src/client.rs), [vahren-relay/src/lib.rs](../vahren-app/crates/vahren-relay/src/lib.rs), [vahren-node/src/main.rs](../vahren-app/crates/vahren-node/src/main.rs) | Uniform 4 KiB hash-chained E2EE delta sync frames, `VHRNICBK1` Hybrid Cloud Backup Key (iCloud Keychain E2EE / Zero-Apple 2-of-2 Split), `INCINERATE`/`BEQUEATH` stream isolation, Decoy sync ban, permanent-delete tombstones, order-independent causal-frontier merge + deterministic `VHRNCHAT1` message-union merge, `SLH-DSA` HSM gate, and self-hosted Home Box sync + presence + LAN GPU proxy. |
| **`vahren-macos-keychain` & `vahren-macos-updater`** (Apple Native Bridges) | [vahren_dp_keychain.m](../vahren-app/crates/vahren-macos-keychain/src/vahren_dp_keychain.m), [vahren-macos-keychain/src/lib.rs](../vahren-app/crates/vahren-macos-keychain/src/lib.rs), [vahren_sparkle.m](../vahren-app/crates/vahren-macos-updater/src/vahren_sparkle.m), [vahren-apple-ai.swift](../vahren-app/scripts/vahren-apple-ai.swift) | In-process macOS Data Protection Keychain (`kSecUseDataProtectionKeychain = @YES`, `.biometryCurrentSet`) storing only a random 32B KEK + structured Touch ID outcome codes + iCloud Keychain synchronizable Mode A key; Sparkle 2 EdDSA update bridge (`SUEnableSystemProfiling = false`); weak-linked offline `SystemLanguageModel.default` helper. |
| **`vahren-ios` (`VahrenMobileKit`)** (Native Swift 6.2 iOS App) | [CryptoKitVaultEngine.swift](../vahren-ios/Sources/VahrenMobileKit/Services/CryptoKitVaultEngine.swift), [Blake3AndXChaCha.swift](../vahren-ios/Sources/VahrenMobileKit/Services/Blake3AndXChaCha.swift), [CloudBackupKeyService.swift](../vahren-ios/Sources/VahrenMobileKit/Services/CloudBackupKeyService.swift), [ICloudDriveFolderSync.swift](../vahren-ios/Sources/VahrenMobileKit/Services/ICloudDriveFolderSync.swift), [LocalPresenceServer.swift](../vahren-ios/Sources/VahrenMobileKit/Services/LocalPresenceServer.swift), [AnimatedURBridge.swift](../vahren-ios/Sources/VahrenMobileKit/Services/AnimatedURBridge.swift), [LocalChatEngine.swift](../vahren-ios/Sources/VahrenMobileKit/Services/LocalChatEngine.swift), [SanctuaryStore.swift](../vahren-ios/Sources/VahrenMobileKit/Services/SanctuaryStore.swift) | Pure-Swift wire-compatible `BLAKE3` + `HChaCha20` + `XChaCha20-Poly1305`, `VHRNICBK1` Mode A/B Backup Key, `.vframe` iCloud Drive sync, `VUR1` fountain QR, `_vahren-pbee._tcp` per-note tap approval server (`HTTP 429` flood guard), Cold Phone `NWPathMonitor` radio alarm, `isSceneCaptured` blur curtain, and RAM-only Ephemeral Chat. |
| **`vahren-ffi` & Desktop Shell** | [vahren-ffi/src/lib.rs](../vahren-app/crates/vahren-ffi/src/lib.rs), [src-tauri/src/main.rs](../vahren-app/src-tauri/src/main.rs), [tauri.conf.json](../vahren-app/src-tauri/tauri.conf.json), [app.js](../vahren-app/ui/app.js) | Handle-registry C-ABI bridge, Tauri v2 IPC boundary, CSP enforcement (`connect-src 'none'`), XSS-safe Markdown rendering, and `lockNow()` / autosave / ephemeral wipe hygiene. |
| **Property & Auth E2E Suites** | [vahren-core/tests/property_invariants.rs](../vahren-core/tests/property_invariants.rs), [vahren-vault/tests/property_invariants.rs](../vahren-app/crates/vahren-vault/tests/property_invariants.rs), [vahren-vault/tests/auth_methods_e2e.rs](../vahren-app/crates/vahren-vault/tests/auth_methods_e2e.rs), [vahren-sync/tests/property_invariants.rs](../vahren-app/crates/vahren-sync/tests/property_invariants.rs) | Randomized `proptest` invariants, 8 end-to-end login/unlock/lockdown/decoy/rekey tests, permanent-delete sync tombstone tests, and live Rust <-> Swift interop tests. |

---

## 3. Cryptographic Invariants & Domain Separation Matrix

| Mechanism | Primitive & Parameters | Domain Separator / AAD | Required Invariant |
| :--- | :--- | :--- | :--- |
| **Passphrase KDF (Slots 0 & 1)** | Argon2id v0x13 (`m = 64 MiB`, `t = 3`, `p = 1`, 16B `OsRng` salt) | AAD: `vahren-header-slot-v1\|{slot_id}` | `Slot 0` (Real), `Slot 1` (Decoy or chaff), and `Slot 2` (24-word Recovery or chaff) ALWAYS have identical `80B` (`64B + 16B tag`) `wrapped_root`, `16B` CSPRNG `salt`, and `24B` `nonce`. |
| **24-Word Recovery Kit (Slot 2)** | 23B `OsRng` entropy + 1B `BLAKE3` checksum (`WORDLIST[256]`) -> `blake3::derive_key` | Checksum: `VAHREN-RECOVERY-CHECKSUM-v1\|`; KEK: `VAHREN-RECOVERY-KIT-KEK-v1`; AAD: `vahren-header-slot-v1\|2` | Uniform CSPRNG `salt` prevents detecting whether a Recovery Sheet was generated; `has_recovery_kit` stored solely inside encrypted `RealVaultConfig`. |
| **Touch ID / Face ID KEK Root Wrap** | Random 32B `OsRng` KEK stored in Apple Data Protection Keychain behind `.biometryCurrentSet`; wraps 64B roots into `<vault>.touchid-wrap` via `XChaCha20-Poly1305` | Magic: `VHRNTID1`; AAD: `vahren-touchid-wrap-v1\|{vault_hash}` | Raw user passphrase is NEVER persisted in Keychain or disk; OS `secd` enforces `.biometryCurrentSet` on read; unentitled builds refuse to downgrade to login Keychain; `⌘⇧L` calls `SecItemDelete` and unlinks `.touchid-wrap`. |
| **Hybrid Cloud Backup Key (`VHRNICBK1`)** | Mode A: random 32B KEK in Apple E2EE iCloud Keychain (`kSecAttrSynchronizable = @YES`). Mode B: 32B Cloud Half XOR 160-bit Crockford Base32 Personal Half (`VHRN-K2-...`, 16-bit BLAKE3 checksum) -> `BLAKE3` KDF -> `XChaCha20-Poly1305` | Magic: `VHRNICBK1`; AAD bound to `mode`, `key_id`, and `vault_fingerprint` | Zero readable vault key material in iCloud Drive; Mode B purges Apple iCloud Keychain completely; Re-Key rotates and invalidates prior backup keys. |
| **Root Isolation (`INCINERATE` vs `BEQUEATH`)** | Independent 256-bit `primary_root` (`InnerHearthRoot`) and `secondary_root` (`EstateRoot`) | Chamber key: keyed `BLAKE3` `VAHREN-CHAMBER-KEY-v1\|{chamber}`; Bucket tag: `VAHREN-BUCKET-TAG-v1\|{chamber}` | `primary_root` is NEVER passed to `shamir_split`. Even all 5 `.vahren-shard` files yield zero information about `inner-hearth` entries, chats, or attachments. |
| **SQLite Record, Chat & Attachment AEAD** | `XChaCha20-Poly1305` (`24B` random nonce), `PRAGMA secure_delete = ON`, `PRAGMA temp_store = MEMORY`, `wal_checkpoint(TRUNCATE)` on lock | Record/Chat AAD: `vahren-record-v1\|{id}\|{bucket_tag}` (512B bucket); Attachment AAD: `vahren-attachment-v1\|{id}\|{bucket_tag}` (4 KiB bucket) | Zero plaintext `settings` table; `VHRNCHAT1` chat rows indistinguishable on disk from notes; Ephemeral Chat performs **0** SQLite writes and **0** sync frame emissions; 8 uniform random chaff rows seeded at creation. |
| **Two-Device Software XOR Split (PBEE)** | 2-of-2 XOR split of AEAD ciphertext (`S_node` in SQLite, `S_token` on Paired iPhone / Home Box / USB `*.vtoken`) + fresh-pad keyed `BLAKE3` MAC | Token header `VHRNTK01`, MAC over `S_node.data_share` keyed by fresh 32B `mac_key` | Either share alone reveals 0 mutual information about the split ciphertext. In Paired Phone mode, iPhone enforces 1 physical tap per note and blocks concurrent scrapes with `HTTP 429`. |
| **3-of-5 Heirloom Shamir & Paper Codes** | `GF(256)` polynomial `0x11B`, Lagrange interpolation at `x = 0`, canonical Crockford Base32 (`VHRN-<idx>-...`) | Shard checksum: `BLAKE3("VAHREN-SHARD-CHECKSUM-v1\|" \|\| idx \|\| bytes)` | Any 2-of-5 shards leak 0 bits (`InsufficientShards`); any 3-of-5 reconstruct exact `EstateRoot`; non-zero trailing Base32 pad bits rejected. |
| **E2EE Folder & Relay Sync (`vahren-sync`)** | `XChaCha20-Poly1305`, 4 KiB padding, `BLAKE3` hash chain, set-based causal-frontier reducer + `shredded_record_ids` tombstones | Stream keys: `VAHREN-SYNC-KEY-v1\|{scope}`; AAD: `vahren-sync-frame-v1\|\|stream_id\|\|seq\|\|prev_hash` | `VaultMode::Decoy` rejected (`DecoySyncForbidden`); cloud/relay sees zero plaintext and cannot reorder, drop, or roll back frames; concurrent `VHRNCHAT1` merges deterministically with 0 lost messages. |
| **Post-Quantum Asymmetric Modules (`vahren-core`, `burst_ai`, `hsm_gate`)** | `FIPS 205 SLH-DSA-SHAKE-256f` (hash-only root & HSM signatures); `X25519 + FIPS 203 ML-KEM-1024 + PSK` (hybrid KEM) | Contexts: `vahren-bt-merkle-root`, `vahren-hsm-liveness-v1`, `vahren-xwing-hybrid-v1` | Stored local/sync blobs rely on 256-bit symmetric AEAD (128-bit post-quantum margin under Grover's bound with zero RSA/ECC wrap); asymmetric protocol layers use hybrid FIPS 203 + FIPS 205. |

---

## 4. Threat Model & Explicit Non-Goals

| Adversary Class | Capabilities | Vahren Defense Goal | Explicit Non-Goal / Limit |
| :--- | :--- | :--- | :--- |
| **A1. Offline Disk Seizure** | Full forensic copy of powered-off SSD (`vault.db`, `-wal`, `-shm`, app binaries). | Zero plaintext recovery; zero leakage of entry count per chamber, chat vs. note mix, or active header slots. | Brute-force against weak human passphrases (Argon2id slows guesses, cannot rescue trivial passwords). |
| **A2. Border / Coercion Unlock** | Demands immediate unlock & live inspection of open app. | `⌘⇧L` calls `SecItemDelete` on Data Protection Keychain KEK and unlinks `.touchid-wrap`; Slot 1 opens plausible zero-tell `Personal Notes` Decoy; Decoy blocks sync, AI chat, and Real config. | Physical coercion forcing Slot 0 disclosure, or OS artifacts outside `vault.db`. |
| **A3. Cloud Provider / Legal Compulsion (UK IPA / Subpoenas)** | Full read/write/drop control over iCloud Drive or blind relay; judicial preservation orders. | Zero plaintext on vendor servers; client-side 4 KiB E2EE frames retain encryption even where Apple ADP is disabled; Mode B 2-of-2 Split or Local Auto-Backup eliminates Apple Keychain trust. | Traffic-analysis timing/volume correlation when using cloud sync; statutory courtroom privilege (which requires a licensed human attorney/clinician). |
| **A4. Compromised Endpoint / Spyware** | Silent userland scraper or screen recorder on unlocked Mac. | Assume-Spyware Mode caps decrypted UI state to 1 entry at a time, wipes Ephemeral Chat on blur, and requires 1 physical iPhone tap per split note (`HTTP 429` flood guard). | Kernel/root compromise, Accessibility keyloggers, and macOS 15+ `ScreenCaptureKit` (which ignores `NSWindow.SharingType.none`) can observe the single note currently on screen; use Offline Cold Phone + `VUR1` optical QR for kernel separation. |
| **A5. Future Quantum / Cryptanalytic Advances (HNDL)** | Recorded ciphertexts + future CRQC. | 256-bit symmetric AEAD at rest/in sync (`2^128` Grover bound, zero RSA/ECC wrap); FIPS 203 `ML-KEM-1024` + `X25519` and FIPS 205 `SLH-DSA` in asymmetric protocol modules; zero RSA crates in `Cargo.lock`. | Sparkle 2 appcast uses Ed25519 EdDSA + Apple Developer ID notarization; optional Mode A iCloud Keychain relies on Apple HSM escrow (replaceable by Mode B Split Key). |

---

## 5. Priority Questions for Independent Auditors

1. **Cross-Language Rust <-> Swift Wire Cryptography (`vahren-sync` vs `vahren-ios/Sources/VahrenMobileKit/Services/Blake3AndXChaCha.swift`):** Verify pure-Swift `BLAKE3`, `HChaCha20`, `XChaCha20-Poly1305`, `VHRNICBK1` Mode A/B KDFs, and `VUR1` fountain decoder against timing leaks, bounds errors, and cross-platform edge cases.
2. **SQLite Storage, Padding, Chaff & Permanent-Delete Tombstones (`store.rs`, `folder.rs`):** Audit `shredded_record_ids` tombstone propagation, B-tree creation-time leakage across chaff vs. real rows, and `rotate_real_vault_roots` (`Refresh Vault Encryption`) cleanup guarantees (acknowledging APFS wear-leveling limits on single-row delete).
3. **macOS Keychain & Sparkle Bridges (`vahren_dp_keychain.m`, `vahren_sparkle.m`):** Audit `.biometryCurrentSet` ACL enforcement, `LAErrorBiometryLockout` / `UserFallback` paths, `SecItemDelete` on `⌘⇧L`, and Sparkle 2 EdDSA update verification.
4. **In-RAM PDF Extraction, Ephemeral Chat & `WKWebView` Heap (`memory.rs`, `chat.rs`, `ui/app.js`):** Audit untrusted PDF parsing (`/FlateDecode` decompression bomb bounds, memory limits), verify Ephemeral Chat executes zero DB/sync writes, and assess `WKWebView` DOM retention mitigation.
5. **Local Model Downloader & Loopback AI (`local_models.rs`, `local_ai.rs`):** Audit 8-way parallel Range downloader bounds, immutable commit-SHA URL pinning + single-pass SHA-256 verification before launching `llama-server`, and strict `127.0.0.1` loopback binding.
6. **Split-Attester Blinded Token PoC (`vahren-core/src/privacy_pass.rs`):** Explicitly documented as an RFC 9576 payment-attester blinding PoC (not a full issuer-blind KVAC); confirm exact security boundaries before any Tier 3 Cloud Burst deployment.

---

## 6. Reproducible Auditor Verification Commands

```bash
# 1. Verify vahren-core (unit + proptest + strict Clippy + no RSA)
cd vahren-core
cargo test --release
cargo clippy --all-targets -- -D warnings
! cargo tree | grep -iE '(^|[^a-z])rsa([^a-z]|$)'

# 2. Verify vahren-app workspace (vault, cli, sync, relay, node, ffi, keychain, updater)
cd ../vahren-app
cargo test --release --workspace
cargo clippy --workspace --all-targets -- -D warnings
! cargo tree --workspace | grep -iE '(^|[^a-z])rsa([^a-z]|$)'

# 3. Verify Swift 6.2 iOS package (macOS)
cd ../vahren-ios && swift test

# 4. Run passphrase-free read-only forensic inspection on any vault.db
../vahren-app/target/release/vahren-cli inspect /path/to/vault.db --json
```
