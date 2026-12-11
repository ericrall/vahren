# Vahren — Audit #1 Scope, Threat Model & Cryptographic Invariant Specification

**Target Audit Version:** `v0.2.0-alpha` (`vahren-core`, `vahren-vault`, `vahren-cli`, `vahren-sync`, `vahren-desktop`, `vahren-touchid.swift`)  
**Target Auditors:** Radically Open Security (via [NLnet NGI0 Commons proposal](../launch/NLNET-NGI0-PROPOSAL.md)) / Least Authority / Cure53  
**Status:** Pre-Audit Local Alpha · Pre-Incorporation (Prepared December 2026)  
**License:** Apache-2.0

---

## 1. Executive Summary & Audit Objective

Vahren is a local-first, zero-account, **zero-RSA** personal sanctuary combining an encrypted private AI journal (`Inner Hearth`) with a posthumous family handoff vault (`Family & Life`). Before deploying any network-connected cloud sync (`v0.2a`), Swiss HSM liveness gate, or accepting paid subscriptions, we require an independent, public, adversarial code and cryptography audit of the local vault engine, key hierarchy, forensic container uniformity, standalone heir CLI verifier, and zero-knowledge sync protocol.

**Hard Engineering Constraints Verified in CI:**
- **`#![forbid(unsafe_code)]`** on `vahren-vault`, `vahren-cli`, `vahren-sync`, and `vahren-desktop`.
- **Zero RSA crates** anywhere in `vahren-core/Cargo.lock` or `vahren-app/Cargo.lock` (enforced via `cargo tree` grep gate in CI).
- **Zero outbound network** from the desktop WebView (`connect-src 'none'` CSP) and zero networking dependencies in `vahren-cli` and `vahren-sync`.

---

## 2. Exact Files in Scope

| Component | Entry Files | Role & Security Boundary |
| :--- | :--- | :--- |
| **`vahren-core`** (PQ Reference Primitives) | [pbee.rs](../vahren-core/src/pbee.rs), [hybrid_kem.rs](../vahren-core/src/hybrid_kem.rs), [root_trust.rs](../vahren-core/src/root_trust.rs), [heirloom.rs](../vahren-core/src/heirloom.rs), [privacy_pass.rs](../vahren-core/src/privacy_pass.rs) | Tier-0 PBEE XOR/MAC split, IND-CCA `X-Wing` (`X25519 + FIPS 203 ML-KEM-1024 + PSK`), `FIPS 205 SLH-DSA-SHAKE-256f` + Merkle logs, `GF(256)` 3-of-5 Shamir, RFC 9576 Split PQ-KVAC. |
| **`vahren-vault`** (Encrypted Local Engine) | [crypto.rs](../vahren-app/crates/vahren-vault/src/crypto.rs), [store.rs](../vahren-app/crates/vahren-vault/src/store.rs), [heirloom.rs](../vahren-app/crates/vahren-vault/src/heirloom.rs), [recovery_kit.rs](../vahren-app/crates/vahren-vault/src/recovery_kit.rs), [local_ai.rs](../vahren-app/crates/vahren-vault/src/local_ai.rs), [export.rs](../vahren-app/crates/vahren-vault/src/export.rs), [import.rs](../vahren-app/crates/vahren-vault/src/import.rs), [lib.rs](../vahren-app/crates/vahren-vault/src/lib.rs) | Argon2id 3-slot uniform headers, zero-plaintext SQLite container, 512B/4KiB bucket AEAD, two-location USB PBEE, 24-word Emergency Recovery Sheet, 3-of-5 guardian packets, raw IPv4 `127.0.0.1` AI loopback. |
| **`vahren-cli`** (Standalone Heir & Auditor Verifier) | [main.rs](../vahren-app/crates/vahren-cli/src/main.rs), [cli_integration.rs](../vahren-app/crates/vahren-cli/tests/cli_integration.rs) | Read-only forensic `inspect`, offline `verify-shard`, zero-GUI 3-of-5 `heirloom-recover`, and non-destructive 24-word `emergency-recover`. |
| **`vahren-sync`** (`v0.2a` ZK Sync & HSM Gate) | [envelope.rs](../vahren-app/crates/vahren-sync/src/envelope.rs), [hsm_gate.rs](../vahren-app/crates/vahren-sync/src/hsm_gate.rs), [lib.rs](../vahren-app/crates/vahren-sync/src/lib.rs) | Uniform 4 KiB hash-chained delta sync frames, `INCINERATE`/`BEQUEATH` stream isolation, Decoy sync ban, fork-preserving merge, `SLH-DSA` authenticated Swiss HSM Shard 5 gate. |
| **Desktop Shell & Biometrics** | [src-tauri/src/main.rs](../vahren-app/src-tauri/src/main.rs), [tauri.conf.json](../vahren-app/src-tauri/tauri.conf.json), [vahren-touchid.swift](../vahren-app/src-tauri/biometric/vahren-touchid.swift), [app.js](../vahren-app/ui/app.js) | Tauri v2 IPC boundary, CSP enforcement (`connect-src 'none'`), XSS-safe Markdown rendering, macOS Touch ID Keychain storage & `⌘⇧L` `SecItemDelete` purge. |
| **Property Fuzz Suites** | [vahren-core/tests/property_invariants.rs](../vahren-core/tests/property_invariants.rs), [vahren-vault/tests/property_invariants.rs](../vahren-app/crates/vahren-vault/tests/property_invariants.rs), [vahren-sync/tests/property_invariants.rs](../vahren-app/crates/vahren-sync/tests/property_invariants.rs) | Randomized `proptest` invariants across PBEE, AEAD padding, all `C(5,3)=10` Shamir quorums, 24-word checksum/KEK isolation, and sync merge commutativity. |

