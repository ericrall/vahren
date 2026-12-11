# Vahren — NLnet NGI0 Commons Grant Proposal (`€50,000` · Ready to Submit)

> **Target Program:** NLnet Foundation — NGI0 Commons Fund (`https://nlnet.nl/propose`)
> **Requested Grant:** `€50,000` (milestone-based, paid in arrears) + NLnet in-kind support services (**Radically Open Security audit**, **Reproducible Builds review**, **Packaging & Accessibility review**)
> **Repository:** `https://github.com/ericrall/vahren` · **Demo / Spec:** `https://vahren.rall.digital`
> **License:** `Apache-2.0` (Rust software & reference cryptography) · `CC-BY-SA 4.0` (specifications & research)

---

## 1. Project Name & One-Sentence Abstract

**Project Name:** Vahren — Zero-RSA Post-Quantum Local Vault (`vahren-core` & `vahren-vault`) and Sovereign Mortality Continuity Engine

**Abstract:**
Vahren is an open-source, pure-Rust, zero-`unsafe`, zero-RSA cryptographic toolkit and local-first desktop sanctuary solving two unsolved gaps in everyday digital privacy: (1) protecting deeply sensitive personal notes and local AI reflections from disk forensics, cloud subpoenas (post-*U.S. v. Heppner*), and border device coercion without DIY Linux administration; and (2) solving the "all-or-nothing" digital estate dilemma through real 3-of-5 `GF(256)` Shamir secret sharing that cryptographically guarantees private personal journals die with the user (`INCINERATE`) while essential family records and encrypted PDF deeds pass cleanly to heirs (`BEQUEATH`).

---

## 2. Why This Matters for the Commons (Problem Statement)

Today's users face an unacceptable trilemma:
1. **Mainstream Cloud & Consumer AI:** Terms-of-service privacy provides zero courtroom privilege and exposes lifelong personal reflections to corporate M&A, policy drift, breaches, and bulk subpoenas. Legacy access tools (such as Apple Legacy Contact) are all-or-nothing — either grieving families lose access to deeds and accounts, or they inherit raw private journals the owner never wanted exposed.
2. **Local Plaintext Note Apps (Obsidian, Apple Notes, Markdown folders):** Leave readable filenames and plaintext bodies on disk exposed to OS search indexers, cloud backup crawlers, and border inspection, with zero threshold estate continuity or plausible-deniability separation.
3. **Classic E2EE & Cryptographic Debt:** Many privacy tools still rely on RSA / `P-256` roots vulnerable under *Harvest Now, Decrypt Later* or bundle telemetry/third-party web dependencies.

**Vahren's Commons Contribution:** Both reusable pure-Rust crates (`vahren-core` and `vahren-vault`) are permissively licensed (`Apache-2.0`), strictly `#![forbid(unsafe_code)]`, verified to contain **zero RSA crates anywhere in `Cargo.lock`**, and ship with a working, zero-Node native desktop application (`vahren-app/`, CSP `connect-src 'none'`, strictly `127.0.0.1`-only local AI).

---

## 3. What Already Exists Today (Empirical Baseline)

Unlike paper-only proposals, working code and automated CI already exist in `https://github.com/ericrall/vahren`:
- **`vahren-core/` (`8/8` tests passing, strict Clippy `-D warnings`, zero `unsafe`, zero RSA):**
  - `pbee.rs`: Pure XOR Presence-Bound Ephemeral Existence (`S_node = M XOR S_token`) with fresh-pad keyed `BLAKE3` MAC, `ZeroizeOnDrop` volatile handles, and `SLH-DSA`-signed certified deletion receipts.
  - `hybrid_kem.rs`: IND-CCA `X-Wing`-style triple-hybrid KEM (`X25519 + FIPS 203 ML-KEM-1024 + Physical PSK`) with a pluggable `PostQuantumKem` agility slot (`HQC-256` / `FrodoKEM-1344` ready).
  - `root_trust.rs`: Stateless hash-based `FIPS 205 SLH-DSA-SHAKE-256f` root authority + RFC 6962 domain-separated Merkle Tree inclusion proofs.
  - `heirloom.rs`: 3-of-5 `GF(256)` Shamir secret sharing + `HeirloomKeyHierarchy` proving `EstateRoot` cannot derive `InnerHearthRoot` (`INCINERATE`).
  - `privacy_pass.rs`: Zero-RSA Post-Quantum Split KVAC billing PoC inspired by IETF RFC 9576 (`ML-KEM-1024` blinded envelopes + `SLH-DSA` lexicographic epoch Merkle root + `BLAKE3` KVAC + `SHA3-256` nullifiers, with strictly blind `issue_blind_proof`).
