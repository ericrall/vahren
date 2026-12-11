# Vahren — Ready-to-Post Launch & Outreach Kit

> **Live URLs:** `https://vahren.rall.digital` (prototype: `https://vahren.rall.digital/prototype/vahren-prototype.html`) · Repo: `https://github.com/ericrall/vahren`. Zero third-party requests, zero Google Fonts, zero analytics.
> **Pre-Flight Reminder:** Only submit `Show HN` after completing Weeks 1–4 technical teardown (Cohort D) and publishing notarized `v0.1.1` binaries + formal trademark knockout (`Vahren` vs. `Varen Technologies`).

---

## 1. Hacker News (`Show HN`)

**Title:**
`Show HN: Vahren – Local-first Rust encrypted journal & 3-of-5 heirloom vault (zero RSA, pre-audit alpha)`

**URL:** `https://github.com/ericrall/vahren` (or `https://vahren.rall.digital`)

**Top-Level Author Comment (post immediately after submission):**
> Hi HN — I'm building an open-source, local-first sanctuary (`Apache-2.0` / `CC-BY-SA 4.0`, **pre-audit alpha & pre-incorporation RFC — do not trust with life-critical secrets yet**) aimed at two concrete problems that existing cloud apps and DIY setups handle poorly:
>
> 1. **Private AI thinking after *U.S. v. Heppner* (Feb 2026):** Consumer AI chats carry zero legal privilege and can waive existing privilege; meanwhile Obsidian/plain Markdown leaves readable files on disk for Spotlight, backups, or border seizure.
> 2. **The "hit-by-a-bus" mortality paradox:** Apple Legacy Contact and shared password vaults are all-or-nothing — either your family loses deeds/accounts if you die, or grieving loved ones inherit your rawest private diaries.
>
> **What actually compiles & runs locally today (zero Node/npm, zero `unsafe`, zero RSA crates anywhere in `Cargo.lock`):**
> - **`vahren-app/` (Native Tauri v2 + Rust desktop alpha, macOS/Linux):**
>   - Argon2id (`64 MiB`) sealing two identical-length header slots (Slot 0 Real, Slot 1 zero-tell Travel Decoy or uniform random chaff).
>   - Zero-plaintext SQLite (`PRAGMA secure_delete = ON`, `wal_checkpoint(TRUNCATE)` on lock, keyed BLAKE3 bucket tags, 512-byte random-padded `XChaCha20-Poly1305` records + encrypted PDF/photo attachments, constant-size chaff rows).
>   - **Two-location Tier-0 PBEE disk split:** Pair any USB drive or external folder; sealed `Inner Hearth` entries XOR-split ciphertext (`S_node` in `vault.db`, `S_token` on USB) so unplugging the drive collapses local records into uniform noise (`I(M; S_node) = 0` with hardware TRNG pads; OS CSPRNG in software alpha).
>   - **Real 3-of-5 `GF(256)` Shamir `INCINERATE` vs `BEQUEATH`:** Export 5 `.vahren-shard` files derived strictly from `EstateRoot` (never `InnerHearthRoot`). From a locked vault, drop any 3 shards to decrypt & export `Family & Life` entries/attachments while proving `Inner Hearth` fails Poly1305 authentication.
>   - **Strictly `127.0.0.1` Local AI:** WebView CSP enforces `connect-src 'none'`; Rust `local_ai.rs` connects strictly to raw IPv4 `[127, 0, 0, 1]` (zero DNS/TLS) for Ollama / llama.cpp.
> - **`vahren-core/` (Zero-RSA Rust crypto reference crate):** `cargo test --release` verifies IND-CCA `X-Wing` Triple-Hybrid (`X25519 + FIPS 203 ML-KEM-1024 + PSK`, `0.24 ms`), `FIPS 205 SLH-DSA` Merkle proofs, 3-of-5 Heirloom isolation (`0.04 ms`), and a Post-Quantum Split KVAC billing PoC inspired by RFC 9576.
> - **Interactive zero-tracker web prototype & open architectural blueprint:** `https://vahren.rall.digital` (all legal/cloud/hardware layers — Swiss *Stiftung*, Wyoming PPT, Swiss HSM, *Kovel* chambers — are explicitly labeled as planned future architecture, not yet incorporated).
>
> Looking for ruthless forensic critique on the SQLite plausible-deniability schema, the `X-Wing` triple combiner, the Split PQ-KVAC trust boundary, and whether `v0.1` solves a real problem worth taking to an independent audit.

---

