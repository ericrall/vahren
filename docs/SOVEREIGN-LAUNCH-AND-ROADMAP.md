# Vahren: Sovereign Launch, Competitor Positioning & Technical Roadmap

**Version Baseline:** macOS `v0.15.0` (Build `21`) | iOS `v1.8.0` (Build `10`) | Linux CLI & Home Box (`vahren-cli`, `vahren-node`) + Linux Desktop CI  
**Date:** December 17, 2026  
**License:** Apache-2.0 (source code) | CC BY-SA 4.0 (specifications & research)  
**Primary Research Dossier:** [launch-readiness-competitors-and-privacy-landscape.md](../research/launch-readiness-competitors-and-privacy-landscape.md)

---

## 1. Strategic Anchor: "Sovereign"

**"Sovereign"** captures in a single word what "privacy" no longer communicates in late 2026: **ownership, jurisdiction, and zero third-party kill switch.**

Cloud privacy policies are revocable contracts. In 2025 and 2026, three primary-source events proved that trusting a vendor's server policy is structurally fragile:
1. ***United States v. Heppner* (Feb 2026, S.D.N.Y.):** Judge Jed S. Rakoff held that consumer AI chats (Anthropic Claude) carry zero attorney-client privilege and zero work-product protection; crucially, the FBI seized ~31 AI exchange documents directly from devices at the defendant's home.
2. ***The New York Times v. OpenAI* (2025-2026, S.D.N.Y.):** Judicial preservation orders swept up consumer chats and Temporary Chats (May 2025), and Judge Sidney Stein affirmed production of 20 million de-identified ChatGPT logs (Jan 2026). Even outside litigation, OpenAI retains Temporary Chats up to 30 days for safety monitoring and Anthropic retains policy-flagged chats up to 2 years (trust scores up to 7 years).
3. **UK Investigatory Powers Act & Apple ADP (Feb 2025 - Nov 2026):** Faced with a secret Section 253 Technical Capability Notice, Apple withdrew Advanced Data Protection (ADP) for new UK users rather than engineer a cloud backdoor. In November 2026, the UK Investigatory Powers Tribunal lifted the Home Office's NCND secrecy wall. Meanwhile, EU Regulation (EU) 2026/1881 extended voluntary provider scanning through April 3, 2028.

### How to Use "Sovereign" Without Buzzword Backlash
Always pair "sovereign" with a concrete, verifiable meaning:
- **Everyday voice:** *"Sovereign Private AI & Vault: own your notes and AI on your own devices, never rent them."*
- **Plain translation:** *"No company holds your copy or your keys. It runs on your own Mac and iPhone, and keeps working offline even if we disappear tomorrow."*
- **Technical voice:** *"Sovereign by architecture: zero vendor servers, zero account database, zero cloud plaintext, client-side E2EE before touching iCloud Drive (with a 1-click Zero-Apple 2-of-2 Split Key or self-hosted `vahren-node`), and 1-click open Markdown export."*

---

## 2. Cryptographic Honesty & Exact Network Surface

### 2.1 Active Local/Sync Cryptography vs. Shipped PQ Protocol Modules
Never blur symmetric storage encryption with asymmetric post-quantum primitives:

| Layer | Status | Exact Primitives | Security Basis |
| :--- | :--- | :--- | :--- |
| **Vault at Rest (`vault.db`), Private Chat (`VHRNCHAT1`), iCloud/Home Box Sync (`.vframe`), Optical QR (`VUR1`), Counsel Handoff** | **Active Today** | `XChaCha20-Poly1305` (256-bit AEAD, 512 B / 4 KiB padding), `Argon2id` (`64 MiB`, `t=3`, `p=1`), `BLAKE3`, 2-of-2 XOR split, `GF(256)` Shamir 3-of-5 | 256-bit symmetric AEAD retains 128-bit post-quantum security margin under Grover's bound (`2^128`) with zero Shor-vulnerable RSA/ECC key wrap on stored blobs. |
| **Asymmetric Enclave & Signing Protocol Modules (`vahren-core`, `burst_ai.rs`, `hsm_gate.rs`)** | **Shipped in Pure-Rust Crates (Future Cloud Burst / HSM / Transparency)** | NIST FIPS 203 `ML-KEM-1024` + `X25519` hybrid KEM (`hybrid_kem.rs`), NIST FIPS 205 `SLH-DSA-SHAKE-256f` stateless hash-based signatures (`root_trust.rs`), RFC 9576 Split-Attester Blinded Token PoC (`privacy_pass.rs`) | Pure-Rust (`#![forbid(unsafe_code)]`), zero legacy RSA crates in `Cargo.lock` (enforced by CI gate). |
| **Platform / Distribution Exceptions (Disclosed Explicitly)** | **Active Today** | macOS Sparkle 2 updates use Ed25519 EdDSA + Apple Developer ID notarization; optional iCloud Backup Key Mode A uses Apple iCloud Keychain E2EE | Mode A can be purged in 1 click in favor of Mode B (Zero-Apple 2-of-2 Split Backup Key) or Local Auto-Backup / self-hosted `vahren-node`. |

