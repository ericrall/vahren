> **Status Notice (Long-Term Target Specification):** This document is a future-state architectural and governance specification, not a description of incorporated legal entities or deployed hosted infrastructure. For what is built, tested, and shipped today, see [README.md](../../README.md) and [SOVEREIGN-LAUNCH-AND-ROADMAP.md](../SOVEREIGN-LAUNCH-AND-ROADMAP.md).

# Layer 3: Anti-AI-Math Cryptography, Presence-Bound Ephemeral Existence (PBEE) & Sovereign AI Enclave Stack

**Document:** `03-cryptographic-and-enclave-architecture.md`  
**Defends Against:** AI-assisted mathematical breakthroughs, Harvest Now / Decrypt Later (HNDL), quantum cryptanalysis, cloud server breaches, rogue insiders, supply-chain backdoors, and forensic attribution outside live presence.  
**Primary-Source Foundation:** [research/ai-math-cryptography-and-observer-dependent-data.md](../../research/ai-math-cryptography-and-observer-dependent-data.md) | [research/post-quantum-cryptography.md](../../research/post-quantum-cryptography.md)  
**Related Specifications:** [Layer 2: Legal Privilege Shield](./02-legal-privilege-and-jurisdictional-shield.md) | [Layer 4: Frictionless UX & Estate](./04-frictionless-ux-and-estate-continuity.md)

---

## 1. Post-December 2026 Cryptographic Posture ("Minimize Math, Maximize Muddle & Non-Existence")

Following the November–December 2026 cryptographic watershed — Anthropic's Lean 4–formalized galactic quantum attacks on structured module lattices (Nov 30, 2026), Chrome and Edge's emergency March 15, 2027 deprecation of `ECDSA P-256` CA certificates, and Anthropic and OpenAI's December 5, 2026 joint disclosure of AI-discovered classical cryptographic weaknesses — **Vahren refuses to bet a human being's lifelong "soul" on any single algebraic hardness assumption.**

Guided by Bletchley Park cryptanalyst Ian Cassels' **"math-to-muddle" ratio** (highlighted by Bruce Schneier, Nov 30, 2026), Vahren replaces pure public-key dependence with a **four-level cryptographic posture**:
1. **Zero-Math Information-Theoretic Secrecy (Tier-0 Crown Jewels):** Provable Shannon secrecy (\(I(M; S) = 0\)) immune even to infinite AI mathematical genius.
2. **High-Muddle 256-Bit Symmetric Cryptography (Tier-1 Bulk Vaults):** Unstructured permutations and hash constructions (`XChaCha20-Poly1305`, `AES-256-GCM-SIV`, `BLAKE3`) with no algebraic trapdoors to mine.
3. **Pure Hash-Based Asymmetric Roots (`SLH-DSA` + IETF Merkle Tree Certificates):** Root identity, warrant canaries, and software release signing rely strictly on **NIST FIPS 205 (`SLH-DSA` / SPHINCS+)** — zero factoring, zero elliptic curves, zero structured lattices — paired with **IETF PLANTS Merkle Tree Certificates (MTCs)** so large stateless hash-based signatures never bloat TLS/attestation handshakes.
4. **IND-CCA Triple-Hybrid Transport Key Agreement (`X-Wing` Combiner + Non-Lattice Agility):** Naive secret concatenation can lose IND-CCA2 security (Giacon–Heuer–Poettering, `ePrint 2018/024`). Every remote tunnel therefore uses an **IND-CCA-preserving `X-Wing`-style KEM combiner** (`ePrint 2024/039`) that explicitly binds both ciphertexts and public keys alongside a physically-paired 256-bit `PSK` inside `SHA3-256` domain separation — with a pluggable non-lattice backup KEM slot (**`HQC-256`** per NIST IR 8545 or unstructured **`FrodoKEM-1344`** per ISO/IEC 18033-2:2006/Amd 2:2026) ready if structured module lattices ever fall:

$$\text{SessionKey} = \mathrm{SHA3\text{-}256}\!\left(\text{label}_{\text{Vahren}} \;\|\; \text{ss}_{\text{PQ}} \;\|\; \text{ss}_{\text{X25519}} \;\|\; \text{ct}_{\text{X25519}} \;\|\; \text{pk}_{\text{X25519}} \;\|\; \text{ct}_{\text{PQ}} \;\|\; \text{pk}_{\text{PQ}} \;\|\; \text{PSK}_{\text{physically-paired}}\right)$$

### Normative Cryptographic Primitive Table