## 2. r/cryptography / Lobste.rs Technical Review Post

**Title:**
`Zero-RSA Rust PoC & Local Vault Engine: PBEE XOR Splitting, IND-CCA X-Wing (ML-KEM-1024 + X25519 + PSK), FIPS 205 SLH-DSA MTCs & Split PQ-KVAC`

**Body:**
> Sharing an open-source, unaudited pure-Rust cryptographic reference crate (`vahren-core`) and encrypted SQLite local vault engine (`vahren-vault`) for adversarial review (zero `unsafe`, **zero RSA crates anywhere in `Cargo.lock`**, CI-verified):
>
> - **Tier-0 PBEE (`vahren-core/src/pbee.rs` + `vahren-vault`):** Pure XOR split (`S_node = M XOR S_token`) with fresh-pad keyed BLAKE3 MAC and `ZeroizeOnDrop` volatile handles. In `vahren-app`, `S_node` stays in SQLite and `S_token` writes to a paired USB drive/folder. *(Note: `I(M; S_node) = 0` holds information-theoretically under physical TRNG pads; current software alpha uses `OsRng` CSPRNG.)*
> - **IND-CCA `X-Wing`-style Triple-Hybrid (`hybrid_kem.rs`):** Explicitly binds `ct_x25519`, `pk_x25519`, `ct_pq`, `pk_pq`, and a 256-bit `PSK` in `SHA3-256` with a pluggable `PostQuantumKem` agility trait (`HQC-256` / `FrodoKEM-1344` ready). `0.24 ms` on Apple Silicon.
> - **Stateless Hash-Based Root + MTCs (`root_trust.rs`):** `FIPS 205 SLH-DSA-SHAKE-256f` root signing amortized via RFC 6962 domain-separated Merkle inclusion proofs.
> - **Heirloom 3-of-5 `GF(256)` Shamir + `INCINERATE` Isolation (`heirloom.rs`):** Reconstructed `EstateRoot` derives `BEQUEATH` chamber keys via keyed BLAKE3 while `InnerHearthRoot` is cryptographically disjoint and never split.
> - **Split PQ-KVAC PoC inspired by RFC 9576 (`privacy_pass.rs`):** Client seals commitment under `ML-KEM-1024 + XChaCha20-Poly1305` for the Mint; Attester signs only the opaque ciphertext (`SLH-DSA`); Mint sorts epoch batch lexicographically and emits a blind proof (`issue_blind_proof` never sees `token_secret` or `blinding_salt`); client finalizes locally and redeems with `SHA3-256` nullifiers. *(Honest limitation: unlinkability requires operational non-collusion between Attester and Mint, so this only activates once dual-entity ops exist.)*
>
> Repo: `https://github.com/ericrall/vahren` | Prototype: `https://vahren.rall.digital` | Explicit Threat Model & Audit Status: `06-adversarial-threat-model-and-verification.md`
>
> Specifically looking for holes in the SQLite plausible-deniability layout, the `X-Wing` triple combiner, and Split PQ-KVAC edge cases.

---

## 3. Obsidian Forum / r/LocalLLaMA / r/selfhosted Post

**Title:**
`Built an open-source, zero-plaintext Rust desktop journal + 3-of-5 heirloom vault with strictly 127.0.0.1 Ollama support (pre-audit alpha)`

**Body:**
> I wanted a local-first journal and family emergency vault that solves two things plain Markdown + cloud sync doesn't:
> 1. **Zero plaintext on disk** (Argon2id + 512-byte padded `XChaCha20-Poly1305` SQLite + optional USB-drive XOR split + zero-tell Travel Decoy workspace).
> 2. **Clean mortality separation (`INCINERATE` vs `BEQUEATH`)**: export 5 `.vahren-shard` recovery files so any 3 recover your `Family & Life` notes and encrypted PDF deeds directly from a locked vault — while your private `Inner Hearth` journal stays mathematically unreadable forever.
>
> Built in pure Rust (Tauri v2 + bundled SQLite, zero Node/npm, CSP `connect-src 'none'`). Local AI connects strictly over raw IPv4 `127.0.0.1` to local Ollama (`11434`) or `llama-server` (`8080`/`1234`), with 1-click open Markdown & JSON export (and round-trip import) so you're never locked in.
>
> **Honest status:** Unaudited `v0.1` local alpha — seeking early technical testers to try the encrypted attachments, USB split, and 3-of-5 heir recovery drill before we commission our first external audit.
>
> Repo & quickstart: `https://github.com/ericrall/vahren/tree/main/vahren-app`

