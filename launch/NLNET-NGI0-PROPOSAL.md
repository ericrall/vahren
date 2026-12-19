# Vahren: NLnet NGI0 Commons Grant Proposal (`€50,000` · Ready to Submit)

> **Target Program:** NLnet Foundation: NGI0 Commons Fund (`https://nlnet.nl/propose`)
> **Requested Grant:** `€50,000` (milestone-based, paid in arrears) + NLnet in-kind support services (**Radically Open Security audit**, **Reproducible Builds review**, **Packaging & Accessibility review**)
> **Repository:** `https://github.com/ericrall/vahren` · **Site, Engineering Blog & Security Page:** `https://vahren.rall.digital` (`https://vahren.rall.digital/security/`, `https://vahren.rall.digital/blog/`)
> **Live Distribution:** Apple-notarized macOS `v0.15.0` DMG + Homebrew tap (`ericrall/homebrew-vahren`), Apple-approved public iOS TestFlight `v1.8.0` Build `10` (`https://testflight.apple.com/join/2mt4f4Hs`), and Linux Desktop CI + `vahren-cli`/`vahren-node` binaries.
> **License:** `Apache-2.0` (source code across Rust, Tauri UI, Objective-C Keychain bridge, and SwiftUI iOS) · `CC-BY-SA 4.0` (specifications & research)

---

## 1. Project Name & One-Sentence Abstract

**Project Name:** Vahren: Sovereign Local-First Encrypted Private AI Chat & Personal Vault Toolkit (`vahren-core`, `vahren-vault`, `vahren-cli`, `vahren-sync`, `vahren-node`, `vahren-desktop`, `vahren-ios`)

**Abstract:**
Vahren is an open-source, pure-Rust cryptographic library and local-first Mac, iOS, and Linux application solving three urgent privacy gaps for ordinary people in 2026: (1) keeping private AI conversations, notes, PDFs, and voice memos off third-party cloud servers (avoiding the post-*U.S. v. Heppner* third-party waiver and *NYT v. OpenAI* retention hazards); (2) preserving client-side E2EE sync even in jurisdictions where cloud vendors face compelled encryption withdrawals (such as the UK Investigatory Powers Act / Apple ADP withdrawal); and (3) solving the "all-or-nothing" digital estate dilemma via offline 3-of-5 `GF(256)` Shamir paper envelopes that let loved ones recover practical records (`BEQUEATH`) while private journals and chats stay cryptographically unreachable (`INCINERATE`).

---

## 2. Why This Matters for the Commons (Problem Statement)

1. **Cloud AI & Consumer Platforms:** Process prompts on vendor servers where "no training" policies still permit abuse-monitoring retention and judicial preservation orders, while offering zero statutory privilege.
2. **Existing Local LLM Clients:** Popular desktop local AI clients (LM Studio, Ollama Desktop, Jan) store conversation histories in plaintext JSON or plaintext SQLite on disk, readable by OS indexers and backup tools with zero biometric gating or E2EE cross-device sync.
3. **Platform & Cloud Lock-In:** Ordinary users need an open-source, auditable, vendor-independent vault with 1-click open Markdown export, reproducible Linux + macOS binaries, and offline CLI recovery that still works decades later without any company server.

**Vahren's Commons Contribution:** Reusable `Apache-2.0` Rust crates (`vahren-core`, `vahren-vault`, `vahren-cli`, `vahren-sync`, `vahren-relay`, `vahren-node`, `vahren-ffi`) with `#![forbid(unsafe_code)]` on all core cryptography/storage/sync/CLI crates, zero legacy RSA dependencies, `connect-src 'none'` desktop WebView CSP, immutable commit-pinned + SHA-256-verified local model downloads, and a standalone zero-GUI CLI for vendor-independent recovery.

---

## 3. What Already Exists Today (Empirical Baseline: macOS `v0.15.0` / iOS `v1.8.0`)

