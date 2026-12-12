# Vahren — Audit #1 Scope, Threat Model & Cryptographic Invariant Specification

**Target Audit Version:** `v0.2.0-alpha` (`vahren-core`, `vahren-vault`, `vahren-cli`, `vahren-sync`, `vahren-ffi`, `vahren-macos-keychain`, `vahren-desktop`)  
**Target Auditors:** Radically Open Security (via [NLnet NGI0 Commons proposal](../launch/NLNET-NGI0-PROPOSAL.md)) / Least Authority / Cure53  
**Status:** Pre-Audit Local Alpha · Pre-Incorporation (Updated December 2026)  
**License:** Apache-2.0

---

## 1. Executive Summary & Audit Objective

Vahren is a local-first, zero-account personal journal and estate handoff vault where personal diary entries (`My Journal` / `InnerHearthRoot`) are cryptographically separated from family handoff documents (`Family Folder` / `EstateRoot`). Before deploying any network-connected sync relay (`v0.2a`), Swiss HSM liveness gate, or accepting paid subscriptions, we require an independent, public, adversarial audit of the local vault engine, key hierarchy, macOS Data Protection Keychain bridge, forensic container uniformity, standalone heir CLI verifier, and end-to-end encrypted blind-relay sync protocol.

**Engineering Constraints Verified in CI:**
- **`#![forbid(unsafe_code)]`** on `vahren-core`, `vahren-vault`, `vahren-cli`, `vahren-sync`, and `vahren-desktop`.
- **Isolated FFI surface:** Only `vahren-macos-keychain` (`#![deny(unsafe_code)]`, 4 targeted C calls to Apple Security/LocalAuthentication) and `vahren-ffi` (mobile C-ABI boundary) contain `unsafe`.
- **No legacy RSA dependencies** in `vahren-core/Cargo.lock` or `vahren-app/Cargo.lock` (checked via `cargo tree` gate in CI).
- **Zero outbound network** from the desktop WebView (`connect-src 'none'` CSP) and zero networking dependencies in `vahren-cli` and `vahren-sync`.

---

## 2. Exact Files in Scope

