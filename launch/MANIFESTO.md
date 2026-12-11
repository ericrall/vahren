# Your Deepest Thoughts Should Only Exist While You Are in the Room

> **Project Status (Pre-Audit Local Alpha · Pre-Incorporation RFC):** This document outlines the open architectural vision for **Vahren**. Both the zero-RSA Rust cryptographic reference crate (`vahren-core/`) and the local-first `v0.1` desktop alpha (`vahren-app/`) compile and pass automated tests today, **but have not yet undergone an independent external security audit**. The Swiss *Stiftung*, Wyoming Perpetual Purpose Trust, cloud sync relays, Swiss HSM, and *Kovel* chambers described below are planned governance and infrastructure targets — not yet incorporated or deployed. Do not rely on alpha software for life-critical secrets prior to Audit #1.

---

Human beings have always needed spaces where they could speak without calculation: the confessional, the therapist's office, the attorney's study, the locked diary in a bedside drawer. Those sanctuaries worked because **physical presence and human duty created real boundaries**.

In 2026, almost every intimate thought we have has migrated onto cloud servers governed by three quiet structural betrayals:

1. **Corporate Law Forbids Eternal Loyalty.** A venture-backed company owes its fiduciary duty to equity exits, not to your dignity. Even the purest founder can be outvoted, acquired, squeezed for revenue, or liquidated by a bankruptcy trustee.
2. **Terms of Service Are Not Legal Privilege.** In February 2026, the federal ruling in *United States v. Heppner* (S.D.N.Y.) made the illusion undeniable: conversations with consumer AI platforms carry **zero attorney-client or work-product privilege** — and pasting real legal advice into a third-party chatbot can actively *waive* privilege you already had.
3. **Structured Algebraic Cryptography Is Under Structural Pressure.** Between late 2026 AI theorem-proving milestones, tightening `ECDSA P-256` deprecation horizons, and ongoing post-quantum lattice research, storing a human life behind a single unproven algebraic assumption under *Harvest Now, Decrypt Later* is a slow-motion gamble.

Meanwhile, the traditional escape hatch — DIY self-hosting — fails 99% of humanity. Ordinary people should not have to manage Linux servers, port forwarding, RAID rebuilds, and 24-word hex seeds just to keep their inner life safe. And when disaster or death strikes a DIY vault, either loved ones lose everything forever, or grieving heirs stumble across raw private journals you never intended anyone to read.

I started with one concrete design question: **What is the purest organizational, legal, cryptographic, and human-centered structure that could actually exist — combining the sovereign protections historically reserved for the ultra-wealthy with plug-and-play calm?**

The result is **Vahren** — published openly as a six-layer architectural specification, 97 citations of primary research, a zero-tracker interactive UX prototype, a runnable zero-`unsafe`/zero-RSA Rust reference crate (`vahren-core/`), and a local-first `v0.1` native desktop alpha (`vahren-app/`).

---

## Five Planned Shields — Where No Single Layer Must Be Trusted Alone

### 1. Designed to Be Legally Unsellable *(Planned Dual-Jurisdiction Structure)*
Vahren's governance blueprint permanently separates voting control from economic extraction. Once incorporated after Day-60 validation and Audit #1, a **Swiss Non-Profit Foundation (*Stiftung*, Swiss Civil Code Art. 80)** is designed to hold the open protocol, transparency logs, and privacy relays, while a **Wyoming/Delaware Perpetual Purpose Trust** holds 100% of voting shares in the operating entity, policed by an independent **Trust Protector Council** wielding a **Class G Golden Share veto** over buyouts, telemetry, backdoors, or bankruptcy auctions. Encrypted user blobs will be governed by express custodial-trust and digital bailment terms alongside an 18-month segregated sunset reserve and open-source escrow.

### 2. Legal Honesty Instead of Privilege Theater
Vahren never pretends a privacy policy or software toggle creates courtroom privilege. Instead, the architecture layers four honest defenses:
- **Mathematical non-possession** — zero readable plaintext on disk or future sync relays, and zero identity-to-vault graphs.
- **Local hardware custody + 1-tap Lockdown + Travel Decoy** (shipped today in `vahren-app` with dual-slot Argon2id headers and zero-tell decoy UI, with biometric lockout planned in `v0.2.0`) so memorized-passphrase protection holds at borders.
- **Planned *Kovel* Privileged Chambers (`v1.0`)** designed to support counsel-directed workflows where a licensed attorney or clinician co-signs the chamber genesis header and directs an isolated zero-retention enclave subject to local bar and evidentiary rules.

