# Contributing & Peer Review Guide

Vahren is designed to be stress-tested publicly by cryptographers, systems engineers, civil-liberties jurists, industrial designers, and everyday humans.

## Highest-Value Contributions Right Now

1. **Adversarial Architecture Review:** Try to break any guarantee across Layers 1–6 ([06-adversarial-threat-model-and-verification.md](./docs/blueprint/06-adversarial-threat-model-and-verification.md)). If you find a loophole in the Dual-Jurisdiction *Stiftung* + PPT firewall, *Kovel* chamber boundary, PBEE presence assumptions, or Heirloom liveness timing, open a Discussion or PR.
2. **Cryptographic & Formal Verification (`vahren-core/`):**
   - Constant-time auditing & fuzzing harnesses.
   - Real `HQC-256` / `FrodoKEM-1344` backend implementations behind `PostQuantumKem`.
   - Lean 4 formalization targets for PBEE presence splitting and the `X-Wing` triple combiner.
   - WebAssembly (`wasm-bindgen`) bindings bridging `vahren-core` into `prototype/vahren-prototype.html`.
3. **Local Verification Before Opening a PR:**
   ```bash
   cd vahren-core
   cargo test --release
   cargo clippy --all-targets -- -D warnings
   ```

## Licensing of Contributions
By submitting a pull request, you agree that code contributions are licensed under **Apache-2.0** and documentation/research contributions are licensed under **CC BY-SA 4.0** (see [LICENSE](./LICENSE)).