| Component | Entry Files | Role & Security Boundary |
| :--- | :--- | :--- |
| **`vahren-core`** (PQ Reference Primitives) | [pbee.rs](../vahren-core/src/pbee.rs), [hybrid_kem.rs](../vahren-core/src/hybrid_kem.rs), [root_trust.rs](../vahren-core/src/root_trust.rs), [heirloom.rs](../vahren-core/src/heirloom.rs), [privacy_pass.rs](../vahren-core/src/privacy_pass.rs) | 2-of-2 XOR split reference, IND-CCA `X-Wing` (`X25519 + FIPS 203 ML-KEM-1024 + PSK`), hash-based `FIPS 205 SLH-DSA-SHAKE-256f` + Merkle logs, `GF(256)` 3-of-5 Shamir, RFC 9576 Split-Attester Blinded Token PoC. |
| **`vahren-vault`** (Encrypted Local Engine) | [crypto.rs](../vahren-app/crates/vahren-vault/src/crypto.rs), [store.rs](../vahren-app/crates/vahren-vault/src/store.rs), [heirloom.rs](../vahren-app/crates/vahren-vault/src/heirloom.rs), [recovery_kit.rs](../vahren-app/crates/vahren-vault/src/recovery_kit.rs), [memory.rs](../vahren-app/crates/vahren-vault/src/memory.rs), [counsel.rs](../vahren-app/crates/vahren-vault/src/counsel.rs), [burst_ai.rs](../vahren-app/crates/vahren-vault/src/burst_ai.rs), [local_ai.rs](../vahren-app/crates/vahren-vault/src/local_ai.rs), [local_models.rs](../vahren-app/crates/vahren-vault/src/local_models.rs), [export.rs](../vahren-app/crates/vahren-vault/src/export.rs), [import.rs](../vahren-app/crates/vahren-vault/src/import.rs), [lib.rs](../vahren-app/crates/vahren-vault/src/lib.rs) | Argon2id 3-slot uniform headers, zero-plaintext SQLite container, 512B/4KiB bucket AEAD, Touch ID KEK root wrap (`VHRNTID1`), Re-Key & Compact crypto-shredding, volatile in-RAM longitudinal memory, `*.vahren-counsel` encrypted handoff, opt-in attested `burst_ai` envelope, USB XOR split, 24-word Recovery Sheet, 3-of-5 guardian packets + paper codes, raw `127.0.0.1` AI loopback. |
| **`vahren-cli`** (Standalone Heir & Counsel Verifier) | [main.rs](../vahren-app/crates/vahren-cli/src/main.rs), [cli_integration.rs](../vahren-app/crates/vahren-cli/tests/cli_integration.rs) | Read-only forensic `inspect`, offline `verify-shard`, zero-GUI 3-of-5 `heirloom-recover`, non-destructive 24-word `emergency-recover`, and offline `counsel-open`. |
| **`vahren-sync`, `vahren-relay` & `vahren-node`** (E2EE Blind Relay & Home Box) | [envelope.rs](../vahren-app/crates/vahren-sync/src/envelope.rs), [hsm_gate.rs](../vahren-app/crates/vahren-sync/src/hsm_gate.rs), [client.rs](../vahren-app/crates/vahren-sync/src/client.rs), [vahren-relay/src/lib.rs](../vahren-app/crates/vahren-relay/src/lib.rs), [vahren-node/src/main.rs](../vahren-app/crates/vahren-node/src/main.rs) | Uniform 4 KiB hash-chained E2EE delta sync frames, `INCINERATE`/`BEQUEATH` stream isolation, Decoy sync ban, order-independent causal-frontier merge, `EstateRoot` encrypted backup snapshots, `SLH-DSA` authenticated 30-day HSM gate, and self-hosted Home Sanctuary Box daemon. |
| **`vahren-macos-keychain`** (In-Process Biometric KEK Bridge) | [lib.rs](../vahren-app/crates/vahren-macos-keychain/src/lib.rs), [vahren_dp_keychain.m](../vahren-app/crates/vahren-macos-keychain/src/vahren_dp_keychain.m), [build.rs](../vahren-app/crates/vahren-macos-keychain/build.rs) | In-process macOS Data Protection Keychain (`kSecUseDataProtectionKeychain = @YES`, `kSecAccessControlBiometryCurrentSet`) storing ONLY a random 32B KEK; refuses insecure login-Keychain downgrade on unentitled builds; `SecItemDelete` revocation on `⌘⇧L` Lockdown. |
| **`vahren-ffi` & Desktop Shell** | [vahren-ffi/src/lib.rs](../vahren-app/crates/vahren-ffi/src/lib.rs), [src-tauri/src/main.rs](../vahren-app/src-tauri/src/main.rs), [tauri.conf.json](../vahren-app/src-tauri/tauri.conf.json), [app.js](../vahren-app/ui/app.js) | C-ABI mobile bridge, Tauri v2 IPC boundary, CSP enforcement (`connect-src 'none'`), XSS-safe Markdown rendering. |
| **Property Fuzz Suites** | [vahren-core/tests/property_invariants.rs](../vahren-core/tests/property_invariants.rs), [vahren-vault/tests/property_invariants.rs](../vahren-app/crates/vahren-vault/tests/property_invariants.rs), [vahren-sync/tests/property_invariants.rs](../vahren-app/crates/vahren-sync/tests/property_invariants.rs) | Randomized `proptest` invariants across PBEE XOR split, AEAD padding, Touch ID KEK wrap, Base32 paper codes, all `C(5,3)=10` Shamir quorums, 24-word checksum/KEK isolation, and causal-frontier / concurrent-delete sync commutativity. |

---

## 3. Cryptographic Invariants & Domain Separation Matrix