---

## 3. Cryptographic Invariants & Domain Separation Matrix

Auditors should verify each invariant holds without side-channel, domain-collision, or oracle leakage:

| Mechanism | Primitive & Parameters | Domain Separator / AAD | Required Invariant |
| :--- | :--- | :--- | :--- |
| **Passphrase KDF (Slots 0 & 1)** | Argon2id v0x13 (`m = 64 MiB`, `t = 3`, `p = 1`, 16B `OsRng` salt) | AAD: `vahren-header-slot-v1\|{slot_id}` | `Slot 0` (Real), `Slot 1` (Decoy or chaff), and `Slot 2` (24-word Recovery or chaff) ALWAYS have identical `80B` (`64B + 16B tag`) `wrapped_root`, `16B` CSPRNG `salt`, and `24B` `nonce`. |
| **24-Word Recovery Kit (Slot 2)** | 23B `OsRng` entropy + 1B `BLAKE3` checksum (`WORDLIST[256]`) -> `blake3::derive_key` | Checksum: `VAHREN-RECOVERY-CHECKSUM-v1\|`; KEK: `VAHREN-RECOVERY-KIT-KEK-v1`; AAD: `vahren-header-slot-v1\|2` | Uniform CSPRNG `salt` prevents detecting whether a Recovery Sheet was generated; `has_recovery_kit` stored solely inside encrypted `RealVaultConfig`. |
| **Root Isolation (`INCINERATE` vs `BEQUEATH`)** | Independent 256-bit `primary_root` (`InnerHearthRoot`) and `secondary_root` (`EstateRoot`) | Chamber key: keyed `BLAKE3` `VAHREN-CHAMBER-KEY-v1\|{chamber}`; Bucket tag: `VAHREN-BUCKET-TAG-v1\|{chamber}` | `primary_root` is NEVER passed to `shamir_split`. Even all 5 `.vahren-shard` files yield zero information about `inner-hearth` entries or attachments. |
| **SQLite Record & Attachment AEAD** | `XChaCha20-Poly1305` (`24B` random nonce), `PRAGMA secure_delete = ON`, `wal_checkpoint(TRUNCATE)` on lock | Record AAD: `vahren-record-v1\|{id}\|{bucket_tag}` (512B bucket); Attachment AAD: `vahren-attachment-v1\|{id}\|{bucket_tag}` (4 KiB bucket) | Zero plaintext `settings` table; zero `pbee_sealed` flag column; uniform 32B `aux_tag` on every row; 8 uniform random chaff rows seeded at creation. |
| **Two-Location Software PBEE** | XOR split of AEAD ciphertext (`S_node` in SQLite, `S_token` on USB `*.vtoken`) + fresh-pad keyed `BLAKE3` MAC | Token header `VHRNTK01`, MAC over `S_node.data_share` keyed by fresh 32B `mac_key` on token | Detaching USB collapses local `S_node` to random bytes; flipping any bit in `S_node` or `S_token` fails MAC before AEAD decrypt. |
| **3-of-5 Heirloom Shamir** | `GF(256)` polynomial `0x11B` (`x^8+x^4+x^3+x+1`), Lagrange interpolation at `x = 0` | Shard checksum: `BLAKE3("VAHREN-SHARD-CHECKSUM-v1\|" \|\| idx \|\| bytes)` | Any 2-of-5 shards leak 0 bits (`InsufficientShards`); any 3-of-5 reconstruct exact `EstateRoot`. |
| **Zero-Knowledge Sync (`vahren-sync`)** | `XChaCha20-Poly1305`, 4 KiB padding, `BLAKE3` hash chain | Stream keys: `VAHREN-SYNC-KEY-v1\|{scope}`; AAD: `vahren-sync-frame-v1\|\|stream_id\|\|seq\|\|prev_hash` | `VaultMode::Decoy` rejected (`DecoySyncForbidden`); relay sees zero plaintext and cannot reorder, drop, or roll back frames; concurrent edits preserve both revisions. |
| **Swiss HSM Gate (`vahren-sync`)** | `NIST FIPS 205 SLH-DSA-SHAKE-256f` + monotonic `nonce` | Context: `vahren-hsm-liveness-v1`; Payload: `VAHREN-HSM-LIVENESS-v1\|{vault_id}\|{day}\|{nonce}\|{kind}` | Forged or replayed owner Heartbeat/Abort rejected; valid owner Abort permanently blocks Shard 5 release. |

