# Vahren — The Digital Sanctuary Founding Blueprint

**Version:** `v0.2.0-alpha` (Public Blueprint, Playable Zero-Tracker Prototype, Zero-RSA Rust PoC, Native Desktop Sanctuary & Standalone `vahren-cli`)  
**Date:** December 11, 2026  
**Mission:** To construct the purest structurally verifiable organization, cryptographic system, and human-centered experience capable of earning an individual's *implicit, unhesitating trust* — a true digital asylum where a person may store their entire life, thoughts, memories, intimate circle, and private AI reflections with safety rivaling or surpassing attorney-client and doctor-patient sanctuary, delivered with plug-and-play simplicity and sustained by trust-preserving economics.

### Quickstart — Play the UX & Verify the Cryptography Yourself
- **Live Site & Playable Zero-Tracker Prototype:** **[https://vahren.rall.digital](https://vahren.rall.digital)** *(or open [prototype/vahren-prototype.html](./prototype/vahren-prototype.html) / [site/index.html](./site/index.html) locally)* — test the 60s Ritual of Keys, PBEE Walk-Away Zeroization (`I = 0`), Constitutional Lockdown + Travel Decoy, *Kovel* Chambers, Heirloom `INCINERATE`/`BEQUEATH`, and Zero-RSA Post-Quantum Split KVAC billing.
- **Executable Zero-RSA Rust Cryptographic PoC (`vahren-core/`):**
  ```bash
  cd vahren-core && cargo test --release && cargo run --release
  ```
  Verifies zero-`unsafe`, **zero-RSA** NIST `FIPS 203 ML-KEM-1024` IND-CCA `X-Wing` Triple-Hybrid (`0.24 ms`), `FIPS 205 SLH-DSA-SHAKE-256f` Merkle Tree Certificates, Tier-0 PBEE XOR/Zeroize, 3-of-5 `GF(256)` Heirloom `INCINERATE` isolation (`0.04 ms`), and **Post-Quantum RFC 9576 Split KVAC** (`ML-KEM-1024` + `SLH-DSA` Epoch Merkle + `BLAKE3` KVAC + `SHA3-256` nullifier).
- **Runnable `v0.2.0-alpha` Native Desktop Sanctuary & Standalone CLI ([vahren-app/](./vahren-app/README.md)):**
  - Zero-Node, zero-RSA macOS/Linux Tauri v2 desktop app (`Vahren.app`) with Argon2id + 3-slot uniform headers (Real, Travel Decoy, 24-word printable Recovery Sheet), forensically hardened SQLite + `VACUUM INTO` backups, native macOS Touch ID hardware-purged on `⌘⇧L` Constitutional Lockdown, streaming `127.0.0.1` 3-lens local AI + Weekly Thread, Markdown preview, `#tags`, `⌘K` search, in-RAM encrypted voice memos, USB PBEE splitting, and personalized 3-of-5 guardian packets.
  - Standalone zero-GUI, zero-network verifier ([vahren-cli](./vahren-app/crates/vahren-cli/src/main.rs)) for passphrase-free forensic inspection (`inspect`), shard verification (`verify-shard`), 3-of-5 heir recovery (`heirloom-recover`), and read-only 24-word emergency recovery (`emergency-recover`).
  - Zero-knowledge encrypted delta sync & `FIPS 205 SLH-DSA` Swiss HSM Shard 5 liveness-gate protocol crate ([vahren-sync](./vahren-app/crates/vahren-sync/src/lib.rs)) with 4 KiB hash-chained frames, Decoy sync ban, and fork-preserving journal merge.
  - Apple Developer ID–signed, Apple-notarized, offline-stapled macOS `.dmg` installer (`RALL DIGITAL LLC`, `DMB6NPW4DS`, [build-dmg.sh](./vahren-app/scripts/build-dmg.sh)), 1-click on-device AI & offline Whisper model manager ([local_models.rs](./vahren-app/crates/vahren-vault/src/local_models.rs)), zero-RSA C-ABI mobile bridge ([vahren-ffi](./vahren-app/crates/vahren-ffi/src/lib.rs)), and Swift 6.2 SwiftUI iOS Companion package ([vahren-ios/](./vahren-ios/README.md)).
- **Security Audit Readiness & Reproducible Builds:** [security/AUDIT-SCOPE.md](./security/AUDIT-SCOPE.md) · [security/REPRODUCIBLE-BUILDS.md](./security/REPRODUCIBLE-BUILDS.md) · [.github/workflows/release.yml](./.github/workflows/release.yml).
- **Founding Essay, Consumer Playbook, Product Strategy, NLnet Grant & Design-Partner Kit:** [launch/MANIFESTO.md](./launch/MANIFESTO.md) · [product/CONSUMER-EVERYDAY-USER-PLAYBOOK.md](./product/CONSUMER-EVERYDAY-USER-PLAYBOOK.md) · [product/PRODUCT-VISION-AND-STRATEGY.md](./product/PRODUCT-VISION-AND-STRATEGY.md) · [launch/NLNET-NGI0-PROPOSAL.md](./launch/NLNET-NGI0-PROPOSAL.md) · [launch/DESIGN-PARTNER-OUTREACH.md](./launch/DESIGN-PARTNER-OUTREACH.md).

### Why We Start Small: The `v0.1` Wedge (`Inner Hearth + Heirloom Vault`)
The 6-layer specification below describes a 10-year sovereign cathedral, **not** an "everything app" built at once. To avoid scope collapse and deliver immediate single-player value to User #1 with zero network effects, **`v0.1` ships strictly one wedge**:
1. **Post-*Heppner* Private AI Journal & Cognitive Mirror (Chamber 1 `Inner Hearth`)** — offline local NPU AI companion + optional 1-cable BYO Home Node PBEE (`I = 0`).
2. **1-Tap Constitutional Lockdown + Travel Decoy** — Fifth-Amendment memorized passphrase posture for travel and borders.
3. **Heirloom Estate Vault (`INCINERATE` Inner Hearth + `BEQUEATH` Emergency Pack)** — 3-of-5 blind Shamir recovery + 1-click open Markdown/SQLite export.

*Sequencing:* `v0.1` (Inner Hearth + Heirloom) → `v0.2` (PQ Split KVAC Swiss Sync & Confidential GPU Burst + Life Admin) → `v0.3` (Repudiable `PQXDH`/`SPQR` Intimate Circle) → `v0.4` (*Kovel* Privileged Chambers) → `v1.0` (Custom OpenTitan **Vahren Cube**).

### Author's Note & Honest Project Status (Pre-Audit Local Alpha · Pre-Incorporation)
`vahren-core`, `vahren-vault`, `vahren-cli`, and `Vahren.app` compile and pass automated integration + `proptest` cryptographic invariant suites today, **but have not yet undergone an independent external security audit** (a `€50,000` [NLnet NGI0 Commons grant proposal](./launch/NLNET-NGI0-PROPOSAL.md) + Radically Open Security pre-audit request is ready to submit). The Swiss *Stiftung*, Wyoming PPT, cloud sync relays, Swiss HSM, and *Kovel* chambers are **open architectural targets not yet incorporated or deployed**. Do not rely on alpha builds for life-critical secrets prior to Audit #1. Open an issue or PR — every adversarial critique strengthens the foundation.

---

## 1. The Core Problem: Why Implicit Digital Trust Does Not Yet Exist

Every existing paradigm forces human beings into an unacceptable trilemma between **frictionless utility**, **structural sovereignty**, and **eternal confidentiality**:

1. **Surveillance & Venture-Backed Cloud Platforms** deliver effortless UX and frontier AI, yet are structurally untrustworthy. Corporate fiduciary law compels shareholder value maximization; Terms of Service can change unilaterally; acquisitions and bankruptcy auctions liquidate user relationships; and as the federal court confirmed in *United States v. Heppner* (S.D.N.Y., Feb 2026), sharing sensitive thoughts or legal strategy with third-party AI platforms carries **zero evidentiary privilege** and can actively *waive* existing attorney-client protections.
2. **Pure Open Source & DIY Self-Hosting** deliver high sovereignty, yet fail 99% of humanity. Running redundant hardware, managing TLS/DNS/backups, surviving catastrophic house fires or sudden death, and accessing frontier AI reasoning without a systems-engineering background imposes unbearable cognitive load and fragility.
3. **Structured Algebraic Cryptography Alone Is No Longer Enough.** The cryptographic shockwave of November–December 2026 — spanning Anthropic's Lean 4–formalized quantum module-lattice papers (Nov 30, 2026), Chrome and Edge's emergency March 15, 2027 deprecation of `ECDSA P-256` CA certificates, and Anthropic and OpenAI's December 5, 2026 joint disclosure of AI-discovered mathematical weaknesses in classical internet cryptography — proved that relying solely on high "math-to-muddle" algebraic assumptions leaves a human being's lifelong "soul" data permanently exposed to **Harvest Now, Decrypt Later (HNDL)** attacks.

Historically, only the ultra-wealthy or intelligence-grade actors approximated true sanctuary — by stacking offshore trusts, retained legal privilege wrappers, bare-metal sovereign hardware, hardware security modules, and professional estate trustees. **Vahren** fuses and democratizes those exact structural shields — then surpasses them through **Presence-Bound Ephemeral Existence (PBEE)** and plug-and-play industrial design.

---

## 2. The Seven Non-Negotiable Axioms of Implicit Trust

Every legal clause, line of protocol code, hardware decision, and pricing tier in this blueprint obeys seven binding axioms:

1. **Zero Blind Trust (Structural + Mathematical Enforcement):** Never ask the user to trust our founders, our board, our future successors, or our privacy policy. Make betrayal *legally prohibited*, *cryptographically impossible*, and *publicly detectable*.
2. **Non-Existence Beats Encryption (PBEE):** Where feasible (Tier-0 "soul" data), store **provably zero mutual information** (\(I(M; S) = 0\)) on any single device or server. Facts materialize transiently in locked volatile memory solely during the live physical co-presence of the human and their hardware artifacts, defeating even infinite AI mathematical intelligence.
3. **Legal Honesty Over Privilege Theater:** Never falsely imply that software Terms of Service create courtroom privilege. Combine mathematical non-possession, local hardware Fourth/Fifth Amendment custody engineering, and real *Kovel*-compliant Privileged Chambers with licensed counsel and clinicians.
4. **Sovereign Ownership Is Unsellable:** Voting control is locked permanently inside a dual-jurisdiction **Swiss *Stiftung* + Perpetual Purpose Trust** with an independent Golden Share veto. Vahren can never be bought, IPO'd for extractive exits, or stripped in bankruptcy.
5. **Anti-Lock-In Proves Sincerity:** Trust flourishes when exit is effortless. Every byte of user data is local-first, open-format exportable in one click, and permanently operable via open-source software even if Vahren disappears tomorrow.
6. **Human Dignity Over Geek Complexity:** Plug-and-play simplicity is a *security requirement*, not a luxury. A security guarantee that requires editing YAML or memorizing 24-word hex seeds in a crisis fails real humans — especially across loss, aging, and mortality.
7. **Unlinkable, Non-Coercive Economics:** Never monetize data, never paywall core privacy, and never correlate billing identity to vault activity. Monetize verifiable physical resources, cloud convenience relays, confidential frontier compute, and heirloom hardware via **blind-signed anonymous entitlement credentials (RFC 9576 Privacy Pass / KVAC)**.

---

## 3. Master Architecture: The Five-Layer Concentric Shield

Vahren defends the individual across five independent concentric rings. Even if an adversary breaches one ring, the remaining rings hold.

```mermaid
flowchart TD
    subgraph L1 ["Layer 1: Steward-Owned Legal Mission-Lock"]
        ST["Swiss Stiftung (Art. 80) — Protocol, Logs & Relays"]
        PPT["WY / DE Perpetual Purpose Trust — 100% Operating Voting Control"]
        GS["Independent Trust Protector Council — Golden Share Veto"]
    end

    subgraph L2 ["Layer 2: Honest Legal Privilege & Jurisdictional Shield"]
        ZK["Cryptographic Non-Possession (Zero Intelligible Subpoena Yield)"]
        C45["4th/5th Amendment Custody + Passphrase Lockdown & Duress Mode"]
        KOV["Privileged Chambers (Licensed Counsel / Clinician + Kovel Enclave)"]
    end

    subgraph L3 ["Layer 3: Anti-AI-Math & PBEE Cryptographic Stack"]
        PBEE["Tier-0 ITS Presence Splitting (I=0 at Rest) + Fuzzy Extractor + UWB"]
        SYM["Tier-1 High-Muddle 256-bit AEAD + SLH-DSA + Triple-Hybrid Tunnels"]
        AI["3-Tier Sovereign AI: Local NPU -> Home Node -> OHTTP Confidential GPU"]
    end

    subgraph L4 ["Layer 4: Plug-and-Play UX & Mortality Continuity"]
        UX["60s Zero-Jargon Onboarding + Unified Personal Cloud OS"]
        HEIR["3-of-5 Threshold Social Recovery + Heirloom Estate (Incinerate / Bequeath)"]
    end

    subgraph L5 ["Layer 5: Unlinkable Earned-Trust Economics"]
        FREE["Forever-Free Local Core -> Sync -> Confidential AI -> Sovereign Cube"]
        PP["Privacy Pass (RFC 9576) / KVAC Blind-Signed Unlinkable Billing"]
    end

    L1 --> L2
    L2 --> L3
    L3 --> L4
    L4 --> L5
```

---

## 4. Paradigm Comparison Matrix

| Dimension | Big Tech Cloud (Google / Apple / OpenAI) | DIY Self-Hosted Open Source | Ultra-Wealthy Private Setup | **Vahren** |
| :--- | :--- | :--- | :--- | :--- |
| **Ownership / Drift Risk** | Shareholder-controlled; M&A, ad-pivot, ToS shifts | None (self-run), but maintainer abandonment risk | Family office + private offshore trusts | **Swiss *Stiftung* + Perpetual Purpose Trust + Golden Share** |
| **Subpoena / AI Privilege** | Third-Party Doctrine; zero AI privilege (*Heppner* 2026) | Local 4th/5th Amend., but brittle remote access | Retained counsel (*Kovel*) + offshore counsel | **Mathematical non-possession + 5th Amend. Lockdown + *Kovel* Chambers** |
| **AI Math / HNDL Immunity** | Exposed (`ECDSA P-256` / structured PKI + cloud logs) | Exposed if using standard TLS/PGP/ECC | Air-gapped storage, weak usability | **Tier-0 Pure ITS PBEE (\(I=0\)) + `SLH-DSA` + Triple-Hybrid PSK** |
| **Private Frontier AI** | Full frontier AI, zero true confidentiality (or closed PCC) | Weak local models only; no frontier burst | Private bare-metal clusters (\$500k+) | **Local NPU + Home Node + Open-Attested OHTTP Confidential GPU** |
| **Everyday UX Friction** | Effortless plug-and-play | High (Linux, ports, backups, updates) | Concierge staff required | **60-second Passkey/NFC onboarding + 1-cable Home Node** |
| **Mortality / Catastrophe** | Account frozen or lost; private secrets exposed to estate | Catastrophic permanent loss on death or fire | Estate lawyers + safety deposit boxes | **3-of-5 Blind Social Recovery + Per-Chamber Incinerate / Bequeath** |
| **Business Model Alignment** | Data extraction / ecosystem lock-in | Donations / burnout | Direct retainers (\$100k+/yr) | **Free Sovereign Core + Blind-Signed Utility, Compute & Hardware** |

---

## 5. Dossier Navigation & Reading Guide

This founding blueprint is organized into six modular architectural specifications backed by a dedicated primary-source cryptographic research paper:

1. **[01-organizational-and-legal-charter.md](./01-organizational-and-legal-charter.md)** — Dual-jurisdiction steward-ownership architecture (Swiss *Stiftung* + Wyoming/Delaware Perpetual Purpose Trust), Golden Share governance, bankruptcy remoteness, digital bailment, capped-return financing, dead-man's open-source escrow, and model charter language.
2. **[02-legal-privilege-and-jurisdictional-shield.md](./02-legal-privilege-and-jurisdictional-shield.md)** — Post-*U.S. v. Heppner* privilege engineering, zero-knowledge non-possession matrix, Fourth/Fifth Amendment custody and biometric-vs-passphrase lockdown design, *Kovel*-compliant Privileged Chambers, and Swiss/Icelandic jurisdictional firewalls.
3. **[03-cryptographic-and-enclave-architecture.md](./03-cryptographic-and-enclave-architecture.md)** — Post-December 2026 Anti-AI-Math stack (`SLH-DSA`, Triple-Hybrid PSK tunnels), **Presence-Bound Ephemeral Existence (PBEE)** Tier-0 ITS splitting, Tier-1 high-muddle AEAD, Designated-Verifier & Repudiable protocols, 3-Tier Sovereign AI Compute Ladder (Local NPU → OpenTitan Home Node → OHTTP Confidential GPU with remote attestation), reproducible supply chain, and quantum-ready interfaces.
4. **[04-frictionless-ux-and-estate-continuity.md](./04-frictionless-ux-and-estate-continuity.md)** — 60-second zero-jargon onboarding, compartmentalized Personal Cloud OS Chambers, local semantic Soul Graph, Lockdown/Duress UX, 1-click Big Tech escape hatch (in and out), 3-of-5 blind threshold social recovery, and the **Heirloom Estate Protocol** (`INCINERATE` / `BEQUEATH` / `TIME-CAPSULE`).
5. **[05-trust-preserving-economics-and-conversion.md](./05-trust-preserving-economics-and-conversion.md)** — Earned-trust 4-stage conversion ladder (Forever-Free Core → Sync → Confidential Frontier AI → Sovereign Cube & Legacy Endowment), **RFC 9576 Privacy Pass / KVAC** unlinkable billing protocol, open-book unit economics, and Software-First → Phase 2 Hardware capitalization roadmap.
6. **[06-adversarial-threat-model-and-verification.md](./06-adversarial-threat-model-and-verification.md)** — Exhaustive 4-quadrant adversarial threat matrix spanning Corporate Betrayal, State Coercion, Technical/AI-Math/Supply-Chain Compromise, and Catastrophic Loss/Mortality, plus honest residual risk boundaries and the Public Audit & Red-Team Charter.
7. **[research/ai-math-cryptography-and-observer-dependent-data.md](./research/ai-math-cryptography-and-observer-dependent-data.md)** — Primary-source research dossier (50 citations) documenting the November–December 2026 AI mathematical proof shockwave, Information-Theoretic and Everlasting Security foundations, quantum observer-effect primitives, and experimental quantum memory limits.
8. **[research/post-quantum-cryptography.md](./research/post-quantum-cryptography.md)** — Primary-source Post-Quantum Cryptography dossier (47 citations) covering NIST `FIPS 203`–`206`, `HQC` (IR 8545), ISO/IEC Amd 2:2026, `HAWK`'s July 2026 collapse, `Classic McEliece` Goppa distinguisher, `X-Wing` IND-CCA combiners, IETF MTCs, and real-world 2026 PQC deployments.
9. **[research/naming-and-trademark-research.md](./research/naming-and-trademark-research.md)** — Primary-source brand & USPTO/Swiss IGE trademark collision audit (retiring the blocked legacy codename and selecting **`Vahren`** from 34 screened candidates, noting required Swiss IGE + U.S. *DuPont* phonetic counsel clearance).
10. **[prototype/vahren-prototype.html](./prototype/vahren-prototype.html)** & **[site/index.html](./site/index.html)** — Zero-build, zero-tracker playable Vahren OS UX prototype and public landing site (auto-deployed via [pages.yml](./.github/workflows/pages.yml)).
11. **[vahren-core/](./vahren-core/Cargo.toml)** — Executable, zero-`unsafe` Rust cryptographic reference crate verified by [ci.yml](./.github/workflows/ci.yml).
12. **[vahren-app/](./vahren-app/README.md)** — Real `v0.2.0` Native Desktop Application (`Tauri v2` + `vahren-vault` + zero-plaintext SQLite + 24-word Emergency Recovery Sheet + macOS Touch ID with `⌘⇧L` purge + USB PBEE split + encrypted attachments/voice memos + personalized 3-of-5 guardian packets + streaming `127.0.0.1` local AI + offline importers).
13. **[launch/MANIFESTO.md](./launch/MANIFESTO.md)**, **[launch/LAUNCH-POSTS.md](./launch/LAUNCH-POSTS.md)**, **[launch/NLNET-NGI0-PROPOSAL.md](./launch/NLNET-NGI0-PROPOSAL.md)** & **[launch/DESIGN-PARTNER-OUTREACH.md](./launch/DESIGN-PARTNER-OUTREACH.md)** — Public founding essay, channel launch posts, ready-to-submit `€50k` NLnet NGI0 Commons grant proposal (with ROS pre-audit), and First-100 Design Partners outreach & interview rubric.
14. **[ux/v0.1-ux-specification.md](./ux/v0.1-ux-specification.md)** — Synthesized `v0.1` UX & Visual Design Specification covering the Calm / Proof progressive disclosure system, warm horological obsidian tokens, mobile-first navigation, zero-tell Lockdown & Travel Decoy UX, and WCAG AA accessibility rules.
15. **[product/PRODUCT-VISION-AND-STRATEGY.md](./product/PRODUCT-VISION-AND-STRATEGY.md)**, **[product/v0.1-PRD-AND-BACKLOG.md](./product/v0.1-PRD-AND-BACKLOG.md)** & **[product/GTM-PRICING-AND-TRUST-GAP-AUDIT.md](./product/GTM-PRICING-AND-TRUST-GAP-AUDIT.md)** — Product Leadership dossier defining the Beachhead ICP (*"The Frozen Cursor Night"*), re-sequenced 3-year roadmap, `vahren-app/` code-level P0 gap audit & `v0.1.1`/`v0.2.0` backlog, Truth-in-Packaging pre-flight checklist, realistic Year-1 capital/pricing model, and First-100 Design Partners playbook.
