# Security & Cryptographic Disclosure Policy

**Vahren** aims for radical honesty about what the code enforces today and where residual risks remain.

## Scope & Current Audit Status

1. **Desktop Vault, CLI, Sync, FFI & macOS Keychain Bridge (`vahren-app/`):**
   - `vahren-vault`, `vahren-cli`, `vahren-sync`, and `vahren-desktop` enforce `#![forbid(unsafe_code)]`; macOS Data Protection Keychain calls are isolated in a small `#![deny(unsafe_code)]` FFI crate (`vahren-macos-keychain`).
   - **Pre-audit alpha:** None of the crates have completed an independent external security audit yet. Do not store life-critical secrets in alpha builds prior to Audit #1.
   - See [security/AUDIT-SCOPE.md](./security/AUDIT-SCOPE.md) for the exact threat model, cryptographic invariants, and known pre-audit limitations (including APFS/SSD copy-on-write deletion limits and software USB PBEE mounted-path limits).
2. **Reference Cryptographic Crate (`vahren-core/`):**
   - Experimental PoC using RustCrypto `fips203` (`ML-KEM-1024`), `fips205` (`SLH-DSA-SHAKE-256f`), `x25519-dalek`, `chacha20poly1305`, `blake3`, `GF(256)` Shamir secret sharing, a 2-of-2 XOR presence split reference, and an RFC 9576 Split-Attester Blinded Token PoC (no legacy RSA dependencies).
3. **Interactive Browser Prototype (`prototype/vahren-prototype.html`):**
   - In-memory UX state-machine demonstrator with simulated cryptography. Zero network transmission, zero persistence, zero telemetry.
4. **Architecture & Legal Dossiers (`docs/`, `01`–`06`, `research/`):**
   - Adversarial critiques of privilege assumptions, cryptographic combiners, recovery edge cases, and claim-to-code gaps are actively welcomed.

## Reporting a Vulnerability or Claim-to-Code Discrepancy

- **Security / Cryptographic Bugs:** Open a GitHub Private Security Advisory on the repository.
- **Architectural / Threat-Model / Claim-to-Code Critiques:** Open a public GitHub Issue or PR citing the exact file and line.
- **Transparency:** Valid findings and fixes are published openly after coordinated remediation.