| Function | Normative Vahren Primitive | Standard / Origin | Explicitly Prohibited |
| :--- | :--- | :--- | :--- |
| **Tier-0 Soul Vault Confidentiality** | Pure XOR / Shamir Information-Theoretic Presence Splitting (ITPS) | Shannon (1949) / Shamir (1979) | Any cloud-stored computational-only encryption |
| **Tier-0 Authenticity** | **Wegman–Carter Universal-Hash MAC** (or fresh-pad Poly1305 / BLAKE3-MAC) | Wegman & Carter (1981) | Algebraic signatures over Tier-0 blobs |
| **Tier-1 Bulk Vault AEAD** | **`XChaCha20-Poly1305`** (primary) / **`AES-256-GCM-SIV`** (nonce-misuse resistant) | RFC 8439 / RFC 8452 | 128-bit symmetric keys; CBC/unauthenticated modes |
| **Root & Release Signatures** | **`SLH-DSA-SHAKE-256f/s`** + **Merkle Tree Certificates (MTCs)** | NIST FIPS 205 (2024) + IETF PLANTS | RSA (all sizes), **`ECDSA P-256` (`secp256r1`)**, withdrawn `HAWK` |
| **Remote Tunnel KEM** | **`X-Wing`-Style IND-CCA Triple-Hybrid:** `X25519` + `ML-KEM-1024` *(or `HQC-256` / `FrodoKEM-1344` agility slot)* + Physical 256-bit `PSK` | `ePrint 2024/039` + FIPS 203 + NIST IR 8545 + ISO/IEC Amd 2:2026 | Naive secret concatenation; classical-only TLS; un-hybridized ECDH |
| **Intimate Circle Messaging** | **Signal `PQXDH` + `SPQR` (Triple Ratchet)** (1:1) & **PQ-MLS + Keyhive** (groups) | RFC 9420 + `ePrint 2025/078` + AlphaProof Code verified `libsignal` (Nov 2026) | Non-repudiable PGP signatures on private chats |
| **Hardware Auth & Key Derivation** | **WebAuthn PRF** + **Fuzzy Extractor** + **`Argon2id`** (Lockdown Mode) | WebAuthn L3 + Dodis et al. (2004) + RFC 9106 | Password-only cloud KDFs; biometric-only unlock |
| **Collision-Resistant Hashing** | **`BLAKE3`** (256-bit) & **`SHA3-256` / `SHAKE256`** | NIST FIPS 202 | SHA-1, MD5 |

---

## 2. Presence-Bound Ephemeral Existence (PBEE): Data That Exists Only in Live Presence

PBEE realizes the physical antithesis to AI cryptanalysis: **at rest, a person's crown-jewel life data literally does not exist anywhere in the universe as an encrypted fact.**

### 2.1 Information-Theoretic Presence Splitting (Tier-0 Soul Vault)
Every Tier-0 record \(M\) (master recovery roots, private diaries, mental-health/legal reflections, intimate relationship metadata, personal AI soul-graph core — typically **100 MB to 32 GB**) is generated and split across physically disjoint custody domains using hardware True Random Number Generator (TRNG) entropy:

$$S_{\text{node}} = M \;\oplus\; S_{\text{token}}, \qquad I(M;\, S_{\text{node}}) = 0, \qquad I(M;\, S_{\text{token}}) = 0$$

```mermaid
flowchart TD
    subgraph REST ["ABSENT STATE (Zero Mutual Information Everywhere)"]
        NODE["Home Node NVMe: S_node (Uniform Noise) — Sealed by SRAM PUF + Tamper Mesh"]
        TOK["Carried Personal Token: S_token (Uniform Noise) — Air-Gapped USB-C/NFC Sync"]
        CLOUD["Optional Swiss Sync Mirror: S_node_mirror (Still Uniform Noise — Zero Keys)"]
    end

    subgraph LIVE ["LIVE CO-PRESENCE (Transient Materialization in Locked Volatile RAM)"]
        UWB["UWB / NFC Centimeter Proximity Verification"]
        FE["Fuzzy Extractor: Live Biometric + Cognitive Secret (or 5th-Amend. Passphrase)"]
        SRAM["Pinned Hardware-Encrypted Volatile SRAM (mlock): M = S_node XOR S_token"]
        T1["Unseals Tier-1 Per-Object DEKs -> Mounts Personal Cloud OS & Local AI"]
    end

    subgraph COLLAPSE ["DEPARTURE OR INTRUSION (Observer-Effect Collapse)"]
        WIPE["Microsecond Zeroization: SRAM Scrubbed, Caches Flushed, PUF Powered Down"]
    end

    NODE -->|"PUF Unsealed on Local Presence"| SRAM
    TOK -->|"Proximity-Only Stream"| SRAM
    UWB -->|"Confirms Co-Location"| SRAM
    FE -->|"Authorizes Hardware Unsealing"| SRAM
    SRAM --> T1
    SRAM -->|"User Leaves / Timeout / Chassis Tamper"| WIPE
```

