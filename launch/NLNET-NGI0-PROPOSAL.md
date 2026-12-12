# Vahren — NLnet NGI0 Commons Grant Proposal (`€50,000` · Ready to Submit)

> **Target Program:** NLnet Foundation — NGI0 Commons Fund (`https://nlnet.nl/propose`)
> **Requested Grant:** `€50,000` (milestone-based, paid in arrears) + NLnet in-kind support services (**Radically Open Security audit**, **Reproducible Builds review**, **Packaging & Accessibility review**)
> **Repository:** `https://github.com/ericrall/vahren` · **Demo / Site:** `https://vahren.rall.digital`
> **License:** `Apache-2.0` (source code) · `CC-BY-SA 4.0` (specifications & research)

---

## 1. Project Name & One-Sentence Abstract

**Project Name:** Vahren — Open-Source Local-First Encrypted Journal & Selective Family Estate Continuity Toolkit (`vahren-core`, `vahren-vault`, `vahren-cli`, `vahren-sync`)

**Abstract:**
Vahren is an open-source, pure-Rust cryptographic library and local-first desktop app solving two practical privacy gaps for ordinary people: (1) keeping personal notes, voice memos, and optional local AI reflections strictly off third-party cloud servers (avoiding the post-*U.S. v. Heppner* third-party waiver problem); and (2) solving the "all-or-nothing" digital estate dilemma via 3-of-5 `GF(256)` Shamir paper envelopes that allow families to recover wills, deeds, and practical documents offline (`BEQUEATH`) while leaving the owner's private journal cryptographically unreachable (`INCINERATE`).

---

## 2. Why This Matters for the Commons (Problem Statement)

1. **Cloud & Consumer AI Platforms:** Store plaintext personal reflections on vendor servers, offer no statutory privilege by terms of service, and expose users to breaches, M&A policy drift, and all-or-nothing legacy access (either families are locked out of essential deeds, or they inherit raw private journals).
2. **Local Plaintext Note Apps:** Leave readable filenames and Markdown files exposed to OS indexers, cloud backup crawlers, and casual inspection, with no threshold estate recovery or plausible-deniability separation.
3. **Recovery Fragility:** Even strong local tools rarely provide a non-technical family with an offline, vendor-independent way to recover practical estate files decades later without handing over everything.

**Vahren's Commons Contribution:** Reusable Apache-2.0 Rust crates (`vahren-core`, `vahren-vault`, `vahren-cli`, `vahren-sync`, `vahren-ffi`) with `#![forbid(unsafe_code)]` on all core cryptography/storage/sync/CLI crates, no legacy RSA dependencies, `connect-src 'none'` desktop CSP, strictly `127.0.0.1` local AI, and a standalone zero-GUI CLI for vendor-independent recovery.

---

## 3. What Already Exists Today (Empirical Baseline)

Working code, automated tests, property tests, and a signed/notarized macOS `.dmg` already exist in `https://github.com/ericrall/vahren`:

- **`vahren-core/` (unit + `proptest` suites, strict Clippy `-D warnings`, `#![forbid(unsafe_code)]`):**
  - `hybrid_kem.rs`: `X-Wing`-style triple-hybrid KEM (`X25519 + FIPS 203 ML-KEM-1024 + PSK`) with a pluggable `PostQuantumKem` agility slot.
  - `root_trust.rs`: Hash-based `FIPS 205 SLH-DSA-SHAKE-256f` signatures + RFC 6962 domain-separated Merkle inclusion proofs.
  - `heirloom.rs`: 3-of-5 `GF(256)` Shamir secret sharing + `HeirloomKeyHierarchy` isolating `EstateRoot` (`BEQUEATH`) from `InnerHearthRoot` (`INCINERATE`).
  - `pbee.rs`: Software reference 2-of-2 XOR split (`OsRng`) with fresh-pad keyed `BLAKE3` MAC, `ZeroizeOnDrop` handles, and signed logical deletion receipts.
  - `privacy_pass.rs`: RFC 9576 Split-Attester Blinded Token PoC (`ML-KEM-1024` payment-attester blinding + `SLH-DSA` lexicographic epoch Merkle root + `BLAKE3` epoch MAC + local `SHA3-256` nullifier; explicitly documented as a split-attester PoC rather than a full issuer-blind KVAC).