### 2.2 Exact Outbound Network Touchpoints (Zero Little Snitch Surprises)
The desktop Tauri WebView enforces `connect-src 'none'; base-uri 'none'; form-action 'none'; object-src 'none'; frame-src 'none'`, so JavaScript in the UI cannot open sockets. Outside the WebView, native macOS/Rust code has exactly **four** bounded network paths:

| # | Destination | Trigger | Telemetry / Prompt Data | Can User Disable? |
| :-: | :--- | :--- | :--- | :--- |
| 1 | `https://vahren.rall.digital/appcast.xml` | Sparkle 2 update check (EdDSA-signed) | Zero telemetry (`SUEnableSystemProfiling = false`), zero user data | Yes (Settings -> Privacy & Updates -> toggle off) |
| 2 | `https://huggingface.co/.../resolve/<40-hex-sha>/...` | Only when user clicks **Download** on a curated model | Model file fetch only; verified against compiled-in SHA-256 before execution | Yes (never contacted unless clicked; use macOS 26 Apple AI or custom local `.gguf`) |
| 3 | Apple iCloud Drive (`iCloud.digital.rall.vahren`) | Opt-in only (off by default) | Client-side `XChaCha20-Poly1305` 4 KiB ciphertext frames only | Yes (opt-in; use Local Auto-Backup or self-hosted `vahren-node` instead) |
| 4 | User's LAN / Tailscale IP (`_vahren-pbee._tcp` or `vahren-node`) | Opt-in only (Paired Phone or Private Home Server) | Strictly local LAN/VPN; never leaves user's network | Yes (off by default) |

### 2.3 Explicit Non-Goals (What Software Cannot Defend Against)
1. **Courtroom Privilege:** Software encryption provides mathematical non-possession by third parties, never statutory attorney-client or doctor-patient privilege (which attaches strictly to licensed human professionals).
2. **Kernel Compromise & macOS 15+ `ScreenCaptureKit`:** Root spyware, kernel keyloggers, or macOS `ScreenCaptureKit` (which ignores `NSWindow.SharingType.none`) can read the single entry currently decrypted on screen. Paired Phone mode caps blast radius to 1 note at a time; Offline Phone + `VUR1` optical QR provides physical kernel separation.
3. **WebView JS Heap Retention:** Strings rendered inside `WKWebView` / `WebKitGTK` DOM cannot be deterministically zeroized like Rust `ZeroizeOnDrop` buffers.
4. **APFS / SSD Wear-Leveling:** Single-note deletion is logical database deletion; run **Refresh Vault Encryption** (Re-Key & Compact) to rotate vault keys and render old blocks unreadable.
5. **Pre-External-Audit Status:** Vahren has completed an expanded internal line-by-line review ([INTERNAL-SECURITY-REVIEW.md](../security/INTERNAL-SECURITY-REVIEW.md)) and randomized `proptest` suites, not yet an independent third-party audit.

---

## 3. Honest Competitor Positioning (When to Choose Them vs. Vahren)

Never trash-talk respected privacy tools. Acknowledge honestly where each competitor excels:

- **Choose Confer (\$34.99/mo), Maple AI (\$20-\$100/mo), Tinfoil (\$35/seat/mo), Proton Lumo (\$9.99-\$12.99/mo), or Apple PCC** when you need 70B-671B+ cloud frontier model reasoning speed on a thin device without running a home server, and you accept cloud connectivity and hardware-TEE (or Swiss/EU zero-access server) trust assumptions. *(Caveat: 2025-2026 physical interposer attacks like *Battering RAM* and *TEE.fail* showed DDR4/DDR5 bus interposition sits outside Intel TDX / AMD SEV-SNP threat models; none of these provide an offline air-gapped vault.)*
- **Choose LM Studio, Ollama, Jan, AnythingLLM, or GPT4All** when you want a developer workbench for benchmarking quantizations, serving local OpenAI-compatible APIs for coding agents, or working on Windows today. *(Caveat: LM Studio, Ollama Desktop, and Jan store chat logs in plaintext JSON or plaintext SQLite on disk with no biometric lock or E2EE iPhone sync.)*
- **Choose Standard Notes (Proton) or Notesnook** when you want zero AI anywhere near your notebook, mature Linux/Windows/Android/Web parity today, and (for Standard Notes) multiple completed Cure53 and Trail of Bits audits.
- **Choose Obsidian (+ Sync)** when you want 1,500+ community plugins, Canvas, and Cure53/Trail of Bits audited Sync over plaintext local `.md` files where OS FileVault fits your threat model.
- **Choose Vahren** when you want **one sovereign, open-source (`Apache-2.0`) local-first home** uniting **private offline AI chat (plus true RAM-only Ephemeral Chat)** with **encrypted notes, PDFs, and voice memos** inside a single 512B-padded `XChaCha20-Poly1305` container with Touch ID / Face ID hardware gating, volatile in-RAM PDF RAG, offline ChatGPT/Claude import, optional client-side E2EE iCloud Drive sync (working even in the UK without Apple ADP) or Local Folder Auto-Backup, Travel Decoy, Paired Phone 1-note approval, and camera-only Offline Phone air-gap transfers.

---

## 4. Technical Feature & Sovereignty Implementation Plan

Every item identified from the competitor research is mapped to concrete deliverables below:

### 4.1 Shipped in `v0.15.0` (macOS Build `21`) & `v1.8.0` (iOS Build `10`)
1. **True RAM-Only Ephemeral / Ghost Chat Mode (macOS + iOS):**
   - Dedicated `send_ephemeral_chat_streaming` backend command on macOS and in-memory `ephemeralMessages` mode in `vahren-ios`.
   - Zero writes to `vault.db`, zero `VHRNCHAT1` rows, zero `.vframe` iCloud sync emission, optional volatile-RAM pinned Vault note context, instant 1-click **Burn Now**, and automatic wipe on Lock, Close, or Assume-Spyware Blur.
   - Automated unit test asserting `0` SQLite rows and `0` sync frames written after an ephemeral exchange.
2. **Immutable Hugging Face Commit SHA Pinning (`local_models.rs`):**
   - All 7 curated model URLs pinned to verified 40-character git commit SHAs (`/resolve/<commit_sha>/...`) matching compiled-in `expected_sha256` LFS digests, enforced by an automated unit test rejecting any `/resolve/main/` URL.
3. **Optional Local Folder Auto-Backup (`store.rs` + `main.rs` + `app.js`):**
   - Sovereign non-cloud automatic encrypted backup to any user-chosen local folder or external drive (`local_backup_dir` inside encrypted `RealVaultConfig`).
   - Writes atomic `0o600` encrypted `VACUUM INTO` vault snapshots with rolling 5-copy retention (`Vahren-AutoBackup-*.vahren-vault` + `Vahren-Latest.vahren-vault`), automatically triggered after edits/lock, strictly blocked in Travel Decoy mode, and verified by unit tests.
4. **Dedicated Transparency & Security Page (`https://vahren.rall.digital/security/`):**
   - Public single-page security reference covering Active vs. PQ Crypto, 4-Row Network Touchpoints, Explicit Non-Goals, Honest Competitor Comparison, Pre-Audit Status + Audit #1 Pathway, and 60-Second Verification Commands.
5. **Repo Hygiene, Screenshots, OG Card & Launch Kit:**
   - Moved legacy `01`-`06` target specifications into `docs/blueprint/` with explicit target-state banners; synced all READMEs, `Cargo.toml`, `LICENSE`, `AUDIT-SCOPE.md`, `REPRODUCIBLE-BUILDS.md`, `INTERNAL-SECURITY-REVIEW.md` (Phase 2), `NLNET-NGI0-PROPOSAL.md`, and `LAUNCH-POSTS.md`; added real `v0.15.0` screenshots + `site/og-card.png` and replaced the stale `v0.2` prototype hero link.
6. **Linux Desktop Compilation & Packaging Support (`vahren-app/src-tauri` + CI):**
   - Audited `vahren-desktop` for cross-platform compilation (`#[cfg(target_os = "macos")]` isolation), added Linux desktop bundle targets (`deb`, `appimage`) in `tauri.conf.json`, and added a Linux desktop CI build check job in `.github/workflows/ci.yml`.