#### Rigorous Entropy Accounting (Why This Works Physically Today)
- Human biometrics and passphrases produce ~60–128 bits of min-entropy — *not* gigabytes.
- Vahren therefore separates **Entropy Supply** from **Presence Authorization**:
  - The **Carried Personal Token** (a sleek 64 GB–256 GB hardware-TRNG pocket key / phone Secure Element companion) holds the full Shannon-bound pad \(S_{\text{token}}\) synchronized strictly via **physical proximity** (docked USB-C cradle or short-range encrypted UWB/NFC when physically home — *never* over the internet).
  - The **Living Human** authorizes live hardware unsealing of *both* the Home Node's PUF and the Personal Token's Secure Element through a **Fuzzy Extractor** (Dodis, Reyzin, & Smith, EUROCRYPT 2004) combining local biometric/cognitive input + UWB centimeter time-of-flight ranging.
- **Result:** Stealing the Home Node, subpoenaing every Swiss backup mirror, or stealing the pocket Token yields **mathematically uniform random noise**. Even if an adversary acquires an infinite quantum computer and solves every open conjecture in mathematics, \(I(M; S_{\text{node}}) = 0\) means **every possible life story of length \(|M|\) is equally consistent with the stolen bits**.

### 2.2 Tier-1 Bulk Vault & Local-First CRDT Sync
For multi-terabyte personal data (raw photos, 4K family videos, full email archives, financial PDFs, health datasets) where carrying a 1:1 physical pad is impractical:
- Objects are chunked and encrypted locally with **256-bit `XChaCha20-Poly1305`** (or `AES-256-GCM-SIV`) using fresh per-object Data Encryption Keys (DEKs).
- All per-object DEKs, directory trees, and metadata indexes live exclusively inside the **Tier-0 PBEE Soul Vault** — keeping bulk sync blazingly fast while shielding the entire directory graph behind information-theoretic presence splitting.
- Multi-device state synchronization uses encrypted local-first **CRDTs (Automerge / Loro)** governed by **Keyhive** capability graphs, preventing cloud sync relays from observing folder topology, edit cadence, or collaborator membership.

### 2.3 Non-Transferable & Repudiable External Truth
To ensure that data shared interactively cannot be weaponized as permanent third-party evidence outside your live presence:
- **Designated-Verifier Proofs (Jakobsson–Sako–Impagliazzo, EUROCRYPT 1996):** Whenever you prove an attribute (age, membership, consent, credential) to a counterparty, the proof uses a Designated-Verifier construction that the counterparty could trivially simulate themselves — convincing live inside the relationship, **mathematically non-transferable and worthless as forensic evidence to any court, data broker, or AI scraper**.
- **Repudiable Intimate Messaging:** 1:1 and small-circle chats use **Signal `PQXDH` + Triple Ratchet** (formally machine-code verified in Lean 4 by AlphaProof Code, Nov 2026) and **PQ-MLS (RFC 9420)** with symmetric MAC authentication + Sealed Sender metadata hiding. Both parties have live cryptographic certainty of who spoke, yet exported transcripts are mathematically deniable.
- **Deniable Decoy Chambers (Canetti–Dwork–Naor–Ostrovsky, CRYPTO 1997):** Unallocated disk space on both Home Node and Personal Token is pre-filled with hardware TRNG white noise; hidden Tier-0 volumes are statistically indistinguishable from unused noise, enabling plausible decoy unlocking under duress.

---

## 3. The 3-Tier Sovereign AI Compute Ladder ("Private Intelligence Over Your Soul")

Storage encryption is solved by PBEE; **AI inference over private memories** is the hardest systems problem in modern computing. Vahren resolves it with a **three-tier compute ladder** that routes every query to the *most local, lowest-exposure tier* capable of answering it — automatically and invisibly.

