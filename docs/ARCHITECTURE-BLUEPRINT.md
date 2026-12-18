# Vahren — Multi-Year Architecture Blueprint (Reference Specification)

> **Status Note:** This document describes Vahren's long-term 5-layer target architecture (including planned governance entities, cloud sync relays, and custom hardware). For what is **actually built, tested, and runnable today**, see the root [README.md](../README.md) and [security/AUDIT-SCOPE.md](../security/AUDIT-SCOPE.md).

---

## 1. The Problem Statement

Users today face an uncomfortable tradeoff between three models:

1. **Cloud & Consumer AI Platforms** deliver effortless UX and frontier AI, yet terms-of-service promises can shift after acquisitions or policy updates, and as *United States v. Heppner* (S.D.N.Y., Feb 2026) confirmed, sharing sensitive notes with third-party AI platforms carries no automatic evidentiary privilege and can risk waiving existing privilege.
2. **DIY Self-Hosting** offers control, yet managing servers, backups, updates, and family inheritance without a systems-engineering background breaks down quickly — especially during illness or death.
3. **All-or-Nothing Digital Estates:** Existing legacy features either lock grieving families out of wills, deeds, and accounts or hand over the owner's raw private journal along with practical documents.

Vahren starts with a single local-first wedge (**private journal that dies with you + family folder that doesn't**) and documents the longer-term legal, cryptographic, and hardware layers below as open specifications for public review.

---

## 2. Design Principles

1. **Verifiability Over Promises:** Open-source code, reproducible builds, and explicit threat boundaries rather than opaque privacy claims.
2. **Cryptographic Non-Possession & Legal Honesty:** Never claim Terms of Service create courtroom privilege. Separate local non-possession from statutory privilege (see [02-legal-privilege-and-jurisdictional-shield.md](./blueprint/02-legal-privilege-and-jurisdictional-shield.md)).
3. **Data Minimization & Optional Split Storage:** Keep sensitive entries strictly local, support optional 2-of-2 XOR splitting onto a removable USB drive, and design toward future hardware-enforced presence splitting.
4. **Anti-Lock-In:** Local-first files, 1-click open Markdown/JSON export, and a standalone zero-GUI CLI (`vahren-cli`) so heirs can recover documents even if the desktop app ceases to exist.
5. **Planned Steward-Ownership Governance (Pre-Incorporation):** Future cloud/sync infrastructure is designed to operate under non-profit steward-ownership (Swiss *Stiftung* + Perpetual Purpose Trust blueprint) so control cannot be sold to acquirers — clearly distinguished from today's unincorporated alpha.
6. **Everyday Usability:** Privacy that requires terminal commands or manual key management fails real families during a crisis.

---

## 3. Target Five-Layer Concentric Architecture

```mermaid
flowchart TD
    subgraph L1 ["Layer 1: Planned Governance (Pre-Incorporation)"]
        ST["Swiss Stiftung (Art. 80) — Protocol & Relays (Target)"]
        PPT["Perpetual Purpose Trust — Voting Control Lock (Target)"]
        GS["Independent Trust Protector Council (Target)"]
    end

    subgraph L2 ["Layer 2: Legal Clarity & Custody Engineering"]
        ZK["Local Non-Possession (No Cloud Copy in v0.2)"]
        C45["Passphrase Custody + Lockdown & Travel Decoy"]
        KOV["Privileged Chambers w/ Licensed Counsel (Future)"]
    end

    subgraph L3 ["Layer 3: Cryptographic Stack"]
        PBEE["2-of-2 XOR Split (Software Alpha -> Hardware Target)"]
        SYM["XChaCha20-Poly1305 + FIPS 205 SLH-DSA + Hybrid X25519/ML-KEM-1024"]
        AI["Local 127.0.0.1 AI -> Planned OHTTP Confidential GPU"]
    end

    subgraph L4 ["Layer 4: Everyday UX & Mortality Continuity"]
        UX["Warm Paper Desktop + SwiftUI iOS Companion SDK"]
        HEIR["3-of-5 GF(256) Paper Envelopes (INCINERATE vs BEQUEATH)"]
    end

    subgraph L5 ["Layer 5: Privacy-Preserving Utility Economics (Planned)"]
        FREE["Free Local Core -> Planned E2EE Sync & Optional Cloud Tools"]
        PP["RFC 9576 Split-Attester Blinded Token PoC"]
    end

    L1 --> L2
    L2 --> L3
    L3 --> L4
    L4 --> L5
```

---

## 4. Full Repository Reading Guide

1. **[01-organizational-and-legal-charter.md](./blueprint/01-organizational-and-legal-charter.md)** — Planned dual-jurisdiction steward-ownership blueprint (Swiss *Stiftung* + Wyoming/Delaware Perpetual Purpose Trust), bankruptcy remoteness, and model charter language (pre-incorporation).
2. **[02-legal-privilege-and-jurisdictional-shield.md](./blueprint/02-legal-privilege-and-jurisdictional-shield.md)** — Post-*U.S. v. Heppner* legal reality card, non-possession vs. statutory privilege, Fourth/Fifth Amendment custody analysis, and *Kovel* chamber design.
3. **[03-cryptographic-and-enclave-architecture.md](./blueprint/03-cryptographic-and-enclave-architecture.md)** — Cryptographic architecture covering `FIPS 205 SLH-DSA`, hybrid `X25519 + FIPS 203 ML-KEM-1024`, 2-of-2 XOR presence splitting (software reference vs. future hardware enclave), and local/confidential AI tiers.
4. **[04-frictionless-ux-and-estate-continuity.md](./blueprint/04-frictionless-ux-and-estate-continuity.md)** — Onboarding UX, compartmentalized spaces, Lockdown/Travel Decoy ergonomics, 1-click export, and the 3-of-5 Heirloom protocol (`INCINERATE` vs. `BEQUEATH`).
5. **[05-trust-preserving-economics-and-conversion.md](./blueprint/05-trust-preserving-economics-and-conversion.md)** — Planned free-core + paid-utility economics and RFC 9576 split-attester blinded billing design.
6. **[06-adversarial-threat-model-and-verification.md](./blueprint/06-adversarial-threat-model-and-verification.md)** — Adversarial threat matrix across corporate drift, coercion, cryptographic/supply-chain compromise, and mortality, plus residual risk boundaries.
7. **[research/ai-math-cryptography-and-observer-dependent-data.md](../research/ai-math-cryptography-and-observer-dependent-data.md)** — Primary-source research dossier on AI-assisted cryptanalysis, information-theoretic splitting, and quantum-adjacent primitives.
8. **[research/post-quantum-cryptography.md](../research/post-quantum-cryptography.md)** — Primary-source post-quantum cryptography dossier (`FIPS 203`–`206`, `HQC`, `HAWK` withdrawal, `Classic McEliece` distinguisher, `X-Wing` combiners, IETF MTCs).
9. **[research/naming-and-trademark-research.md](../research/naming-and-trademark-research.md)** — Brand & USPTO/Swiss IGE trademark collision screening (including the pending U.S. *DuPont* phonetic clearance check against `Varen Technologies`).
10. **[security/AUDIT-SCOPE.md](../security/AUDIT-SCOPE.md)** & **[security/REPRODUCIBLE-BUILDS.md](../security/REPRODUCIBLE-BUILDS.md)** — Audit #1 specification, exact files in scope, cryptographic invariants, known limitations, and deterministic CLI build recipe.
11. **[launch/NLNET-NGI0-PROPOSAL.md](../launch/NLNET-NGI0-PROPOSAL.md)** & **[product/FIVE-FAMILY-REHEARSAL-PROTOCOL.md](../product/FIVE-FAMILY-REHEARSAL-PROTOCOL.md)** — Grant application for Audit #1 / forensic hardening and the 5-family weekend inheritance rehearsal validation plan.
12. **[vahren-app/README.md](../vahren-app/README.md)** & **[vahren-ios/README.md](../vahren-ios/README.md)** — Desktop application, standalone `vahren-cli`, `vahren-sync`, `vahren-ffi`, and Swift 6.2 iOS Companion package documentation.
