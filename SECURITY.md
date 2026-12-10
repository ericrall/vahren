# Security & Cryptographic Disclosure Policy

**Vahren** is built on Axiom 1 (*Zero Blind Trust*) and radical honesty about residual risks.

## Scope

1. **Reference Cryptographic Crate (`vahren-core/`):**
   - Experimental, zero-`unsafe`, **zero-RSA** PoC implementing Tier-0 PBEE, IND-CCA `X-Wing` Triple-Hybrid (`X25519 + FIPS 203 ML-KEM-1024 + Physical PSK`), `FIPS 205 SLH-DSA-SHAKE-256f` Merkle Tree Certificates, 3-of-5 `GF(256)` Heirloom Shamir / `INCINERATE` isolation, and **Post-Quantum RFC 9576 Split KVAC** (`ML-KEM-1024` + `SLH-DSA` Epoch Merkle + `BLAKE3` KVAC).
   - **Not yet externally audited for production use.** Do not use this PoC to protect life-critical secrets prior to independent cryptographic and side-channel audits.
2. **Interactive UX Prototype (`prototype/vahren-prototype.html`):**
   - Throwaway in-memory UX & state-machine demonstrator with simulated cryptography. Zero network transmission, zero persistence, zero telemetry.
3. **Architecture & Threat Model (`01`–`06`, `research/`):**
   - We actively welcome adversarial critiques of legal structure, privilege assumptions, cryptographic combiners, hardware tamper assumptions, and recovery edge cases.

## Reporting a Vulnerability or Architectural Flaw

- **Cryptographic / Implementation Bugs:** Open a GitHub Private Security Advisory on the repository (or submit a signed issue once our `SLH-DSA` security contact key is published).
- **Architectural / Threat-Model Critiques:** Open a public GitHub Discussion or PR referencing the exact section in `06-adversarial-threat-model-and-verification.md`.
- **No NDA Suppression:** All valid findings and fixes are published transparently after coordinated remediation.