- **`vahren-app/` (`vahren-vault` + Tauri v2 desktop app, `9/9` integration tests passing, zero RSA):**
  - Forensically hardened zero-plaintext SQLite (`PRAGMA secure_delete = ON`, WAL truncation on lock, zero plaintext `settings` table, zero `pbee_sealed` flag columns, 3 identical-length Argon2id header slots for Real / Travel Decoy / 24-word Emergency Recovery Sheet, 8 constant-size chaff rows, 512 B / 4 KiB padded `XChaCha20-Poly1305`).
  - Two-location USB PBEE splitting (`S_node` in SQLite, `S_token` on paired USB/folder).
  - Encrypted PDF/photo/voice attachments + personalized 3-of-5 guardian packets (`INSTRUCTIONS-FOR-GUARDIAN.html` + `.vahren-shard`) + 1-click Recovered Family Pack export directly from a locked vault.
  - Strictly `127.0.0.1`-only streaming local AI client (Ollama NDJSON + llama.cpp SSE) with zero DNS and zero TLS.
  - Zero-tracker static site (`https://vahren.rall.digital` — verified zero third-party requests, zero Google Fonts, zero analytics).

---

## 4. Requested Milestones & Budget (`€50,000` Total · 6 Months)

| # | Milestone Deliverable | Concrete Verification Criteria | Allocation |
| :-: | :--- | :--- | :---: |
| **M1** | **Forensic Hardening & Constant-Time/Side-Channel Review of `vahren-vault` + `vahren-core`** | Eliminate remaining SQLite free-page/WAL forensic artifacts; implement optional fixed-size encrypted container mode (`VFS`/page-level envelope) so even file-size growth cannot distinguish Slot 0 vs. Slot 1; formal property-based fuzz tests (`proptest` / `cargo-fuzz`) across `pbee`, `heirloom`, `hybrid_kem`, and `store`. | **`€12,000`** |
| **M2** | **Bit-for-Bit Reproducible Builds & Cross-Platform Linux/macOS Packaging** | Deterministic Cargo/Tauri release pipeline producing verifiable Linux `.AppImage`/`.deb`/Flatpak and signed macOS `.dmg` artifacts with published SHA-256 + `SLH-DSA` build attestations and reproducible-builds CI checks. | **`€10,000`** |
| **M3** | **Standalone `vahren-cli` & Open Recovery Verifier (Zero-GUI Heir Recovery)** | Publish a tiny, auditable, standalone CLI crate (`vahren-cli`) allowing any heir or auditor on Linux/macOS/BSD to verify `.vahren-shard` files, reconstruct `EstateRoot`, and decrypt `BEQUEATH` entries/PDFs from `vault.db` decades from now even if the desktop GUI no longer exists. | **`€8,000`** |
| **M4** | **Cryptographic Specification Freeze & `HQC-256` Non-Lattice Agility Integration** | Integrate a real pure-Rust NIST `HQC-256` backend into `vahren-core`'s `PostQuantumKem` agility slot (replacing the test mock), publish formal wire-format specs for `.vahren-shard`, `.vtoken`, and `vault.db` v1 format so third-party implementations can interoperate cleanly. | **`€10,000`** |
| **M5** | **Independent Pre-Audit Remediation (Radically Open Security) & Public Release `v0.2`** | Remediate 100% of High/Medium findings from NLnet-facilitated Radically Open Security (ROS) audit, publish the unredacted audit report in the repo, and ship audited `v0.2` binaries. | **`€10,000`** |
| | **Total Grant Request** | | **`€50,000`** |

### Requested In-Kind NLnet Support Services
- **Security Audit:** Radically Open Security (ROS) review of `vahren-core` and `vahren-vault` (SQLite forensic layout, Argon2id/AEAD framing, `GF(256)` Shamir implementation, and `X-Wing` combiner).
- **Reproducible Builds & Packaging Support:** Guidance on reproducible Linux/macOS binary verification.
- **Accessibility Review:** WCAG 2.1 AA screen-reader and keyboard-only verification of `vahren-app/ui/`.

---

## 5. Prior Art & Ecosystem Complementarity

- **Signal:** Gold standard for ephemeral real-time E2EE messaging (`PQXDH` + `SPQR`). Vahren explicitly refuses to build chat/messaging and focuses solely on lifelong local personal archives and cryptographic estate continuity.
- **Proton / Standard Notes:** Audited Swiss cloud SaaS suites requiring user accounts. Vahren requires zero accounts, zero servers, and provides dual-slot local Travel Decoy, physical USB PBEE splitting, and `INCINERATE`/`BEQUEATH` 3-of-5 recovery.
- **VeraCrypt / KeePassXC:** Strong local containers/passwords, but lack calm daily reflection workflows, local loopback AI, and dual-root `INCINERATE`/`BEQUEATH` mortality packets for non-technical family members.
- **Obsidian:** Beloved local Markdown editor, but stores readable plaintext `.md` files on disk with no encryption-at-rest or estate protocol; Vahren provides 1-click Markdown folder import and 1-click open Markdown export to interoperate cleanly with the local-first ecosystem.