---

## 4. Threat Model & Adversary Classes

| Adversary Class | Capabilities | Vahren Defense Goal | Explicit Non-Goal / Limit |
| :--- | :--- | :--- | :--- |
| **A1. Offline Disk Seizure** | Full forensic copy of powered-off SSD (`vault.db`, `-wal`, `-shm`, app binaries). | Zero plaintext recovery; zero leakage of entry count per chamber, USB path, or whether Slot 1/Slot 2 are active. | Brute-force against weak human passphrases (user entropy responsibility; Argon2id slows guesses). |
| **A2. Border / Coercion Unlock** | Demands immediate passphrase & live inspection of open app. | `⌘⇧L` purges Touch ID Keychain immediately; Slot 1 opens plausible zero-tell `Personal Notes` Decoy; Decoy cannot access Real config or sync streams. | Physical violence while owner is forced to reveal Slot 0, or OS-level timeline forensics (e.g., macOS Spotlight/Time Machine snapshots outside `vault.db`). |
| **A3. Compromised Sync Relay (`v0.2a`)** | Full read/write/drop/reorder control over Swiss/Icelandic relay storage. | Zero plaintext disclosure; uniform 4 KiB frame sizes; hash-chain + AAD catches rollback, truncation, splicing, and replay. | Traffic-analysis timing/volume correlation between IP and upload timestamps (mitigated by OHTTP/Tor transport in deployment, out of scope for `vahren-sync` framing crate). |
| **A4. Curious or Colluding Guardians** | 1 or 2 guardians colluding (or 3 guardians acting prematurely while owner is alive). | 1–2 shards leak 0 bits (`GF(256)`); 2 guardians + Swiss HSM triggers 30-day window abortable by owner's `SLH-DSA` signature; even 5 shards NEVER unlock `Inner Hearth`. | 3 human guardians simultaneously colluding offline without involving Shard 5 (explicit threshold boundary). |
| **A5. Future Quantum / AI Cryptanalysis (HNDL)** | Recorded ciphertexts + future CRQC or algebraic lattice/ECC breaks. | Zero RSA anywhere; `FIPS 205 SLH-DSA` hash-only root & HSM auth; `X-Wing` triple hybrid (`X25519 + ML-KEM-1024 + PSK`); Tier-0 PBEE splits ciphertext across physical locations. | Software PBEE currently uses `OsRng` CSPRNG (computational), NOT hardware TRNG pads. |
| **A6. Malicious Local AI / Compromise on `127.0.0.1`** | Local rogue daemon listening on `11434`/`8080`/`1234`. | Strict raw IPv4 `[127, 0, 0, 1]` socket (zero DNS/outbound SSRF); response rendered via XSS-safe escaped renderer; size/timeout caps. | A malicious local process running as the same OS user can already read user files or inject into the desktop process (same-UID compromise is out of scope for userland apps). |

