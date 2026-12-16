# Vahren

**Your digital home, with real walls.**  
Keep your writing, records, voice notes, and private on-device AI inside one native macOS and iOS sanctuary that opens in a second to Touch ID or Face ID. Quantum-resistant 256-bit Rust encryption protects your devices with zero cloud accounts and zero dongles required, plus Assume-Spyware 1-note-at-a-time isolation, zero-dongle two-half splitting across your iPhone or self-hosted Home Box, and zero-radio `VUR1` animated optical QR transfers.

- **Site & Interactive Preview:** https://vahren.rall.digital *(or open [prototype/vahren-prototype.html](./prototype/vahren-prototype.html) locally)*
- **Plain-English Privacy Guide (with live 2-of-2 key simulator):** https://vahren.rall.digital/guide/
- **Download for macOS (`v0.11.0`, Apple Silicon, Zero-Trust, Apple-Notarized):** [Vahren-v0.11.0-macos-arm64.dmg](https://github.com/ericrall/vahren/releases/download/v0.11.0/Vahren-v0.11.0-macos-arm64.dmg) · [Sparkle Appcast](https://vahren.rall.digital/appcast.xml) · [Release Notes & SHA-256 Checksums](https://github.com/ericrall/vahren/releases/tag/v0.11.0)
- **Install via Homebrew:** `brew install --cask ericrall/vahren/vahren` *(CLI & Home Box: `brew install ericrall/vahren/vahren-cli ericrall/vahren/vahren-node`)*
- **Native iOS App (`vahren-ios/`):** Swift 6.2 + SwiftUI (`1.0.0` in Apple App Review, `1.5.0` Build 7 on Internal TestFlight with shared Mac <-> iPhone iCloud Drive E2EE sync, Data Not Collected) · [Privacy Policy](https://vahren.rall.digital/privacy/)
- **Open-Source Internal Review (16 Remediated Findings):** [security/INTERNAL-SECURITY-REVIEW.md](./security/INTERNAL-SECURITY-REVIEW.md) *(Apache-2.0: inspect every line and verify locally)*

---

## What Opens Up When the Walls Are Real

When the door truly closes behind you, the internal censor steps off duty. Keep the full, unedited weight of a real life in clear order:

1. **Candid Writing & Private On-Device AI (`127.0.0.1`):** Keep unfinished drafts, career pivots, creative work, and candid reflections inside one private workspace. Run optional 1-click on-device AI (`llama-server` / Ollama) and volatile in-RAM memory that stays wholly indoors.
2. **Health, Therapy & Voice Memos:** Speak aloud after therapy, track symptoms and doctor questions, and keep lab PDFs alongside local `whisper-cli` transcripts inside one uniform encrypted file invisible to macOS Spotlight.
3. **Sealed Letters for Your Doctor or Lawyer (`*.vahren-counsel`):** Keep negotiations, equity terms, investigative timelines, or medical histories wholly on your Mac. When you choose to share with a retained attorney or clinician, seal selected notes and attachments into a standalone `.vahren-counsel` letter that opens only with the key you hand them.
4. **Cold Phone Kernel Separation & Bidirectional Optical QR (`v0.6.0` / iOS `1.3.0`):** Turn any spare Airplane-Mode iPhone into an offline **Cold Phone** (live `NWPathMonitor` radio alarm + hard network block) and exchange individual encrypted notes (`VHRNNT01`, zero password prompt) or full backups (`VHRNBK01`) in both directions using rateless fountain-coded `VUR1` animated QR codes and Mac's built-in pure-Rust `rqrr` webcam scanner. On your daily Mac, enable **Assume-Spyware Mode** to keep at most 1 decrypted note body in UI memory and require 1 physical **Approve 1 Note** tap on your iPhone per split note (`HTTP 429` flood blocking).

---

## Who Could Try to Get In, and Why the Walls Hold

| Who Could Try | How They Try | Why the Walls Hold |
| :--- | :--- | :--- |
| **A Breached Cloud Company, Buyout, or Subpoena** | Pull copies from the app maker's servers using a company master key, breach, or legal order (or government cloud encryption bans like the UK Investigatory Powers Act). | **Impossible to breach from our servers, because our servers never hold a copy.** There is only one home, and it lives on your own devices (and optional self-hosted Home Box). Vahren keeps no account database, no cloud copy, and no company spare key. |
| **Cloud AI Logging & Courtroom Discovery** | Remote GPUs retain prompts that can be reviewed or produced in court (confirmed in *U.S. v. Heppner*, Feb 2026). | **Your AI stays indoors.** Optional AI reflection and voice transcription run on your Mac's silicon (`127.0.0.1`), and the app window blocks outbound connections (`connect-src 'none'`). |
| **A Stolen Laptop, Drive Clone, or Border Checkpoint** | Copy raw files off disk, search Spotlight indexes, or pressure you to unlock with Touch ID / Face ID. | **Quantum-resistant local encryption, plus optional zero-dongle two-half splitting.** Everything sits in one padded 256-bit `XChaCha20-Poly1305` + `Argon2id` container off Spotlight. Pair your iPhone Mac Key (`_vahren-pbee._tcp`) or self-hosted `vahren-node` Home Box, and disconnecting leaves mathematically 0 bits on your Mac alone. Press `⌘⇧L` to delete biometric Keychain wrapping on the spot, or open Travel Decoy. |
| **Compromised Endpoint / Bulk Spyware Scraping** | Silent malware reads every note in RAM or scrapes all split shares over LAN while the Mac is unlocked. | **Blast-radius containment, honestly bounded.** Assume-Spyware Mode keeps at most 1 decrypted note body in UI memory, clears it on switch/blur, requires 1 physical tap per split note on your iPhone (rejecting bulk floods with `HTTP 429`), and enables iOS `isSceneCaptured` blur protection. *Honest limit:* no software can defeat a kernel keylogger or macOS 15+ `ScreenCaptureKit` on the single note currently on screen; use an offline iPhone plus `VUR1` optical QR for zero-radio isolation. |
| **Future Quantum Machines & AI Codebreaking** | Copy encrypted cloud files today ("Save Now, Read Later") to crack legacy RSA/P-256 locks decades later. | **Built for the next fifty years.** Your archive stays off remote servers in the first place, builds on NIST's highest post-quantum tier (Category 5: `ML-KEM-1024` and `SLH-DSA`) in memory-safe Rust without legacy RSA, and offers 2-of-2 one-time-pad physical splitting (`I = 0`) that holds against unbounded compute. |

---

## Built & Shipped Today (`v0.11.0` macOS / `1.5.0` iOS) vs. Roadmap

| Capability | Status Today | Implementation & Honest Scope |
| :--- | :--- | :--- |
| **macOS Desktop Sanctuary (`Vahren.app`)** | **Shipped (`v0.11.0`, Apple-Notarized)** | Tauri v2 (`connect-src 'none'`), 1-click Touch ID-first onboarding (`.biometryCurrentSet` random 32B KEK + optional Backup Password / 24-word Backup Key), opt-in Zero-Trust shared **Mac <-> iPhone** iCloud Drive (`iCloud.digital.rall.vahren`) & folder encrypted backup/sync (`vahren-sync::folder` + `vahren-sync::backup_key`: local SQLite WAL + atomic `VACUUM INTO` snapshots + immutable 4 KiB hash-chained per-device frames + encrypted attachments + clickable offline `Vahren-Backup-Key.html` Trust Card + Hybrid Backup Key in 1-click Apple iCloud Keychain E2EE or Zero-Apple-Trust 2-of-2 Split `VHRN-K2-...` mode + iPhone-created vault bootstrap, Travel Decoy & PBEE excluded), Sparkle 2 EdDSA-verified auto critical updates (`vahren-macos-updater`, zero system profiling), 3-level Protection picker (Everyday / Paired Phone / Offline Phone), single universal camera Scan button, Argon2id + 256-bit `XChaCha20-Poly1305` (512B/4KiB bucket padding), bidirectional `VUR1` optical QR player & webcam scanner (`rqrr`), zero-dongle iPhone/Home Box two-half splitting, Travel Decoy, Re-Key & Compact crypto-shredding, Permanent Destroy Vault, Homebrew cask. |
| **Native iOS App (`vahren-ios/`)** | **Shipped (`1.0.0` in App Review, `1.5.0` TestFlight)** | Pure Swift 6.2 + SwiftUI + Apple `CryptoKit`, 1-tap Face ID-first onboarding with `.biometryCurrentSet` Keychain wrapping, opt-in shared **Mac <-> iPhone** iCloud Drive E2EE sync (`iCloud.digital.rall.vahren`) + wire-compatible `VHRNICBK1` Hybrid Backup Key (1-tap Apple iCloud Keychain E2EE restore/sync + Zero-Apple-Trust 2-of-2 Split `VHRN-K2-...`, strictly excluded in Travel Decoy and Offline Phone modes), iCloud Backup exclusion, 3-level Protection picker (Everyday / Paired Phone / Offline Phone with live Airplane Mode alert), one universal Scan sheet (auto-detects Wi-Fi link, single-note QR, or whole-vault QR), `isSceneCaptured` blur curtain, 24 automated Swift tests + live Rust <-> Swift interop verification. |
| **Zero-Cloud Transfer & Bidirectional Optical Air-Gap (`VUR1`)** | **Shipped & Interop-Verified** | Single-use 120s local Wi-Fi QR transfer (`XChaCha20-Poly1305`), offline passphrase-sealed `.vahren-backup` (`VHRNBK01`), 24-word Home Box disaster restore (`VHRNRC01`), and bidirectional wire-compatible Rust/Swift rateless Luby/XOR fountain-coded `VUR1` animated optical QR bridge for both single notes (`VHRNNT01`, zero password prompt) and full backups (zero Wi-Fi/Bluetooth/USB). |
| **1-Second Hardware Biometrics** | **Shipped (macOS & iOS)** | In-process Apple Data Protection Keychain (`kSecUseDataProtectionKeychain` + `.biometryCurrentSet`) wrapping vault roots under a random 32B KEK. Raw passphrase stays off disk; disabled on unsigned builds rather than downgrading. |
| **Indoors AI & Offline Voice** | **Shipped (`127.0.0.1` only)** | Managed `llama-server` / Ollama + `whisper-cli` model manager with fail-closed `.sha256` sidecars; wholly on-device. |
| **Post-Quantum Core (`vahren-core`)** | **Shipped & Benchmarked** | Pure-Rust (`forbid(unsafe_code)`) NIST Category 5 RustCrypto `fips203` (`ML-KEM-1024`) + `x25519-dalek` contributory hybrid KEM, `fips205` (`SLH-DSA`) Merkle logs, 2-of-2 XOR split, RFC 9576 Split-Attester Blinded Token PoC. Zero RSA crates in `Cargo.lock`. |
| **Self-Hosted Home Box (`vahren-node`)** | **Shipped (`v0.5.0` Homebrew + Docker/systemd)** | Blind SQLite HTTP relay (`4 KiB` hash-chained `XChaCha20-Poly1305` frames + causal-frontier merge + `/v1/pbee/{slot_hex}` second-half store + `/v1/backups/{id}` 24-word disaster capsules). Cross-language Rust/Swift sync verified live. |
| **Optional 3-of-5 Shared Recovery & `vahren-cli`** | **Shipped & Tested** | Separate `GF(256)` Shamir 3-of-5 paper codes (`VHRN-1-...`) and offline zero-GUI CLI (`vahren-cli`) for passphrase-free forensic `inspect`, shard verification, and family recovery without exposing your primary vault. |
| **Hosted Relay, Burst AI & Steward Entities** | **Protocol / Legal Draft Only** | `burst_ai.rs` protocol and [governance/STEWARD-OWNERSHIP-COUNSEL-KIT.md](./governance/STEWARD-OWNERSHIP-COUNSEL-KIT.md) are future roadmap items; no hosted servers or steward entities exist yet. |

---

## Verify Locally in 60 Seconds

```bash
# 1. Run post-quantum cryptography tests & benchmarks (FIPS 203/205, X25519, XOR split, Shamir)
cd vahren-core && cargo test --release && cargo run --release

# 2. Run vault engine, CLI, sync, relay, node, C-FFI & macOS Keychain tests + proptests
cd ../vahren-app && cargo test --release --workspace

# 3. Inspect any vault.db without a passphrase (read-only forensic check)
./target/release/vahren-cli inspect /path/to/vault.db --json

# 4. Run Swift 6.2 iOS Companion package tests (macOS / Xcode)
cd ../vahren-ios && swift test
```

---

## Documentation & Research

- **Changelog & Releases:** [CHANGELOG.md](./CHANGELOG.md) · https://github.com/ericrall/vahren/releases
- **Internal Security & Cryptography Review (16 Remediated Findings):** [security/INTERNAL-SECURITY-REVIEW.md](./security/INTERNAL-SECURITY-REVIEW.md)
- **Threat Model, Audit Scope & Reproducible Builds:** [SECURITY.md](./SECURITY.md) · [security/AUDIT-SCOPE.md](./security/AUDIT-SCOPE.md) · [security/REPRODUCIBLE-BUILDS.md](./security/REPRODUCIBLE-BUILDS.md)
- **Endpoint Compromise & Assume-Spyware Research (63 Primary Sources):** [research/assume-spyware-architecture.md](./research/assume-spyware-architecture.md)
- **Plain-English Guide (What "Truly Secure" Means in 2026):** [Interactive Web Guide](https://vahren.rall.digital/guide/) · [docs/WHAT-TRULY-SECURE-MEANS.md](./docs/WHAT-TRULY-SECURE-MEANS.md)
- **Legal Reality Post-*U.S. v. Heppner*:** [02-legal-privilege-and-jurisdictional-shield.md](./02-legal-privilege-and-jurisdictional-shield.md) *(distinguishes local non-possession from statutory privilege)*
- **Desktop, CLI, Home Node & iOS Guides:** [vahren-app/README.md](./vahren-app/README.md) · [vahren-node/README.md](./vahren-app/crates/vahren-node/README.md) · [vahren-ios/README.md](./vahren-ios/README.md)
- **Architecture Blueprint & Cryptography Dossiers:** [docs/ARCHITECTURE-BLUEPRINT.md](./docs/ARCHITECTURE-BLUEPRINT.md) · [research/post-quantum-cryptography.md](./research/post-quantum-cryptography.md) · [research/ai-math-cryptography-and-observer-dependent-data.md](./research/ai-math-cryptography-and-observer-dependent-data.md)

**License:** `Apache-2.0` (source code) · `CC-BY-SA 4.0` (specifications & research). Inspect the code, run `vahren-cli inspect` on a real vault, and open an issue or PR if you find a flaw.
