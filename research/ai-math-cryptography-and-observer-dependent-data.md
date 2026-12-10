# AI-Assisted Mathematical Discovery, the Cryptographic Shockwave of Late 2026, and Observer-Dependent Data Architecture

**Prepared for:** Digital Sanctuary Architectural Design (Layer 3 — Sovereign Cryptographic & Physical Storage Foundation)  
**Date:** December 8, 2026  
**Epistemic Standard:** Primary sources only (arXiv preprints, IACR Cryptology ePrint Archive, NIST FIPS publications, peer-reviewed journals/conferences, first-party AI lab disclosures, and direct analyses from primary cryptographers/mathematicians).

---

## Executive Summary

The "rumblings" surrounding AI solving mathematical proofs and destabilizing cryptography are neither idle sci-fi nor internet hysteria—they reflect a concrete, unfolding watershed that reached a crescendo between **November 23 and December 5, 2026**:

1. **What Is Verified Reality:**
   - Frontier AI proof systems crossed from Olympiad competition gold medals (July 2025) to autonomous, Lean 4–checked research proofs of long-standing open mathematical problems in 2026 (including Paul Erdős's 1946 planar unit distance conjecture in May 2026 and independent Lean-formalized manuscripts targeting Leslie Valiant's 1979 $\mathrm{VP} \neq \mathrm{VNP}$ conjecture on November 23, 2026).
   - On **November 30, 2026**, Anthropic released four AI-discovered lattice cryptography papers with Lean 4 formalizations (`anthropics/formal-math`), led by a ~283-page proof of an asymptotic quasi-polynomial quantum algorithm targeting structured module lattices (Module-LWE / Module-SIS, the math underlying NIST FIPS 203 ML-KEM and FIPS 204 ML-DSA). An independent 21-cryptographer **Cryptography Incident Review Group (CIRG)** confirmed the attack's concrete cost is "galactic" ($> 2^{1000}$ quantum operations on deployed parameters) and poses no near-term practical threat.
   - On **December 2, 2026**, ONCD, NSA, and CISA issued urgent warnings accelerating post-quantum cryptography (PQC) migration. On **December 3–4, 2026**, Google Chrome (matched by Microsoft Edge, with Mozilla evaluating) announced an emergency March 15, 2027 cutoff distrusting TLS chains with **ECDSA P-256 (`secp256r1`)** CA certificates (~23–25% of unexpired web certificates).
   - On **December 5, 2026**, **Anthropic and OpenAI published an identical joint statement** confirming that unreleased frontier models at *both* labs independently uncovered preexisting mathematical weaknesses in classical internet cryptography—explicitly *unrelated* to Anthropic's November 30 lattice papers, not affecting NIST PQC standards, restricted from publication, and driving both labs to accelerate internal migration to H1 2027.
2. **What Is Debunked Hype:**
   - Viral claims (notably circulated by Martin Shkreli in early December 2026) that OpenAI proved $\mathrm{P} = \mathrm{BQP}$ or classically broke Bitcoin (`secp256k1` + SHA-256) and RSA were explicitly refuted by OpenAI leadership (Dan Roberts, Mark Chen) and complexity theorist Scott Aaronson (*"BQP lives another day!"*, Dec 5, 2026).
3. **The Structural Lesson & The Antithesis:**
   - As Bruce Schneier highlighted via Bletchley Park cryptanalyst Ian Cassels' **"math-to-muddle" ratio** (Nov 30, 2026), public-key cryptography (RSA, ECC, isogenies, and even structured lattices) relies on clean algebraic structure that makes it structurally exposed to sudden theorem discovery—especially under **Harvest Now, Decrypt Later (HNDL)**.
   - **The Antithesis** is to stop defending human privacy with *unproven computational difficulty* and instead anchor it in **Information-Theoretic Non-Existence + Physical/Observer-Dependent Reality**:
     - **Mathematical immunity:** Information-Theoretic Security (Shannon 1949; Shamir 1979; Wegman-Carter 1981), the Bounded-Storage Model (Maurer 1992; Raz 2018; Guan-Zhandry 2019), Everlasting Security (Müller-Quade & Unruh 2007/2013), and high-muddle 256-bit symmetric primitives.
     - **Observer-dependent physics:** Quantum Certified Deletion (Broadbent-Islam 2020; Bartusek-Khurana 2023), Unclonable Encryption (Broadbent-Lord 2020), One-Shot Signatures (Amos et al. 2020; Shmueli-Zhandry 2025), Quantum Position-Based Cryptography (Kent et al. 2010; Bluhm et al. 2022), and—deployable *today* on classical hardware—**Physical Unclonable Functions (PUFs)** and **FIPS 140-3 Level 4 active tamper-zeroizing envelopes**.
   - Synthesizing these yields a new paradigm for the Digital Sanctuary: **Presence-Bound Ephemeral Existence (PBEE)**—a system in which personal facts *literally do not exist anywhere at rest* (every stored medium holds provably uniform random noise with zero mutual information), materialize transiently in volatile SRAM solely during live physical co-presence of the person and their hardware artifacts, and emit only **non-transferable, repudiable truths** outside their presence.

---

## Track 1: 2025–2026 Revelations — AI Solving Math Proofs & Impact on Cryptography

### 1.1 From Olympiad Gold to Machine-Checked Open Problems (2025–2026)

In less than 18 months, automated mathematical reasoning crossed three thresholds previously thought to be a decade away:

| Date | System / Actors | Verified Milestone | Primary Source / Verification Status |
| :--- | :--- | :--- | :--- |
| **May–Jun 2025** | Google DeepMind (**AlphaEvolve**) | Gemini-powered evolutionary coding agent discovered a 48-scalar-multiplication algorithm for $4 \times 4$ complex matrices, beating Volker Strassen's 1969 record of 49 after 56 years, plus improved bounds across combinatorics and analysis. | Novikov et al., *AlphaEvolve: A coding agent for scientific and algorithmic discovery*, [arXiv:2506.13131](https://arxiv.org/abs/2506.13131) (2025). |
| **Jul 2025** | Google DeepMind (**Gemini Deep Think**), **OpenAI**, **Harmonic (Aristotle)** | **IMO 2025 Gold Medals:** Gemini Deep Think solved 5/6 problems (35/42), officially graded by IMO coordinators within competition time; OpenAI's unreleased reasoning model independently scored 35/42; Harmonic's **Aristotle** reached gold-medal standard with fully machine-checked **Lean 4** proofs. | DeepMind IMO 2025 announcement; Harmonic formal verification release (July 2025). |
| **Jan 2026** | OpenAI (**GPT-5.2 Pro**) + Harmonic (**Aristotle**) | Resolved and formally disproved open Erdős problems (**Erdős #397**, followed by **#728**) in Lean 4; independently reviewed by Fields Medalist Terence Tao. | Formal Lean proofs & Terence Tao verification commentary (Jan 2026). |
| **May 2026** | **OpenAI** (internal reasoning model) | Constructed a definitive counterexample and infinite construction family refuting a central conjecture of Paul Erdős's 1946 **Planar Unit Distance Problem** in discrete geometry. | OpenAI research disclosure & *Quanta Magazine* coverage (May 2026). |
| **Nov 10, 2026** | Google DeepMind (**AlphaProof Code**) | Formally verified the unmodified production **`libsignal` v0.105.4** (Signal's post-quantum **PQXDH** handshake and **Triple Ratchet**) compiled down to AArch64 machine code, generating ~6.5 million lines of Lean 4 proofs over 4 weeks with 5 researchers. | DeepMind technical paper ([Formal_Verification_of_Signal_4.pdf](https://deepmind.google/documents/36/Formal_Verification_of_Signal_4.pdf)) & [google-deepmind.github.io/code-verification](https://google-deepmind.github.io/code-verification/). |
| **Nov 23, 2026** | **Anthropic** & **OpenAI** | Both labs independently released Lean-formalized manuscripts claiming proofs of Leslie Valiant's 1979 algebraic complexity conjecture **$\mathrm{VP} \neq \mathrm{VNP}$**, followed shortly by OpenAI tensor/matrix-multiplication exponent ($\omega$) manuscripts. | `github.com/anthropics/formal-math`; OpenAI release; Scott Aaronson (*Shtetl-Optimized*, Nov 2026). **Epistemic caveat:** While Lean's kernel verifies logical derivation from definitions, full human audit that formal definitions exactly match canonical statements remains ongoing. |

> [!NOTE]
> **Terence Tao's Epistemic Warning ("Vibe Proving"):** While confirming that AI theorem provers represent a genuine phase transition for closing open combinatorial and algebraic problems, Terence Tao warned throughout 2026 against opaque, "Lean-only" proof dumps ("vibe proving") where neither prompt operators nor the community understand the conceptual structure—creating a risk of formally valid yet unintelligible proofs whose definitions must still be painstakingly audited by human experts.

---

### 1.2 The Late-November / Early-December 2026 Cryptographic Shockwave

The exact sequence of events fueling current cryptography "rumblings" unfolded over just six days:

```mermaid
flowchart LR
    A["Nov 10: AlphaProof Code verifies libsignal (6.5M lines Lean 4)"] --> B["Nov 23: Lean proofs of VP != VNP (Anthropic & OpenAI)"]
    B --> C["Nov 30: Anthropic 4 Lattice Papers (Module-LWE galactic quantum attack)"]
    C --> D["Dec 2: ONCD / NSA / CISA Urgent PQC Advisory"]
    D --> E["Dec 3-4: Chrome & Edge Deprecate ECDSA P-256 CAs by Mar 15, 2027"]
    E --> F["Dec 5: OpenAI + Anthropic Joint Disclosure (Classical Weaknesses)"]
    F --> G["Dec 5: OpenAI & Aaronson Debunk Viral P=BQP / Bitcoin Panic"]
```

#### Event A — Anthropic's Four AI-Discovered Lattice Papers (November 30, 2026)
Published on GitHub (`github.com/anthropics/formal-math`) with machine-checked Lean 4 formalizations and discovered by an internal research Claude model:
1. ***Galactic quasi-polynomial quantum algorithms for integral and module lattices*** (~283 pp.): Constructs an asymptotic quasi-polynomial-time quantum algorithm targeting structured module lattice problems (variants of search Module-LWE and Module-SIS, the algebraic foundation of NIST FIPS 203 **ML-KEM** and FIPS 204 **ML-DSA**).
2. ***Approximate search SVP reduces to SIS and SIVP and, quantumly, to LWE and GapSVP***: Extends worst-case-to-average-case lattice reductions below the standard smoothing parameter.
3. ***A converse of the dual attack, and a quantum equivalence of SIVP and LWE at small noise rates***: Proves that a Gaussian-noise distinguisher yields a short dual vector via a quantum algorithm and establishes quantum equivalence of SIVP and LWE at small noise rates.
4. ***Public-key encryption from GapSVP within $\tilde{O}(n)$, classically: an adaptive reduction to decision LWE in dimension $kn$ with exponential modulus***: Classical GapSVP-to-decision-LWE reductions eliminating the quantum step in classic Regev-style reductions.

**Independent Cryptographic Review (CIRG):** Prior to publication, an independent panel of 21 cryptographers—the **Cryptography Incident Review Group** (`cirg.org`)—audited the papers and reported:
- The lead quantum algorithm is genuinely **galactic**: attacking production parameters such as ML-KEM-512 or ML-DSA-44 requires far more than **$2^{1000}$ quantum operations** on a large-scale fault-tolerant quantum computer, posing **zero practical near-term threat**.
- There were **no improvements to classical attacks** on lattices and **no quantum breakthroughs on unstructured lattices** (whose theoretical foundations were actually strengthened by papers 2–4).
- **Yet the strategic signal is unmistakable:** an AI model autonomously discovered a 283-page asymptotic reduction chipping away at the extra *algebraic ring/module structure* that makes NIST's primary PQC standards fast.

#### Event B — Government Advisories, Browser Cutoffs & The Joint Lab Statement (December 2–5, 2026)
- **December 2, 2026 (ONCD / NSA / CISA):** Following private disclosures from frontier AI labs, the Office of the National Cyber Director, NSA (*Immediate Actions to Push Toward Post-Quantum*), and CISA warned that AI capabilities are accelerating cryptanalysis and urged immediate PQC migration for National Security Systems.
- **December 3–4, 2026 (Web PKI Emergency Deprecation):** Google Chrome announced that effective **March 15, 2027** (Chrome 164+), it will distrust TLS server certificates chaining to any root or intermediate CA using an **ECDSA P-256 (`secp256r1`)** key (~23–25% of unexpired web certificates), with Microsoft Edge matching the cutoff and Mozilla initiating phase-out evaluation. Major cloud/AI operators (Cloudflare, Google, Amazon, Apple, Microsoft, Meta, Oracle, OpenAI, Anthropic) accelerated PQC transition schedules into 2027.
- **December 5, 2026 (Anthropic & OpenAI Joint Statement):** Both labs published an identical statement (*Joint statement from Anthropic and OpenAI on recent advances in cryptography*) confirming four critical facts:
  1. Unreleased frontier AI models at *both* companies independently discovered **preexisting mathematical weaknesses** in classical cryptography currently securing the internet (not implementation bugs, and not generated by the AI—inherent mathematical properties that always existed).
  2. These findings are **entirely unrelated** to Anthropic's November 30 lattice papers and **do not affect NIST's PQC standards**.
  3. The findings pose no immediate public exploit threat, exact methods and discovery dates are being withheld to prevent weaponization, and both companies pulled their internal infrastructure migration deadlines forward to **H1 2027**.
  4. As both labs (echoing Shafi Goldwasser) acknowledged, restricting publication only buys transition time—hostile or independent labs with comparable AI theorem-proving models will inevitably rediscover mathematical truths that exist in nature.

---

### 1.3 Separating Fact from Rumor: The Debunked $\mathrm{P} = \mathrm{BQP}$ Panic

In early December 2026, after Scott Aaronson wrote on *Shtetl-Optimized* that he was "virtually certain from multiple reliable sources" that frontier AI labs were sitting on unreleased cryptanalytic "bombshells," a viral game of telephone—amplified by posts from Martin Shkreli claiming OpenAI had privately briefed intelligence agencies on a proof of $\mathrm{P} = \mathrm{BQP}$—wiped roughly \$1 billion off quantum computing equities and triggered a Bitcoin sell-off toward \$42,000–\$45,000.

**Verified Debunking:**
- OpenAI scientists and executives (including Dan Roberts and Chief Research Officer Mark Chen) publicly denied the claim: *"Can confirm we do not have this result."*
- On December 5, 2026, Scott Aaronson published [*"BQP lives another day!"*](https://scottaaronson.blog/?p=8662) confirming directly from OpenAI researchers that no $\mathrm{P} = \mathrm{BQP}$ proof exists, and noting that proving $\mathrm{P} = \mathrm{BQP}$ would first require resolving major derandomization open problems such as $\mathrm{P} = \mathrm{BPP}$.
- Bitcoin developers and cryptographers additionally noted that the panic conflated Web PKI's deprecation of **ECDSA P-256 (`secp256r1`)** CA certificates with Bitcoin's distinct curve (**`secp256k1`**) and **SHA-256** proof-of-work/hash commitments.

---

### 1.4 Historical Precedents & Why Computational-Hardness Crypto Is Structurally Fragile

The late-2026 shockwave did not emerge from a vacuum. Three primary-source threads reveal *why* AI-driven mathematics poses an asymmetric structural hazard to classical and post-quantum public-key cryptography:

1. **ML Heuristic Attacks vs. Formal Theorem Discovery (Meta FAIR's SALSA → Cool & Cruel Arc):**
   - **SALSA** (Wenger et al., IACR ePrint `2022/935`) trained Transformers to recover sparse binary secrets in small-dimension LWE instances, followed by **Picante**, **SALSA VERDE**, and **SALSA FRESCA** scaling embeddings and preprocessing.
   - ***The cool and the cruel*** (Nolte, Malhou, Wenger, Charton, Lauter et al., ePrint `2024/374`, AFRICACRYPT 2024) pivoted from pure neural networks to a low-memory statistical/lattice-reduction attack partitioning sparse LWE secrets into "cruel" and "cool" coordinates.
   - ***Cool + Cruel = Dual*** (Postlethwaite, Karenin, Kirshanova, Nowakowski, Pulles, Virdia, & Vié, ePrint `2025/1002`, EUROCRYPT 2026) proved that Cool & Cruel was actually a special case of Albrecht's known EUROCRYPT 2017 dual lattice attack—and standard tuned primal/dual attacks matched or beat it.
   - **Key takeaway:** Pure black-box ML heuristic guessing has *not* broken production cryptography. What changed in November 2026 is **neuro-symbolic formal theorem discovery** (frontier LLMs coupled with Lean 4 / evolutionary search discovering deep algebraic reductions across disparate subfields of pure mathematics).

2. **The SIKE Precedent — Overnight Collapse from a 25-Year-Old Pure-Math Theorem:**
   - In July 2022, **SIKE (Supersingular Isogeny Key Encapsulation)** advanced to Round 4 of NIST's Post-Quantum Cryptography standardization process after years of scrutiny.
   - Weeks later, Wouter Castryck and Thomas Decru (*An efficient key recovery attack on SIDH*, ePrint `2022/975`, EUROCRYPT 2023) completely broke SIKEp434 in roughly one hour on a single classical CPU core by pulling an obscure 1997 algebraic-geometry result—**Ernst Kani's theorem on reducible $(2,2)$-isogenies between products of elliptic curves**—into cryptanalysis.
   - **Key takeaway:** Cross-pollinating a forgotten theorem from another branch of pure mathematics into a cryptographic hardness assumption is *precisely* the cognitive regime where 2026-era AI provers operate at superhuman breadth.

3. **The "Math-to-Muddle" Ratio & Harvest Now, Decrypt Later (HNDL):**
   - On November 30, 2026, Bruce Schneier ([*Will AI Break Cryptography This Week?*](https://www.schneier.com/blog/archives/2026/11/will-ai-break-cryptography-this-week.html)) revived Bletchley Park cryptanalyst **Ian Cassels' maxim**:
     > *"Cryptography is a mixture of mathematics and muddle, and without the muddle the mathematics can be used against you."*
   - Public-key cryptography (RSA, Diffie-Hellman, ECC, isogenies, and structured module lattices) *requires* rich, clean algebraic trapdoors so a public key and private key can commute—giving it an extraordinarily **high math-to-muddle ratio**.
   - Compounded by **Harvest Now, Decrypt Later (HNDL)**, any ciphertext encrypted under a structured public-key assumption and intercepted today is a ticking time bomb: confidentiality is broken retroactively the instant *any* human or AI mathematician discovers a shortcut 5, 10, or 30 years from now.
   - Ironically, while **AlphaProof Code** (Nov 10, 2026) proves AI can virtually eliminate *implementation bugs* in protocols like Signal's `libsignal`, formal verification of code **cannot** protect against a collapse of the *underlying mathematical hardness assumption*.

---

## Track 2: The Mathematical Antithesis — What Infinite AI Math Genius Cannot Break

If an adversary possesses an **arbitrarily powerful AI mathematician** (even one with infinite computation time, solving $\mathrm{P}$ vs. $\mathrm{NP}$ or finding polynomial-time algorithms for factoring, ECDLP, and Module-LWE), what cryptographic guarantees remain *mathematically unbreakable*?

Only guarantees whose security rests on **information theory** (missing entropy) or **physical resource laws** (storage bounds, spacetime/relativity, quantum no-cloning), rather than unproven algorithmic hardness.

### 2.1 Information-Theoretic Security (ITS): Zero Mutual Information

Information-theoretic (unconditional) security remains intact against an adversary with infinite intelligence and infinite classical or quantum computing power:

1. **Perfect Secrecy & the One-Time Pad (Claude Shannon, 1949):**
   - In *Communication Theory of Secrecy Systems* (*Bell System Technical Journal*, 1949), Shannon formalized perfect secrecy as zero statistical dependence between plaintext $M$ and ciphertext $C$:
     $$H(M \mid C) = H(M) \quad \Longleftrightarrow \quad I(M; C) = 0$$
   - Observing $C$ conveys literally **zero bits of information** about $M$—every candidate plaintext of the same length remains mathematically consistent with $C$ for some equally likely key $K$.
   - **Shannon's Necessary Condition (The Entropy Tax):** Perfect secrecy requires key entropy at least as large as message entropy:
     $$H(K) \ge H(M)$$
   - The Vernam One-Time Pad ($C = M \oplus K$, where $K$ is uniformly random, never reused, and truly secret) achieves this bound tightly. No proof in Lean, no quantum computer, and no future theorem can break it because *the information is physically absent from the ciphertext*.

2. **Information-Theoretic Secret Sharing (Adi Shamir, 1979):**
   - In *How to Share a Secret* (*Communications of the ACM*, 22(11), 1979), Shamir showed how to split a secret $S \in \mathrm{GF}(p)$ (or byte-wise over $\mathrm{GF}(2^8)$) into $n$ shares by encoding $S$ as the constant term $f(0) = S$ of a random degree-$(k-1)$ polynomial $f(x) = S + a_1 x + \dots + a_{k-1} x^{k-1}$.
   - Any $k$ shares reconstruct $S$ via Lagrange interpolation; any $k-1$ or fewer shares satisfy $I(S; s_{i_1}, \dots, s_{i_{k-1}}) = 0$.
   - For the $(n, n)$ special case, simple bitwise XOR splitting ($S = s_1 \oplus s_2 \oplus \dots \oplus s_n$ with $n-1$ independent uniformly random shares) is even faster, requires zero field arithmetic, and leaves every proper subset provably indistinguishable from uniform white noise.

3. **Unconditionally Secure Authentication (Wegman & Carter, 1981):**
   - In *New Hash Functions and Their Use in Authentication and Set Equality* (*J. Comput. Syst. Sci.*, 22(3), 1981), Mark Wegman and J. Lawrence Carter proved that hashing a message with a secretly chosen **strongly universal₂ hash family** and XOR-masking the short digest with a one-time pad produces an **unconditionally unforgeable MAC**—requiring exponentially smaller keys than a full OTP while resisting even computationally unbounded forgers.

4. **Information-Theoretic Multi-Party Computation (BGW, STOC 1988):**
   - Ben-Or, Goldwasser, and Wigderson (*Completeness Theorems for Non-Cryptographic Fault-Tolerant Distributed Computing*, STOC 1988) proved that any distributed function can be computed privately with **zero computational assumptions** over private channels as long as fewer than $n/2$ parties are passively corrupted (or fewer than $n/3$ actively malicious).

---

### 2.2 The Bounded-Storage Model (BSM): Physics of Memory Instead of Hardness of Math

Can we escape Shannon's $H(K) \ge H(M)$ key-length tax *without* falling back on unproven algebraic hardness?

- **Ueli Maurer (1992) & Cachin–Maurer (1997):** In *Conditionally-Perfect Secrecy and a Provably-Secure Randomized Cipher* (*Journal of Cryptology*, 5(1), 1992), Maurer introduced the **Bounded-Storage Model (BSM)**. Honest parties share a short secret key $k$ and sample random subsets of a massive public high-entropy stream $R$ (far larger than an adversary's physical storage capacity $S$). Because the adversary cannot physically record all of $R$ as it flies past, once the stream ends, the derived pad is information-theoretically hidden from an adversary with **unbounded future computation**. Cachin and Maurer (1997) extended BSM to key agreement, oblivious transfer, and privacy amplification via randomness extractors.
- **Ran Raz (FOCS 2017 / *J. ACM* 2018):** In *Fast learning requires good memory: A time-space lower bound for parity learning*, Raz proved the first unconditional exponential **time-space lower bound** for learning parities (showing that streaming parity learning requires either $\Omega(n^2)$ memory or $2^{\Omega(n)}$ samples)—providing rock-solid mathematical foundations independent of $\mathrm{P} \neq \mathrm{NP}$.
- **Jiaxin Guan & Mark Zhandry (EUROCRYPT 2019, ePrint `2019/507`) & Quantum Extensions:** In *Simple Schemes in the Bounded Storage Model*, Guan and Zhandry harnessed Raz's time-space bounds to build drastically simpler, round-optimal BSM protocols (encryption, key agreement, commitment, OT), later extending with collaborators to incompressible/disappearing cryptography and the **Bounded Quantum Storage Model (BQSM)**—directly neutralizing mass surveillance by ensuring intercepted traffic becomes irrecoverably noisy once an attacker's storage ceiling is saturated.

---

### 2.3 Everlasting Security: Breaking the "Harvest Now, Decrypt Later" Chain

In **Everlasting Security**, introduced by **Jörn Müller-Quade and Dominique Unruh** (CRYPTO 2007; *Long-Term Security and Universal Composability*, *J. Cryptology*, 2010) and extended to quantum protocols by **Unruh** (*Everlasting Multi-Party Computation*, CRYPTO 2013, ePrint `2012/177`):
- A protocol may rely on computational hardness **only during its live execution window** (e.g., to authenticate parties or prevent real-time man-in-the-middle tampering over a few seconds).
- Once the protocol completes, the resulting transcript and stored state satisfy **statistical / information-theoretic secrecy**: even if an AI mathematician completely destroys RSA, ECC, and LWE a year later, the recorded transcript yields zero information about the secret.
- Combining live computational authentication with **post-execution information-theoretic secrecy** (via QKD, BSM, physical proximity key exchange, or quantum certified deletion) cleanly resolves the fundamental flaw of HNDL.

---

### 2.4 Asymmetric Risk Profile: Structured Public-Key vs. High-"Muddle" Symmetric Primitives

Not all computational cryptography carries equal exposure to AI mathematicians:

| Primitive Family | Examples | Math-to-Muddle Ratio | Structural Exposure to AI Theorem Discovery | Quantum Speedup | Role in an Anti-AI-Math Architecture |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Classical Structured Public-Key** | RSA, DH, ECDSA P-256, `secp256k1`, X25519 | **Extreme** (clean number theory / abelian groups) | **Critical.** Directly impacted by Dec 2026 AI lab disclosures & Chrome P-256 cutoff; broken by Shor's algorithm. | Exponential (Shor) | **Deprecate / never rely on alone** for confidentiality or long-term roots of trust. |
| **Structured Post-Quantum Public-Key** | ML-KEM (FIPS 203), ML-DSA (FIPS 204), Isogenies (SIKE — broken 2022) | **High** (ring/module lattices, algebraic geometry) | **Elevated.** SIKE collapsed overnight (2022); Anthropic's Nov 2026 galactic quantum attack targeted module structure specifically. | Asymptotic improvements (Nov 2026) | **Defense-in-depth layer only** (always hybridize with symmetric PSKs or unstructured fallbacks). |
| **Hash-Based / Unstructured PQC** | SLH-DSA (FIPS 205 / SPHINCS+), FrodoKEM (unstructured LWE) | **Low–Medium** (minimal algebraic trapdoors) | **Low.** SLH-DSA relies *solely* on hash collision/preimage resistance; unstructured LWE survived Nov 2026 untouched. | Quadratic (Grover) | **Preferred asymmetric signature standard** (SLH-DSA) when public verifiability is mandatory. |
| **High-Muddle Symmetric Primitives** | AES-256, ChaCha20, SHA-3 / Keccak, BLAKE3, Argon2id | **Very Low** (nonlinear S-boxes, ARX diffusion, no trapdoor) | **Very Low.** No clean algebraic trapdoor to invert; decades of differential/linear/algebraic cryptanalysis yield only marginal reduced-round gains. | At most quadratic ($\sqrt{N}$ via Grover → 256-bit keys retain 128-bit security) | **Workhorse encryption for bulk data** (multi-GB/TB media) where OTP storage is impractical. |
| **Information-Theoretic Primitives** | One-Time Pad, Shamir/XOR Secret Sharing, Wegman-Carter MAC, BSM | **Zero** (pure entropy / physical space bounds) | **Literally Zero (Provably Immune).** Impossible to break even with infinite mathematical genius & compute. | **None** | **Crown-jewel Tier-0 foundation** for identity, keys, journals, and presence-split facts. |

---

## Track 3: "Measuring Something Changes It" — Quantum & Quantum-Adjacent Primitives

The user's intuition—*"the notion of measuring something changes it, quantum adjacent"*—maps directly onto one of the most active frontiers of theoretical cryptography (2020–2026) as well as concrete classical hardware physics deployable today.

### 3.1 Quantum Encryption with Certified Deletion

In classical cryptography, once a ciphertext is copied to an adversary's drive, no mathematical action can ever prove it was deleted. Quantum mechanics overturns this via conjugate-basis measurement disturbance (Heisenberg uncertainty / no-cloning):

- **Broadbent & Islam (TCC 2020, [arXiv:1910.03551](https://arxiv.org/abs/1910.03551)):** Introduced *Quantum Encryption with Certified Deletion*. A classical plaintext is encoded alongside BB84/Wiesner conjugate states ($\{|0\rangle, |1\rangle\}$ computational basis and $\{|+\rangle, |-\rangle\}$ Hadamard basis). To delete the ciphertext, the holder measures the quantum state in the Hadamard basis—which *physically destroys* the computational-basis data bits while outputting a classical string that serves as a **cryptographic deletion certificate**. Once the sender verifies the certificate, **even if the decryption key is later leaked or broken by an infinitely powerful adversary**, the plaintext is **information-theoretically unrecoverable** (everlasting security).
- **Bartusek & Khurana (CRYPTO 2023, [arXiv:2207.01754](https://arxiv.org/abs/2207.01754)):** Generalized certified deletion via a universal compiler that upgrades standard post-quantum Public-Key Encryption (PKE), Attribute-Based Encryption (ABE), Fully Homomorphic Encryption (FHE), witness encryption, and timed-release encryption into certified-deletion counterparts with information-theoretic post-deletion security.
- **Publicly Verifiable Deletion & Key Leasing (2023–2025):**
  - **Kitagawa, Nishimaki, & Yamakawa** (*Publicly Verifiable Deletion from Minimal Assumptions*, TCC 2023, ePrint `2023/538`) showed anyone can verify deletion certificates using only one-way functions.
  - **Hiroka, Kitagawa, Morimae, Nishimaki, Pal, & Yamakawa** (EUROCRYPT 2024) achieved certified everlasting security for collusion-resistant functional encryption.
  - **Bartusek et al.** (*Software with Certified Deletion*, EUROCRYPT 2024) extended deletion to executable programs.
  - **Kitagawa, Nishimaki, & Pappu** (CRYPTO 2025) and **Champion, Kitagawa, Nishimaki, & Yamakawa** (TCC 2025) advanced **Secure Key Leasing (SKL)** and **untelegraphable encryption**—allowing a secret key or capability to be leased temporarily and provably destroyed on revocation.

### 3.2 Unclonable Encryption & Quantum Copy-Protection

Harvest Now, Decrypt Later relies on a single hidden classical assumption: **ciphertexts can be silently copied without disturbing the original.** Quantum no-cloning forbids that:

- **Scott Aaronson (CCC 2009):** *Quantum Copy-Protection and Quantum Money* formalized encoding software/functionality into quantum states that can be evaluated but not duplicated.
- **Anne Broadbent & Sébastien Lord (TQC 2020, [arXiv:1903.00130](https://arxiv.org/abs/1903.00130)):** *Uncloneable Quantum Encryption via Oracles* encoded a classical message into a quantum ciphertext such that if an adversary tries to split/clone the ciphertext between two isolated colluders (Bob and Charlie), **both cannot simultaneously decrypt the message even after the secret key is revealed publicly**.
- **Coladangelo, Majenz, & Poremba ([arXiv:2009.13865](https://arxiv.org/abs/2009.13865), *Quantum* 2024)** and **Ananth & Kaleoglu (TCC 2021, [arXiv:2103.15009](https://arxiv.org/abs/2103.15009)):** Constructed reusable public-key/private-key unclonable encryption and compute-and-compare copy-protection in the Quantum Random Oracle Model (QROM), mapping formal equivalences between unclonable ciphertexts and software copy-protection.

### 3.3 One-Shot Signatures & Self-Destructing Credentials

Imagine a digital signing key that physically **vanishes the instant it is used once**:

- **Amos, Georgiou, Kiayias, & Zhandry (STOC 2020, ePrint `2020/107`):** Introduced **One-Shot Signatures (OSS)**—a quantum secret key capable of producing a classically verifiable signature on *at most one* message before collapsing irreversibly via measurement. (A subtle proof bug was subsequently found in the original classical-oracle security reduction.)
- **Omri Shmueli & Mark Zhandry (2025, [arXiv:2507.12456](https://arxiv.org/abs/2507.12456)):** Resolved the bug with an unconditional classical-oracle construction *and* delivered the **first standard-model One-Shot Signature scheme** (from sub-exponential indistinguishability obfuscation $i\mathcal{O}$ + LWE via permutable pseudorandom permutations), followed by memory-optimal constructions (Huang, Shmueli, Vaikuntanathan, & Zhandry, 2025–2026).

### 3.4 Quantum Position-Based Cryptography (Spacetime-Bound Reality)

Can data exist *only* when the recipient occupies a specific point in physical spacetime?

- **Kent, Munro, & Spiller ([arXiv:1008.2147](https://arxiv.org/abs/1008.2147), *Phys. Rev. A* 2011):** Introduced **Quantum Tagging** (Quantum Position Verification, QPV), using relativistic speed-of-light timing across multiple verifiers surrounding a target coordinate so a message can only be assembled at that exact spacetime intersection.
- **Buhrman, Chandran, Fehr, Gelles, Goyal, Ostrovsky, & Schaffner (CRYPTO 2011 / *SIAM J. Comput.* 2014):** Proved a fundamental **impossibility theorem**: if adversaries surrounding the location share an *unbounded* reservoir of pre-shared quantum entanglement, they can simulate any non-local quantum computation instantaneously and spoof the position.
- **Practical Salvage (Unruh, CRYPTO 2014; Bluhm, Christandl, & Speelman, [arXiv:2104.06301](https://arxiv.org/abs/2104.06301), *Nature Physics* 2022):** Unruh showed QPV works in the Random Oracle Model, and Bluhm–Christandl–Speelman proved a landmark practical result: **a single-qubit position verification protocol remains secure against entangled adversaries** by scaling up the *classical* communication bits exchanged alongside the single qubit—forcing adversaries to burn exponentially more entanglement than they can practically store.

### 3.5 Classical Physics Analogs of the Observer Effect (Buildable in 2026)

Because long-term consumer quantum memory does not yet exist (see Section 4.2), **quantum-adjacent classical physics** is the critical bridge available right now:

1. **Physical Unclonable Functions (PUFs) — Keys That Do Not Exist at Rest:**
   - **Optical PUFs (Pappu, Recht, Taylor, & Gershenfeld, *Science* 2002):** *Physical One-Way Functions* embedded microscopic randomly distributed glass spheres inside an epoxy token. Laser illumination generates a unique interference speckle pattern; **attempting to physically section, probe, or clone the token alters its microscopic scattering paths and destroys the function**.
   - **Intrinsic Silicon / SRAM PUFs (Guajardo, Kumar, Schrijen, & Tuyls, CHES 2007):** Exploits atomic-scale manufacturing variations in CMOS transistor thresholds that cause uninitialized SRAM cells to power up in a reproducible, chip-unique random bit pattern. When power is cut, **the cryptographic key literally does not exist anywhere in non-volatile memory**; decapping or microprobing the silicon die alters local capacitance and perturbs the startup fingerprint.
   - **Quantum Readout of PUFs (QR-PUFs / QPUFs):** Classical challenge-response PUFs are vulnerable to ML modeling attacks if an attacker collects many challenge-response pairs. **Boris Škorić (*IJQI* 2012)** proposed interrogating PUFs with single photons/quantum states so eavesdropping disturbs the readout; **Arapinis, Delavar, Doosti, & Kashefi ([arXiv:1910.02126](https://arxiv.org/abs/1910.02126), *Quantum* 2021)** formally analyzed QPUFs, proving that while no QPUF achieves universal existential unforgeability against universal quantum emulators, **unitary QPUFs achieve quantum selective unforgeability**.

2. **Active Tamper-Responding Envelopes (NIST FIPS 140-3 Level 4):**
   - **FIPS 140-3** (approved March 2019, aligned with ISO/IEC 19790) defines **Physical Security Level 4** as a complete active envelope surrounding a cryptographic module—combining ultra-fine serpentine wire meshes, optical intrusion sensors, and temperature/voltage/radiation fault detectors.
   - Any attempt to measure the interior (drilling, chemical etching, freezing against cold-boot attacks, laser fault injection) triggers **hardware zeroization** in microseconds, physically draining volatile battery-backed SRAM / blowing fuses so the measurement itself **annihilates the state being measured**.

---

## Track 4: "Data Only Exists as Fact in the Presence of the Person" — Conceiving a New Paradigm

### 4.1 Presence-Bound Ephemeral Existence (PBEE)

Conventional encryption assumes data exists at rest as a frozen mathematical puzzle waiting to be unlocked. Under the threat of superhuman AI mathematicians and Harvest Now, Decrypt Later, we propose a radically different architectural ontology for the Digital Sanctuary: **Presence-Bound Ephemeral Existence (PBEE)**.

PBEE rests on two pillars—one governing **existence at rest** and one governing **epistemic factuality in interaction**:

#### Pillar I: Information-Theoretic Presence Splitting (ITPS)
A personal fact $M$ is never stored anywhere as a self-contained ciphertext. Instead, at write time it is information-theoretically split across **three physically disjoint realms** such that any proper subset has strictly **zero mutual information** ($I = 0$) with $M$:

$$M = S_{\text{node}} \;\oplus\; S_{\text{token}} \;\oplus\; S_{\text{ephemeral}}$$

1. **Realm 1 — The Stationary Sanctuary Share ($S_{\text{node}}$):** Stored on the Home Node's encrypted NVMe, sealed beneath an **SRAM PUF + active tamper-zeroizing hardware boundary**. If the Home Node is stolen, subpoenaed, or exfiltrated over the network, $S_{\text{node}}$ is statistically indistinguishable from pure white noise.
2. **Realm 2 — The Carried Physical Token Share ($S_{\text{token}}$):** Stored on a physically carried personal artifact (dedicated hardware token / phone Secure Element / high-capacity portable entropy drive) paired strictly via **physical proximity** (NFC / USB-C / UWB), never transmitted over the internet. If stolen alone, $S_{\text{token}}$ is also pure uniform random noise.
3. **Realm 3 — The Living Person Gate ($S_{\text{person}}$ via Fuzzy Extractor):** Derived transiently *only in the live presence of the human* via a **Fuzzy Extractor** (Dodis, Reyzin, & Smith, EUROCRYPT 2004) combining noisy local biometric measurements + a cognitive secret (passphrase/gesture) + ultra-wideband (UWB) physical co-presence verification.
   - *Rigorous Shannon Entropy Accounting:* Human biometrics and passphrases supply ~60–128 bits of min-entropy, **not** gigabytes. Therefore, for **Tier-0 Crown-Jewel Data** (megabytes to gigabytes of identity keys, diaries, private memories), $S_{\text{token}}$ supplies the full Shannon-bound entropy ($|S_{\text{token}}| = |M|$, generated from hardware TRNG) while $S_{\text{person}}$ gates live hardware unsealing of *both* the Home Node PUF and the carried Token's Secure Element and mixes into a volatile session mask. Neither device ever exports its share unless live human presence is actively verified; the moment the person leaves, volatile RAM is overwritten and $M$ **ceases to exist anywhere in the universe**.

```mermaid
flowchart TD
    subgraph ABSENT ["1. ABSENT STATE: Zero Mutual Information at Rest"]
        N["Home Node NVMe: Share S_node (Uniform Noise) guarded by SRAM PUF + Tamper Mesh"]
        T["Carried Personal Token: Share S_token (Uniform Noise), Hardware TRNG Pad, Air-Gapped Sync"]
        H["Living Person Absent: No Biometric / Cognitive Input"]
    end

    subgraph PRESENCE ["2. LIVE CO-PRESENCE: Transient Materialization"]
        FE["Fuzzy Extractor (Dodis et al.): Live Biometric + Cognitive Secret + UWB Proximity"]
        RAM["Volatile Locked SRAM (Non-Swappable): M = S_node XOR S_token (Materialized Fact)"]
    end

    subgraph OUTPUT ["3. INTERACTION: Non-Transferable Truth"]
        DVP["Designated-Verifier Proof / Repudiable MAC (Convincing Live, Unprovable to 3rd Parties)"]
        DEC["Deniable Decoy Chamber (Coercion-Resistant Plausible Alternate Volume)"]
    end

    subgraph DEPART ["4. DEPARTURE / INTRUSION: Observer-Effect Collapse"]
        ZERO["Microsecond Zeroization: RAM Wiped, PUF Powered Down -> Pure Noise Restored"]
    end

    N -->|"Unsealed Only on Local Presence"| RAM
    T -->|"NFC / UWB Proximity Transfer"| RAM
    FE -->|"Authorizes Unsealing"| RAM
    RAM --> DVP
    RAM --> DEC
    RAM -->|"Proximity Lost / Case Breached / Power Off"| ZERO
```

#### Pillar II: Non-Transferable & Repudiable Truth (Preventing Data from Existing as "Fact" Outside Presence)
Even if a person temporarily shares a fact during a live interaction, conventional digital signatures turn fleeting human expression into permanent, weaponizable, third-party-verifiable artifacts. PBEE ensures that **outside the live presence of the person, recorded bits cannot function as verifiable fact**:

1. **Designated-Verifier Proofs (Jakobsson, Sako, & Impagliazzo, EUROCRYPT 1996):** Allows Alice to prove a statement (e.g., age, membership, consent, identity attribute) *exclusively* to Bob. Because Bob possesses the algebraic capability to simulate an indistinguishable transcript himself without Alice's help, **Bob cannot prove to any third party (court, broker, AI scraper, adversary) that Alice ever made the statement**. The proof exists as *truth* only inside the live bilateral relationship; exported outside, it collapses into non-evidence.
2. **Repudiable Messaging & Session Ephemerality:** Built on **Off-the-Record Messaging** (Borisov, Goldberg, & Brewer, WPES 2004) and Signal's **X3DH / PQXDH** (Marlinspike & Perrin 2016, formally verified in Lean 4 by AlphaProof Code in Nov 2026), replacing non-repudiable public-key signatures on messages with symmetric MACs (or Wegman-Carter authenticators) that either participant could forge after the fact—preserving live authentication while destroying forensic third-party attribution.
3. **Deniable Encryption & Coercion-Resistant Chambers (Canetti, Dwork, Naor, & Ostrovsky, CRYPTO 1997; Sahai & Waters, STOC 2014):** Canetti et al. formalized encryption allowing a coerced user to open a ciphertext to a plausible decoy plaintext with valid-looking fake randomness (solved in the general public-key setting by Sahai & Waters via $i\mathcal{O}$ in STOC 2014). Practically in 2026, combining **hidden outer/inner volumes** with **uniform TRNG chaff partitions** ensures that even under physical coercion, the presence of a hidden Tier-0 share is mathematically indistinguishable from unallocated disk noise.

---

### 4.2 Hard Physical & Theoretical Limits (Honest Boundary Analysis)

Architectural integrity requires drawing an unsparing line between what physics guarantees today versus what remains an open engineering frontier:

| Property | Classical Silicon + Physics (Buildable in 2026) | True Quantum Cryptography (Future Horizon) | Hard Physical / Theoretical Wall |
| :--- | :--- | :--- | :--- |
| **Immunity to AI Math Proofs** | **100% Achievable Today** via OTP / Shamir / XOR splitting + Wegman-Carter MACs + BSM. | Same information-theoretic foundation. | **Shannon's Entropy Tax:** $H(K) \ge H(M)$. Pure ITS requires carrying random key material equal in size to the protected Tier-0 data (practical for MB–GBs; hybridize with 256-bit symmetric AEAD for TBs). |
| **Measurement Destroys Data (Observer Effect)** | **Boundary-Only Emulation** via SRAM/Optical PUFs + FIPS 140-3 Level 4 tamper-zeroizing meshes. | **Intrinsic to the Ciphertext** (Broadbent-Islam Certified Deletion; Broadbent-Lord Unclonable Encryption). | **The Classical Copyability Wall:** Once classical bits are materialized in RAM or displayed on glass, a compromised local OS, DMA implant, or camera can passively copy them without physical disturbance. Classical observer effects require trusting the hardware enclosure boundary. |
| **Quantum Memory Coherence Time (2026 State of the Art)** | N/A (volatile SRAM / flash holds bits indefinitely while powered/stored). | **Experimental Records (2015–2026):**<br>• 2D Superconducting transmons: **>1 ms** (Bland et al., *Nature* Nov 2025, tantalum-on-silicon)<br>• Single trapped $^{171}\text{Yb}^+$ ion: **>10 min**<br>• Optical AFC memory: **1 hour** (Ma et al., *Nature Comm.* 2021)<br>• Rare-earth nuclear spins ($\text{Eu}^{3+}:\text{Y}_2\text{SiO}_5$): **6 to >18 hours** (Zhong et al., *Nature* 2015; ANU breakthroughs) | **Years-Long Quantum Storage Does Not Exist in 2026:** Even the world-record >18-hour solid-state nuclear-spin memory requires liquid-helium cryostats (~2–4 K) and precision magnetic shielding, not a pocket token or home server. True long-term quantum certified deletion / unclonable storage at rest awaits room-temperature or compact fault-tolerant quantum memories. |
| **Spacetime-Bound Existence** | **Local Physical Proximity** (NFC / UWB time-of-flight ~centimeter ranging + wired USB-C). | **Quantum Position Verification** (Bluhm et al., *Nature Physics* 2022). | Classical UWB time-of-flight resists remote internet attacks but assumes honest local transceiver hardware; quantum QPV requires entanglement limits on colluding adversaries (Buhrman et al. 2014). |

**Bottom Line:** Do **not** wait for consumer quantum memories to defend against 2026's AI math revolution. Classical **Information-Theoretic Presence Splitting + Physical Proximity + PUF/Tamper-Zeroizing Hardware** already defeats *infinite mathematical intelligence* and *Harvest Now, Decrypt Later* today—with zero dependency on unproven algebraic assumptions.

---

### 4.3 Actionable Upgrade Path: The Digital Sanctuary Layer 3 Anti-AI-Math Defense Stack

To insulate **Layer 3** of the Digital Sanctuary (Home Node + Personal Phone/Token + Living Person) against both the late-2026 AI cryptanalytic acceleration and future quantum hardware, adopt a **six-layer defense stack**:

#### 1. Retire Exposed Structured Public-Key Surfaces Immediately
- **Audit and eliminate** all long-lived RSA and **ECDSA P-256 (`secp256r1`)** trust anchors (directly neutralizing the March 15, 2027 browser deprecation and Dec 5, 2026 AI-lab classical weakness warning).
- Where asymmetric identity/software-update signing is unavoidable, migrate root verification keys to **NIST FIPS 205 (SLH-DSA / SPHINCS+)**—purely hash-based signatures with zero lattice, factoring, or elliptic-curve algebraic structure.
- For all network tunnels (e.g., remote Phone ↔ Home Node WireGuard/TLS links), enforce **Triple-Hybrid Key Agreement**:
  $$\text{SessionKey} = \mathrm{HKDF}(\text{X25519} \;\|\; \text{ML-KEM-1024} \;\|\; \text{PSK}_{\text{physically-paired}})$$
  Even if an AI mathematician completely collapses *both* elliptic curves and Module-LWE simultaneously, the session remains protected by the 256-bit physically paired pre-shared key ($\text{PSK}$), achieving high-muddle symmetric resilience.

#### 2. Implement Tiered Information-Theoretic Storage (Zero-Math Crown Jewels)
Partition Sanctuary storage into two mathematically distinct tiers:
- **Tier 0 — Crown-Jewel Soul Vault (Pure Information-Theoretic Security, $I = 0$):**
  - Scope: Master identity seeds, private journals, legal/medical/mental-health records, intimate relationships, personal AI memory graph summaries (typically **100 MB – 32 GB**).
  - Mechanism: At physical pairing (USB-C / local docked cradle), Home Node and Personal Token generate and synchronize gigabytes of pure hardware TRNG pad (or continuous XOR shares). Every Tier-0 record is stored as $S_{\text{node}} = M \oplus S_{\text{token}}$ with a **Wegman-Carter universal-hash MAC** (or Poly1305/BLAKE3 keyed by fresh pad slice).
  - Security guarantee: **Provably unbreakable by any AI mathematician or quantum computer for all time.** Stealing the Home Node or any cloud mirror yields literally zero bits of information.
- **Tier 1 — Bulk Media & Archive Vault (High-Muddle Symmetric AEAD + Split Keys):**
  - Scope: Photos, video, raw audio, large datasets (hundreds of GB to multi-TB).
  - Mechanism: Encrypted with **256-bit high-muddle symmetric AEAD** (**XChaCha20-Poly1305** or **AES-256-GCM-SIV** with per-chunk nonce derivation via **BLAKE3**), whose per-object data encryption keys (DEKs) live inside the **Tier-0 Information-Theoretic Vault**.

#### 3. Enforce Physical-Proximity Co-Presence & Disjoint Multi-Shard Custody
- Use a **$(2, 3)$ Shamir / XOR custody topology** for Tier-0 recovery seeds and critical roots:
  1. **Home Node Share** (bound to local hardware PUF).
  2. **Carried Personal Token / Phone Secure Element Share** (paired physically, never cloud-synced).
  3. **Offline Physical Recovery Vault** (air-gapped tamper-evident hardware/steel share in an independent physical location, protecting against fire or lost token without introducing cloud exposure).
- Require **physical UWB / NFC proximity + biometric/cognitive Fuzzy Extractor verification** before the Personal Token releases its ephemeral share slice to the Home Node.

#### 4. Harden the Physical Observer Boundary (Home Node Hardware)
- **Zero-Key-at-Rest Boot:** Anchor the Home Node root sealing key to an **SRAM PUF / hardware Secure Element** (e.g., TPM 2.0 / Apple Secure Enclave / dedicated OpenTitan-class RoT) so raw key bits never sit in flash/NVMe when powered off.
- **Volatile-Only Materialization:** Reconstruct Tier-0 plaintext strictly inside **pinned, non-swappable volatile RAM** (`mlock`, swap disabled, hardware RAM encryption such as AMD SEV / Intel TME / Apple Silicon memory protection). Configure an aggressive **presence watchdog**: if UWB/NFC proximity drops, the session idles, or chassis tamper switches trigger, execute immediate memory zeroization (zeroing + cache flush).
- **Tamper-Responding Enclosure Roadmap:** For high-threat users, house the Home Node Root-of-Trust module inside a **FIPS 140-3 Level 3/4 active tamper-zeroizing HSM / enclosure** so physical probing physically annihilates the node's local share.

#### 5. Default External Interactions to Repudiable, Designated-Verifier Protocols
- Use **Signal's PQXDH + Double/Triple Ratchet** (benefiting directly from DeepMind's Nov 2026 Lean 4 machine-code verification of `libsignal`) for sanctuary-to-sanctuary messaging, ensuring forward secrecy, post-compromise security, and repudiability.
- For third-party credential attestations (proving attributes without leaving permanent signed receipts), implement **Designated-Verifier Proofs** so statements lose cryptographic evidentiary force outside the live counterparty session.
- Maintain **deniable outer/inner volumes** padded with TRNG noise on both the Home Node and Personal Token so coercion yields plausible decoy data with zero statistical evidence of hidden Tier-0 existence.

#### 6. Build a Modular Quantum-Ready Interface (2027–2035+ Horizon)
Abstract Layer 3's vault lifecycle behind three explicit protocol traits:
- `Materialize(presence_proof, proximity_channel)` — today backed by ITPS + Fuzzy Extractor + UWB; future-upgradeable to **Bluhm–Christandl–Speelman QPV**.
- `CertifiedDelete(object_id) -> Receipt` — today backed by cryptographic share shredding + NVMe crypto-erase + physical zeroization; future-upgradeable to **Broadbent–Islam / Bartusek–Khurana Quantum Certified Deletion** as solid-state quantum memories mature.
- `IssueOneShotCapability(scope)` — today backed by hardware-counter-enforced Secure Element tokens; future-upgradeable to **Shmueli–Zhandry One-Shot Signatures**.

---

## Primary Sources & Verified Bibliography

### Track 1: 2025–2026 AI Math Proofs, Cryptanalysis & Cryptographic Advisories
1. **Anthropic & OpenAI** (Dec 5, 2026). *Joint statement from Anthropic and OpenAI on recent advances in cryptography*. [https://www.anthropic.com/news/joint-statement-from-anthropic-and-openai-on-recent-advances-in-cryptography](https://www.anthropic.com/news/joint-statement-from-anthropic-and-openai-on-recent-advances-in-cryptography) and [https://openai.com/index/joint-statement-from-openai-and-anthropic-on-recent-advances-in-cryptography/](https://openai.com/index/joint-statement-from-openai-and-anthropic-on-recent-advances-in-cryptography/)
2. **Anthropic** (Nov 30, 2026). Four AI-discovered lattice cryptography papers & Lean 4 formalizations (*Galactic quasi-polynomial quantum algorithms for integral and module lattices*; *Approximate search SVP reduces to SIS and SIVP and, quantumly, to LWE and GapSVP*; *A converse of the dual attack, and a quantum equivalence of SIVP and LWE at small noise rates*; *Public-key encryption from GapSVP within $\tilde{O}(n)$, classically*) and Nov 23, 2026 $\mathrm{VP} \neq \mathrm{VNP}$ formalization. GitHub: [https://github.com/anthropics/formal-math](https://github.com/anthropics/formal-math)
3. **Cryptography Incident Review Group (CIRG)** (Nov 30, 2026). *Initial Assessment of Anthropic's Lattice Cryptography Papers*. [https://cirg.org/](https://cirg.org/)
4. **National Security Agency (NSA), CISA, & ONCD** (Dec 2, 2026). *Immediate Actions to Push Toward Post-Quantum* / NSA PQC Transition Advisory. [https://www.nsa.gov/Press-Room/Press-Releases-Statements/Press-Release-View/Article/4039411/nsa-advises-immediate-transition-to-post-quantum-cryptography-to-protect-nation/](https://www.nsa.gov/Press-Room/Press-Releases-Statements/Press-Release-View/Article/4039411/nsa-advises-immediate-transition-to-post-quantum-cryptography-to-protect-nation/)
5. **Bruce Schneier** (Nov 30, 2026). *Will AI Break Cryptography This Week?* (citing Ian Cassels' "math-to-muddle" principle). [https://www.schneier.com/blog/archives/2026/11/will-ai-break-cryptography-this-week.html](https://www.schneier.com/blog/archives/2026/11/will-ai-break-cryptography-this-week.html)
6. **Scott Aaronson** (Dec 5, 2026). *BQP lives another day!* *Shtetl-Optimized*. [https://scottaaronson.blog/?p=8662](https://scottaaronson.blog/?p=8662)
7. **Google DeepMind** (Nov 10, 2026). *AlphaProof Code: Verifying Signal's Security at the Machine-Code Level* (`libsignal` v0.105.4). Technical Paper: [https://deepmind.google/documents/36/Formal_Verification_of_Signal_4.pdf](https://deepmind.google/documents/36/Formal_Verification_of_Signal_4.pdf) | Project Page: [https://google-deepmind.github.io/code-verification/](https://google-deepmind.github.io/code-verification/)
8. **Novikov, A., Vũ, N., Eisenberger, M., Dupont, E., Huang, P.-S., Wagner, A. Z., et al.** (Google DeepMind, Jun 2025). *AlphaEvolve: A coding agent for scientific and algorithmic discovery*. [arXiv:2506.13131](https://arxiv.org/abs/2506.13131)
9. **Wenger, E., Chen, M., Charton, F., & Lauter, K.** (2022). *SALSA: Attacking Lattice Cryptography with Transformers*. IACR Cryptology ePrint Archive [2022/935](https://eprint.iacr.org/2022/935) (NeurIPS 2022).
10. **Nolte, N., Malhou, M., Wenger, E., Charton, F., Lauter, K., et al.** (2024). *The cool and the cruel: separating hard parts of LWE secrets*. IACR ePrint [2024/374](https://eprint.iacr.org/2024/374) (AFRICACRYPT 2024).
11. **Postlethwaite, E., Karenin, A., Kirshanova, E., Nowakowski, J., Pulles, L., Virdia, F., & Vié, P.** (2025/2026). *Cool + Cruel = Dual, and New Benchmarks for Sparse LWE*. IACR ePrint [2025/1002](https://eprint.iacr.org/2025/1002) (EUROCRYPT 2026).
12. **Castryck, W., & Decru, T.** (2022/2023). *An efficient key recovery attack on SIDH*. IACR ePrint [2022/975](https://eprint.iacr.org/2022/975) (EUROCRYPT 2023).
13. **NIST** (Aug 13, 2024). *FIPS 203 (ML-KEM)*, *FIPS 204 (ML-DSA)*, and *FIPS 205 (SLH-DSA)* Post-Quantum Cryptography Standards. National Institute of Standards and Technology.

### Track 2: Information-Theoretic Security, Bounded-Storage Model & Everlasting Security
14. **Shannon, C. E.** (1949). *Communication Theory of Secrecy Systems*. *Bell System Technical Journal*, 28(4), 656–715.
15. **Shamir, A.** (1979). *How to Share a Secret*. *Communications of the ACM*, 22(11), 612–613.
16. **Wegman, M. N., & Carter, J. L.** (1981). *New Hash Functions and Their Use in Authentication and Set Equality*. *Journal of Computer and System Sciences*, 22(3), 265–279.
17. **Ben-Or, M., Goldwasser, S., & Wigderson, A.** (1988). *Completeness Theorems for Non-Cryptographic Fault-Tolerant Distributed Computing*. *Proceedings of STOC 1988*, 1–10.
18. **Maurer, U. M.** (1992). *Conditionally-Perfect Secrecy and a Provably-Secure Randomized Cipher*. *Journal of Cryptology*, 5(1), 53–66. (Extended with **Cachin, C., & Maurer, U.**, *Unconditional Security Against Memory-Bounded Adversaries*, CRYPTO 1997.)
19. **Raz, R.** (2018). *Fast Learning Requires Good Memory: A Time-Space Lower Bound for Parity Learning*. *Journal of the ACM*, 66(1), Article 3 (preliminary version: FOCS 2017).
20. **Guan, J., & Zhandry, M.** (2019). *Simple Schemes in the Bounded Storage Model*. *EUROCRYPT 2019*, LNCS 11478, 500–524. IACR ePrint [2019/507](https://eprint.iacr.org/2019/507).
21. **Müller-Quade, J., & Unruh, D.** (2007/2010). *Long-Term Security and Universal Composability*. *TCC 2007* / *Journal of Cryptology*, 23(4), 594–671 (2010).
22. **Unruh, D.** (2013). *Everlasting Multi-Party Computation*. *CRYPTO 2013*, LNCS 8043, 380–397. IACR ePrint [2012/177](https://eprint.iacr.org/2012/177).

### Track 3: Quantum Observer-Effect Primitives, PUFs & Experimental Limits
23. **Broadbent, A., & Islam, R.** (2020). *Quantum Encryption with Certified Deletion*. *TCC 2020*, LNCS 12552, 92–122. [arXiv:1910.03551](https://arxiv.org/abs/1910.03551)
24. **Bartusek, J., & Khurana, D.** (2023). *Cryptography with Certified Deletion*. *CRYPTO 2023*. [arXiv:2207.01754](https://arxiv.org/abs/2207.01754)
25. **Kitagawa, F., Nishimaki, R., & Yamakawa, T.** (2023). *Publicly Verifiable Deletion from Minimal Assumptions*. *TCC 2023*. IACR ePrint [2023/538](https://eprint.iacr.org/2023/538).
26. **Hiroka, T., Kitagawa, F., Morimae, T., Nishimaki, R., Pal, T., & Yamakawa, T.** (2024). *Certified Everlasting Secure Collusion-Resistant Functional Encryption, and More*. *EUROCRYPT 2024*.
27. **Aaronson, S.** (2009). *Quantum Copy-Protection and Quantum Money*. *Proceedings of CCC 2009*, 229–242.
28. **Broadbent, A., & Lord, S.** (2020). *Uncloneable Quantum Encryption via Oracles*. *TQC 2020*, LIPIcs 158, 4:1–4:22. [arXiv:1903.00130](https://arxiv.org/abs/1903.00130)
29. **Coladangelo, A., Majenz, C., & Poremba, A.** (2020/2024). *Quantum copy-protection of compute-and-compare programs in the quantum random oracle model*. *Quantum*, 8, 1330 (2024). [arXiv:2009.13865](https://arxiv.org/abs/2009.13865)
30. **Ananth, P., & Kaleoglu, F.** (2021). *Unclonable Encryption, Revisited*. *TCC 2021*. [arXiv:2103.15009](https://arxiv.org/abs/2103.15009)
31. **Amos, R., Georgiou, M., Kiayias, A., & Zhandry, M.** (2020). *One-shot Signatures and Applications to Hybrid Quantum/Classical Authentication*. *STOC 2020*, DOI: `10.1145/3357713.3384304`. IACR ePrint [2020/107](https://eprint.iacr.org/2020/107).
32. **Shmueli, O., & Zhandry, M.** (2025). *On One-Shot Signatures, Quantum vs Classical Binding, and Obfuscating Permutations*. [arXiv:2507.12456](https://arxiv.org/abs/2507.12456)
33. **Kent, A., Munro, W. J., & Spiller, T. P.** (2011). *Quantum tagging: Authenticating location via quantum information and relativistic signaling constraints*. *Physical Review A*, 84, 012326. [arXiv:1008.2147](https://arxiv.org/abs/1008.2147)
34. **Buhrman, H., Chandran, N., Fehr, S., Gelles, R., Goyal, V., Ostrovsky, R., & Schaffner, C.** (2014). *Position-Based Quantum Cryptography: Impossibility and Constructions*. *SIAM Journal on Computing*, 43(1), 150–178 (preliminary version: CRYPTO 2011).
35. **Unruh, D.** (2014). *Quantum Position Verification in the Random Oracle Model*. *CRYPTO 2014*, LNCS 8617, 1–18.
36. **Bluhm, A., Christandl, M., & Speelman, F.** (2022). *A single-qubit position verification protocol that is secure against multi-qubit attacks*. *Nature Physics*, 18, 623–626, DOI: [10.1038/s41567-022-01577-0](https://doi.org/10.1038/s41567-022-01577-0). [arXiv:2104.06301](https://arxiv.org/abs/2104.06301)
37. **Pappu, R., Recht, B., Taylor, J., & Gershenfeld, N.** (2002). *Physical One-Way Functions*. *Science*, 297(5589), 2026–2030.
38. **Guajardo, J., Kumar, S. S., Schrijen, G.-J., & Tuyls, P.** (2007). *FPGA Intrinsic PUFs and Their Use for IP Protection*. *CHES 2007*, LNCS 4727, 63–80.
39. **Škorić, B.** (2012). *Quantum Readout of Physical Unclonable Functions*. *International Journal of Quantum Information*, 10(01), 1250001.
40. **Arapinis, M., Delavar, M., Doosti, M., & Kashefi, E.** (2021). *Quantum Physical Unclonable Functions: Possibilities and Impossibilities*. *Quantum*, 5, 475. [arXiv:1910.02126](https://arxiv.org/abs/1910.02126)
41. **NIST** (Mar 22, 2019). *FIPS PUB 140-3: Security Requirements for Cryptographic Modules* (aligned with ISO/IEC 19790).
42. **Zhong, M., Hedges, M. P., Ahlefeldt, R. L., Bartholomew, J. G., Beavan, S. E., Wittig, S. M., Longdell, J. J., & Sellars, M. J.** (2015). *Optically addressable nuclear spins in a solid with a six-hour coherence time*. *Nature*, 517, 177–180.
43. **Ma, Y., Ma, Y.-Z., Zhou, Z.-Q., Li, C.-F., & Guo, G.-C.** (2021). *One-hour coherent optical storage in an atomic frequency comb memory*. *Nature Communications*, 12, 2381.
44. **Bland, M. P., Bahrami, F., de Leon, N. P., Houck, A. A., et al.** (Nov 2025). *Millisecond lifetimes and coherence times in 2D transmon qubits*. *Nature* (2025).

### Track 4: Presence-Bound Ephemeral Existence, Fuzzy Extractors, Repudiability & Deniability
45. **Dodis, Y., Reyzin, L., & Smith, A.** (2004). *Fuzzy Extractors: How to Generate Strong Keys from Biometrics and Other Noisy Data*. *EUROCRYPT 2004*, LNCS 3027, 523–540 (full version: *SIAM J. Comput.*, 2008).
46. **Jakobsson, M., Sako, K., & Impagliazzo, R.** (1996). *Designated Verifier Proofs and Their Applications*. *EUROCRYPT 1996*, LNCS 1070, 143–154.
47. **Borisov, N., Goldberg, I., & Brewer, E.** (2004). *Off-the-Record Communication, or, Why Not To Use PGP*. *Proceedings of WPES 2004*, 77–84.
48. **Marlinspike, M., & Perrin, T.** (2016). *The X3DH Key Agreement Protocol*. Signal Specification.
49. **Canetti, R., Dwork, C., Naor, M., & Ostrovsky, R.** (1997). *Deniable Encryption*. *CRYPTO 1997*, LNCS 1294, 90–104.
50. **Sahai, A., & Waters, B.** (2014). *How to Use Indistinguishability Obfuscation: Deniable Encryption, and More*. *Proceedings of STOC 2014*, 475–484.