| Mechanism | Primitive & Parameters | Domain Separator / AAD | Required Invariant |
| :--- | :--- | :--- | :--- |
| **Passphrase KDF (Slots 0 & 1)** | Argon2id v0x13 (`m = 64 MiB`, `t = 3`, `p = 1`, 16B `OsRng` salt) | AAD: `vahren-header-slot-v1\|{slot_id}` | `Slot 0` (Real), `Slot 1` (Decoy or chaff), and `Slot 2` (24-word Recovery or chaff) ALWAYS have identical `80B` (`64B + 16B tag`) `wrapped_root`, `16B` CSPRNG `salt`, and `24B` `nonce`. |
| **24-Word Recovery Kit (Slot 2)** | 23B `OsRng` entropy + 1B `BLAKE3` checksum (`WORDLIST[256]`) -> `blake3::derive_key` | Checksum: `VAHREN-RECOVERY-CHECKSUM-v1\|`; KEK: `VAHREN-RECOVERY-KIT-KEK-v1`; AAD: `vahren-header-slot-v1\|2` | Uniform CSPRNG `salt` prevents detecting whether a Recovery Sheet was generated; `has_recovery_kit` stored solely inside encrypted `RealVaultConfig`. |
| **Touch ID KEK Root Wrap** | Random 32B `OsRng` KEK stored in macOS Data Protection Keychain behind `.biometryCurrentSet`; wraps 64B roots into `<vault>.touchid-wrap` via `XChaCha20-Poly1305` | Magic: `VHRNTID1`; AAD: `vahren-touchid-wrap-v1\|{vault_hash}` | Raw user passphrase is NEVER persisted in Keychain or disk; OS `secd` enforces `.biometryCurrentSet` on read; unentitled builds refuse to downgrade to login Keychain; `⌘⇧L` calls `SecItemDelete` and unlinks `.touchid-wrap`. |
| **Root Isolation (`INCINERATE` vs `BEQUEATH`)** | Independent 256-bit `primary_root` (`InnerHearthRoot`) and `secondary_root` (`EstateRoot`) | Chamber key: keyed `BLAKE3` `VAHREN-CHAMBER-KEY-v1\|{chamber}`; Bucket tag: `VAHREN-BUCKET-TAG-v1\|{chamber}` | `primary_root` is NEVER passed to `shamir_split`. Even all 5 `.vahren-shard` files yield zero information about `inner-hearth` entries or attachments. |
| **SQLite Record & Attachment AEAD** | `XChaCha20-Poly1305` (`24B` random nonce), `PRAGMA secure_delete = ON`, `PRAGMA temp_store = MEMORY`, `wal_checkpoint(TRUNCATE)` on lock | Record AAD: `vahren-record-v1\|{id}\|{bucket_tag}` (512B bucket); Attachment AAD: `vahren-attachment-v1\|{id}\|{bucket_tag}` (4 KiB bucket) | Zero plaintext `settings` table; zero `pbee_sealed` flag column; uniform 32B `aux_tag` on every row; keyed-BLAKE3 `RealVaultConfig` record ID; 8 uniform random chaff rows seeded at creation. |
| **Two-Location Software XOR Split (PBEE)** | 2-of-2 XOR split of AEAD ciphertext (`S_node` in SQLite, `S_token` on USB `*.vtoken`) + fresh-pad keyed `BLAKE3` MAC | Token header `VHRNTK01`, MAC over `S_node.data_share` keyed by fresh 32B `mac_key` on token | Either share file alone reveals 0 mutual information about the split ciphertext (assuming independent pad; software alpha uses `OsRng`). Does NOT protect against live OS malware with simultaneous read access to both mounted paths. |
| **3-of-5 Heirloom Shamir & Paper Codes** | `GF(256)` polynomial `0x11B`, Lagrange interpolation at `x = 0`, canonical Crockford Base32 (`VHRN-<idx>-...`) | Shard checksum: `BLAKE3("VAHREN-SHARD-CHECKSUM-v1\|" \|\| idx \|\| bytes)` | Any 2-of-5 shards leak 0 bits (`InsufficientShards`); any 3-of-5 reconstruct exact `EstateRoot`; non-zero trailing Base32 pad bits rejected. |
| **E2EE Blind-Relay Sync (`vahren-sync`)** | `XChaCha20-Poly1305`, 4 KiB padding, `BLAKE3` hash chain, set-based causal-frontier reducer | Stream keys: `VAHREN-SYNC-KEY-v1\|{scope}`; AAD: `vahren-sync-frame-v1\|\|stream_id\|\|seq\|\|prev_hash` | `VaultMode::Decoy` rejected (`DecoySyncForbidden`); relay sees zero plaintext and cannot reorder, drop, or roll back frames; merge is strictly associative/commutative across causal chains and concurrent edits/deletes. |
| **Post-Quantum Primitives (`vahren-core`)** | `FIPS 205 SLH-DSA-SHAKE-256f` (hash-only root & HSM signatures); `X25519 + FIPS 203 ML-KEM-1024 + PSK` (hybrid KEM) | Contexts: `vahren-bt-merkle-root`, `vahren-hsm-liveness-v1`, `vahren-xwing-hybrid-v1` | Root-of-trust signatures rely solely on hash security (independent of ECC/lattices); KEM requires breaking both X25519 and ML-KEM-1024. |

