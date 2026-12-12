# Vahren

**A local-first private journal for macOS — strictly yours for personal thoughts, with a separate Family Folder ready for loved ones when needed.**

- **Live Demo & Site (zero trackers):** https://vahren.rall.digital *(or open [prototype/vahren-prototype.html](./prototype/vahren-prototype.html) locally)*
- **Download macOS Preview (Apple Silicon, signed & Apple-notarized `.dmg`):** [Vahren-v0.2.0-alpha-macos-arm64.dmg](https://github.com/ericrall/vahren/releases/download/v0.2.0-alpha/Vahren-v0.2.0-alpha-macos-arm64.dmg) · [Release Notes & SHA-256 Checksums](https://github.com/ericrall/vahren/releases/tag/v0.2.0-alpha)

> **Pre-Audit Alpha Caution:** Vahren `v0.2.0-alpha` has **not** yet undergone an independent third-party security audit (see [security/AUDIT-SCOPE.md](./security/AUDIT-SCOPE.md)). Keep regular backups and **do not store life-critical secrets** in alpha builds until Audit #1 is completed and published.

---

## What It Does Today

Vahren separates one encrypted local SQLite vault (`vault.db`) into two cryptographically isolated spaces under independent 256-bit roots:

1. **My Journal (`InnerHearthRoot` — strictly yours):** Warm Paper / Dark Mode local notebook, offline voice notes (optional offline `whisper-cli` transcription), optional 1-click on-device AI (`127.0.0.1` only), and optional 2-of-2 USB folder splitting. `InnerHearthRoot` is **never** passed to Shamir splitting.
2. **Family Folder (`EstateRoot` — ready when needed):** Home deeds, household accounts, insurance PDFs, emergency contacts, and personal family notes. Print 5 **Family Envelopes** with human-typable Crockford Base32 paper codes (`VHRN-1-…`) and optional `.vahren-shard` files. Any 1 or 2 envelopes reveal 0 bits; any 3 reconstruct `EstateRoot` and generate a printable **`Open-Family-Folder.html`** binder — while `My Journal` remains unreadable.

Both `Vahren.app` and the standalone zero-GUI `vahren-cli` (`macos-arm64`, `linux-x86_64`, `linux-aarch64`) can run the 3-of-5 recovery offline without an internet connection or vendor servers.

---

## What's Built Today vs. Planned Blueprint

| Capability | Status Today (`v0.2.0-alpha`) | Notes & Honest Limits |
| :--- | :--- | :--- |
| **macOS Desktop App (`Vahren.app`)** | **Built, Signed & Notarized** | Tauri v2 (`connect-src 'none'`), Argon2id + `XChaCha20-Poly1305` (512B/4KiB bucket padding), Travel Decoy slot, 24-word Backup Key, Re-Key & Compact crypto-shredding. |
| **Touch ID Quick-Unlock** | **Built (Signed macOS Bundle)** | In-process macOS Data Protection Keychain (`kSecUseDataProtectionKeychain` + `.biometryCurrentSet`) storing a random 32B KEK wrapping vault roots — raw passphrase never stored; disabled on unsigned builds rather than downgrading. |
| **3-of-5 Paper Family Envelopes & `vahren-cli`** | **Built & Tested** | `GF(256)` Shamir + Crockford Base32 paper codes + printable `Open-Family-Folder.html` binder + zero-GUI offline CLI verifier. |
| **On-Device AI & Voice Notes** | **Built (`127.0.0.1` only)** | Managed `llama-server` + `whisper-cli` model manager with SHA-256 sidecar checks; zero cloud calls. |
| **Post-Quantum Reference Primitives (`vahren-core`)** | **Built (Reference PoC)** | RustCrypto `fips203` (`ML-KEM-1024`) + `x25519-dalek` hybrid KEM, `fips205` (`SLH-DSA`) root/Merkle logs, 2-of-2 XOR split reference, RFC 9576 Split-Attester Blinded Token PoC. No legacy RSA crates. |
| **Private Longitudinal Memory & Counsel Handoff** | **Built & Tested (In-RAM / Offline)** | Volatile in-RAM BM25 life-thread indexing (`memory.rs`, zero disk index) + standalone `*.vahren-counsel` encrypted Attorney/Clinician packets with embedded *U.S. v. Heppner* Legal Reality Notice (`vahren-cli counsel-open`). |
| **Blind E2EE Relay, Home Sanctuary Box & iOS Companion** | **Runnable Local/LAN + SwiftUI SDK** | `vahren-relay` & `vahren-node` (SQLite blind HTTP server + `Dockerfile`/`systemd` + `EstateRoot` encrypted backups + `SLH-DSA` 30-day Check-In gate) + `Vahren.app` opt-in sync client + `vahren-ios/` Swift 6.2 `RelaySyncClient`. No hosted cloud relays are deployed yet. |
| **Opt-In Confidential Burst AI & Steward Governance** | **Protocol + Counsel Draft Kit** | `burst_ai.rs` (`SLH-DSA` Merkle attestation + `X-Wing` envelope, no hosted GPU yet) and [governance/STEWARD-OWNERSHIP-COUNSEL-KIT.md](./governance/STEWARD-OWNERSHIP-COUNSEL-KIT.md) (draft for legal counsel; entities not yet incorporated). |

---

## Verify Locally in 60 Seconds

```bash
# 1. Run reference cryptography tests & benchmarks (FIPS 203/205, X25519, Shamir, split tokens)
cd vahren-core && cargo test --release && cargo run --release

# 2. Run vault engine, CLI, sync, C-FFI & macOS Keychain workspace tests + proptest suites
cd ../vahren-app && cargo test --release --workspace

# 3. Inspect any vault.db without a passphrase (read-only forensic check)
./target/release/vahren-cli inspect /path/to/vault.db --json

# 4. Run Swift 6.2 iOS Companion package tests (macOS / Xcode)
cd ../vahren-ios && swift test
```

---

## Documentation & Deep Dives

- **Plain-English Guide — What "Truly Secure" Means in 2026:** [Interactive Web Guide](https://vahren.rall.digital/guide/) · [docs/WHAT-TRULY-SECURE-MEANS.md](./docs/WHAT-TRULY-SECURE-MEANS.md)
- **Audit Scope, Threat Model & Known Limits:** [security/AUDIT-SCOPE.md](./security/AUDIT-SCOPE.md) · [SECURITY.md](./SECURITY.md) · [security/REPRODUCIBLE-BUILDS.md](./security/REPRODUCIBLE-BUILDS.md)
- **Legal Reality Post-*U.S. v. Heppner*:** [02-legal-privilege-and-jurisdictional-shield.md](./02-legal-privilege-and-jurisdictional-shield.md) *(distinguishes local non-possession from statutory privilege)*
- **Desktop, CLI, Home Node & iOS Guides:** [vahren-app/README.md](./vahren-app/README.md) · [vahren-node/README.md](./vahren-app/crates/vahren-node/README.md) · [vahren-ios/README.md](./vahren-ios/README.md)
- **Steward-Ownership Counsel Draft Kit (Pre-Incorporation):** [governance/STEWARD-OWNERSHIP-COUNSEL-KIT.md](./governance/STEWARD-OWNERSHIP-COUNSEL-KIT.md)
- **Weekend Family Validation Protocol:** [product/FIVE-FAMILY-REHEARSAL-PROTOCOL.md](./product/FIVE-FAMILY-REHEARSAL-PROTOCOL.md)
- **Grant Proposal for Audit #1 (NLnet NGI0):** [launch/NLNET-NGI0-PROPOSAL.md](./launch/NLNET-NGI0-PROPOSAL.md)
- **Long-Term 5-Layer Blueprint & Research Dossiers:** [docs/ARCHITECTURE-BLUEPRINT.md](./docs/ARCHITECTURE-BLUEPRINT.md) · [research/post-quantum-cryptography.md](./research/post-quantum-cryptography.md) · [research/ai-math-cryptography-and-observer-dependent-data.md](./research/ai-math-cryptography-and-observer-dependent-data.md)

**License:** `Apache-2.0` (source code) · `CC-BY-SA 4.0` (specifications & research). Open an issue or PR — adversarial review is welcome.