---

## 5. Known Pre-Audit Alpha Limitations & Priority Questions for Auditors

We explicitly flag the following areas where we seek auditor scrutiny and concrete hardening recommendations prior to `v1.0` / `v0.2a` launch:

1. **Software PBEE Entropy Source (`vahren-core/src/pbee.rs`, `vahren-vault/src/crypto.rs`):** Software alpha uses `OsRng` CSPRNG. Confirm that all docs and UI accurately frame this as two-location computational splitting until hardware TRNG arrives.
2. **WebView Heap & DOM Retention (`vahren-app/ui/app.js`):** While Rust root keys implement `ZeroizeOnDrop`, decrypted note strings rendered in macOS `WKWebView` / Linux `WebKitGTK` DOM cannot be deterministically zeroized in JavaScript memory. Evaluate whether clearing DOM text nodes on `lock` + optional process restart on `⌘⇧L` Constitutional Lockdown meaningfully reduces cold-boot / swap exposure.
3. **SQLite Page Cache & Temp Buffers (`rusqlite`):** `PRAGMA secure_delete = ON`, `PRAGMA temp_store = MEMORY`, and `PRAGMA wal_checkpoint(TRUNCATE)` on lock are active; verify whether `PRAGMA shrink_memory` or a custom SQLite VFS is needed to minimize heap retention.
4. **macOS Touch ID Helper IPC (`vahren-app/src-tauri/biometric/vahren-touchid.swift`):** Currently stores the Slot 0 passphrase in macOS Keychain under `kSecAccessControlBiometryCurrentSet` and prints it over stdout to the parent Rust process on unlock. Audit the exact Keychain access-control flags, Keychain item visibility across ad-hoc vs Developer-ID signed builds, and whether wrapping a random Keychain KEK (instead of storing the raw user passphrase string) is cleaner.
5. **SQLite Chaff Row Indistinguishability (`store.rs`):** Initial vault creation seeds 8 uniform 512B+16B chaff rows, and `RealVaultConfig` now uses a keyed `BLAKE3` derived 32-hex-char record ID (`VAHREN-CONFIG-ID-v1`) indistinguishable from ordinary entry IDs. Verify whether row insertion order or SQLite B-tree page layout still leaks creation timing between chaff rows and real entries.
6. **Argon2id Cost Calibration (`crypto.rs`):** Current default is `64 MiB`, `t = 3`, `p = 1`. Evaluate against OWASP 2026 guidance and low-RAM laptop ergonomics.
7. **Deterministic `SLH-DSA` Signing & Key Persistence (`vahren-sync/src/hsm_gate.rs`):** Evaluate `SLH-DSA-SHAKE-256f` (49.8 KB sigs, fast signing) vs `SLH-DSA-SHAKE-256s` (29.8 KB sigs) for mobile `v0.2a` heartbeat packets.

---

## 6. Reproducible Auditor Verification Commands

```bash
# 1. Verify vahren-core (8 unit tests + 4 proptest fuzz suites + strict Clippy + Zero-RSA)
cd vahren-core
cargo test --release
cargo clippy --all-targets -- -D warnings
! cargo tree | grep -iE '(^|[^a-z])rsa([^a-z]|$)'

# 2. Verify vahren-vault, vahren-cli & vahren-sync (unit + proptest + E2E CLI + Clippy + Zero-RSA)
cd ../vahren-app
cargo test --release -p vahren-vault -p vahren-cli -p vahren-sync
cargo clippy --workspace --all-targets -- -D warnings
! cargo tree --workspace | grep -iE '(^|[^a-z])rsa([^a-z]|$)'

# 3. Run passphrase-free read-only forensic inspection on any vault.db
./target/release/vahren-cli inspect /path/to/vault.db --json
```