```mermaid
flowchart LR
    Q["User Prompt / Reflection / Personal OS Query"] --> ROUTER["Local Privacy Router (Runs On-Device)"]

    ROUTER -->|"Tier 0: Everyday Memory, RAG, Voice, Journaling (Default ~80%)"| NPU["On-Device NPU (Phone / Laptop) — 100% Offline, Zero Bytes Leave Device"]
    ROUTER -->|"Tier 1: Deep Life Synthesis, Overnight Indexing, 30B-70B Models (~15%)"| HOME["Home Sanctuary Node (Local GPU/Unified RAM) — Inside Physical Home"]
    ROUTER -->|"Tier 2: Optional Frontier 400B+ Reasoning Burst (~5%, Explicit Badge)"| OHTTP["Independent 3rd-Party OHTTP Relay -> Attested Confidential GPU Enclave"]
```

### Tier 0 — On-Device Local NPU (Zero Network Exposure)
- Local quantized 3B–12B models + local vector/graph embeddings run directly on Apple Neural Engine / Snapdragon / Desktop NPU.
- Handles voice transcription, daily journaling companion, local semantic search across your entire Personal Cloud OS, and prompt redaction/context minimization. **Zero bytes ever touch a network interface.**

### Tier 1 — The Plug-and-Play Home Sanctuary Node (Sovereign Edge Appliance)
- **Phase 1 (Launch — Software-First BYO Home Node):** A single-click reproducible OS image / container stack for any existing Apple Silicon Mac Mini, mini-PC, or Linux/Raspberry Pi node — auto-paired via short-range QR/UWB with **zero port-forwarding, zero dynamic DNS, and zero Linux admin**, connected remotely via **Triple-Hybrid QUIC / Iroh P2P hole-punching** (falling back to blind encrypted relays only behind symmetric NAT).
- **Phase 2 (Custom Hardware — The Vahren Cube):** Silent fanless desk appliance built around:
  - **OpenTitan** open-source silicon Root of Trust (eliminating blind vendor trust in closed management engines like Intel ME / AMD PSP).
  - **SRAM PUF** key sealing (root sealing key exists *only* as silicon startup physics while powered; zero raw key stored in flash).
  - **RAID-1 Mirrored NVMe** (instant hardware-failure resilience) + unified-memory AI accelerator running local 30B–70B quantized models overnight over your Soul Graph.
  - **FIPS 140-3 Level 3/4 Active Tamper-Zeroizing Root Module** (Pro Edition): fine-pitch conductive tamper mesh + voltage/thermal/light sensors that trigger microsecond zeroization of volatile keys and PUF lockout upon physical probing or case breach — the classical hardware realization of *"measuring it destroys it."*

### Tier 2 — Verifiable Confidential Cloud Enclave (Frontier AI Burst)
When a user explicitly requests frontier-class reasoning exceeding local hardware capacity (e.g., complex medical research synthesis, multi-document legal review, heavy coding):

```mermaid
sequenceDiagram
    participant U as User Device (Local Context Minimizer)
    participant L as Public Binary Transparency Log (SLH-DSA Signed)
    participant R as Independent OHTTP Relay (Sees IP, Never Prompt)
    participant E as Confidential GPU Enclave (Intel TDX / AMD SEV-SNP + NVIDIA CC)

    U->>L: 1. Fetch reproducible build hashes & valid hardware cert roots
    U->>R: 2. Request Attestation Quote (OHTTP encapsulated)
    R->>E: 3. Forward anonymous attestation challenge
    E-->>R: 4. Signed CPU TEE Quote + NVIDIA GPU Attestation + Ephemeral Pubkey
    R-->>U: 5. Relay returns attestation bundle
    U->>U: 6. Verify hardware signatures + exact image hash match in Public Log
    U->>U: 7. Strip PII locally; encrypt minimal prompt + Blind Privacy Pass Token to Enclave Pubkey
    U->>R: 8. Send OHTTP request (Relay sees IP, cannot read prompt or token)
    R->>E: 9. Forward encrypted payload (Enclave sees prompt + anonymous token, NEVER IP or Identity)
    E->>E: 10. Decrypt inside hardware-encrypted CPU/GPU RAM; run stateless inference (Zero Disk / Zero Logs)
    E-->>R: 11. Return encrypted response; zeroize session RAM & GPU HBM immediately
    R-->>U: 12. User decrypts response locally and merges into private Soul Graph
```