### 3. Presence-Bound Ephemeral Existence (PBEE) — Removing the Math Problem at Rest
When AI theorem provers target structured algebra, the cleanest antithesis is **removing the math problem at rest**.

Inside Vahren's Tier-0 Soul Vault, a record is split via pure XOR across two physically disjoint locations — your stationary machine/Home Box and a physically carried token or USB drive:

$$M = S_{\text{node}} \oplus S_{\text{token}}, \qquad I(M; S_{\text{node}}) = 0$$

With hardware TRNG pads (modeled using OS CSPRNG `OsRng` in our `v0.1` software alpha), each device at rest holds statistically uniform noise. Stealing either location alone yields zero bits of information. Plaintext materializes transiently in RAM (`ZeroizeOnDrop`) only while both shares are present, and `vahren-app` already lets you verify this live today using any external USB drive or folder.

For remote tunnels and bulk archives, `vahren-core` eliminates RSA and `ECDSA P-256` completely — anchoring roots in hash-based **NIST FIPS 205 (`SLH-DSA`)** with Merkle Tree Certificates and transport in an **IND-CCA `X-Wing` Triple-Hybrid (`X25519 + FIPS 203 ML-KEM-1024 + Physical PSK`)** with a pluggable non-lattice agility trait (`HQC-256` slot).

### 4. Plug-and-Play Dignity Across Life and Death
Sovereignty only matters if real humans can use it calmly:
- **Zero-Account Local Start (`v0.1` today):** No email, no phone number, no credit card, and CSP `connect-src 'none'`.
- **The Heirloom Protocol (`v0.1` today + planned Swiss HSM in `v0.2a`):** `Inner Hearth` keys derive strictly from `InnerHearthRoot` (`INCINERATE` — never split, dies cleanly with you), while `Family & Life` derives from `EstateRoot` split via **3-of-5 `GF(256)` Shamir** into `.vahren-shard` files. Anyone can test real 3-of-5 recovery directly from a locked vault today; a 30-day abortable Swiss HSM liveness gate (Shard 5) is planned for `v0.2a`.

### 5. Non-Coercive Economics (Zero RSA Anywhere)
Core local sovereignty — encrypted journaling, Lockdown, Travel Decoy, USB PBEE, 3-of-5 Heirloom recovery, `127.0.0.1` local AI, and 1-click Markdown/JSON export — is **\$0 forever**. Planned paid tiers (`v0.2a` 25 GB Swiss/Icelandic Sync + Swiss HSM Shard 5 at `\$6/mo`; `v0.2b` metered attested Confidential Frontier AI at `\$19/mo`) never gate safety primitives, and `vahren-core` ships an executable PoC for **Zero-RSA Post-Quantum Split KVAC** (inspired by IETF RFC 9576 Split Attester/Issuer) designed to sever billing identity from vault usage once independent operating entities exist.

---

## Starting Small: The `v0.1` Wedge

To avoid the "everything app" trap, **`v0.1` ships strictly one single-player desktop sanctuary today** (`vahren-app/`): **Inner Hearth Private Journal + Heirloom Vault** — zero-plaintext padded SQLite, `127.0.0.1`-only Ollama/llama.cpp reflections, USB PBEE splitting, zero-tell Travel Decoy, real 3-of-5 `.vahren-shard` recovery, encrypted estate attachments, and 1-click open Markdown/JSON export.

---

## Don't Take My Word For It — Test and Break It

- **Run the `v0.1` Native Desktop Alpha (`vahren-app/`)**: `cd vahren-app && cargo run --release -p vahren-desktop` (zero Node/npm, zero RSA crates, CSP `connect-src 'none'`).
- **Play the zero-tracker UX prototype** at [https://vahren.rall.digital](https://vahren.rall.digital) (zero external requests, zero cookies, zero analytics).
- **Run the Zero-RSA Rust reference crate (`vahren-core/`)**: `cd vahren-core && cargo test --release && cargo run --release`.
- **Read the Residual Risk Disclosure** in `06-adversarial-threat-model-and-verification.md` and the candid product audit in `product/GTM-PRICING-AND-TRUST-GAP-AUDIT.md`.

I am publishing all of this openly to invite cryptographers, Rust systems engineers, privacy-minded practitioners, and future stewards to attack every assumption before external audits or foundation incorporation.

*Build a sanctuary worthy of a human soul.*