---

## 4. Threat Model & Adversary Classes

| Adversary Class | Capabilities | Vahren Defense Goal | Explicit Non-Goal / Limit |
| :--- | :--- | :--- | :--- |
| **A1. Offline Disk Seizure** | Full forensic copy of powered-off SSD (`vault.db`, `-wal`, `-shm`, app binaries). | Zero plaintext recovery; zero leakage of entry count per chamber, USB path, or whether Slot 1/Slot 2 are active. | Brute-force against weak human passphrases (Argon2id slows guesses, cannot rescue trivial passwords). |
| **A2. Border / Coercion Unlock** | Demands immediate passphrase & live inspection of open app. | `⌘⇧L` calls `SecItemDelete` on the Data Protection Keychain KEK and unlinks `.touchid-wrap`; Slot 1 opens plausible zero-tell `Personal Notes` Decoy; Decoy cannot access Real config or sync streams. | Physical coercion forcing Slot 0 disclosure, or OS-level timeline artifacts outside `vault.db` (e.g., macOS Spotlight/Time Machine snapshots). |
| **A3. Compromised Blind Sync Relay (`v0.2a`)** | Full read/write/drop/reorder control over relay storage. | Zero plaintext disclosure; uniform 4 KiB frame sizes; hash-chain + AAD catches rollback, truncation, splicing, and replay. | Traffic-analysis timing/volume correlation (mitigated by OHTTP/Tor transport in future deployment, out of scope for `vahren-sync` framing crate). |
| **A4. Curious or Colluding Guardians** | 1 or 2 guardians colluding (or premature claim while owner is alive). | 1–2 shards leak 0 bits (`GF(256)`); planned HSM Shard 5 adds a 30-day window abortable by owner's `SLH-DSA` signature; even 5 shards NEVER unlock `Inner Hearth`. | 3 human guardians simultaneously colluding offline without involving Shard 5 (explicit threshold boundary). |
| **A5. Future Quantum / Cryptanalytic Advances (HNDL)** | Recorded ciphertexts + future CRQC or algebraic breaks. | Hash-based `FIPS 205 SLH-DSA` root/HSM auth; hybrid `X25519 + ML-KEM-1024` KEM; 256-bit symmetric AEAD (`XChaCha20-Poly1305`); optional 2-of-2 USB XOR splitting. | Software alpha uses `OsRng` CSPRNG (computational), not hardware TRNG pads; mounted-folder USB split does not defend against live OS malware with access to both mounts. |
| **A6. Local Compromise / Rogue Local AI (`127.0.0.1`)** | Rogue local daemon on `11434`/`8080`/`1234`/`18434`. | Strict raw IPv4 `[127, 0, 0, 1]` socket (zero DNS/outbound SSRF); XSS-safe escaped renderer; size/timeout caps. | A malicious process running as the same OS user can already read user files or attach to userland memory (same-UID compromise is out of scope for userland apps; `.biometryCurrentSet` Data Protection Keychain isolates the Touch ID KEK from other user processes when signed). |