---

## 4. X / Bluesky / Mastodon Launch Thread (5 Posts — Honest Status Throughout)

- **1/5:** Consumer AI chats have zero legal privilege (*U.S. v. Heppner*, 2026), and all-or-nothing legacy tools force a painful choice between leaving your family locked out or exposing your rawest private diaries. I open-sourced **Vahren** — an open blueprint, zero-tracker UX demo, and pre-audit `v0.1` Rust desktop alpha: `https://vahren.rall.digital`
- **2/5:** What actually runs on disk today (`vahren-app/`, zero Node, zero RSA, CSP `connect-src 'none'`): Argon2id dual-slot encrypted SQLite (with a zero-tell Travel Decoy), encrypted PDF/photo estate attachments, `127.0.0.1`-only Ollama/llama.cpp reflections, and 1-click open Markdown/JSON export.
- **3/5:** Two primitives you can test live today: (1) **USB PBEE splitting** — unplug your paired USB folder and local `Inner Hearth` entries collapse into uniform noise (`S_node`); (2) **3-of-5 `GF(256)` Shamir Heirloom recovery** — drop 3 shards on a locked vault to unlock `Family & Life` while `Inner Hearth` stays mathematically unreadable.
- **4/5:** Why open architecture before incorporation? Our long-term blueprint maps a steward-owned Swiss *Stiftung* + Wyoming Perpetual Purpose Trust, `$6/mo` Swiss Sync, and metered Confidential AI — **none of those entities or servers exist yet.** We're validating the `v0.1` local app with 100 Design Partners and funding Audit #1 first.
- **5/5:** Zero third-party requests (not even Google Fonts), zero `unsafe`, zero RSA crates in `Cargo.lock`. Inspect `vahren-core` & `vahren-app` (`https://github.com/ericrall/vahren`) — ruthless cryptographer and UX critique welcome!

---

## 5. Direct Outreach Templates (Grants & Legal Counsel)

### A. NLnet NGI0 Commons Grant Inquiry *(Zero U.S.-Gov Funding Taint + Subsidized ROS Audit)*
> Subject: NGI0 Commons Inquiry: Zero-RSA Rust Cryptographic Vault (`vahren-core` / `vahren-vault`) & Local-First Sovereign Continuity
>
> Hello NLnet team,
>
> I am preparing an NGI0 Commons proposal for **Vahren** (`Apache-2.0`), a zero-`unsafe`, zero-RSA pure-Rust cryptographic core (`vahren-core`) and local-first encrypted SQLite vault engine (`vahren-vault` + Tauri v2 desktop app) providing:
> 1. Forensically hardened zero-plaintext local storage with dual-slot Argon2id plausible deniability and two-location XOR PBEE disk splitting (`vahren-core::pbee`).
> 2. Real 3-of-5 `GF(256)` Shamir estate recovery (`vahren-core::heirloom`) cryptographically isolating `INCINERATE` journals from `BEQUEATH` family records/attachments.
> 3. Pure-Rust NIST `FIPS 203` (`ML-KEM-1024`) `X-Wing` triple-hybrid transport, `FIPS 205` (`SLH-DSA`) Merkle proofs, and an RFC-9576-inspired Split PQ-KVAC anonymous billing PoC.
>
> Both crates compile, pass CI tests with strict Clippy, and ship with a zero-tracker interactive spec (`https://vahren.rall.digital`) and repository (`https://github.com/ericrall/vahren`). We are specifically interested in a milestone grant supporting forensic hardening, reproducible builds, and a Radically Open Security pre-audit ahead of steward-owned incorporation.

### B. Trademark & Steward-Ownership Counsel Inquiry
> Subject: U.S. *DuPont* Trademark Clearance (`Vahren` vs. `Varen Technologies`) & Future Steward-Ownership Structure
>
> Hello [Name],
>
> Before scaling our open-source local-first encrypted vault project (**Vahren**, `https://github.com/ericrall/vahren`), we need a formal U.S. Class 9/42 *DuPont* phonetic clearance opinion regarding `Varen Technologies` (`VAREN`) and Swiss IGE screening (with `Aldum` screened as our clean fallback candidate). Once we clear our Day-60 design-partner validation gate, we plan to establish a steward-owned Swiss Art. 80 *Stiftung* paired with a Wyoming Perpetual Purpose Trust — happy to share our preliminary legal screening dossier (`research/naming-and-trademark-research.md` and `01-organizational-and-legal-charter.md`).