- **`vahren-app/` (`vahren-vault`, `vahren-cli`, `vahren-sync`, `vahren-ffi`, `vahren-macos-keychain`, Tauri v2 desktop app):**
  - Zero-plaintext SQLite container (`PRAGMA secure_delete = ON`, `PRAGMA temp_store = MEMORY`, WAL truncation on lock, 3 identical-length Argon2id header slots for Real / Travel Decoy / 24-word Backup Key, keyed-BLAKE3 `RealVaultConfig` record ID, 8 uniform chaff rows, 512 B / 4 KiB padded `XChaCha20-Poly1305`), plus `Re-Key & Compact` root-rotation crypto-shredding.
  - In-process macOS Data Protection Keychain bridge (`vahren-macos-keychain`) storing a random 32-byte KEK behind `kSecAccessControlBiometryCurrentSet` (never storing the raw passphrase; refusing insecure login-Keychain fallback on unentitled builds).
  - 3-of-5 printable Family Envelopes with canonical Crockford Base32 paper codes (`VHRN-<idx>-...`), printable `Open-Family-Folder.html` binder export, and standalone zero-GUI `vahren-cli` (`macos-arm64`, `linux-x86_64`, `linux-aarch64`).
  - `vahren-sync`: transport-agnostic 4 KiB hash-chained E2EE blind-relay delta sync frames + associative/commutative causal-frontier journal merge + `SLH-DSA` HSM gate protocol.
  - Signed, Apple-notarized, offline-stapled macOS `.dmg` installer and zero-tracker site (`https://vahren.rall.digital`).

---

## 4. Requested Milestones & Budget (`€50,000` Total · 6 Months)

| # | Milestone Deliverable | Concrete Verification Criteria | Allocation |
| :-: | :--- | :--- | :---: |
| **M1** | **Forensic Hardening, SQLite VFS / Page Envelope & Fuzzing (`vahren-vault` + `vahren-core`)** | Implement optional fixed-size encrypted container / page-level envelope to eliminate SQLite B-tree timing/size leaks; expand `cargo-fuzz` + `proptest` coverage across `store`, `heirloom`, `pbee`, `hybrid_kem`, and `vahren-sync`. | **`€12,000`** |
| **M2** | **Bit-for-Bit Reproducible Builds & Linux Desktop Packaging** | Deterministic release pipeline producing reproducible Linux `.AppImage` / `.deb` / Flatpak packages alongside macOS `.dmg`, published SHA-256 + `SLH-DSA` build attestations, and automated verification in CI. | **`€10,000`** |
| **M3** | **Wire-Format Freeze & Interoperability Spec (`vault.db`, `.vahren-shard`, Paper Codes, `vahren-cli`)** | Freeze v1 wire formats, publish clean RFC-style specification + test vectors, and validate zero-GUI recovery across Linux, macOS, and BSD with `vahren-cli`. | **`€8,000`** |
| **M4** | **Non-Lattice KEM Agility (`HQC-256`) & Real-World Usability Validation** | Integrate a pure-Rust NIST `HQC-256` backend into `vahren-core`'s `PostQuantumKem` slot (replacing the test mock) and complete structured inheritance-rehearsal usability testing with non-technical families (fixing all discovered recovery friction). | **`€10,000`** |
| **M5** | **Independent Audit Remediation (Radically Open Security) & Public Audited `v0.3`** | Remediate 100% of High/Medium findings from NLnet-facilitated Radically Open Security audit ([security/AUDIT-SCOPE.md](../security/AUDIT-SCOPE.md)), publish the unredacted report in the repo, and cut audited binaries. | **`€10,000`** |
| | **Total Grant Request** | | **`€50,000`** |

### Requested In-Kind NLnet Support Services
- **Security Audit:** Radically Open Security (ROS) audit covering [security/AUDIT-SCOPE.md](../security/AUDIT-SCOPE.md) (`vahren-vault`, `vahren-core`, `vahren-cli`, `vahren-sync`, `vahren-macos-keychain`).
- **Reproducible Builds & Packaging Support:** Guidance on bit-for-bit reproducible Linux/macOS builds.
- **Accessibility Review:** WCAG 2.1 AA screen-reader and keyboard-only audit of `vahren-app/ui/`.

---

## 5. Ecosystem Complementarity

- **Signal:** Gold standard for real-time E2EE messaging. Vahren does not build chat/messaging and focuses strictly on local long-term personal records and selective estate handoff.
- **Proton / Standard Notes:** Audited encrypted cloud suites requiring accounts. Vahren requires zero accounts or servers and separates `My Journal` (`INCINERATE`) from `Family Folder` (`BEQUEATH`) via offline 3-of-5 paper envelopes.
- **VeraCrypt / KeePassXC:** Strong general containers/passwords, without daily reflection ergonomics, local loopback AI, or non-technical printable family binder recovery.
- **Obsidian:** Plaintext local Markdown ecosystem; Vahren interoperates directly via 1-click Markdown folder import and 1-click open Markdown export.