---

## 5. Known Pre-Audit Alpha Limitations & Priority Questions for Auditors

1. **Software PBEE vs. Hardware Reality (`vahren-core/src/pbee.rs`, `vahren-vault/src/crypto.rs`):** Software alpha uses `OsRng` CSPRNG and a mounted USB/folder path. It prevents offline single-disk recovery when the USB drive is physically detached, but does NOT defend against live OS malware that has read access to both paths simultaneously.
2. **Logical Deletion on APFS/SSDs vs. Crypto-Shredding (`store.rs`, `crypto.rs`):** Single-note "Delete Forever" (`permanently_shred_record`) executes SQLite `DELETE` (`PRAGMA secure_delete = ON`) and best-effort `.vtoken` unlink; on APFS copy-on-write filesystems and wear-leveled SSDs, this is a **logical** operation, not physical media erasure. `rotate_real_vault_roots` (**Re-Key & Compact**) rotates `primary_root`/`secondary_root` and compacts into fresh pages — auditors should verify that old root material is fully zeroized and no old Real rows survive compaction (while noting external backups retaining old headers + old passphrases remain decryptable).
3. **Split-Attester Blinded Token PoC Limitations (`vahren-core/src/privacy_pass.rs`):** This PoC implements RFC 9576 payment-attester blindness (via `ML-KEM-1024`) and lexicographic epoch shuffling, **not** a full issuer-blind KVAC. The Mint decrypts commitments; deterministic `BLAKE3` epoch MACs are linkable across colluding origins; and per-verifier nullifiers do not stop cross-origin double-spend without a shared nullifier log or origin-scoped tokens.
4. **macOS Data Protection Keychain Bridge (`vahren-macos-keychain`):** In-process Obj-C bridge stores a random 32-byte KEK under `kSecUseDataProtectionKeychain = @YES` and `kSecAccessControlBiometryCurrentSet` (wrapping `primary_root || secondary_root` into `<vault>.touchid-wrap`; raw passphrase is never stored). Audit the `SecAccessControl` flags, `SecItemDelete` cleanup on `⌘⇧L`, and entitlement binding (`DMB6NPW4DS.digital.rall.vahren`).
5. **WebView Heap & DOM Retention (`vahren-app/ui/app.js`):** Decrypted note strings rendered in `WKWebView` / `WebKitGTK` DOM cannot be deterministically zeroized in JavaScript memory. Evaluate whether clearing DOM nodes on lock + optional process restart on `⌘⇧L` Lockdown meaningfully reduces swap/cold-boot exposure.
6. **SQLite Page Cache, Chaff Layout & Argon2id Calibration (`store.rs`, `crypto.rs`):** Evaluate whether SQLite B-tree insertion order leaks creation timing between initial chaff rows and real entries, whether `PRAGMA shrink_memory` or a custom VFS is warranted, and whether Argon2id (`64 MiB`, `t = 3`, `p = 1`) aligns with 2026 OWASP guidance on low-RAM machines.

---

## 6. Reproducible Auditor Verification Commands

```bash
# 1. Verify vahren-core (unit + proptest + strict Clippy + no RSA)
cd vahren-core
cargo test --release
cargo clippy --all-targets -- -D warnings
! cargo tree | grep -iE '(^|[^a-z])rsa([^a-z]|$)'

# 2. Verify vahren-app workspace (vault, cli, sync, ffi, macos-keychain)
cd ../vahren-app
cargo test --release --workspace
cargo clippy --workspace --all-targets -- -D warnings
! cargo tree --workspace | grep -iE '(^|[^a-z])rsa([^a-z]|$)'

# 3. Verify Swift 6.2 iOS companion package (macOS)
cd ../vahren-ios && swift test

# 4. Run passphrase-free read-only forensic inspection on any vault.db
../vahren-app/target/release/vahren-cli inspect /path/to/vault.db --json
```