Working code, 89 automated Rust tests (unit + `proptest` + E2EE sync + auth suites), 34 Swift tests, an Apple-notarized macOS `v0.15.0` `.dmg`, a live Homebrew tap, Apple-approved public iOS TestFlight `v1.8.0` (Build `10`), Linux desktop Tauri v2 CI verification, and deterministic Linux/macOS CLI & Home Box releases already exist in `https://github.com/ericrall/vahren`:

- **`vahren-core/` (`#![forbid(unsafe_code)]`, unit + `proptest` suites, strict Clippy `-D warnings`):**
  - `hybrid_kem.rs`: `X-Wing`-style triple-hybrid KEM (`X25519 + FIPS 203 ML-KEM-1024 + PSK`) with a pluggable `PostQuantumKem` agility trait.
  - `root_trust.rs`: Hash-based `FIPS 205 SLH-DSA-SHAKE-256f` signatures + RFC 6962 domain-separated Merkle inclusion proofs.
  - `heirloom.rs`: 3-of-5 `GF(256)` Shamir secret sharing + `HeirloomKeyHierarchy` isolating `EstateRoot` (`BEQUEATH`) from `InnerHearthRoot` (`INCINERATE`).
  - `pbee.rs`: Reference 2-of-2 XOR split with fresh-pad keyed `BLAKE3` MAC and `ZeroizeOnDrop` handles.
  - `privacy_pass.rs`: RFC 9576 Split-Attester Blinded Token PoC (`ML-KEM-1024` payment-attester blinding + `SLH-DSA` epoch root; explicitly documented as a split-attester PoC rather than a full issuer-blind KVAC).
- **`vahren-app/` (`vahren-vault`, `vahren-cli`, `vahren-sync`, `vahren-relay`, `vahren-node`, `vahren-ffi`, `vahren-macos-keychain`, `vahren-macos-updater`, Tauri v2 desktop app):**
  - Zero-plaintext SQLite container (`XChaCha20-Poly1305` 512 B / 4 KiB padding, `Argon2id` 3-slot uniform headers for Real / Travel Decoy / 24-word Backup Key, 8 chaff rows, permanent-delete sync tombstones, Refresh Vault Encryption crypto-shredding, and Local Folder Auto-Backup).
  - First-class encrypted multi-turn Private AI Chat (`VHRNCHAT1`), true RAM-only **Ephemeral Chat** (zero SQLite writes, zero sync frames), volatile in-RAM PDF/Vault RAG, immutable commit-pinned + SHA-256-verified 8-way parallel model downloader, bundled Apple-notarized Metal `llama-server`, macOS 26+ offline `vahren-apple-ai`, and offline ChatGPT/Claude import.
  - In-process macOS Data Protection Keychain bridge (`kSecUseDataProtectionKeychain` + `.biometryCurrentSet`), 3-of-5 printable Family Envelopes + `VHRN-<idx>-...` paper codes, bidirectional `VUR1` optical QR (`rqrr`), `vahren-sync` 4 KiB E2EE delta sync (iCloud Drive folder + self-hosted `vahren-node` Home Box), and standalone zero-GUI `vahren-cli` (`macos-arm64`, `linux-x86_64`, `linux-aarch64`).
- **`vahren-ios/` (Native Swift 6.2 + SwiftUI, zero third-party dependencies):**
  - Wire-compatible pure-Swift `BLAKE3` + `HChaCha20` + `XChaCha20-Poly1305`, `VHRNCHAT1` Private Chat + Ephemeral Chat, Apple Foundation Models, `VHRNICBK1` Hybrid Backup Key, iCloud Drive E2EE sync, Assume-Spyware Mac Key (`_vahren-pbee._tcp` with `HTTP 429` flood guard), Cold Phone radio alarm, and `VUR1` optical QR verified by live Rust <-> Swift interop tests.

---

## 4. Requested Milestones & Budget (`€50,000` Total · 6 Months)

