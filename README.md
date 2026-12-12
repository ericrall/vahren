# Vahren

**Your thoughts, mathematically out of reach.**  
A post-quantum, zero-cloud encrypted vault for macOS — with paper-notebook simplicity, optional 2-of-2 USB physical splitting, hardware-gated Touch ID, Travel Decoy, and 100% on-device AI.

- **Site & Zero-Tracker Demo:** https://vahren.rall.digital *(or open [prototype/vahren-prototype.html](./prototype/vahren-prototype.html) locally)*
- **Plain-English Guide — What "Truly Secure" Means in 2026:** https://vahren.rall.digital/guide/
- **Download for macOS (Apple Silicon, Developer ID signed & Apple-notarized `.dmg`):** [Vahren-v0.2.0-alpha-macos-arm64.dmg](https://github.com/ericrall/vahren/releases/download/v0.2.0-alpha/Vahren-v0.2.0-alpha-macos-arm64.dmg) · [Release Assets & SHA-256 Checksums](https://github.com/ericrall/vahren/releases/tag/v0.2.0-alpha)
- **Open-Source Security Review:** [security/INTERNAL-SECURITY-REVIEW.md](./security/INTERNAL-SECURITY-REVIEW.md) *(Apache-2.0 — inspect every line, test, and fix yourself)*

---

## Real Everyday Use Cases

Most tools force a bad trade-off: cloud convenience (where a breach, buyout, policy shift, or subpoena exposes your life) or fragile DIY encryption nobody actually uses at 11 p.m. Vahren is built for the thoughts and records you cannot put in the cloud:

1. **Unfiltered Thinking & Private On-Device AI (`127.0.0.1`):** Think through major career, relationship, or personal decisions with a local model running strictly on your own Mac (`llama-server` or Ollama). Zero prompts leave your machine, avoiding *U.S. v. Heppner* (2026) cloud-AI exposure.
2. **Health, Therapy & Medical Notes:** Keep session prep, lab PDFs, diagnoses, and offline voice notes (`whisper-cli`) completely off Spotlight, cloud sync folders, and corporate AI servers.
3. **Sensitive Career, Founder & Legal Prep:** Draft negotiations, board memos, IP timelines, or legal prep offline — and export an encrypted standalone `*.vahren-counsel` packet when handing material to a licensed attorney or clinician.
4. **High-Stakes Travel & Border Crossings:** Split ultra-sensitive records across your Mac + a paired USB drive (`S_node = C XOR S_token` — unplugging either half leaves mathematically **0 bits** of information), keep a zero-tell **Travel Decoy** workspace on a second passphrase, and revoke Touch ID wrapping immediately with `⌘⇧L`.

---

## How the Cryptography Works (No Cloud Copy, No Legacy RSA)

- **Zero Cloud Possession by Default:** Your vault is one local encrypted SQLite file (`vault.db`) on your Mac. WebView CSP enforces `connect-src 'none'`; zero analytics, zero telemetry, zero vendor account.
- **Argon2id + `XChaCha20-Poly1305` Storage:** Dual-slot headers (Real + zero-tell Travel Decoy or uniform random chaff), 512B/4KiB bucket-padded records, encrypted PDF/photo/voice attachments, and single-click Re-Key & Compact crypto-shredding.
- **2-of-2 Physical Splitting (Zero-Bit Leak When Separated):** Pair any USB drive or external folder. Sealed records XOR-split their ciphertext across your Mac (`S_node`) and USB (`S_token`). Either drive alone is statistically indistinguishable from random noise (`I(M; S_node) = 0`), even against future quantum computers. *(Honest boundary: protects stolen or separated drives, not live OS malware while both drives are unlocked simultaneously.)*
- **Hardware-Gated Touch ID (`kSecUseDataProtectionKeychain`):** Signed macOS builds wrap vault roots under a random 32-byte KEK protected by `.biometryCurrentSet` in Apple's Data Protection Keychain — your raw passphrase is never stored, and `⌘⇧L` Emergency Lockdown deletes the wrap immediately.
- **Post-Quantum Core (`vahren-core`):** Pure-Rust (`forbid(unsafe_code)`) NIST `FIPS 203` (`ML-KEM-1024`) + `x25519-dalek` contributory triple-hybrid KEM, `FIPS 205` (`SLH-DSA`) root & Merkle inclusion proofs, and zero legacy RSA crates anywhere in `Cargo.lock`.

---

## What's Built Today vs. Optional / Future Modules

| Capability | Status Today (`v0.2.0`) | Implementation & Honest Scope |
| :--- | :--- | :--- |
| **macOS Desktop Vault (`Vahren.app`)** | **Built, Signed & Notarized** | Tauri v2 (`connect-src 'none'`), Argon2id + `XChaCha20-Poly1305`, 2-of-2 USB splitting, Travel Decoy, 24-word Backup Key, Re-Key & Compact crypto-shredding. |
| **Touch ID Quick-Unlock** | **Built (Signed macOS Bundle)** | In-process macOS Data Protection Keychain (`kSecUseDataProtectionKeychain` + `.biometryCurrentSet`) wrapping vault roots with a random 32B KEK; disabled on unsigned builds rather than downgrading. |
| **On-Device AI & Offline Voice** | **Built (`127.0.0.1` only)** | Managed `llama-server` (`18434`/`1234`) / Ollama (`11434`) + `whisper-cli` model manager with fail-closed `.sha256` sidecars; zero outbound network calls. |
| **Post-Quantum Primitives (`vahren-core`)** | **Built & Benchmarked** | RustCrypto `fips203` (`ML-KEM-1024`) + `x25519-dalek` hybrid KEM, `fips205` (`SLH-DSA`) Merkle logs, 2-of-2 XOR split, RFC 9576 Split-Attester Blinded Token PoC. Zero RSA crates. |
| **Volatile Memory & Counsel Handoff** | **Built & Tested** | In-RAM BM25 recall (`memory.rs`, zero disk search index) + standalone encrypted `*.vahren-counsel` packets with authenticated *U.S. v. Heppner* Legal Reality Notice (`vahren-cli counsel-open`). |
| **Optional 3-of-5 Shared Recovery & `vahren-cli`** | **Built & Tested (Settings → Advanced)** | Separate `GF(256)` Shamir 3-of-5 paper codes (`VHRN-1-…`) and offline zero-GUI CLI verifier for a secondary shared recovery folder without exposing your primary private vault. |
| **Self-Hosted Blind Relay & iOS SDK** | **Runnable Local/LAN + Swift 6.2 SDK** | `vahren-relay` & `vahren-node` (blind SQLite HTTP server + `Dockerfile`/`systemd`) + `vahren-ios/` SwiftUI `RelaySyncClient`. No hosted vendor servers deployed; use behind TLS/WireGuard for remote LAN sync. |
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
- **Plain-English Guide — What "Truly Secure" Means in 2026:** [Interactive Web Guide](https://vahren.rall.digital/guide/) · [docs/WHAT-TRULY-SECURE-MEANS.md](./docs/WHAT-TRULY-SECURE-MEANS.md)
- **Legal Reality Post-*U.S. v. Heppner*:** [02-legal-privilege-and-jurisdictional-shield.md](./02-legal-privilege-and-jurisdictional-shield.md) *(distinguishes local non-possession from statutory privilege)*
- **Desktop, CLI, Home Node & iOS Guides:** [vahren-app/README.md](./vahren-app/README.md) · [vahren-node/README.md](./vahren-app/crates/vahren-node/README.md) · [vahren-ios/README.md](./vahren-ios/README.md)
- **Architecture Blueprint & Research Dossiers:** [docs/ARCHITECTURE-BLUEPRINT.md](./docs/ARCHITECTURE-BLUEPRINT.md) · [research/post-quantum-cryptography.md](./research/post-quantum-cryptography.md) · [research/ai-math-cryptography-and-observer-dependent-data.md](./research/ai-math-cryptography-and-observer-dependent-data.md)

**License:** `Apache-2.0` (source code) · `CC-BY-SA 4.0` (specifications & research). Inspect the code, run `vahren-cli inspect` on a real vault, and open an issue or PR if you find a flaw.