#### Five Ways Vahren's Tier-2 Enclave Surpasses Closed Consumer Clouds (Including Apple PCC)
1. **100% Open-Source & Reproducibly Built Enclave Image:** Anyone on earth can compile the exact OS, inference engine, and attestation stack from public source and confirm its SHA3-256 measurement matches the hash attested by the live TEE hardware.
2. **Multi-Vendor Silicon Heterogeneity:** Runs across both **Intel TDX + NVIDIA H100/Blackwell Confidential Computing** and **AMD SEV-SNP + Confidential GPU** pools (plus Swiss/Icelandic colocation) so no single silicon vendor holds a global monopoly over trust.
3. **Mandatory Independent OHTTP Relay Separation:** The OHTTP Relay is operated by an *independent legal entity* (e.g., an external non-profit or privacy partner under separate jurisdiction from the GPU enclave host), mathematically preventing IP-to-prompt correlation without collusion across independent organizations.
4. **Unlinkable Anonymous Compute Credits:** The enclave validates payment strictly via an unblinded **RFC 9576 Privacy Pass / KVAC token** (Layer 5), ensuring zero billing identity ever reaches the inference node.
5. **Local Context Minimization:** Before bursting to Tier 2, the local Tier-0/Tier-1 model optionally abstracts/pseudonymizes real names and sensitive identifiers locally and re-hydrates them after the encrypted answer returns.

---

## 4. Anti-Backdoor Supply Chain & Formal Verification

The most realistic insider or state-coercion threat against any E2EE product is a **targeted silent software update** pushed to one user's phone or Home Node. Vahren neutralizes this completely:

1. **Bit-for-Bit Reproducible Builds:** Every mobile app, desktop app, Home Node OS image, OpenTitan firmware binary, and Tier-2 Confidential GPU container builds deterministically across independent third-party builder nodes.
2. **M-of-N `SLH-DSA` Threshold Release Signing:** Production releases require cryptographic signatures from **at least 5 of 7 independent keys** split across Vahren Operations engineering, the Swiss *Stiftung*, and external Trust Protector cryptographers. No coerced executive or rogue engineer can sign a release unilaterally.
3. **Mandatory Append-Only Binary Transparency Log:** Before any Vahren client installs an update or trusts a Tier-2 enclave, it verifies a cryptographic inclusion proof in a public, witness-cosigned **Binary Transparency Log** (Sigstore/Trillian model). Targeted one-user backdoors become mathematically impossible to execute silently.
4. **Machine-Checked Core Cryptography (Lean 4):** Leveraging the post-2026 formal verification revolution demonstrated by DeepMind's AlphaProof Code verification of `libsignal`, Vahren commits grant funding via the Swiss *Stiftung* to maintain **machine-checked Lean 4 proofs** of its PBEE presence-splitting state machine, Triple-Hybrid key schedule, and OHTTP attestation verifier.

---

## 5. Honest Quantum Boundary & Forward-Compatible Quantum Interface (2027–2035+)

Primary experimental literature (detailed in [our research report](../../research/ai-math-cryptography-and-observer-dependent-data.md)) establishes a sober engineering boundary for 2026:
- **Quantum memory coherence today** reaches >1 millisecond in 2D superconducting transmons (*Nature*, Nov 2025), >10 minutes in trapped ions, 1 hour in optical AFC memories, and 6 to >18 hours in liquid-helium rare-earth nuclear-spin crystals — **not years-long consumer pocket storage**.
- Therefore, **PBEE delivers AI-proof information-theoretic immunity and PUF/FIPS-4 observer-effect physics on classical silicon TODAY**, while abstracting Layer 3 behind three quantum-ready protocol traits so Vahren absorbs true quantum hardware seamlessly as it matures:

```rust
/// Forward-compatible Layer 3 Vault Sovereignty Traits
/// Phase 1-2 Implementation: Classical ITPS + Fuzzy Extractor + UWB + SRAM PUF + FIPS-4 Zeroization
/// Future Quantum Backend:   Certified Deletion + Unclonable Encryption + One-Shot Sigs + QPV
pub trait SovereignVaultBackend {
    type PresenceProof;      // Today: Fuzzy Extractor + UWB ToF  | Future: Bluhm-Christandl-Speelman QPV
    type EphemeralHandle;    // Pinned mlock() RAM view; auto-zeroizes on Drop or proximity loss
    type DeletionReceipt;    // Today: Share-shred + NVMe erase   | Future: Broadbent-Islam / Bartusek-Khurana Certified Deletion
    type OneShotToken;       // Today: Hardware monotonic counter | Future: Shmueli-Zhandry Standard-Model One-Shot Signature

    fn materialize(&self, proof: Self::PresenceProof) -> Result<Self::EphemeralHandle, TamperOrAbsenceError>;
    fn certified_delete(&mut self, chamber_id: ChamberId) -> Result<Self::DeletionReceipt, CryptoError>;
    fn issue_one_shot_capability(&self, scope: CapabilityScope) -> Result<Self::OneShotToken, CryptoError>;
}
```
