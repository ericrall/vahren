# Post-Quantum Cryptography (PQC) — Primary-Source State of the Field (December 2026)

**Prepared for:** Digital Sanctuary Architectural Design (Layer 3 — Sovereign Cryptographic & Enclave Architecture)  
**Date:** December 9, 2026  
**Epistemic Standard:** Primary sources only (NIST CSRC FIPS/SP/IR publications, ISO/IEC amendments, NSA/ONCD/CISA and BSI/ANSSI/EU advisories, IETF RFCs and active working-group drafts, arXiv preprints, IACR Cryptology ePrint Archive papers, and first-party protocol specifications).  
**Related Documents:** [Layer 3: Cryptographic & Enclave Architecture](../docs/blueprint/03-cryptographic-and-enclave-architecture.md) | [AI-Assisted Math & Late-2026 Cryptographic Shockwave](./ai-math-cryptography-and-observer-dependent-data.md)

---

## Executive Summary

By **December 2026**, Post-Quantum Cryptography (PQC) has crossed irreversibly from academic standardization into urgent, globally mandated infrastructure cutover—driven by the collision of three independent accelerations:

1. **Algorithms Dropped the Quantum Hardware Bar by 20x:** In May 2025, Google Quantum AI researcher Craig Gidney ([arXiv:2505.15917](https://arxiv.org/abs/2505.15917)) reduced the estimated resource cost of factoring RSA-2048 from **~20 million noisy physical qubits** (Gidney & Ekerå, 2021) to **fewer than 1 million noisy physical qubits** in under one week under the *exact same* $0.1\%$ gate-error assumptions. Meanwhile, 256-bit elliptic curves (`P-256`, `secp256k1`, `X25519`) require even *fewer* logical qubits (~2,124–2,330 logical qubits; Roetteler et al., 2017; Häner et al., 2020) than RSA-2048. While 2024–2026 hardware breakthroughs—Google **Willow** crossing below the surface-code threshold (*Nature*, Dec 2024), Harvard/QuEra neutral-atom logical magic-state distillation, Quantinuum **Helios** GPU-decoded qLDPC qubits, and IBM's **Gross Code / Starling** blueprint—still remain orders of magnitude shy of a Cryptographically Relevant Quantum Computer (CRQC), **Harvest Now, Decrypt Later (HNDL)** and late-2026 **AI-assisted cryptanalysis** leave zero time to defer migration.
2. **The 2026 Standardization & Regulatory Map Is Now Locked In:**
   - **Core NIST FIPS Suite (Final, Aug 13, 2024):** **FIPS 203 (`ML-KEM`)**, **FIPS 204 (`ML-DSA`)**, and **FIPS 205 (`SLH-DSA`)** are finalized production standards, backed by **NIST SP 800-227** (KEM recommendations, Final Sept 2025) and **NIST SP 800-208** (stateful hash-based `LMS`/`XMSS`, Final Oct 2020). **FIPS 206 (`FN-DSA` / FALCON)** remains in draft development as of December 2026 due to floating-point discrete Gaussian sampling complexities, targeting final publication in late 2026–early 2027.
   - **Backup KEMs & International Diversity:** NIST selected code-based **HQC** as its Round 4 backup KEM in **NIST IR 8545** (March 11, 2025; draft FIPS targeting ~2027). In **June 2026**, **ISO/IEC 18033-2:2006/Amd 2:2026** formally standardized **ML-KEM**, unstructured-lattice **FrodoKEM**, and code-based **Classic McEliece**.
   - **Additional Digital Signatures & 2026 Cryptanalytic Tremors:** **NIST IR 8610** (May 14, 2026) advanced 9 candidates to Round 3 (`FAEST`, `HAWK`, `MAYO`, `MQOM`, `QR-UOV`, `SDitH`, `SNOVA`, `SQIsign`, `UOV`) and cut 5 (`CROSS`, `LESS`, `Mirath`, `PERK`, `RYDE`). Two months later, on **July 29, 2026**, **HAWK was withdrawn** after Anthropic researchers (`Claude Mythos Preview`) discovered a Galois-automorphism key-recovery attack—leaving **8 active Round 3 candidates**. In **August 2026**, Ghoshal, Ishai, Jain, and Sun ([ePrint 2026/1630](https://eprint.iacr.org/2026/1630)) published a classical quasipolynomial-time distinguisher for binary Goppa codes, prompting Germany's **BSI** (Oct 1, 2026) to advise against **Classic McEliece** for new deployments.
   - **Hard Federal & European Mandates:** **Executive Order 14412** (June 22, 2026), **OMB M-26-15** (June 24, 2026), and finalized **NIST IR 8547** (Oct 27, 2026) lock in **2030 deprecation / 2035 disallowance** (with Dec 31, 2030 / Dec 31, 2031 hard federal High-Value Asset deadlines). **NSA CNSA 2.0** hits its first hard acquisition gate on **January 1, 2027**, reinforced by the urgent **December 2, 2026** ONCD/NSA/CISA advisory (`PP-26-4956`) following frontier AI lab classical-weakness disclosures, while the **EU Coordinated PQC Roadmap** (BSI, ANSSI, NL NCSC) mandates critical-infrastructure PQC by **end of 2030** and full completion by **2035**.
3. **Production Deployment & Structural Defense-in-Depth:** Key exchange has already transitioned broadly via **RFC 10024** (`X25519MLKEM768` across Chrome, Edge, Firefox, Safari, Cloudflare, OpenSSL 3.5+), **OpenSSH 10.0** (`mlkem768x25519-sha256` default), **IKEv2** (`RFC 9242` / `RFC 9370`), **Signal `PQXDH` + `SPQR` (Triple Ratchet)**, and **Apple `PQ3`**. Authentication bloat in X.509 certificate chains is being solved through **Merkle Tree Certificates (MTCs)** in the IETF **PLANTS** working group. Yet real-world side-channels (`KyberSlash`, FO-transform decapsulation leaks, `FN-DSA` FPU leaks) and 2026's structural cryptanalysis shocks against structured lattices and Goppa codes confirm the core architectural lesson of **Vahren's Layer 3**: *never entrust lifelong human privacy to any single algebraic assumption*—combine stateless hash-based roots (**`SLH-DSA`**), IND-CCA-bound **Triple-Hybrid KEMs** (`X25519 || ML-KEM-1024 || Physical PSK` with an **`HQC` / `FrodoKEM`** agility slot), **256-bit symmetric AEAD**, and **Information-Theoretic Presence Splitting (PBEE)**.

---

## Track 1: The Quantum Cryptanalytic Threat & Realistic Timelines (Through Dec 2026)

### 1.1 The Fundamental Asymmetry: Shor's Algorithm vs. Grover's Algorithm

Quantum computing does **not** break all cryptography equally. Its impact splits cleanly along algebraic structure:

| Cryptographic Class | Representative Primitives | Best Known Quantum Attack | Asymptotic Speedup | Post-Quantum Status |
| :--- | :--- | :--- | :--- | :--- |
| **Integer Factorization** | RSA-2048, RSA-3072, RSA-4096 | **Shor's Algorithm** (quantum Fourier transform period-finding; Shor, 1994/1997) | **Exponential** — $O((\log N)^2 \log\log N)$ quantum gates vs. sub-exponential classical GNFS | **Completely broken** once a CRQC exists. Increasing RSA key sizes to 8192+ bits is futile against polynomial scaling. |
| **Discrete Logarithm (Finite Fields & Elliptic Curves)** | DH, DSA, ECDH, ECDSA (`P-256`, `P-384`, `secp256k1`), Ed25519, X25519 | **Shor's Algorithm** (hidden subgroup problem over abelian groups) | **Exponential** — polynomial time $O(n^3 \log n)$ | **Completely broken**—and requires *fewer* logical qubits than RSA at equivalent classical strength. |
| **Symmetric Ciphers** | AES-128, AES-192, **AES-256**, **ChaCha20** | **Grover's Algorithm** (unstructured amplitude amplification; Grover, 1996) | **At most quadratic** — $O(2^{k/2})$ oracle queries (strictly optimal; Bennett et al., 1997) | **AES-256 and ChaCha20 remain secure** ($\ge 128$-bit post-quantum margin, and far stronger under realistic circuit-depth limits). |
| **Cryptographic Hash Functions** | SHA-256, SHA-384, SHA-512, **SHA3-256**, **SHAKE256**, **BLAKE3** | **Grover's Algorithm** (preimage: $O(2^{n/2})$) & **BHT / CNS** (collision: $O(2^{n/3})$ query / $O(2^{2n/5})$ realistic gate-depth cost) | **Quadratic (preimage) / Sub-quadratic realistic (collision)** | **256-bit hashes retain 128-bit preimage security**; **SHA-384 / SHA-512 / SHAKE256** (and BLAKE3 with 384/512-bit XOF digests when needed) preserve $\ge 128$-bit quantum collision resistance. |

#### Why Practical Grover Attacks on AES-256 Are Even Harder Than $2^{128}$
Textbook summaries state that Grover's algorithm halves symmetric key bits (AES-128 → 64-bit security; AES-256 → 128-bit security). Primary quantum resource analyses demonstrate that real-world quantum physics imposes a steep additional penalty:

- **NIST `MAXDEPTH` Constraint:** Grover's algorithm is inherently sequential: finding a $k$-bit key requires $\approx \frac{\pi}{4} 2^{k/2}$ *serial* oracle iterations. Because any physical quantum computer has finite gate speed and coherence time, NIST defines a maximum allowable sequential circuit depth **`MAXDEPTH`** ($2^{40}$, $2^{64}$, or $2^{96}$ logical gate layers—where even $2^{64}$ serial gates at $10\,\text{ns}$ per gate would take thousands of years).
- **Poor Parallel Scaling:** Splitting a Grover search across $m$ independent quantum computers reduces the per-machine depth by only $\sqrt{m}$, *not* $m$. Halving the runtime requires $4\times$ as many quantum computers, increasing total gate-cost overhead by $\sqrt{m}$.
- **Jaques, Naehrig, Roetteler, & Virdia (EUROCRYPT 2020, [ePrint 2019/1146](https://eprint.iacr.org/2019/1146)):** By synthesizing complete Q# depth-optimized Grover oracles for AES-128, AES-192, and AES-256 under NIST's `MAXDEPTH` bounds, Jaques et al. proved that even a full key search on **AES-128** requires immense spacetime volume (vastly exceeding naive $2^{64}$ estimates), while **AES-256** (and **ChaCha20** / **SHA3-256** / **BLAKE3**) remains thoroughly out of reach for any physically conceivable quantum computer. Doubling symmetric key size from 128 to 256 bits therefore neutralizes Grover's threat decisively.

---

### 1.2 Evolution of Fault-Tolerant Quantum Resource Estimates (2017–2026)

Over the past decade, quantum circuit and error-correction optimizations have slashed the physical hardware required to break RSA and ECC by more than an order of magnitude *without* waiting for better qubits:

| Target Primitive | Primary Paper & Year | Logical Qubits | Physical (Noisy) Qubits | Estimated Runtime | Core Algorithmic / QEC Innovations |
| :--- | :--- | :---: | :---: | :---: | :--- |
| **RSA-2048** | **Gidney & Ekerå** ([arXiv:1905.09749](https://arxiv.org/abs/1905.09749), *Quantum*, Apr 2021) | ~6,189 (incl. routing/ancillas) | **~20 million** | **~8 hours** | Windowed modular exponentiation, coset representation, Ekerå–Håstad discrete-log factoring ($10^{-3}$ physical gate error, $1\,\mu\text{s}$ surface-code cycle, $10\,\mu\text{s}$ reaction time). |
| **RSA-2048** | **Craig Gidney** ([arXiv:2505.15917](https://arxiv.org/abs/2505.15917), May 2025) | ~1,400–2,000 active (compact layout) | **< 1 million** (~20x drop!) | **< 1 week** | Three stacked breakthroughs under the *same* $0.1\%$ gate-error assumptions: (1) **approximate residue arithmetic** (Chevignard–Fouque–Schrottenloher, 2024), (2) **yoked surface codes** compressing idle logical memory (Gidney et al., 2023), and (3) **magic state cultivation** shrinking distillation factories (Gidney–Shutty–Jones, 2024). |
| **256-bit Prime ECC** (`P-256`, `secp256k1`) | **Roetteler, Naehrig, Svore, & Lauter** ([arXiv:1706.06752](https://arxiv.org/abs/1706.06752), ASIACRYPT 2017) | **$\le 2,330$** ($9n + 2\lceil\log_2 n\rceil + 10$) | ~Millions (surface code dependent) | Hours–days | First gate-level ECDLP circuits ($\approx 1.3 \times 10^{11}$ Toffoli gates); proved 256-bit ECC requires **far fewer logical qubits** than RSA-3072 (~6,144+ logical qubits). |
| **256-bit Prime ECC** (`P-256`, `secp256k1`) | **Häner, Jaques, Naehrig, Roetteler, & Soeken** ([arXiv:2001.09580](https://arxiv.org/abs/2001.09580), PQCrypto 2020) | **~2,124** (width-optimized) | Reduced spacetime footprint | Hours | Binary Euclidean modular inversion, windowed point addition, and T-depth trade-off optimizations. |

> [!IMPORTANT]
> **Why Elliptic-Curve Keys Fall *Before* RSA Keys:** A widespread engineering misconception assumes that because `ECDSA P-256` and `X25519` offer 128-bit classical security (matching RSA-3072), they are equally resilient to early quantum computers. In reality, an $n$-bit elliptic curve needs only $\approx 9n$ logical qubits (~2,124–2,330 for 256-bit curves), whereas RSA-3072 requires $>6,000$ logical qubits under standard modular arithmetic. Early fault-tolerant quantum computers will break **256-bit ECC before RSA-3072**.

---

### 1.3 Fault-Tolerant Quantum Hardware (2024–2026) vs. Why Migration Cannot Wait

Between December 2024 and December 2026, experimental quantum hardware crossed a historic physics inflection point—moving from noisy intermediate-scale quantum (NISQ) demonstrations to genuine **below-threshold quantum error correction (QEC)** and **high-rate qLDPC architectures**:

- **Google Quantum AI — Willow ([arXiv:2408.13687](https://arxiv.org/abs/2408.13687), *Nature*, Dec 2024):** First superconducting 2D surface code operating decisively **below the fault-tolerance threshold**. On the 105-qubit Willow chip (101 physical qubits for a distance-7 code), increasing code distance exponentially suppressed logical errors by $\Lambda = 2.14 \pm 0.02$ per step, reaching a logical error rate of **$0.143\%$ per cycle**, a logical memory lifetime of **$291\,\mu\text{s}$** ($2.4\times$ the best individual physical qubit's $119\,\mu\text{s}$), and **$63\,\mu\text{s}$ real-time decoding**. Crucially, distance-29 repetition tests also exposed an empirical **correlated error floor** (cosmic-ray / substrate bursts roughly once per hour, $\sim 1$ per $3 \times 10^9$ cycles) that hardware engineers must suppress before deep cryptographic runs are viable.
- **Harvard / MIT / QuEra (Neutral-Atom Arrays, 2024–2026):** Reconfigurable rubidium arrays trapped in optical tweezers demonstrated logical entanglement across dozens of logical qubits, mid-circuit qubit reuse, the **first experimental magic state distillation on logical qubits**, and parallel atom shuttling enabling high-rate **quantum Low-Density Parity-Check (qLDPC)** codes with sharply lower physical-to-logical ratios.
- **Quantinuum — Helios (Trapped Ions, 2025–2026):** Demonstrated real-time GPU-accelerated decoding (belief propagation + ordered-statistics decoding over NVQLink to NVIDIA Grace Hopper) on constant-rate qLDPC codes and record logical gate fidelities reaching **$99.9995\%$** (~$5 \times 10^{-6}$ logical error rate), advancing toward Quantinuum's 2029 fault-tolerant *Apollo* target.
- **IBM Quantum — "Gross Code" & Starling Roadmap (2025–2026):** Replaced the ~1,000:1 physical-qubit tax of surface codes with **bivariate bicycle qLDPC codes**—specifically the `[[144, 12, 12]]` gross code and `[[288, 12, 18]]` two-gross code encoding 12 logical qubits per compact physical block—anchoring IBM's roadmap toward its 2029 fault-tolerant *Starling* system.

#### The Honest Boundary vs. Immediate Urgency
**Reality Check (Dec 2026):** Despite real QEC breakthroughs, today's systems operate on tens to low hundreds of physical qubits (or a few dozen logical qubits at short circuit depth). Reaching Gidney's **<1 million noisy qubits** (or an equivalent high-rate qLDPC architecture running billions of logical Toffoli gates with real-time decoding and sub-$10^{-10}$ logical error floors) still requires multi-year scaling breakthroughs.

**Yet delaying PQC migration is catastrophic for two compounding reasons:**
1. **Harvest Now, Decrypt Later (HNDL) & Mosca's Inequality:** If sensitive data requires confidentiality for $X$ years (e.g., 20–70 years for personal journals, medical/legal records, state secrets) and migrating complex global infrastructure takes $Y$ years (typically 5–10 years), then whenever $X + Y > Z$ (time until a CRQC arrives), **adversaries capturing encrypted traffic today have already defeated your confidentiality**.
2. **Late-2026 AI-Assisted Cryptanalytic Acceleration:** As documented in our companion primary-source dossier ([ai-math-cryptography-and-observer-dependent-data.md](./ai-math-cryptography-and-observer-dependent-data.md)), 2026 revealed a second, non-quantum clock: **frontier AI theorem provers**. Between July and December 2026, AI-assisted mathematical discovery broke NIST Round 3 candidate **HAWK** (July 28–29, 2026), produced a 283-page Lean 4–checked galactic quantum reduction on structured module lattices (Anthropic, Nov 30, 2026), triggered an urgent **ONCD/NSA/CISA** PQC advisory (`PP-26-4956`, Dec 2, 2026) and **Chrome/Edge's** emergency March 15, 2027 distrust of `ECDSA P-256` CA certificates (Dec 3–4, 2026), and culminated in **Anthropic and OpenAI's December 5, 2026 joint disclosure** that frontier models at both labs independently uncovered preexisting mathematical weaknesses in classical internet cryptography. Classical asymmetric cryptography is now squeezed from *both* quantum hardware and AI-driven classical mathematics.

---

## Track 2: Complete NIST & International PQC Standardization Map (As of Dec 2026)

### 2.1 NIST Core FIPS Standards & Exact Parameter Byte Sizes

On **August 13, 2024**, NIST published its first three finalized Post-Quantum Cryptography Federal Information Processing Standards (**FIPS 203**, **FIPS 204**, and **FIPS 205**). A fourth core standard (**FIPS 206 / `FN-DSA`**) remains in draft development as of December 2026.

#### Table 2.1 — FIPS 203: `ML-KEM` (Module-Lattice-Based KEM, derived from CRYSTALS-Kyber; Final Aug 13, 2024)

| Parameter Set | NIST Security Category | Encapsulation Key (`ek`, Public) | Decapsulation Key (`dk`, Private) | Ciphertext (`c`) | Shared Secret (`K`) | Primary Deployment Role |
| :--- | :---: | :---: | :---: | :---: | :---: | :--- |
| **`ML-KEM-512`** | Category 1 (~AES-128) | 800 bytes | 1,632 bytes | 768 bytes | 32 bytes | Constrained / embedded devices |
| **`ML-KEM-768`** | Category 3 (~AES-192) | 1,184 bytes | 2,400 bytes | 1,088 bytes | 32 bytes | **Global web default** (TLS 1.3 `X25519MLKEM768`, OpenSSH 10.0) |
| **`ML-KEM-1024`** | Category 5 (~AES-256) | 1,568 bytes | 3,168 bytes | 1,568 bytes | 32 bytes | **NSA CNSA 2.0 mandated**; Vahren Layer 3 |

#### Table 2.2 — FIPS 204: `ML-DSA` (Module-Lattice-Based Digital Signature Algorithm, derived from CRYSTALS-Dilithium; Final Aug 13, 2024)

| Parameter Set | NIST Security Category | Public Key (`pk`) | Private Key (`sk`) | Signature Size | Primary Deployment Role |
| :--- | :---: | :---: | :---: | :---: | :--- |
| **`ML-DSA-44`** | Category 2 (~SHA-256 collision) | 1,312 bytes | 2,560 bytes | 2,420 bytes | Lightweight general signing |
| **`ML-DSA-65`** | Category 3 (~AES-192) | 1,952 bytes | 4,032 bytes | 3,309 bytes | Recommended general-purpose enterprise / PKI signing |
| **`ML-DSA-87`** | Category 5 (~AES-256) | 2,592 bytes | 4,896 bytes | 4,627 bytes | **NSA CNSA 2.0 mandated** high-assurance signing |

#### Table 2.3 — FIPS 205: `SLH-DSA` (Stateless Hash-Based Digital Signature Algorithm, derived from SPHINCS+; Final Aug 13, 2024)

FIPS 205 defines **12 parameter sets** across two underlying hash families (**`SHA2`** and **`SHAKE`**), three security categories (**128, 192, 256**), and two optimization profiles (**`s`** = smaller signatures / slower signing; **`f`** = faster signing / larger signatures). Key sizes are identical across `SHA2` and `SHAKE` variants (`pk` = $2n$ bytes; `sk` = $4n$ bytes):

| Parameter Set Family (`*` = `SHA2` or `SHAKE`) | NIST Security Category | Public Key (`pk`) | Private Key (`sk`) | Signature Size (`s` — Small) | Signature Size (`f` — Fast) |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **`SLH-DSA-*-128s` / `128f`** | Category 1 (~AES-128) | 32 bytes | 64 bytes | 7,856 bytes | 17,088 bytes |
| **`SLH-DSA-*-192s` / `192f`** | Category 3 (~AES-192) | 48 bytes | 96 bytes | 16,224 bytes | 35,664 bytes |
| **`SLH-DSA-*-256s` / `256f`** | Category 5 (~AES-256) | 64 bytes | 128 bytes | 29,792 bytes | 49,856 bytes |

- **Why `SLH-DSA` Is Uniquely Conservative:** Unlike `ML-DSA` and `FN-DSA`, `SLH-DSA` relies on **zero algebraic trapdoors**—no lattices, no rings, no error-correcting codes, no elliptic curves, and no multivariate polynomials. Its unforgeability reduces strictly to standard hash-function security properties (second-preimage resistance and PRF security of SHA-2 or SHAKE) combined with hyper-tree Merkle authentication paths and FORS few-time signatures. Even a complete mathematical collapse of all lattice assumptions leaves `SLH-DSA` completely unscathed.

#### Table 2.4 — Draft FIPS 206: `FN-DSA` (FFT over NTRU-Lattice-Based Digital Signature Algorithm, derived from FALCON)

| Parameter Set | NIST Security Category | Public Key (`pk`) | Private Key (`sk`) | Signature Size (Avg.) | Dec 2026 Standardization Status |
| :--- | :---: | :---: | :---: | :---: | :--- |
| **`FN-DSA-512`** | Category 1 (~AES-128) | 897 bytes | 1,281 bytes | ~666 bytes | **Draft / In Development** (draft submitted/previewed Sept 2025; final publication targeted late 2026–early 2027) |
| **`FN-DSA-1024`** | Category 5 (~AES-256) | 1,793 bytes | 2,305 bytes | ~1,280 bytes | **Draft / In Development** |

- **Why FIPS 206 Lagged FIPS 203–205:** `FN-DSA` delivers the smallest combined key-plus-signature footprint of any NIST-selected signature scheme—ideal for bandwidth-constrained protocols like DNSSEC or certificate chains. However, its key generation and signing rely on **Fast Fourier Sampling over NTRU lattices** requiring double-precision **floating-point arithmetic (IEEE 754)** and LDL-tree discrete Gaussian sampling. Achieving strict constant-time execution across heterogeneous CPUs and deterministic Known Answer Tests (KATs) despite platform floating-point rounding differences proved vastly harder than integer-only `ML-DSA`. Crucially, **verification uses integer-only arithmetic**, making `FN-DSA` fast and safe to verify once finalized.

---

### 2.2 NIST Round 4 Backup KEM (HQC) & ISO/IEC PQC Standardization (2025–2026)

Because `ML-KEM` relies on structured module lattices, NIST ran a dedicated Fourth Round solely to standardize a **non-lattice backup KEM** providing mathematical diversity:

- **NIST IR 8545 (Published March 11, 2025 — *Status Report on the Fourth Round*):** NIST selected **HQC (Hamming Quasi-Cyclic)** as its sole Round 4 KEM for standardization, targeting a dedicated draft FIPS for public review in 2026 and final FIPS publication around **2027**.
  - **HQC Parameter Sizes (NIST IR 8545 / HQC spec):**
    - **`HQC-128`** (Cat 1): `ek` = 2,241–2,249 B | `ct` = 4,433–4,497 B | `dk` ≈ 2,321 B *(minor byte differences reflect salt/seed serialization refinements during FIPS drafting)*
    - **`HQC-192`** (Cat 3): `ek` = 4,514–4,522 B | `ct` = 8,978–9,042 B | `dk` ≈ 4,602 B
    - **`HQC-256`** (Cat 5): `ek` = 7,237–7,245 B | `ct` = 14,421 B | `dk` ≈ 7,333 B
  - **Why NIST Passed on BIKE, Classic McEliece, and SIKE:** **SIKE** was eliminated after Castryck and Decru ([ePrint 2022/975](https://eprint.iacr.org/2022/975)) broke it in ~1 hour on a single classical core. **BIKE** lost to HQC primarily because HQC features a cleaner, rigorously bounded **Decryption Failure Rate (DFR)** analysis without requiring tricky iterative bit-flipping decoder bounds, alongside balanced performance. **Classic McEliece** was passed over by NIST *not* for lack of security at the time, but because its **255 KB to 1.36 MB public keys** are prohibitive for general internet protocols like TLS.
- **ISO/IEC 18033-2:2006/Amd 2:2026 (Published June 2026):** In a pivotal divergence from NIST's single-lattice KEM focus, ISO/IEC formally standardized **three** post-quantum KEMs in June 2026:
  1. **`ML-KEM`** (structured module lattice)
  2. **`FrodoKEM`** (conservative *unstructured* plain LWE — `FrodoKEM-640/976/1344`: `pk` = 9,616 / 15,632 / 21,520 B; `ct` = 9,752 / 15,792 / 21,696 B; championed by BSI and ANSSI as hedge against ring/module structure attacks)
  3. **`Classic McEliece`** (binary Goppa codes — `mceliece348864` through `8192128`: `pk` = 261,120 B to 1,357,824 B; tiny `ct` = 96 B to 208 B)
- **The August–October 2026 Classic McEliece Shock:** Just two months after ISO/IEC publication, Ashrujit Ghoshal, Yuval Ishai, Aayush Jain, and Nuozhou Sun published *"Quasipolynomial Cryptanalysis of the McEliece Cryptosystem (or: PIR Meets McEliece)"* ([ePrint 2026/1630](https://eprint.iacr.org/2026/1630), Aug 2026), introducing a classical $n^{O(\log n)}$ distinguisher for binary Goppa codes derived from Private Information Retrieval (PIR) polynomial/multiplicity methods plus a heuristic decryption framework. Although concrete costs on NIST/ISO parameter sets remain higher than generic Information Set Decoding (ISD)—meaning no practical break exists—Germany's **BSI** issued an advisory on **October 1, 2026** recommending **against Classic McEliece for new cryptographic designs** (while confirming existing BSI-mandated hybrid deployments retain full classical security).

---

### 2.3 NIST Additional Digital Signatures On-Ramp (2024–2026)

Recognizing that NIST's primary signature suite (`ML-DSA`, `FN-DSA`) relies heavily on structured lattices while hash-based `SLH-DSA` produces 7.8–49.8 KB signatures, NIST launched an on-ramp for **fast, short, non-lattice digital signatures**:

- **Round 2 (NISTIR 8528, October 2024):** Narrowed 40 Round 1 submissions to **14 Round 2 candidates**: `CROSS`, `FAEST`, `HAWK`, `LESS`, `MAYO`, `Mirath`, `MQOM`, `PERK`, `QR-UOV`, `RYDE`, `SDitH`, `SNOVA`, `SQIsign`, and `UOV`.
- **Round 3 (NISTIR 8610, Published May 14, 2026):** Eliminated 5 candidates (`CROSS`, `LESS`, `Mirath`, `PERK`, `RYDE`) and advanced **9 candidates** into Round 3 across four families:
  - *Multivariate (4):* **`MAYO`**, **`SNOVA`**, **`UOV`**, **`QR-UOV`**
  - *MPC-in-the-Head / VOLE-in-the-Head (3):* **`FAEST`**, **`MQOM`**, **`SDitH`**
  - *Isogeny-Based (1):* **`SQIsign`**
  - *Lattice — Module-LIP (1):* **`HAWK`**
- **July 29, 2026 — AI-Assisted Collapse and Withdrawal of `HAWK`:** On July 28, 2026, Anthropic researchers disclosed a key-recovery attack on `HAWK` developed with **Claude Mythos Preview**, exploiting an overlooked Galois automorphism in HAWK's cyclotomic lattice structure to halve the effective SVP dimension ($n/2 + 1$) and break `HAWK-256` end-to-end in hours. Because re-parameterizing would make HAWK non-competitive, the HAWK team **formally withdrew from Round 3 on July 29, 2026**, leaving **8 active Round 3 candidates** entering 2027. Meanwhile, ongoing 2025–2026 cryptanalysis (MinRank / exterior-algebra wedge attacks) continues to scrutinize `MAYO` and `SNOVA`, though NIST retained all four multivariate schemes for their compact signature profiles.

---

### 2.4 Stateful Hash-Based Signatures (`NIST SP 800-208`)

Published as final on **October 29, 2020**, **NIST SP 800-208** standardizes two stateful hash-based signature schemes:
- **`LMS` / `HSS`** (Leighton–Micali Signature / Hierarchical Signature System, RFC 8554)
- **`XMSS` / `XMSS^MT`** (eXtended Merkle Signature Scheme / Multi-Tree, RFC 8391)

Both schemes offer tiny keys, small-to-moderate signatures (~2.5–4.5 KB), blazing verification speed, and hash-only security—making them the **NSA CNSA 2.0 mandate for firmware, secure boot, and software-update signing**. However, they carry a **catastrophic operational footgun**: every signature consumes a one-time Merkle leaf index that **must never be reused**. Cloning a VM, restoring an HSM backup, or experiencing an unsynchronized crash rollback that reuses a single index permanently leaks enough one-time key material to forge arbitrary future signatures. SP 800-208 strictly requires hardware-enforced monotonic state management inside dedicated FIPS 140-3 HSMs; general-purpose, distributed, or cloud-replicated signing must use stateless **`SLH-DSA`** (FIPS 205) or **`ML-DSA`** (FIPS 204).

---

### 2.5 Official Global PQC Transition Mandates & Timelines (As of Dec 2026)

```mermaid
flowchart LR
    M1["Aug 2024: NIST FIPS 203, 204, 205 Final"] --> M2["Mar 2025: NIST IR 8545 Selects HQC | Sep 2025: SP 800-227 Final"]
    M2 --> M3["May-Jun 2026: IR 8610 R3 + ISO 18033-2 Amd 2 + EO 14412 & OMB M-26-15"]
    M3 --> M4["Oct-Dec 2026: IR 8547 Final + NSA PP-26-4956 + EU National Strategies"]
    M4 --> M5["Jan-Mar 2027: CNSA 2.0 New Acquisition Gate + Chrome P-256 CA Cutoff"]
    M5 --> M6["End 2030: NIST Deprecation + EO 14412 KEM + EU Critical Infra + CNSA Legacy Exit"]
    M6 --> M7["End 2031: EO 14412 Sigs + CNSA Baseline + BSI Classical KEM Sunset"]
    M7 --> M8["2033-2035: CNSA 2.0 Cloud/OS 2033 -> Global Disallowance & Completion 2035"]
```

| Authority / Standard | Publication & Status (Dec 2026) | Key Deadlines & Transition Rules | Approved / Preferred Algorithms |
| :--- | :--- | :--- | :--- |
| **NIST SP 800-227** | **Final** (September 2025) | Normative specification for KEM integration, validation, decapsulation error handling, and hybrid key derivation. | `ML-KEM` (FIPS 203), future `HQC` FIPS |
| **U.S. EO 14412 & OMB M-26-15** | **Issued** (June 22 & June 24, 2026) | Binding federal High-Value Asset (HVA) cutoffs: **Dec 31, 2030** (PQC key establishment), **Dec 31, 2031** (PQC digital signatures); mandatory FAR contractor clauses & OMB Migration Plans (submitted Oct 2026). | NIST FIPS 203, 204, 205 |
| **NIST IR 8547** (*Transition to PQC Standards*) | **Final** (Approved Oct 21, 2026; released Oct 27, 2026) | Quantum-vulnerable public-key crypto (RSA, ECDSA, EdDSA, DH/ECDH) **deprecated after 2030**, **disallowed after 2035**; explicitly harmonizes with EO 14412 HVA deadlines and approves hybrid transition schemes. | `ML-KEM`, `ML-DSA`, `SLH-DSA`, `LMS`/`XMSS` (specialized), future `FN-DSA`/`HQC` |
| **NSA CNSA 2.0 + Dec 2, 2026 Advisory (`PP-26-4956`)** | **Active Mandate** (FAQ updated Jan 2025; urgent advisory **Dec 2, 2026**) | **Jan 1, 2027:** mandatory for new NSS acquisitions; **Dec 31, 2030:** legacy un-upgradable hardware exit + networking/firmware exclusive; **Dec 31, 2031:** operational NSS baseline; **2033:** browsers/OS/cloud; **2035:** 100% NSM-10 completion. Dec 2, 2026 ONCD/NSA/CISA advisory urges *immediate* CA, TLS, code-signing, and hardware RoT upgrades. | **Pure PQC preferred:** `ML-KEM-1024`, `ML-DSA-87`, `LMS`/`XMSS`, `AES-256`, `SHA-384`/`SHA-512` |
| **EU Coordinated PQC Roadmap** (NIS Coop. Group: **BSI, ANSSI, NL NCSC**) | **Active** (2025 roadmap + 2026 NIS2/CRA alignment `COM(2026)13`) | **End of 2026:** national strategies, inventories, pilots; **End of 2030:** high-risk & critical infrastructure (NIS2) fully migrated; **2035:** full broad completion. **BSI TR-02102-1 (2026-01):** classical-only KEMs sunset after Dec 31, 2031; classical-only signatures after Dec 31, 2035. | **Hybrid mandatory/strongly preferred:** `ML-KEM`, `FrodoKEM` (ISO 2026), `ML-DSA`, `SLH-DSA` *(BSI advised against Classic McEliece for new designs on Oct 1, 2026)* |
| **UK NCSC** | **Active Guidance** (2025–2026) | Discovery/planning through 2028; high-priority system migrations by **2031**; complete transition by **2035**. | NIST FIPS 203–205; supports hybrid deployment during transition |

---

## Track 3: Comparing the Five PQC Mathematical Families (Security vs. Performance vs. Structural Risk)

Not all post-quantum algorithms carry equal exposure to sudden mathematical breakthroughs. Guided by Ian Cassels' **"math-to-muddle" ratio** (see [ai-math-cryptography-and-observer-dependent-data.md](./ai-math-cryptography-and-observer-dependent-data.md)), the five post-quantum families trade off **wire efficiency and speed** against **algebraic attack surface**:

### Master Comparison of the Five PQC Families (NIST Level 1 / Baseline Benchmarks Unless Noted)

| Mathematical Family | Key Representatives (2026 Status) | Core Hardness Assumption | Representative Sizes (Level 1 / Baseline) | Performance Profile | Algebraic / Structural Risk (Dec 2026 Assessment) |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **1A. Structured Lattices** | `ML-KEM` (FIPS 203), `ML-DSA` (FIPS 204), `FN-DSA` (Draft FIPS 206); ~~`HAWK`~~ *(withdrawn Jul 2026)* | Module-LWE, Module-SIS, NTRU; *(Module-LIP broken in HAWK)* | **KEM (`ML-KEM-768`, L3):** `ek` 1,184 B, `ct` 1,088 B<br>**Sig (`ML-DSA-65`, L3):** `pk` 1,952 B, `sig` 3,309 B<br>**Sig (`FN-DSA-512`, L1):** `pk` 897 B, `sig` ~666 B | **Fastest & most balanced** (microseconds via NTT $O(n \log n)$); ideal for TLS/SSH/messaging. | **Medium–Elevated.** Ring/module symmetries enable fast NTTs but expose algebraic structure: **HAWK** collapsed via a Galois automorphism (Jul 2026), and Anthropic found a galactic quantum module-lattice algorithm (Nov 30, 2026; $>2^{1000}$ ops, non-practical). |
| **1B. Unstructured Lattices** | **`FrodoKEM`** (ISO/IEC 18033-2:2026) | Plain Learning With Errors (LWE) over unstructured matrices | **`FrodoKEM-640` (L1):** `pk` 9,616 B, `ct` 9,752 B<br>**`FrodoKEM-1344` (L5):** `pk` 21,520 B, `ct` 21,696 B | Moderate CPU ($O(n^2)$ matrix products); ~8–14x larger bandwidth than `ML-KEM`. | **Low.** Worst-case-to-average-case reductions hold with zero ring/module symmetry; untouched by July and November 2026 structured-lattice attacks. |
| **2. Error-Correcting Codes** | **`HQC`** (NIST IR 8545 backup KEM), **`Classic McEliece`** (ISO/IEC 18033-2:2026), `BIKE` | Quasi-cyclic syndrome decoding (HQC); Hidden binary Goppa code decoding (McEliece) | **`HQC-128` (L1):** `pk` ~2,241 B, `ct` ~4,433 B<br>**`mceliece348864` (L1):** `pk` 261,120 B, `ct` **96 B** | **McEliece:** tiny `ct`, blazing encap/decap, slow keygen & huge `pk`.<br>**HQC:** balanced speed & kilobyte keys/ct. | **Low–Medium (Nuanced in 2026).** Decoding random linear codes is NP-complete, providing true non-lattice diversity. However, Ghoshal et al. ([ePrint 2026/1630](https://eprint.iacr.org/2026/1630), Aug 2026) discovered a classical quasipolynomial distinguisher for binary Goppa codes (prompting BSI Oct 2026 caution on McEliece), whereas HQC relies on quasi-cyclic structure with explicit DFR proofs. |
| **3. Hash-Based Signatures** | **`SLH-DSA`** (FIPS 205, stateless), **`LMS` / `XMSS`** (SP 800-208, stateful) | Preimage, second-preimage, and PRF security of SHA-2 / SHAKE **only** | **`SLH-DSA-128s/f` (L1):** `pk` 32 B, `sig` 7,856 / 17,088 B<br>**`SLH-DSA-256s/f` (L5):** `pk` 64 B, `sig` 29,792 / 49,856 B | Tiny keys; slow signing & large signatures (stateless); fast & compact but stateful (`LMS`/`XMSS`). | **Lowest (Gold Standard Conservatism).** Zero algebraic trapdoors—pure "muddle." Structurally immune to Shor, algebraic geometry, and AI theorem-discovery shortcuts. Only risk is operational state-reuse in `LMS`/`XMSS` (eliminated in `SLH-DSA`). |
| **4. Multivariate Quadratic (MQ)** | **`UOV`**, **`QR-UOV`**, **`MAYO`**, **`SNOVA`** (NIST R3); ~~`Rainbow`~~ *(broken 2022)* | Solving systems of multivariate quadratic polynomials over finite fields (MQ / UOV / MinRank) | **`UOV` (L1):** `pk` ~272 KB (~43–67 KB compressed), `sig` **96 B**<br>**`MAYO-1` (L1):** `pk` 1,420 B, `sig` 454 B<br>**`SNOVA-I` (L1):** `pk` 1,016 B, `sig` 248 B | **Ultra-tiny signatures** and very fast signing/verification; large-to-moderate public keys. | **High / Historically Checkered.** Multi-layer variants suffered repeated collapses—most dramatically Ward Beullens' laptop break of Round 3 finalist **Rainbow** in 53 hours ([ePrint 2022/214](https://eprint.iacr.org/2022/214), CRYPTO 2022). Single-layer UOV is 25+ years old, while compressed variants (`MAYO`, `SNOVA`) face active MinRank and exterior-algebra cryptanalysis. |
| **5A. Isogenies** | **`SQIsign`** (NIST R3 sole survivor); ~~`SIKE`~~ *(broken 2022)* | Endomorphism-ring / quaternion path-finding in supersingular elliptic-curve isogeny graphs | **`SQIsign` (L1):** `pk` 64–83 B, `sig` **148–200 B** *(dim-4: 139 B)* | **Smallest combined `pk + sig` in all of PQC**, but slow signing, complex math, hard constant-time code. | **Elevated.** **SIKE** collapsed overnight in 2022 via Castryck–Decru ([ePrint 2022/975](https://eprint.iacr.org/2022/975)) applying Ernst Kani's 1997 algebraic-geometry theorem. `SQIsign` avoids SIDH's auxiliary torsion points (blocking Castryck–Decru directly), yet remains mathematically young and structurally rich. |
| **5B. MPC-in-the-Head / VOLE-in-the-Head (ZK)** | **`FAEST`**, **`MQOM`**, **`SDitH`** (NIST R3); ~~`CROSS`, `LESS`, `Mirath`, `PERK`, `RYDE`~~ *(cut May 2026)* | Zero-knowledge proof of knowledge of AES key (`FAEST`), syndrome (`SDitH`), or random MQ solution (`MQOM`) | **`FAEST-128s/f` (L1):** `pk` 32 B, `sig` 4,506 / 5,924 B<br>**`MQOM` (L1):** `pk` 60–65 B, `sig` 2,916–3,280 B<br>**`SDitH` (L1):** `pk` ~120 B, `sig` 5,689–8,241 B | Tiny public keys; kilobyte signatures; moderate-to-high CPU signing/verification (much smaller than `SLH-DSA`). | **Low–Medium.** `FAEST` rests strictly on symmetric AES security (ultra-low math-to-muddle ratio, rivaling `SLH-DSA` with smaller signatures!); `SDitH` and `MQOM` rely on unstructured random instances with no trapdoors. Primary trade-off is verification latency vs. lattice signatures. |

### Deep Architectural Insights Across the Five Families
1. **The Structure-vs.-Efficiency Tax in Lattices:** Replacing an $n \times n$ random matrix (`FrodoKEM`) with a $k \times k$ matrix of cyclotomic ring polynomials (`ML-KEM` / `ML-DSA`, where $R_q = \mathbb{Z}_q[X]/(X^{256}+1)$) shrinks keys by $\sim 10\times$ and enables Number Theoretic Transforms (NTTs). Every major 2026 lattice cryptanalysis result—both the **practical withdrawal of `HAWK`** (Galois automorphism on cyclotomic module-LIP, July 2026) and **Anthropic's galactic quantum algorithm** on structured Module-LWE/SIS (Nov 30, 2026)—explicitly exploited that *extra ring/module structure*. Unstructured plain LWE (`FrodoKEM`) remained completely untouched.
2. **Even "1978 Conservatism" Has Hidden Structure:** For 48 years, Classic McEliece's hidden binary Goppa codes were viewed as the single most battle-hardened public-key assumption in post-quantum cryptography. Ghoshal et al.'s August 2026 PIR-inspired quasipolynomial distinguisher ([ePrint 2026/1630](https://eprint.iacr.org/2026/1630)) proved that *any* trapdoored algebraic code carries latent structural risk—validating both NIST's decision to standardize **HQC** (which avoids hidden Goppa generator matrices via explicit random quasi-cyclic codes + public Reed–Muller/Reed–Solomon decoding) and European mandates requiring **hybridization** even on conservative KEMs.
3. **Why Symmetric-Only Signatures (`SLH-DSA` & `FAEST`) Anchor Long-Term Roots of Trust:** Both **FIPS 205 (`SLH-DSA`)** and Round 3 contender **`FAEST`** (VOLE-in-the-Head over AES) eliminate algebraic trapdoors entirely. For infrequent, ultra-high-value signatures—root identities, warrant canaries, software release manifests, and transparency-log tree heads—where 8–50 KB signatures are negligible, **`SLH-DSA` is strictly superior in structural survivability** to every algebraic signature scheme.

---

## Track 4: Real-World Deployment, Hybrids, Side-Channels & Vahren Alignment

### 4.1 Production PQC Protocols Deployed in 2026

| Protocol Layer | 2026 Production Standard / Spec | Concrete Primitives & Mechanisms | Real-World Adoption & Bottlenecks Solved |
| :--- | :--- | :--- | :--- |
| **Web Transport (TLS 1.3 Key Agreement)** | **IETF RFC 10024** (Aug 2026, instantiating RFC 9954 hybrid framework; obsoletes early Kyber draft `0x6399`) | **`X25519MLKEM768`** (`0x11EC`, Recommended), `SecP256r1MLKEM768` (`0x11EB`), `SecP384r1MLKEM1024` (`0x11ED`) | Enabled by default in **Chrome (v131+)**, Edge, Firefox, Safari, **BoringSSL**, **Cloudflare** edge, AWS, Apple, and **OpenSSL 3.5+** (early 2025, closing the origin-server deployment gap). Majority of global human browser-to-edge HTTPS traffic is already PQ-protected against HNDL. |
| **Web PKI Authentication (Solving X.509 Bloat)** | **Merkle Tree Certificates (MTCs)** — IETF **PLANTS** WG (`draft-ietf-plants-merkle-tree-certs`, evolved from `draft-davidben-tls-merkle-tree-certs`) | CA publishes a public Merkle transparency tree of issued certs and signs only the compact tree head; TLS servers transmit lightweight **Merkle inclusion proofs** (a few hashes) instead of multi-kilobyte `ML-DSA` X.509 chains + multiple CT SCTs. | Endorsed by **Chrome** and **Apple** (Apple policy pairs MTCs with 7-day short-lived validity and FIPS 140-3 Level 3 operator HSMs). Eliminates the ~15–18 KB certificate chain bloat that overflows TCP IW10 and stalls QUIC handshakes. |
| **Secure Shell (SSH)** | **OpenSSH 9.9 / 10.0** | **`mlkem768x25519-sha256`** (hybrid `ML-KEM-768` + `X25519`) | Introduced in OpenSSH 9.9; promoted to the **default** key exchange in **OpenSSH 10.0** (with explicit client warnings when negotiating legacy classical-only exchanges). |
| **1:1 End-to-End Messaging** | **Signal `PQXDH` + `SPQR` (Triple Ratchet)** (Sept 2023 & Oct 2025; Dodis et al., [ePrint 2025/078](https://eprint.iacr.org/2025/078))<br>**Apple iMessage `PQ3`** (Feb 2024, iOS 17.4 / macOS 14.4) | **Signal:** `PQXDH` hybridizes the initial handshake (`X25519` + `ML-KEM-1024`), while **`SPQR`** (Sparse Post-Quantum Ratchet, Rust) chunks `ML-KEM` keys/ciphertexts with **erasure coding** across message headers in parallel with the classical Double Ratchet.<br>**Apple `PQ3`:** Hybridizes initial setup *and* executes periodic PQ rekeying (~every 50 messages), formally verified in Tamarin (USENIX Security 2025). | Closes the critical post-handshake gap: delivers continuous **post-quantum Forward Secrecy (FS)** and **Post-Compromise Security (PCS)** without per-message kilobyte bloat. DeepMind's **AlphaProof Code** (Nov 10, 2026) formally verified unmodified production `libsignal` v0.105.4 (`PQXDH` + Triple Ratchet) down to AArch64 machine code in ~6.5M lines of Lean 4. |
| **Group Messaging (`PQ-MLS`)** | **IETF `draft-ietf-mls-pq-ciphersuites`** (Mahy & Barnes, extending RFC 9420; submitted to IESG late 2026) | Hybrid (`X25519 + ML-KEM-768`, `P-384 + ML-KEM-1024`) and pure PQ (`ML-KEM-768 + ML-DSA-65`, `SHAKE256` KDF) TreeKEM ciphersuites | Brings scalable $O(\log N)$ group key agreement and continuous PCS to enterprise and federated post-quantum group messaging. |
| **IPsec & WireGuard VPNs** | **IKEv2:** **RFC 9242** (`IKE_INTERMEDIATE`) + **RFC 9370** (Multiple Key Exchanges)<br>**WireGuard:** **Rosenpass** companion protocol | **IKEv2:** Chains classical DH + up to 7 additional PQ KEM exchanges without UDP fragmentation failure (strongSwan, Cisco, Palo Alto).<br>**Rosenpass:** Out-of-band Rust daemon runs PQ KEMs (`Classic McEliece` / `ML-KEM`) and continuously injects fresh 256-bit secrets into WireGuard's native **`IKpsk1` PSK** slot. | Preserves WireGuard's minimal Noise state machine and 1-RTT packet sizes while adding continuous PQ forward secrecy. |

---

### 4.2 The Hybrid vs. Pure-PQC Agency Debate & Cryptographic KEM Combiners

A sharp strategic divide governs global PQC transition policy in 2026:

- **The Pure-PQC Camp (NSA CNSA 2.0):** NSA advises National Security Systems to migrate directly to **pure PQC** (`ML-KEM-1024`, `ML-DSA-87`, `LMS`/`XMSS`) rather than mandating classical+PQ hybrids permanently. Its rationale: dual stacks double code complexity, complicate FIPS 140-3 module validation, enlarge attack surfaces for side-channels and downgrade bugs, and prolong dependence on classical algorithms scheduled for disallowance anyway.
- **The Hybrid-First Camp (BSI Germany, ANSSI France, NL/UK NCSC, IETF):** European agencies and the IETF mandate or strongly prefer **PQ/Traditional (PQ/T) hybrids** throughout the transition window. Their rationale—directly vindicated in 2026 by the **HAWK withdrawal** (July 2026), the **Classic McEliece Goppa distinguisher** (August 2026), and **Anthropic's galactic module-lattice reduction** (November 2026)—is that post-quantum math is younger and less battle-tested than classical ECC/DH. Because BSI mandated hybrid deployment for Classic McEliece, its October 1, 2026 advisory confirmed that every deployed system remained fully protected by its classical layer. Conversely, against the December 2026 classical-weakness disclosures, the post-quantum layer protects the hybrid if the classical component falters.

#### Why Naive Hybrid Concatenation Fails — And How **X-Wing** Fixes It
Combining two KEMs securely is subtler than hashing their outputs together:
- **The Naive Combiner Trap (Giacon, Heuer, & Poettering, PKC 2018, [ePrint 2018/024](https://eprint.iacr.org/2018/024)):** A naive combiner computing $K = H(ss_1 \,\|\, ss_2)$ over ciphertexts $(c_1, c_2)$ **breaks IND-CCA security** if *either* KEM is compromised or malleable. If an adversary can modify $c_1 \to c_1'$ such that decapsulation still yields the identical $ss_1$, submitting $(c_1', c_2)$ to a decapsulation oracle returns the exact challenge key $K$—completely defeating IND-CCA indistinguishability even when KEM #2 is perfectly secure.
- **X-Wing (`draft-connolly-cfrg-xwing-kem`; Barbosa, Connolly, Duarte, Kaiser, Schwabe, Varner, & Westerbaan, [ePrint 2024/039](https://eprint.iacr.org/2024/039)):** X-Wing defines a streamlined, provably IND-CCA–secure general-purpose hybrid KEM combining **`ML-KEM-768`** and **`X25519`** via the **QSF combiner**:
  $$K = \mathrm{SHA3\text{-}256}\!\left(\text{label} \;\|\; ss_{\text{ML-KEM}} \;\|\; ss_{\text{X25519}} \;\|\; ct_{\text{X25519}} \;\|\; pk_{\text{X25519}}\right)$$
  Because `ML-KEM` already binds its own ciphertext and public key internally (satisfying ciphertext second-preimage resistance, `C2PRI`), explicitly hashing $ct_{\text{X25519}}$ and $pk_{\text{X25519}}$ alongside both shared secrets guarantees IND-CCA security as long as **at least one** of `ML-KEM-768` or `X25519` holds—without re-hashing the bulky 1 KB `ML-KEM` ciphertext/key.

---

### 4.3 Five Real-World Implementation & Network Traps

Even mathematically sound PQC standards fail catastrophically when implemented naively or dropped into legacy networks:

1. **Compiler-Induced Division Timing Leaks (`KyberSlash` — Bernstein et al., [ePrint 2024/1049](https://eprint.iacr.org/2024/1049), *TCHES* 2025):**
   - `KyberSlash1` and `KyberSlash2` affected multiple production libraries—including the official Kyber reference implementation—when standard C compilers (GCC/Clang) compiled divisions by the modulus $q = 3329$ inside `poly_tomsg`, `poly_compress`, and `polyvec_compress` into hardware **variable-time division instructions** (notably on ARM Cortex-M4/A7 and certain x86 paths). Measuring tiny timing variations over chosen ciphertexts achieved **full secret-key recovery in minutes to hours**, forcing mandatory Barrett/constant-time shift-multiply replacements across FIPS 203 implementations.
2. **Fujisaki–Okamoto (FO) Transform Decapsulation Side-Channels (Ravi et al., *TCHES* 2020 & [ePrint 2020/1559](https://eprint.iacr.org/2020/1559); Guo, Johansson, & Nilsson, CRYPTO 2020, [ePrint 2020/743](https://eprint.iacr.org/2020/743)):**
   - Lattice KEMs achieve IND-CCA security via the FO transform: decapsulation decrypts $c \to m'$, **re-encrypts** $m' \to c'$, compares $c \stackrel{?}{=} c'$, and outputs an implicit rejection key on mismatch. Physical power, electromagnetic (EM), or timing leakage during re-encryption or ciphertext comparison exposes whether a crafted ciphertext triggered a decryption failure—creating a practical plaintext-checking oracle that recovers long-term secret keys in minutes unless decapsulation is rigorously constant-time and masked.
3. **`FN-DSA` / FALCON Floating-Point Timing & EM Leaks (*Falcon Down* — Karabulut & Aysu, DAC 2021, [ePrint 2021/772](https://eprint.iacr.org/2021/772)):**
   - Hardware FPUs frequently execute subnormal numbers, divisions, and multiplications in variable time, and FFT floating-point operations leak exponent/mantissa bits via power/EM traces (~10,000 traces on ARM Cortex-M4 recovered the secret key). Safe `FN-DSA` signing requires constant-time integer-emulated floating-point or fixed-point arithmetic (Fouque–Prest et al.)—a primary reason FIPS 206 remains in draft as of late 2026.
4. **Stateful Hash-Based State Reuse Catastrophe (`LMS` / `XMSS`, SP 800-208):**
   - Reusing a single one-time signature index due to VM snapshotting, disk cloning, RAID split-brain, or crash rollback completely destroys existential unforgeability. Stateful schemes must never run in general software containers or cloud VMs without hardware-enforced, non-clonable monotonic state counters.
5. **Transport Fragmentation, TCP IW10 Overflow & QUIC 3x Anti-Amplification Limits:**
   - **TLS ClientHello Fragmentation:** Adding an `X25519MLKEM768` key share (~1,216 B) pushes the TLS ClientHello past a single ~1,460 B Ethernet/TCP MSS, causing legacy stateful firewalls, DPI middleboxes, and misconfigured proxies to reset connections (`ERR_CONNECTION_RESET`).
   - **TCP Initial Window (IW10 ≈ 14.5 KB):** Full `ML-DSA` X.509 certificate chains plus Certificate Transparency SCTs easily hit 15–18 KB, overflowing IW10 and adding extra handshake round-trips (directly motivating IETF PLANTS **Merkle Tree Certificates**).
   - **QUIC Anti-Amplification (RFC 9000 §8.1):** Until a client's IP address is validated, a QUIC server may transmit at most **$3\times$ the bytes received**. Against a minimum 1,200-byte padded Client Initial packet, the server's initial budget is only **3,600 bytes**—far too small for un-compressed PQC certificate chains, stalling handshakes unless clients pad Initial packets larger or deploy compact MTC proofs.

---

### 4.4 Concrete Architectural Mapping to Vahren (Layer 3)

Every major cryptographic decision in Vahren's [Layer 3 Specification](../docs/blueprint/03-cryptographic-and-enclave-architecture.md) maps directly onto 2026's verified PQC primary-source landscape—and explicitly hardens against *both* a CRQC *and* an AI-driven collapse of structured lattices:

```mermaid
flowchart TD
    subgraph T0 ["Tier-0 Soul Vault (Zero-Math Immunity)"]
        PBEE["Information-Theoretic Presence Splitting (XOR / Shamir) + Wegman-Carter MAC"]
    end

    subgraph T1 ["Tier-1 Bulk Vault (High-Muddle Symmetric)"]
        SYM["XChaCha20-Poly1305 / AES-256-GCM-SIV + BLAKE3 / SHA3-256"]
    end

    subgraph ROOTS ["Identity, Releases & Transparency Log (Hash-Only Asymmetric)"]
        SLH["NIST FIPS 205 SLH-DSA-SHAKE-256f/s (M-of-N Threshold + Merkle Log Proofs)"]
    end

    subgraph NET ["Remote Tunnels & Intimate Messaging (Multi-Family Defense-in-Depth)"]
        TH["Triple-Hybrid KEM: X25519 || ML-KEM-1024 || Physical 256-bit PSK (QSF/X-Wing KDF)"]
        AG["Crypto-Agility Fallback Slot: HQC-256 (NIST IR 8545) / FrodoKEM-1344 (ISO 2026)"]
        MSG["Signal PQXDH + SPQR Triple Ratchet (Lean-Verified) & IETF PQ-MLS"]
    end

    PBEE -->|"Zero computational assumption (I = 0)"| IMM1["Survives Infinite Quantum + Infinite AI Math"]
    SYM -->|"256-bit keys under Grover / MAXDEPTH"| IMM2["Survives CRQC + Zero Algebraic Trapdoors"]
    SLH -->|"Pure SHAKE hash assumption (Stateless)"| IMM3["Survives ECC + Structured Lattice + Goppa Collapse"]
    TH -->|"Physically-paired PSK + IND-CCA Combiner"| IMM4["Survives Simultaneous X25519 AND ML-KEM Collapse"]
    AG -.->|"Hot-swap if Module-LWE weakens"| TH
    MSG -->|"Continuous PQ FS + PCS + Repudiability"| IMM5["Defeats HNDL & Forensic Transcript Weaponization"]
```

| Vahren Layer 3 Component | Normative Primitive | Verified 2026 Primary-Source Alignment | What Happens If Structured Lattices (`ML-KEM` / `ML-DSA`) Collapse Tomorrow? |
| :--- | :--- | :--- | :--- |
| **Root Identity, Canaries & Release Signing** | **`SLH-DSA-SHAKE-256f/s`** (M-of-N threshold + Merkle Binary Transparency Log) | **NIST FIPS 205** (Aug 2024). Stateless (zero SP 800-208 cloning/rollback footgun); Merkle transparency proofs mirror **IETF PLANTS MTCs**, keeping client verification wire payloads tiny despite 29.8–49.8 KB root signatures. | **Zero impact.** `SLH-DSA` uses zero lattices, zero codes, and zero elliptic curves. |
| **Phone ↔ Home Node Remote Tunnels** | **Triple-Hybrid KEM:** `X25519` + `ML-KEM-1024` + Physically-Paired 256-bit `PSK` (bound via X-Wing/QSF-style IND-CCA KDF) | Combines **RFC 10024 / X-Wing** IND-CCA hybrid combiner hygiene, **CNSA 2.0** Level-5 `ML-KEM-1024`, and **Rosenpass/WireGuard** PSK injection (sourced from physical USB-C/UWB pairing, never transmitted online). | **Zero plaintext loss.** Even a simultaneous total collapse of *both* `X25519` and `ML-KEM-1024` leaves full 256-bit symmetric PSK confidentiality intact against HNDL. |
| **KEM Crypto-Agility Slot** | Reserved drop-in trait for **`HQC-256`** / **`FrodoKEM-1344`** | Directly tracks **NIST IR 8545** (HQC, March 2025) and **ISO/IEC 18033-2:2026** (FrodoKEM, June 2026), while avoiding Classic McEliece for new deployments following Ghoshal et al. (Aug 2026) and BSI's Oct 1, 2026 advisory. | **Clean hot-swap** via trait abstraction without re-architecting QUIC/Iroh transport framing (respecting RFC 9000 3x anti-amplification padding). |
| **Intimate Circle Messaging** | **Signal `PQXDH` + `SPQR` (Triple Ratchet)** & **IETF `PQ-MLS`** | Aligns with Signal's Oct 2025 `SPQR` ([ePrint 2025/078](https://eprint.iacr.org/2025/078)), DeepMind's Nov 2026 Lean 4 machine-code verification of `libsignal`, and IETF `draft-ietf-mls-pq-ciphersuites` (IESG submission late 2026). | **Bounded exposure:** Hybrid `X25519` protects against classical-only lattice breaks; physically paired circle PSKs can be mixed into group root keys for triple-hybrid defense. |
| **Tier-1 Bulk Archive Vault** | **`XChaCha20-Poly1305`** / **`AES-256-GCM-SIV`** + **`BLAKE3` / `SHA3-256`** | Validated by Jaques et al. ([ePrint 2019/1146](https://eprint.iacr.org/2019/1146)) and NIST `MAXDEPTH` analysis: 256-bit high-muddle symmetric primitives defeat Grover's algorithm with overwhelming margin. | **Zero impact.** No public-key algebra exists anywhere in Tier-1 bulk ciphertexts. |
| **Tier-0 Crown-Jewel Soul Vault** | **Pure Information-Theoretic PBEE** ($S_{\text{node}} = M \oplus S_{\text{token}}$, Wegman–Carter MAC) | Unconditional Shannon secrecy ($I(M; S) = 0$)—completely orthogonal to computational complexity theory. | **Provably immune** even to infinite quantum computation and infinite AI mathematical genius. |

---

## Primary Sources & Verified Bibliography

### Track 1: Quantum Cryptanalysis, Resource Estimates & 2024–2026 Hardware
1. **Shor, P. W.** (1994/1997). *Algorithms for Quantum Computation: Discrete Logarithms and Factoring* (FOCS 1994); full version: *Polynomial-Time Algorithms for Prime Factorization and Discrete Logarithms on a Quantum Computer*, *SIAM Journal on Computing*, 26(5), 1484–1509 (1997).
2. **Grover, L. K.** (1996). *A Fast Quantum Mechanical Algorithm for Database Search*. *Proceedings of STOC 1996*, 212–219.
3. **Jaques, S., Naehrig, M., Roetteler, M., & Virdia, F.** (2020). *Implementing Grover oracles for quantum key search on AES and LowMC*. *EUROCRYPT 2020*, LNCS 12106, 280–310. IACR ePrint [2019/1146](https://eprint.iacr.org/2019/1146).
4. **Gidney, C., & Ekerå, M.** (2021). *How to factor 2048 bit RSA integers in 8 hours using 20 million noisy qubits*. *Quantum*, 5, 433 (April 2021). [arXiv:1905.09749](https://arxiv.org/abs/1905.09749).
5. **Gidney, C.** (May 2025). *How to factor 2048 bit RSA integers with less than a million noisy qubits*. Google Quantum AI. [arXiv:2505.15917](https://arxiv.org/abs/2505.15917).
6. **Roetteler, M., Naehrig, M., Svore, K. M., & Lauter, K.** (2017). *Quantum Resource Estimates for Computing Elliptic Curve Discrete Logarithms*. *ASIACRYPT 2017*, LNCS 10625, 241–270. [arXiv:1706.06752](https://arxiv.org/abs/1706.06752).
7. **Häner, T., Jaques, S., Naehrig, M., Roetteler, M., & Soeken, M.** (2020). *Improved Quantum Circuits for Elliptic Curve Discrete Logarithms*. *PQCrypto 2020*, LNCS 12100, 425–444. [arXiv:2001.09580](https://arxiv.org/abs/2001.09580).
8. **Google Quantum AI and Collaborators** (Dec 2024). *Quantum error correction below the surface code threshold* (Willow processor). *Nature* (2024). [arXiv:2408.13687](https://arxiv.org/abs/2408.13687).
9. **Harvard / MIT / QuEra Collaboration** (2024–2026). Fault-tolerant neutral-atom logical processors, experimental logical magic-state distillation, and high-rate reconfigurable qLDPC arrays.
10. **Quantinuum** (2025–2026). *Helios* trapped-ion real-time GPU-decoded qLDPC demonstrations (BP+OSD via NVQLink) and logical fidelity milestones toward *Apollo* (2029).
11. **IBM Quantum** (2024–2026). Bivariate bicycle qLDPC "Gross Code" (`[[144, 12, 12]]` / `[[288, 12, 18]]`) blueprints and *Starling* fault-tolerant architecture roadmap.

### Track 2: NIST, ISO/IEC, NSA & European PQC Standards and Mandates
12. **NIST** (Aug 13, 2024). *FIPS PUB 203: Module-Lattice-Based Key-Encapsulation Mechanism Standard (ML-KEM)*. U.S. Department of Commerce / NIST CSRC.
13. **NIST** (Aug 13, 2024). *FIPS PUB 204: Module-Lattice-Based Digital Signature Standard (ML-DSA)*. NIST CSRC.
14. **NIST** (Aug 13, 2024). *FIPS PUB 205: Stateless Hash-Based Digital Signature Standard (SLH-DSA)*. NIST CSRC.
15. **NIST** (2025–2026, Draft). *FIPS PUB 206 (Draft): FFT over NTRU-Lattice-Based Digital Signature Standard (FN-DSA / FALCON)*. Presented at the 6th NIST PQC Standardization Conference (Sept 2025); final targeted late 2026–early 2027.
16. **NIST** (Oct 29, 2020). *NIST SP 800-208: Recommendation for Stateful Hash-Based Signature Schemes* (`LMS`/`HSS` and `XMSS`/`XMSS^MT`). NIST CSRC.
17. **NIST** (Sept 2025). *NIST SP 800-227: Recommendations for Key-Encapsulation Mechanisms* (Final). NIST CSRC.
18. **NIST** (Mar 11, 2025). *NIST IR 8545: Status Report on the Fourth Round of the NIST Post-Quantum Cryptography Standardization Process* (selecting **HQC**). NIST CSRC.
19. **NIST** (Oct 2024 & May 14, 2026). *NISTIR 8528* (Round 2 selection of 14 Additional Digital Signature candidates) and *NIST IR 8610: Status Report on the Second Round of the Additional Digital Signature Schemes for the NIST Post-Quantum Cryptography Standardization Process* (May 14, 2026 — advancing 9 candidates to Round 3). NIST CSRC.
20. **NIST** (Moody, D., Perlner, R., Regenscheid, A., Robinson, A., & Cooper, D.; Final Oct 27, 2026, approved Oct 21, 2026). *NIST IR 8547: Transition to Post-Quantum Cryptography Standards*. NIST CSRC.
21. **ISO/IEC** (June 2026). *ISO/IEC 18033-2:2006/Amd 2:2026 — Information technology — Security techniques — Encryption algorithms — Part 2: Asymmetric ciphers — Amendment 2* (standardizing **ML-KEM**, **FrodoKEM**, and **Classic McEliece**).
22. **White House & OMB** (June 22 & June 24, 2026). *Executive Order 14412: Securing the Nation Against Advanced Cryptographic Attacks* and *OMB Memorandum M-26-15: Execution of the Migration to Post-Quantum Cryptography*.
23. **NSA, CISA, & ONCD** (2022–2026; updated Jan 2025 & Dec 2, 2026). *Commercial National Security Algorithm Suite 2.0 (CNSA 2.0)* and Cybersecurity Advisory *Immediate Actions to Push Toward Post-Quantum* (`PP-26-4956`, Dec 2, 2026).
24. **EU NIS Cooperation Group (BSI, ANSSI, NL NCSC)** (2025–2026). *EU Coordinated Implementation Roadmap for the Transition to Post-Quantum Cryptography*, BSI Technical Guideline *TR-02102-1 (Version 2026-01)*, and UK NCSC PQC migration timelines.

### Track 3: Mathematical Families & 2022–2026 Cryptanalysis Milestones
25. **Beullens, W.** (2022). *Breaking Rainbow Takes a Weekend on a Laptop*. *CRYPTO 2022*, LNCS 13508, 464–479. IACR ePrint [2022/214](https://eprint.iacr.org/2022/214).
26. **Castryck, W., & Decru, T.** (2022/2023). *An efficient key recovery attack on SIDH*. *EUROCRYPT 2023*, LNCS 14008, 423–447. IACR ePrint [2022/975](https://eprint.iacr.org/2022/975).
27. **Anthropic Research & HAWK Team** (July 28–29, 2026). AI-assisted (`Claude Mythos Preview`) Galois-automorphism key-recovery attack on module-LIP / `HAWK` and subsequent withdrawal of `HAWK` from NIST Additional Digital Signatures Round 3.
28. **Ghoshal, A., Ishai, Y., Jain, A., & Sun, N.** (Aug 2026). *Quasipolynomial Cryptanalysis of the McEliece Cryptosystem (or: PIR Meets McEliece)*. IACR ePrint [2026/1630](https://eprint.iacr.org/2026/1630).
29. **BSI (Bundesamt für Sicherheit in der Informationstechnik)** (Oct 1, 2026). Advisory on Classic McEliece following 2026 binary Goppa code distinguishing preprints (advising against Classic McEliece for new projects while noting hybrid deployments remain unaffected).
30. **Anthropic & Cryptography Incident Review Group (CIRG)** (Nov 30, 2026). Four Lean 4–formalized lattice cryptography papers (`github.com/anthropics/formal-math`, led by *Galactic quasi-polynomial quantum algorithms for integral and module lattices*) and CIRG independent security assessment (`cirg.org`).
31. **NIST Round 3 Candidate Specifications (2024–2026):** `MAYO` (`pqmayo.org`), `SNOVA`, `UOV` / `QR-UOV`, `SQIsign` (`sqisign.org`), `FAEST`, `SDitH`, and `MQOM` (`mqom.org`).

### Track 4: Production Protocols, KEM Combiners & Side-Channel Engineering
32. **IETF** (Aug 2026). *RFC 10024: Post-Quantum Traditional (PQ/T) Hybrid Key Exchange in TLS 1.3 with ML-KEM* (instantiating *RFC 9954*; defining `X25519MLKEM768`, `SecP256r1MLKEM768`, `SecP384r1MLKEM1024`).
33. **IETF PLANTS Working Group** (2025–2026). *Merkle Tree Certificates for TLS* (`draft-ietf-plants-merkle-tree-certs`, evolved from `draft-davidben-tls-merkle-tree-certs`) and Chrome/Apple MTC root-program policy frameworks.
34. **OpenSSL Project** (2025). *OpenSSL 3.5 Release* (native FIPS 203/204/205 and `X25519MLKEM768` support).
35. **OpenSSH Project** (2024–2025). *OpenSSH 9.9* (introduction) and *OpenSSH 10.0* (`mlkem768x25519-sha256` default key exchange).
36. **IETF IPsecME Working Group** (2022–2023). *RFC 9242: Intermediate Exchange in the Internet Key Exchange Protocol Version 2 (IKEv2)* and *RFC 9370: Multiple Key Exchanges in the Internet Key Exchange Protocol Version 2 (IKEv2)*.
37. **Rosenpass Project** (`rosenpass.eu`). Post-quantum key-exchange companion protocol feeding PQ KEM secrets into WireGuard's `IKpsk1` PSK interface.
38. **Signal Messenger & Academic Collaborators** (Sept 2023 & Oct 2025). *The PQXDH Key Agreement Protocol* (Sept 2023); *Sparse Post-Quantum Ratchet (SPQR)* (Oct 2025); and **Dodis, Y., Jost, D., Katsumata, S., Prest, T., & Schmidt, R.** (2025), *Triple Ratchet: A Bandwidth Efficient Hybrid-Secure Signal Protocol*, IACR ePrint [2025/078](https://eprint.iacr.org/2025/078). (Plus **Google DeepMind AlphaProof Code**, Nov 10, 2026, formal Lean 4 machine-code verification of `libsignal` v0.105.4.)
39. **Apple Security Engineering and Architecture (SEAR)** (Feb 2024). *iMessage with PQ3: The new state of the art in quantum-proof messaging at scale* (and formal Tamarin analysis, USENIX Security 2025).
40. **IETF MLS Working Group** (Mahy, R., & Barnes, R.; 2025–2026). *Post-Quantum Cipher Suites for Messaging Layer Security (MLS)* (`draft-ietf-mls-pq-ciphersuites`, extending *RFC 9420*; submitted to IESG late 2026).
41. **Giacon, F., Heuer, F., & Poettering, B.** (2018). *KEM Combiners*. *PKC 2018*, LNCS 10769, 190–218. IACR ePrint [2018/024](https://eprint.iacr.org/2018/024).
42. **Barbosa, M., Connolly, D., Duarte, J. D., Kaiser, A., Schwabe, P., Varner, K., & Westerbaan, B.** (2024). *X-Wing: The Hybrid KEM You've Been Looking For*. IACR ePrint [2024/039](https://eprint.iacr.org/2024/039) & IETF CFRG `draft-connolly-cfrg-xwing-kem`.
43. **Bernstein, D. J., Bhargavan, K., Bhasin, S., Chattopadhyay, A., Chia, T. K., Kannwischer, M. J., Kiefer, F., Paiva, T., Ravi, P., & Tamvada, G.** (2024/2025). *KyberSlash: Exploiting secret-dependent division timings in Kyber implementations*. IACR ePrint [2024/1049](https://eprint.iacr.org/2024/1049); *IACR TCHES*, 2025(2), 209–234.
44. **Guo, Q., Johansson, T., & Nilsson, A.** (2020). *A key-recovery timing attack on post-quantum primitives using the Fujisaki-Okamoto transformation and its application on FrodoKEM*. *CRYPTO 2020*. IACR ePrint [2020/743](https://eprint.iacr.org/2020/743).
45. **Ravi, P., Bhasin, S., Roy, S. S., & Chattopadhyay, A.** (2020). *Generic Side-channel attacks on CCA-secure lattice-based PKE and KEMs* (*TCHES* 2020) and *On Exploiting Message Leakage in (few) NIST PQC Candidates* (IACR ePrint [2020/1559](https://eprint.iacr.org/2020/1559)).
46. **Karabulut, E., & Aysu, A.** (2021). *Falcon Down: Breaking Falcon Post-Quantum Signature Scheme through Side-Channel Attacks*. *DAC 2021*. IACR ePrint [2021/772](https://eprint.iacr.org/2021/772).
47. **IETF QUIC Working Group** (May 2021). *RFC 9000: QUIC: A UDP-Based Multiplexed and Secure Transport* (§8.1 Address Validation / 3x Anti-Amplification Limit).