| # | Milestone Deliverable | Concrete Verification Criteria | Allocation |
| :-: | :--- | :--- | :---: |
| **M1** | **Forensic Hardening, SQLite Page Envelope & Fuzzing (`vahren-vault` + `vahren-core` + `vahren-ios`)** | Add optional fixed-size encrypted container / page-level envelope to eliminate SQLite B-tree creation-time leaks; expand `cargo-fuzz` + `proptest` across `store`, `chat`, `memory` (PDF parser), `ur_qr`, `heirloom`, and `vahren-sync`. | **`€12,000`** |
| **M2** | **Bit-for-Bit Reproducible Linux Desktop Packaging (`AppImage` / `.deb` / Flatpak)** | Deterministic release pipeline producing reproducible Linux desktop packages alongside macOS `.dmg` and Linux `vahren-cli`/`vahren-node`, with optional FIDO2/YubiKey `hmac-secret` unlock and automated CI verification. | **`€10,000`** |
| **M3** | **Wire-Format v1 Freeze & Cross-Language Interop Test Vectors (`vault.db`, `.vframe`, `VHRNCHAT1`, `VHRNICBK1`, `VUR1`)** | Freeze v1 wire specifications, publish canonical RFC-style test vectors verified identically by Rust and Swift CI, and validate zero-GUI recovery across Linux, macOS, and BSD with `vahren-cli`. | **`€8,000`** |
| **M4** | **Non-Lattice KEM Agility (`HQC-256`) & Real-World Usability Validation** | Integrate a pure-Rust NIST `HQC-256` backend into `vahren-core`'s `PostQuantumKem` slot and complete structured onboarding and recovery usability rehearsals with non-technical users. | **`€10,000`** |
| **M5** | **Independent Audit Remediation (Radically Open Security) & Public Audited `v1.0`** | Remediate 100% of High/Medium findings from NLnet-facilitated Radically Open Security audit ([security/AUDIT-SCOPE.md](../security/AUDIT-SCOPE.md)), publish the unredacted report in the repo, and cut audited binaries ready for Privacy Guides nomination. | **`€10,000`** |
| | **Total Grant Request** | | **`€50,000`** |

### Requested In-Kind NLnet Support Services
- **Security Audit:** Radically Open Security (ROS) audit covering [security/AUDIT-SCOPE.md](../security/AUDIT-SCOPE.md) (`vahren-vault`, `vahren-sync`, `vahren-core`, `vahren-macos-keychain`, `vahren-ios`, and Tauri IPC).
- **Reproducible Builds & Packaging Support:** Guidance on bit-for-bit reproducible Linux/macOS builds.
- **Accessibility Review:** WCAG 2.1 AA screen-reader and keyboard-only audit of `vahren-app/ui/`.

---

## 5. Ecosystem Complementarity

- **Signal:** Gold standard for real-time E2EE messaging. Vahren does not build multi-party messaging and focuses strictly on sovereign local AI, personal encrypted archives, and selective estate handoff.
- **Standard Notes / Notesnook:** Mature cross-platform encrypted notes with zero AI. Vahren serves users who want encrypted notes, PDFs, voice memos, and local AI chat inside one zero-account container.
- **LM Studio / Ollama / Obsidian:** Great developer model workbenches and Markdown plugin ecosystems that store plaintext JSON/SQLite/Markdown on disk (exposed once FileVault is unlocked on a logged-in Mac). Vahren offers biometric-locked encrypted storage, zero-DB-write Ephemeral Chat, volatile PDF RAG, and 1-click Markdown import/export.

## 6. Long-Term Sustainability (Near-Zero Server Cost, Signal-Aligned)
Because all inference and storage run strictly on the user's own hardware with zero mandatory vendor servers, Vahren requires near-$0/month baseline cloud infrastructure. Long-term maintenance and recurring independent audits are designed to be funded through public-interest grants (NLnet NGI0, OTF, Sovereign Tech Agency), voluntary GitHub Sponsors / supporter contributions, and optional zero-lock-in commercial practice support while keeping 100% of core privacy and cryptographic features free and Apache-2.0 forever.
