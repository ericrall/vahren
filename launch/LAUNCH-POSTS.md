# Vahren — Ready-to-Post Launch & Outreach Kit

> **Live URLs Wired:** Landing & playable prototype at `https://vahren.rall.digital` (direct prototype: `https://vahren.rall.digital/prototype/vahren-prototype.html`) and public repository at `https://github.com/ericrall/vahren`. Zero UTM tracking parameters or analytics.

---

## 1. Hacker News (`Show HN`)

**Title:**
`Show HN: Vahren – Open blueprint, UX demo, and Rust PoC for a post-Heppner, PBEE digital sanctuary`

**URL:** `https://vahren.rall.digital` (or `https://github.com/ericrall/vahren`)

**Top-Level Author Comment (post immediately after submission):**
> Hi HN — I spent the past few days trying to answer a concrete design question: *what is the purest organizational, legal, cryptographic, and UX structure that could actually exist to let a normal person store their whole life and private AI reflections with zero blind trust — without DIY self-hosting misery?*
>
> Two 2026 developments forced the design past standard "E2EE + nice privacy policy" assumptions:
> 1. ***U.S. v. Heppner* (S.D.N.Y., Feb 2026)** confirmed consumer AI chats enjoy zero attorney-client or work-product privilege and can waive real legal privilege.
> 2. **Late-2026 AI theorem-proving & PQC shifts** (Anthropic/OpenAI classical weakness disclosure, Chrome's Mar 2027 `ECDSA P-256` CA cutoff, `HAWK` withdrawal, and module-lattice research) highlighted how brittle high "math-to-muddle" public-key assumptions are under Harvest Now, Decrypt Later.
>
> What's in the repo (`Apache-2.0` / `CC-BY-SA 4.0`, zero trackers):
> - **Live playable prototype** (`prototype/vahren-prototype.html`, single zero-build file): test 60s zero-account onboarding, walking 14.5m away to watch Tier-0 PBEE volatile SRAM zeroize into white noise (`I = 0`), 1-tap 5th-Amendment Lockdown + Travel Decoy, counsel-directed *Kovel* Chambers, 3-of-5 Heirloom `INCINERATE`/`BEQUEATH`, and RFC 9576 Privacy Pass unlinkable billing.
> - **Runnable Rust reference crate (`vahren-core/`)**: zero `unsafe`, Clippy clean, 8/8 passing adversarial tests using real pure-Rust `fips203` (`ML-KEM-1024`), `fips205` (`SLH-DSA-SHAKE-256f`), `x25519-dalek`, `chacha20poly1305`, `zeroize`, and `blind-rsa-signatures` (RFC 9474). On Apple Silicon (`cargo run --release`): IND-CCA `X-Wing` Triple-Hybrid (`X25519 + ML-KEM-1024 + PSK`) runs in `0.26 ms`; 3-of-5 `GF(256)` Shamir + `INCINERATE` isolation runs in `0.05 ms`; RSA-2048 blind mint+redeem runs in `16.42 ms`.
> - **Six-layer founding architecture + 97-citation research dossiers** covering Swiss *Stiftung* + WY Perpetual Purpose Trust governance, legal realism, and an explicit **Residual Risk Boundary** doc (`06-adversarial-threat-model-and-verification.md`) stating what this still *cannot* solve (compromised unlocked endpoint kernels, physical coercion while co-present, 3-guardian collusion, cloud TEE silicon foundries).
>
> I'd love ruthless adversarial critique — especially on our `X-Wing` triple combiner, PBEE entropy/usability trade-offs, and Swiss *Stiftung* / Wyoming PPT bankruptcy-remoteness edge cases.

---

## 2. r/cryptography Post

**Title:**
`Open-source Rust PoC + Spec: Presence-Bound Ephemeral Existence (I=0 at rest), IND-CCA X-Wing Triple-Hybrid (ML-KEM-1024 + X25519 + PSK), FIPS 205 SLH-DSA MTCs & RFC 9474 Privacy Pass`

**Body:**
> Following the late-2026 AI cryptanalysis news (HAWK's withdrawal, classic `P-256` deprecations, module-lattice papers) and the growing gap between "math-heavy" public-key assumptions and 100-year personal confidentiality under HNDL, I put together an open architecture spec and a runnable pure-Rust reference crate (`vahren-core`, zero `unsafe`, `cargo test --release` passes 8/8):
>
> - **Tier-0 PBEE (`src/pbee.rs`):** Pure XOR presence splitting (`S_node = M XOR S_token`) across physically disjoint devices with fresh-pad keyed BLAKE3 authentication and `ZeroizeOnDrop` volatile handles gated by UWB proximity + Fuzzy Extractor — `I(M; S) = 0` at rest.
> - **IND-CCA `X-Wing`-style Triple-Hybrid (`src/hybrid_kem.rs`):** Explicitly binds `ct_x25519`, `pk_x25519`, `ct_pq`, `pk_pq`, and a physically paired 256-bit `PSK` in `SHA3-256` (avoiding Giacon–Heuer–Poettering naive concatenation pitfalls), with a pluggable `PostQuantumKem` trait ready for `HQC-256` / `FrodoKEM-1344`. Runs in `0.26 ms` on Apple Silicon.
> - **Stateless Hash-Based Root + MTCs (`src/root_trust.rs`):** `FIPS 205 SLH-DSA-SHAKE-256f` root signing amortized via RFC 6962 domain-separated Merkle Tree inclusion proofs.
> - **Heirloom 3-of-5 `GF(256)` Shamir + Cryptographic `INCINERATE` Isolation (`src/heirloom.rs`):** Proves reconstructed Estate Roots cleanly derive `BEQUEATH` chambers while remaining mathematically unable to derive `INCINERATE` chambers.
> - **Unlinkable Billing (`src/privacy_pass.rs`):** Real RFC 9474 RSA-2048 blind signatures + SHA3-256 double-spend nullifiers (`16.42 ms`).
>
> Repo: `https://github.com/ericrall/vahren` | Research dossiers (97 primary citations): `/research/`
>
> Explicitly looking for cryptographers to poke holes in the combiner, PBEE threat boundaries, and Heirloom recovery invariants.

---

## 3. r/selfhosted & r/LocalLLaMA Post

**Title:**
`Designing the "plug-and-play self-hosted sanctuary" for non-technical humans: 1-cable Home Node, 3-Tier Private AI (Local NPU -> Home 70B -> Attested OHTTP GPU), and Heirloom Estate Continuity`

**Body:**
> Most people who want off Big Tech cloud & AI hit a brick wall: DIY self-hosting breaks on updates, ports, backups, and worst of all — **what happens when you die** (your family loses access to everything, or reads raw private diaries you wanted destroyed).
>
> We published an open founding blueprint + clickable zero-tracker UX prototype (`https://vahren.rall.digital`) exploring how to combine Apple-grade calm with true hardware custody:
> - **60-second setup:** No email or cloud account; Passkey PRF local start + 1-cable Home Node auto-pairing over short-range UWB/QR (zero port-forwarding, zero DNS).
> - **3-Tier Private AI Ladder:** ~80% runs offline on your phone/laptop NPU, ~15% on your Home Node (30B–70B overnight over your private Soul Graph), and ~5% optional frontier burst over an independent OHTTP relay into an open-source reproducibly built Confidential GPU (Intel TDX / SEV-SNP + NVIDIA CC) verified client-side before sending a byte.
> - **Heirloom Estate Protocol:** 3-of-5 blind social recovery with a 30-day abortable liveness gate, where your Inner Hearth (`INCINERATE`) dies cleanly with you while family photos & life admin (`BEQUEATH`) pass smoothly to loved ones.
>
> Try the live interactive prototype (`https://vahren.rall.digital`) and tell us what still feels too complex for a non-technical parent or spouse.

---

## 4. X / Bluesky / Mastodon Launch Thread (5 Posts) + 60-Second Video Shot List

**60-Second Screen-Recording Shot List (record at `1440x900`, crisp, no audio needed, short captions):**
- `0:00–0:12`: Open live prototype -> click through 60s Ritual of Keys (zero email/account) -> land on **Inner Hearth (Gold Aura: Home PBEE Active)**.
- `0:12–0:26`: Click **Walk Away (14.5m → Zeroize PBEE)** -> watch journal entries instantly dissolve into uniform white noise (`SRAM: 0 Bytes`, `I = 0`) -> click **Return Home** to re-materialize.
- `0:26–0:40`: Click **1-Tap Lockdown** -> enter decoy passphrase (`airport-coffee-12`) -> reveal convincing **Travel Decoy** with zero hint of the hidden Sanctuary.
- `0:40–0:52`: Switch to **Heirloom & Recovery** -> trigger Verified Estate Handoff -> watch Inner Hearth show **`SHREDDED / INCINERATED`** while Life Admin & Family Memories **`BEQUEATH`**.
- `0:52–1:00`: Terminal split-screen running `cargo run --release` showing `0.26 ms` `X-Wing ML-KEM-1024 + X25519 + PSK` & `8/8 tests passed`.

**Thread:**
- **1/5:** In 2026, federal courts confirmed your AI chats have zero legal privilege (*U.S. v. Heppner*), and AI theorem provers are accelerating attacks on classical cryptography. What would the *purest possible* Digital Sanctuary look like — with plug-and-play simplicity? We open-sourced the full blueprint, playable prototype, and Rust PoC today: `https://vahren.rall.digital` *(attach 60s video)*
- **2/5:** The core cryptographic shift is **Presence-Bound Ephemeral Existence (PBEE)**. Your Tier-0 thoughts are split via pure XOR across your Home Node and carried Token (`I = 0` at rest). Walk 2 meters away and locked SRAM zeroizes. Even an infinite AI math god stealing your server gets pure white noise.
- **3/5:** Legal honesty matters more than privacy-policy theater. Vahren combines zero-yield subpoena non-possession, 1-tap 5th-Amendment Lockdown + Travel Decoy, and real attorney/clinician **Kovel Privileged Chambers** air-gapped from your personal AI so statutory privilege actually survives.
- **4/5:** Governance is permanently unsellable: a **Swiss Art. 80 Stiftung** holds the open protocol & relays, while a **Wyoming Perpetual Purpose Trust** + **Class G Golden Share Council** block VC exits, acquisitions, and bankruptcy data sales. Paid tiers use **RFC 9576 Privacy Pass** blind signatures so your credit card can never be linked to your vault.
- **5/5:** Don't trust a manifesto — play the zero-tracker UX demo (`https://vahren.rall.digital`) or run `cargo test --release && cargo run --release` on `vahren-core` (`https://github.com/ericrall/vahren`). Real `FIPS 203 ML-KEM-1024` `X-Wing` Triple-Hybrid (`0.26 ms`), `FIPS 205 SLH-DSA` MTCs, and 3-of-5 Heirloom `INCINERATE` (`0.05 ms`). Tear it apart!

---

## 5. Direct 5-Line Outreach Templates (Grants, Stewards & Counsel)

### A. Open-Source / Privacy Grant Program (NLnet, OTF, Mozilla)
> Subject: Open-source PQC + Presence-Bound Personal Vault Spec & Rust Reference Crate (`vahren-core`)
>
> Hi [Name],
>
> I'm sharing an open specification and working pure-Rust cryptographic reference crate (`Apache-2.0`) exploring **Presence-Bound Ephemeral Existence** (information-theoretic splitting across local devices), IND-CCA `X-Wing` Triple-Hybrid (`FIPS 203 ML-KEM-1024 + X25519 + PSK` with an `HQC-256` agility slot), `FIPS 205 SLH-DSA` Merkle Tree Certificates, and RFC 9474 Privacy Pass unlinkable billing.
>
> - Live interactive UX prototype (zero trackers): `https://vahren.rall.digital`
> - Repository + passing `cargo test --release` crate + 97-citation 2026 PQC/AI-cryptanalysis research: `https://github.com/ericrall/vahren`
>
> We're preparing Phase 0 steward-owned incorporation (Swiss *Stiftung* + open protocol R&D) and would welcome feedback on whether the cryptographic core and Lean 4 verification roadmap fit [Foundation]'s upcoming funding cycle.

### B. Steward-Ownership / Swiss *Stiftung* & Wyoming PPT Counsel
> Subject: Dual-jurisdiction Steward-Ownership Architecture Review (Swiss Art. 80 *Stiftung* + WY PPT + Digital Bailment)
>
> Hello [Name],
>
> We have drafted a complete founding legal & technical blueprint for a steward-owned sovereign personal cloud/AI sanctuary anchored by a **Swiss Art. 80 *Stiftung*** (protocol, relays, transparency logs) paired with a **Wyoming Perpetual Purpose Trust** + Class G Golden Share Council holding 100% voting stock of the operating PBC (with 3x-capped non-voting redeemable financing and `11 U.S.C. § 541(d)` digital bailment covenants).
>
> The draft legal charter (`01`), post-*Heppner* *Kovel* privilege architecture (`02`), playable UX demo (`https://vahren.rall.digital`), and working Rust cryptographic PoC (`https://github.com/ericrall/vahren`) are openly published for review. Would you be open to a 20-minute scoping call on formalizing the Phase 0 charter?
