# Vahren

**Sovereign Private AI & Vault: Your digital home, with real walls.**  
Ask AI anything privately, flip on strict RAM-only **Ephemeral Chat** whenever you want zero trace on disk, and keep your notes, PDFs, and voice memos inside one native macOS, iOS, and Linux sanctuary that opens in a second to Touch ID or Face ID. Vahren bundles Apple-notarized on-device Metal AI on Mac (with immutable Hugging Face commit-SHA pinning and compiled-in SHA-256 verification), supports zero-byte Apple Foundation Models on macOS 26+ and iOS 26+ plus self-hosted Home Box LAN GPU offload, grounds replies in your encrypted notes and PDFs strictly in volatile RAM, imports ChatGPT and Claude exports offline, and offers both zero-cloud rolling Local Folder Auto-Backup and opt-in Mac <-> iPhone iCloud Drive E2EE sync.

- **Site & Security Transparency:** https://vahren.rall.digital · [Security & Threat Model](https://vahren.rall.digital/security/) · [5-Minute Plain-English Guide](https://vahren.rall.digital/guide/)
- **Download for macOS (`v0.17.2`, Apple Silicon, Apple-Notarized):** [Vahren-v0.17.2-macos-arm64.dmg](https://github.com/ericrall/vahren/releases/download/v0.17.2/Vahren-v0.17.2-macos-arm64.dmg) · [Sparkle Appcast](https://vahren.rall.digital/appcast.xml) · [Release Notes & SHA-256 Checksums](https://github.com/ericrall/vahren/releases/tag/v0.17.2)
- **Install via Homebrew:** `brew install --cask ericrall/vahren/vahren` *(CLI & Home Box: `brew install ericrall/vahren/vahren-cli ericrall/vahren/vahren-node`)*
- **Native iOS App (`vahren-ios/`):** Swift 6.2 + SwiftUI (`v1.10.0` Build 13 with 1-scan Mac + iPhone Max Security onboarding, keyed-BLAKE3 LAN auth, Private AI Chat, RAM-only Ephemeral Chat, `LocalMLXEngineProtocol` seam, 1-tap Face ID onboarding, Apple Foundation Models, Home Box LAN GPU offload, and zero-conflict Mac <-> iPhone E2EE sync, Data Not Collected) · [Privacy Policy](https://vahren.rall.digital/privacy/)
- **Master Sovereign Launch & Roadmap Spec:** [docs/SOVEREIGN-LAUNCH-AND-ROADMAP.md](./docs/SOVEREIGN-LAUNCH-AND-ROADMAP.md) · [Internal Security Review](./security/INTERNAL-SECURITY-REVIEW.md) *(Apache-2.0: pre-third-party-audit open beta, inspect every line and verify locally)*

| Private AI Chat (Paper Light, Local Metal AI + Vault Citations) | Ephemeral Chat (Obsidian Dark, Strict RAM Only + Burn Now) |
| :---: | :---: |
| ![Vahren v0.15.0 Private AI Chat in Paper Light](./site/assets/vahren-chat-paper.png) | ![Vahren v0.15.0 Ephemeral RAM-Only Chat in Obsidian Dark](./site/assets/vahren-ephemeral-dark.png) |

---

## Active Cryptography (At Rest & Live Post-Quantum In Transit)

We separate symmetric at-rest encryption, live post-quantum key exchange running in transit today, and post-quantum signature/token modules built into `vahren-core`:

- **Active on Disk & Sync Today:** `XChaCha20-Poly1305` (256-bit AEAD, retaining ~128-bit post-quantum symmetric security under Grover's algorithm), `Argon2id` (64 MiB, 3 iterations, 1 lane), `BLAKE3` domain-separated derivation and opaque tags, `512 B` / `4 KiB` uniform bucket padding, Apple Data Protection Keychain (`.biometryCurrentSet` random 32B KEK wrap; raw passphrase never touches disk), 2-of-2 `OsRng` one-time-pad XOR splitting (`I = 0` on one isolated device), and 3-of-5 `GF(256)` Shamir paper envelopes.
- **Active Post-Quantum Key Exchange in Transit Today:** Live IND-CCA `X-Wing` triple-hybrid KEM (RustCrypto `fips203 ML-KEM-1024` on Mac/Home Box + native Apple `CryptoKit.MLKEM1024` on iOS 26+, combined with `X25519` + 256-bit `PSK` via NIST FIPS 202 `SHA3-256`) protecting 1-scan QR pairing (`vahren://pair-max` & `vahren://transfer`), Home Box LAN GPU AI streaming (`POST /v1/ai/chat`), Mac <-> iPhone presence transport (`/v1/pbee/*`), and passphrase-free `VHRNCNS2` Public-Key Counsel handoffs. iOS 18-25 devices transparently negotiate forward-secret `X25519 + PSK` fallback.
- **Additional Post-Quantum Modules (`vahren-core`, Tested & Benchmarked):** Pluggable non-lattice `HQC-256` agility slot, `fips205` (`SLH-DSA-SHAKE-256f`) hash-based root signatures and Merkle log (wired into `vahren-relay` 30-day Family Check-In), and an `RFC 9576` split-attester blinded token PoC. Zero legacy RSA crates anywhere in `Cargo.lock`, `#![forbid(unsafe_code)]` across core and desktop crates.

---

## Exact Outbound Network Touchpoints (Zero Telemetry, `connect-src 'none'`)

| Feature | Default | Destination | What Leaves Your Device |
| :--- | :--- | :--- | :--- |
| **Vault, Notes, Private AI (Apple AI / installed GGUF), Ephemeral Chat, Voice, Search, Optical QR** | Always Local | `None` (or `127.0.0.1` loopback) | **0 bytes.** WebView enforces `connect-src 'none'`. |
| **1-Click Open-Weight Model Download** | Opt-in (on click) | `huggingface.co` (immutable 40-char git commit SHA URLs) | Downloads static weights only; fails closed on compiled-in SHA-256 mismatch. Never uses mutable `/resolve/main/`. |
| **Sparkle 2 Signed Updates (macOS)** | Toggleable Off | `vahren.rall.digital/appcast.xml` + GitHub Releases | Static EdDSA-signed XML feed (`sendsSystemProfile = false`). Disable in Settings for strict air-gap operation. |
| **Optional Sync / Offload** | Off by default | Apple iCloud Drive (`iCloud.digital.rall.vahren`) OR your own LAN `vahren-node` | Only `XChaCha20-Poly1305` ciphertext frames or `X-Wing` (`ML-KEM-1024 + X25519`) encrypted LAN prompts/replies to your own hardware. Zero Vahren servers exist. |

---

## Built & Shipped Today (`v0.17.2` macOS / `v1.10.0` iOS / Linux Desktop CI)

| Capability | Status Today | Implementation & Honest Scope |
| :--- | :--- | :--- |
| **macOS Desktop Sanctuary (`Vahren.app`)** | **Shipped (`v0.17.2`, Apple-Notarized)** | Tauri v2 (`connect-src 'none'`), 1-tap Touch ID + 1-scan **Max Security** iPhone onboarding (keyed-BLAKE3 LAN auth, Bonjour DHCP auto-reconnect, 2-of-2 split saved AI chats & notes with offline upgrade queue), Paper Light & Obsidian Dark native titlebar sync, remembered window geometry with default screen-fill zoom, first-class encrypted **Private AI Chat** (`VHRNCHAT1`) + true RAM-only **Ephemeral Chat** (zero SQLite writes, instant Burn Now, auto-wipe on Lock/Blur), instant 0-byte macOS 26+ Apple Foundation Models (`vahren-apple-ai`), bundled Apple-notarized Metal `llama-server` with immutable HF commit-SHA + SHA-256 pinned `Qwen3` 1.7B/4B/8B/14B models + **Load Custom `.gguf`**, volatile in-RAM Vault & PDF RAG, offline ChatGPT/Claude import, **Automatic Local Folder Backup (No Cloud)** (rolling 5 `0o600` encrypted snapshots), opt-in shared Mac <-> iPhone iCloud Drive E2EE sync + Hybrid Backup Key, EdDSA-signed Sparkle 2 updates, 3-level Protection, bidirectional `VUR1` optical QR, Travel Decoy, Re-Key crypto-shredding, and Destroy Vault. |
| **Native iOS App (`vahren-ios/`)** | **Shipped (`v1.10.0` Build 13)** | Pure Swift 6.2 + SwiftUI + Apple `CryptoKit`, 1-tap Face ID or 1-scan **Link With Your Mac (Max Security)** onboarding (`vahren://pair-max`, keyed-BLAKE3 `X-Vahren-Pair-Auth` HTTP `401` enforcement, deterministic `Vahren-<shortId>` Bonjour bridge), **Private AI Chat** + true RAM-only **Ephemeral Chat** (zero disk writes, wipes on Burn & Lock), `LocalMLXEngineProtocol` seam for future offline MLX Swift weights, Apple Foundation Models (`iOS 26+` strictly local), Home Box LAN GPU streaming, volatile in-RAM Vault Memory, shared Mac <-> iPhone iCloud Drive E2EE sync, `VHRNICBK1` Hybrid Backup Key, `isSceneCaptured` blur curtain, 46 automated Swift tests + live Rust <-> Swift interop. |
| **Linux Desktop (`vahren-desktop`), CLI & Home Box (`vahren-node`)** | **Shipped & CI-Verified** | Linux desktop Tauri build verified via Clippy (`-D warnings`) & test job in GitHub Actions on Ubuntu; standalone `vahren-cli` forensic `inspect` & recovery CLI; self-hosted `vahren-node` blind SQLite HTTP relay + LAN GPU proxy (`brew install ericrall/vahren/vahren-node`). |
| **Post-Quantum Core (`vahren-core`)** | **Shipped & Benchmarked** | Pure-Rust (`forbid(unsafe_code)`) NIST Category 5 `fips203` (`ML-KEM-1024`) + `x25519-dalek` `X-Wing` KEM, `fips205` (`SLH-DSA`) Merkle logs, 2-of-2 XOR split, `GF(256)` Shamir 3-of-5, RFC 9576 Split-Attester Blinded Token PoC. Zero RSA crates in `Cargo.lock`. |
| **External Audit, Hosted Relay & Steward Entities** | **Roadmap (Transparently Scoped)** | Open [Internal Security Review](./security/INTERNAL-SECURITY-REVIEW.md) (16 remediated findings) and [NLnet NGI0 Audit Proposal](./launch/NLNET-NGI0-PROPOSAL.md) published; third-party audit, optional hosted blind relay, and steward-owned legal entities are future milestones, not yet completed or deployed. |

---

## Verify Locally in 60 Seconds

```bash
# 1. Run post-quantum cryptography tests & benchmarks (FIPS 203/205, X25519, XOR split, Shamir)
cd vahren-core && cargo test --release && cargo run --release

# 2. Run vault engine, Ephemeral Chat, Local Auto-Backup, CLI, sync, relay, node, C-FFI & Keychain tests
cd ../vahren-app && cargo test --release --workspace

# 3. Inspect any vault.db without a passphrase (read-only forensic check)
./target/release/vahren-cli inspect /path/to/vault.db --json

# 4. Run Swift 6.2 iOS Companion package tests (macOS / Xcode)
cd ../vahren-ios && swift test
```

---

## Documentation, Security & Research

- **Sovereign Launch Spec & Roadmap:** [docs/SOVEREIGN-LAUNCH-AND-ROADMAP.md](./docs/SOVEREIGN-LAUNCH-AND-ROADMAP.md)
- **Changelog & Releases:** [CHANGELOG.md](./CHANGELOG.md) · https://github.com/ericrall/vahren/releases
- **Security & Transparency:** [vahren.rall.digital/security/](https://vahren.rall.digital/security/) · [SECURITY.md](./SECURITY.md) · [Internal Security Review](./security/INTERNAL-SECURITY-REVIEW.md) · [Audit Scope](./security/AUDIT-SCOPE.md) · [Reproducible Builds](./security/REPRODUCIBLE-BUILDS.md)
- **Competitor & Privacy Landscape Research:** [Launch Readiness & Competitor Research](./research/launch-readiness-competitors-and-privacy-landscape.md) · [Private LLM Research](./research/private-llm-conversations-and-competitor-landscape.md) · [Endpoint Compromise Research](./research/assume-spyware-architecture.md)
- **Plain-English Guide:** [Interactive Web Guide](https://vahren.rall.digital/guide/) · [docs/WHAT-TRULY-SECURE-MEANS.md](./docs/WHAT-TRULY-SECURE-MEANS.md)
- **Desktop, CLI, Home Node & iOS Guides:** [vahren-app/README.md](./vahren-app/README.md) · [vahren-node/README.md](./vahren-app/crates/vahren-node/README.md) · [vahren-ios/README.md](./vahren-ios/README.md)
- **Target-State Architecture Blueprint:** [docs/ARCHITECTURE-BLUEPRINT.md](./docs/ARCHITECTURE-BLUEPRINT.md) · [docs/blueprint/](./docs/blueprint/01-organizational-and-legal-charter.md)

**License:** `Apache-2.0` (source code) · `CC-BY-SA 4.0` (specifications & research). Inspect the code, run `vahren-cli inspect` on a real vault, and open an issue or PR if you find a flaw.
