# Vahren

**A local-first private journal for macOS where your personal diary dies with you — and your family folder doesn't.**

- **Live Demo & Site (zero trackers):** https://vahren.rall.digital *(or open [prototype/vahren-prototype.html](./prototype/vahren-prototype.html) locally)*
- **Download macOS Preview (Apple Silicon, signed & Apple-notarized `.dmg`):** [Vahren-v0.2.0-alpha-macos-arm64.dmg](https://github.com/ericrall/vahren/releases/download/v0.2.0-alpha/Vahren-v0.2.0-alpha-macos-arm64.dmg) · [Release Notes & SHA-256 Checksums](https://github.com/ericrall/vahren/releases/tag/v0.2.0-alpha)

> **Pre-Audit Alpha Caution:** Vahren `v0.2.0-alpha` has **not** yet undergone an independent third-party security audit (see [security/AUDIT-SCOPE.md](./security/AUDIT-SCOPE.md)). Keep regular backups and **do not store life-critical secrets** in alpha builds until Audit #1 is completed and published.

---

## What It Does Today

Vahren separates one encrypted local SQLite vault (`vault.db`) into two cryptographically isolated spaces under independent 256-bit roots:

1. **My Journal (`InnerHearthRoot` — dies with you):** Warm Paper / Dark Mode local notebook, offline voice notes (optional offline `whisper-cli` transcription), optional 1-click on-device AI (`127.0.0.1` only), and optional 2-of-2 USB folder splitting. `InnerHearthRoot` is **never** passed to Shamir splitting.
2. **Family Folder (`EstateRoot` — passes on):** Wills, deeds, insurance PDFs, contacts, and farewell letters. Print 5 **Family Envelopes** with human-typable Crockford Base32 paper codes (`VHRN-1-…`) and optional `.vahren-shard` files. Any 1 or 2 envelopes reveal 0 bits; any 3 reconstruct `EstateRoot` and generate a printable **`Open-Family-Folder.html`** binder — while `My Journal` remains unreadable.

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
| **E2EE Blind-Relay Sync & iOS Companion** | **Protocol + SwiftUI Package** | `vahren-sync` (4 KiB hash-chained frames + causal-frontier merge) and `vahren-ffi` + `vahren-ios/` Swift 6.2 package compile & pass tests; no cloud relay is deployed yet. |
| **Swiss *Stiftung*, Wyoming PPT, Swiss HSM, Hardware Cube** | **Planned Blueprint Only** | Unincorporated architectural targets documented in [docs/ARCHITECTURE-BLUEPRINT.md](./docs/ARCHITECTURE-BLUEPRINT.md); not live today. |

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

- **Audit Scope, Threat Model & Known Limits:** [security/AUDIT-SCOPE.md](./security/AUDIT-SCOPE.md) · [SECURITY.md](./SECURITY.md) · [security/REPRODUCIBLE-BUILDS.md](./security/REPRODUCIBLE-BUILDS.md)
- **Legal Reality Post-*U.S. v. Heppner*:** [02-legal-privilege-and-jurisdictional-shield.md](./02-legal-privilege-and-jurisdictional-shield.md) *(distinguishes local non-possession from statutory privilege)*
- **Desktop, CLI & iOS Guides:** [vahren-app/README.md](./vahren-app/README.md) · [vahren-ios/README.md](./vahren-ios/README.md)
- **Weekend Family Validation Protocol:** [product/FIVE-FAMILY-REHEARSAL-PROTOCOL.md](./product/FIVE-FAMILY-REHEARSAL-PROTOCOL.md)
- **Grant Proposal for Audit #1 (NLnet NGI0):** [launch/NLNET-NGI0-PROPOSAL.md](./launch/NLNET-NGI0-PROPOSAL.md)
- **Long-Term 5-Layer Blueprint & Research Dossiers:** [docs/ARCHITECTURE-BLUEPRINT.md](./docs/ARCHITECTURE-BLUEPRINT.md) · [research/post-quantum-cryptography.md](./research/post-quantum-cryptography.md) · [research/ai-math-cryptography-and-observer-dependent-data.md](./research/ai-math-cryptography-and-observer-dependent-data.md)

**License:** `Apache-2.0` (source code) · `CC-BY-SA 4.0` (specifications & research). Open an issue or PR — adversarial review is welcome.