7. **iOS MLX Architecture Seam (`vahren-ios`):**
   - Added a clean `LocalMLXEngineProtocol` and `LocalModelBackendKind` seam in `VahrenMobileKit` so Swift 6.2 stays zero-dependency today while preparing seamless drop-in MLX Swift (`Qwen3 1.7B/4B` offline on 8 GB iPhones, iOS 18-25) in `v1.9.0`.

### 4.2 Post-Launch Strategic Roadmap (Months 1 to 6)
1. **iOS App Store `v1.8.0` Parity Release (Manual Release Gate):** Ensure the first public App Store release is `v1.8.0+` (never auto-release legacy `v1.0.0`) so Mac and iPhone ship in full Private Chat + Ephemeral Chat + iCloud E2EE sync parity.
2. **Independent Security Audit #1 & Privacy Guides Qualification (Months 1-5):**
   - Submit updated [NLNET-NGI0-PROPOSAL.md](../launch/NLNET-NGI0-PROPOSAL.md) targeting **Radically Open Security** in-kind audit (or self-fund focused audit with **Least Authority** / **Cure53** covering `vahren-vault`, `vahren-sync`, `vahren-macos-keychain`, `vahren-ios` crypto, and Tauri IPC).
   - Freeze wire formats (`vault.db`, `.vframe`, `VHRNCHAT1`, `VHRNICBK1`, `VUR1`) with cross-language test vectors.
   - Publish unredacted audit report + reproducible Linux desktop binaries, then submit to [Privacy Guides Notebooks](https://www.privacyguides.org/en/notebooks/).
3. **iOS MLX Swift Offline Models (`v1.9.0`):** Integrate Apple `mlx-swift` for offline `Qwen3 1.7B / 4B` execution on 8 GB iPhones (iOS 18-25 and iOS 26 power upgrade beyond Apple's 3B Foundation Model).
4. **Tier 3 Optional Verifiable Confidential Cloud Burst (Revenue Engine, Strictly Opt-In):**
   - Activate `burst_ai.rs` (`ML-KEM-1024 + X25519` enclave envelopes + `SLH-DSA` attestation verification) behind an independent Oblivious HTTP (RFC 9458) relay and RFC 9576 split-attester blinded payment tokens (`\$15-\$25/mo` sustainable compute tier funding `\$0 forever` local sovereignty), with radical honesty about physical TEE interposer limits.
5. **Optional Hardware Security Key (FIDO2 / YubiKey `hmac-secret`) Unlock:** Allow sovereign desktop users to wrap their vault KEK on a cross-platform FIDO2 key with zero Apple Keychain dependency.

---

## 5. Sequenced 3-Wave Launch Playbook

- **Wave 1 (Days 1 to 7, Soft Validation with 10 to 20 Real Users):** Four small cohorts (local LLM tinkerers, privacy professionals, Rust/security engineers with Little Snitch, and everyday Mac + TestFlight iPhone users). Pass criteria: 100% clean Gatekeeper launch, under 2 minutes from `.dmg` to first private AI answer, zero data loss across lock/relaunch/backup restore.
- **Wave 2 (Days 8 to 14, Staggered Technical Launch):**
  - Day 8: **Hacker News (`Show HN`)** linking to GitHub / `vahren.rall.digital` with real screenshots, 60s verification commands, pre-audit notice, and humble technical author comment.
  - Day 9: **`r/LocalLLaMA`** (bundled Metal `llama-server` + encrypted chat container vs. plaintext JSON/SQLite + Ephemeral Chat + 8x parallel SHA-256-pinned downloads + custom `.gguf`).
  - Day 10: **`r/MacApps`** (Paper Light & Obsidian Dark visuals, Apple-notarized `.dmg` + Homebrew, 0-byte macOS 26 Apple AI, Touch ID, Spotlight exclusion).
  - Day 11: **`r/privacy`** (sovereign architecture, UK ADP context, 4-row network table, explicit non-goals, fair competitor guide).
  - Day 12: **`r/rust`** (`#![forbid(unsafe_code)]`, `XChaCha20-Poly1305` SQLite, macOS Data Protection Keychain FFI, `proptest`, cross-language Rust <-> Swift sync).
- **Wave 3 (Weeks 3 to 6+, Mainstream Mac + iPhone Launch):** Flip iOS `v1.8.0+` Manual Release live on App Store, launch converged Mac + iPhone story on Product Hunt, and send concise no-hype review notes to *TidBITS*, *MacStories*, *Six Colors*, *Techlore*, *Naomi Brockwell*, and *The New Oil*.
