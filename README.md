# Vahren

**Your digital home, with real walls.**  
Keep your writing, records, voice notes, and a private on-device AI inside one native macOS sanctuary that opens in a second to your Touch ID. Quantum-resistant 256-bit Rust encryption protects your Mac with zero dongles required, plus optional zero-dongle two-half splitting across your own `vahren-node` Home Box or `vahren-ios` iPhone companion so a stolen laptop holds mathematically 0 bits.

- **Site & Interactive Preview:** https://vahren.rall.digital *(or open [prototype/vahren-prototype.html](./prototype/vahren-prototype.html) locally)*
- **Plain-English Privacy Guide (with live 2-of-2 key simulator):** https://vahren.rall.digital/guide/
- **Download for macOS (Apple Silicon, Apple-notarized `.dmg`):** [Vahren-v0.2.0-alpha-macos-arm64.dmg](https://github.com/ericrall/vahren/releases/download/v0.2.0-alpha/Vahren-v0.2.0-alpha-macos-arm64.dmg) · [Release Notes & SHA-256 Checksums](https://github.com/ericrall/vahren/releases/tag/v0.2.0-alpha)
- **Open-Source Internal Review (16 Remediated Findings):** [security/INTERNAL-SECURITY-REVIEW.md](./security/INTERNAL-SECURITY-REVIEW.md) *(Apache-2.0: inspect every line and test yourself)*

---

## What Opens Up When the Walls Are Real

When the door truly closes behind you, the internal censor steps off duty. Keep the full, unedited weight of a real life in clear order:

1. **Candid Writing & Private On-Device AI (`127.0.0.1`):** Keep unfinished drafts, career pivots, creative work, and candid reflections inside one private Mac workspace. Awaken 1-click on-device AI (`llama-server` / Ollama) and volatile in-RAM memory that connects threads across years of your own writing while staying wholly indoors.
2. **Health, Therapy & Voice Memos:** Speak aloud after therapy, track symptoms and doctor questions, and keep lab PDFs alongside local `whisper-cli` transcripts inside one uniform encrypted file invisible to macOS Spotlight.
3. **Sealed Letters for Your Doctor or Lawyer (`*.vahren-counsel`):** Keep negotiations, equity terms, investigative timelines, or medical histories wholly on your Mac. When you choose to share with a retained attorney or clinician, seal selected notes and attachments into a standalone `.vahren-counsel` letter that opens only with the key you hand them.
4. **Quiet Composure, Wherever You Go:** Your Mac alone already uses quantum-resistant 256-bit encryption with zero accessories. For an extra mathematical wall with nothing in your pocket, keep the second half of chosen records on your own `vahren-node` Home Box over private LAN/Tailscale (or via our open `vahren-ios` iPhone proximity SDK, or an optional USB drive). Disconnected, your laptop half holds mathematically 0 bits and is impossible to decode alone. Keep an ordinary **Travel Decoy** notebook for trips, and press `⌘⇧L` to close the door immediately while clearing active memory and Touch ID wrapping.

---

## Who Could Try to Get In, and Why the Walls Hold

| Who Could Try | How They Try | Why the Walls Hold |
| :--- | :--- | :--- |
| **A Breached Cloud Company, Buyout, or Subpoena** | Pull copies from the app maker's servers using a company master key, breach, or legal order. | **Impossible to breach from our servers, because our servers never hold a copy.** There is only one home, and it lives on your Mac. Vahren keeps no account database, no cloud copy, and no company spare key. |
| **Cloud AI Logging & Courtroom Discovery** | Remote GPUs retain prompts that can be reviewed or produced in court (confirmed in *U.S. v. Heppner*, Feb 2026). | **Your AI stays indoors.** Optional AI reflection and voice transcription run on your Mac's silicon (`127.0.0.1`), and the app window blocks outbound connections (`connect-src 'none'`). |
| **A Stolen Laptop, Drive Clone, or Border Checkpoint** | Copy raw files off disk, search Spotlight indexes, or pressure you to unlock with Touch ID. | **Quantum-resistant Mac encryption, plus optional zero-dongle two-half splitting.** With zero accessories, everything sits in one padded 256-bit `XChaCha20-Poly1305` + `Argon2id` file off Spotlight (already quantum-resistant at rest). Pair your own `vahren-node` Home Box over Tailscale (or iPhone SDK / optional USB), and disconnecting leaves mathematically 0 bits on your Mac alone. Press `⌘⇧L` to delete Touch ID wrapping on the spot, or open Travel Decoy. |
| **Future Quantum Machines & AI Codebreaking** | Copy encrypted cloud files today ("Save Now, Read Later") to crack legacy RSA/P-256 locks decades later. | **Built for the next fifty years.** Your archive stays off remote servers in the first place, builds on NIST's highest post-quantum tier (Category 5: `ML-KEM-1024` and `SLH-DSA`) in memory-safe Rust without legacy RSA, and offers 2-of-2 one-time-pad physical splitting that holds even against unbounded future compute. |

*(Honest boundary: Vahren protects locked archives and keeps your private life off corporate servers; it still relies on keeping your Mac itself free of live spyware, printing your 24-word Backup Key, and remembering that legal privilege only attaches when communicating directly with a retained licensed attorney or clinician.)*

### What It Would Actually Take to Break In
If someone wants to read one private note inside your Vahren, here is the exact chain they have to pull off:

1. **Reach your actual Mac (no server to hack):** Hacking Vahren, buying the company, or sending us a subpoena yields zero files and zero keys.
2. **Defeat Argon2id + 256-bit `XChaCha20-Poly1305` (or Touch ID hardware):** Even with a raw copy of `vault.db`, every note, voice memo, and PDF sits in uniform padded blocks invisible to Spotlight. Touch ID uses Apple's `.biometryCurrentSet` hardware-gated key (wiped immediately on `⌘⇧L`), and guessing a 4-word passphrase through memory-hard Argon2id (`64 MiB` per try) defeats brute-force rigs.
3. **Reach your Home Box or iPhone too (when zero-dongle two-half split is enabled):** For split entries, stealing your Mac alone gets them nowhere, with no USB stick to carry or lose. Keep the second half on your own `vahren-node` Home Box over private LAN/Tailscale (or via our open `vahren-ios` proximity SDK, or an optional USB folder). Disconnected, the laptop half is a one-time pad: mathematically impossible to decode even with infinite compute.
4. **Spot the real vault vs. a Travel Decoy:** Dual-slot headers look uniform on disk, so a Travel Decoy passphrase opens an ordinary notebook at a checkpoint.
5. **The one real shortcut (and how you close it):** Live spyware already running inside macOS while your vault sits unlocked, or someone looking over your shoulder. Keep macOS updated, leave auto-lock on, and keep your printed 24-word Backup Key in a safe place.

---

## Built for the Next Fifty Years (What's Shipped Today vs. Roadmap)

| Capability | Status Today (`v0.2.0`) | Implementation & Honest Scope |
| :--- | :--- | :--- |
| **macOS Desktop Sanctuary (`Vahren.app`)** | **Built, Signed & Notarized** | Tauri v2 (`connect-src 'none'`), Argon2id + 256-bit `XChaCha20-Poly1305` (512B/4KiB bucket padding), zero-dongle Home Box two-half splitting (plus optional USB), Travel Decoy, 24-word Backup Key, Re-Key & Compact crypto-shredding. |
| **1-Second Hardware Touch ID** | **Built (Signed macOS Bundle)** | In-process Apple Data Protection Keychain (`kSecUseDataProtectionKeychain` + `.biometryCurrentSet`) wrapping vault roots under a random 32B KEK. Raw passphrase stays off disk; disabled on unsigned builds rather than downgrading. |
| **Indoors AI & Offline Voice** | **Built (`127.0.0.1` only)** | Managed `llama-server` (`18434`/`1234`) / Ollama (`11434`) + `whisper-cli` model manager with fail-closed `.sha256` sidecars; wholly on-device. |
| **Post-Quantum Core (`vahren-core`)** | **Built & Benchmarked** | Pure-Rust (`forbid(unsafe_code)`) NIST Category 5 RustCrypto `fips203` (`ML-KEM-1024`) + `x25519-dalek` contributory hybrid KEM, `fips205` (`SLH-DSA`) Merkle logs, 2-of-2 XOR split, RFC 9576 Split-Attester Blinded Token PoC. Zero RSA crates in `Cargo.lock`. |
| **In-RAM Memory & Sealed Letters** | **Built & Tested** | Volatile in-RAM BM25 recall (`memory.rs`, zero disk search index) + standalone encrypted `*.vahren-counsel` letters with authenticated *U.S. v. Heppner* Legal Reality Notice (`vahren-cli counsel-open`). |
| **Optional 3-of-5 Shared Recovery & `vahren-cli`** | **Built & Tested (Settings → Advanced)** | Separate `GF(256)` Shamir 3-of-5 paper codes (`VHRN-1-...`) and offline zero-GUI CLI verifier for a secondary shared recovery folder without exposing your primary sanctuary. |
| **Self-Hosted Home Box & iOS Companion SDK** | **Runnable Local/LAN + Swift 6.2 SDK** | `vahren-relay` & `vahren-node` (blind SQLite HTTP server + `/v1/pbee/{slot_hex}` zero-dongle second-half store + `Dockerfile`/`systemd`) + `vahren-ios/` SwiftUI `RelaySyncClient` & biometric/range-gated `ProximityPresenceKey`. Place behind Tailscale/WireGuard/TLS for remote access. |
| **Confidential Burst AI & Steward Governance** | **Protocol + Legal Draft Kit** | `burst_ai.rs` (`SLH-DSA` Merkle attestation + hybrid envelope, no hosted GPU yet) and [governance/STEWARD-OWNERSHIP-COUNSEL-KIT.md](./governance/STEWARD-OWNERSHIP-COUNSEL-KIT.md) (draft for counsel; entities not yet incorporated). |

---

## Verify Locally in 60 Seconds

```bash
# 1. Run post-quantum cryptography tests & benchmarks (FIPS 203/205, X25519, XOR split, Shamir)
cd vahren-core && cargo test --release && cargo run --release

# 2. Run vault engine, CLI, sync, relay, C-FFI & macOS Keychain tests + proptests
cd ../vahren-app && cargo test --release --workspace

# 3. Inspect any vault.db without a passphrase (read-only forensic check)
./target/release/vahren-cli inspect /path/to/vault.db --json

# 4. Run Swift 6.2 iOS Companion package tests (macOS / Xcode)
cd ../vahren-ios && swift test
```

---

## Documentation & Deep Dives

- **Internal Security & Cryptography Review (16 Remediated Findings):** [security/INTERNAL-SECURITY-REVIEW.md](./security/INTERNAL-SECURITY-REVIEW.md)
- **Threat Model, Audit Scope & Reproducible Builds:** [SECURITY.md](./SECURITY.md) · [security/AUDIT-SCOPE.md](./security/AUDIT-SCOPE.md) · [security/REPRODUCIBLE-BUILDS.md](./security/REPRODUCIBLE-BUILDS.md)
- **Plain-English Guide (What "Truly Secure" Means in 2026):** [Interactive Web Guide](https://vahren.rall.digital/guide/) · [docs/WHAT-TRULY-SECURE-MEANS.md](./docs/WHAT-TRULY-SECURE-MEANS.md)
- **Legal Reality Post-*U.S. v. Heppner*:** [02-legal-privilege-and-jurisdictional-shield.md](./02-legal-privilege-and-jurisdictional-shield.md) *(distinguishes local non-possession from statutory privilege)*
- **Desktop, CLI, Home Node & iOS Guides:** [vahren-app/README.md](./vahren-app/README.md) · [vahren-node/README.md](./vahren-app/crates/vahren-node/README.md) · [vahren-ios/README.md](./vahren-ios/README.md)
- **Architecture Blueprint & Research Dossiers:** [docs/ARCHITECTURE-BLUEPRINT.md](./docs/ARCHITECTURE-BLUEPRINT.md) · [research/post-quantum-cryptography.md](./research/post-quantum-cryptography.md) · [research/ai-math-cryptography-and-observer-dependent-data.md](./research/ai-math-cryptography-and-observer-dependent-data.md)

**License:** `Apache-2.0` (source code) · `CC-BY-SA 4.0` (specifications & research). Inspect the code, run `vahren-cli inspect` on a real vault, and open an issue or PR if you find a flaw.
