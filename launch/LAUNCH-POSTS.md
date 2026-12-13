# Vahren: Ready-to-Post Launch & Outreach Kit (`v0.2.0`)

> **Live URLs:** https://vahren.rall.digital · Plain-English Guide: https://vahren.rall.digital/guide/ · Repo: https://github.com/ericrall/vahren · Signed & Apple-Notarized macOS `.dmg`: https://github.com/ericrall/vahren/releases/tag/v0.2.0-alpha  
> **Quiet software:** Wholly self-contained site and app. Zero cookies, zero external fonts, zero analytics.

---

## 1. Hacker News (`Show HN`)

**Title:**
`Show HN: Vahren: Your digital home, with real walls (NIST Category 5 Rust sanctuary for macOS)`

**URL:** `https://vahren.rall.digital` *(or `https://github.com/ericrall/vahren`)*

**Top-Level Author Comment (post immediately after submission):**
> Hi HN. I built **Vahren** (`Apache-2.0`, Apple Silicon signed & notarized `.dmg`), a native macOS sanctuary designed to hold your writing, vital records, voice memos, and a private on-device AI wholly on your own machine, built on NIST's highest post-quantum tier (Category 5).
>
> **What opens up when the walls are real:**
> - **Candid writing & indoors AI (`127.0.0.1`):** Keep unfinished drafts, major decisions, and personal archives inside one private Mac workspace with 1-click local AI (`llama-server` or Ollama) and volatile in-RAM memory linking years of your own writing. Staying off remote GPUs matters more than ever after *U.S. v. Heppner* confirmed consumer AI chats carry no automatic courtroom privilege.
> - **Health, therapy & spoken memos:** Keep therapy takeaways, lab PDFs, and locally transcribed `whisper-cli` voice notes in uniform encrypted storage invisible to Spotlight.
> - **Sealed letters for your doctor or lawyer (`*.vahren-counsel`):** Draft sensitive timelines privately on your Mac and export a standalone encrypted `.vahren-counsel` file that opens only with the key you hand your retained attorney or clinician.
> - **Quiet composure, wherever you go:** Your Mac alone already runs quantum-resistant 256-bit encryption with zero dongles. For an extra mathematical wall with nothing in your pocket, keep the second half of chosen records on your own `vahren-node` Home Box over private LAN/Tailscale (or via our open `vahren-ios` iPhone proximity SDK, or an optional USB drive). Disconnected, your laptop half (`S_node = C XOR S_token`) is pure random noise and mathematically impossible to decode alone, even with infinite compute. Travel Decoy opens an ordinary notebook on the road, and `⌘⇧L` wipes active memory and Apple Data Protection Keychain Touch ID wrapping immediately.
>
> **Built for the next fifty years (pure Rust, `forbid(unsafe_code)`, no legacy RSA in `Cargo.lock`):**
> - **`vahren-vault` + `Vahren.app` (Tauri v2, CSP `connect-src 'none'`):** Bounded Argon2id dual-slot headers, 512B/4KiB bucket-padded `XChaCha20-Poly1305` SQLite (`PRAGMA secure_delete = ON`, `wal_checkpoint(TRUNCATE)` on lock), atomic Re-Key & Compact crypto-shredding, and `vahren-cli inspect vault.db --json` forensic proof.
> - **Hardware-gated Touch ID (`vahren-macos-keychain`):** In-process Objective-C bridge storing a random 32-byte KEK in Apple's Data Protection Keychain (`kSecUseDataProtectionKeychain` + `.biometryCurrentSet`). Raw passphrase stays off disk; unsigned builds disable Touch ID rather than downgrading.
> - **Post-quantum core (`vahren-core`):** RustCrypto NIST Category 5 `fips203` (`ML-KEM-1024`) + `x25519-dalek` contributory hybrid KEM, `fips205` (`SLH-DSA`) Merkle inclusion proofs, 2-of-2 XOR physical splitting, and an RFC 9576 Split-Attester Blinded Token PoC.
> - **Plain-English Guide:** https://vahren.rall.digital/guide/ (includes an interactive 2-of-2 physical-split simulator).
>
> We also completed a full line-by-line internal code review across all 9 Rust crates, Objective-C Keychain bridge, C-FFI handle registry, Tauri IPC, and frontend JS, fixing 16 findings documented openly in `security/INTERNAL-SECURITY-REVIEW.md`. Everything is Apache-2.0. Inspect the masonry and tell me where you can break it.

---

## 2. r/privacy & r/LocalLLaMA

**Title:**
`I built Vahren: your digital home, with real walls. Wholly local NIST Category 5 Rust sanctuary for macOS with zero-dongle Home Box splitting, Touch ID, and 127.0.0.1 AI`

**Body:**
> Most apps make you choose between rented cloud convenience (where a company holds the spare key to your archive) or brittle DIY setups that feel like maintaining a server rack.
>
> I built **Vahren** (`Apache-2.0`, Apple-notarized `.dmg` for Apple Silicon) to feel like stepping into a private study with thick walls:
>
> **What you keep inside:**
> 1. **Candid writing & indoors AI:** Connect strictly over raw loopback `127.0.0.1` to managed `llama-server` (`18434`/`1234`) or Ollama (`11434`), with volatile in-RAM memory linking years of your own writing. WebView CSP enforces `connect-src 'none'`.
> 2. **Health, therapy & spoken memos:** Keep encrypted voice recordings with local `whisper-cli` transcription and lab PDFs in uniform padded SQLite storage off Spotlight.
> 3. **Sealed letters for your doctor or lawyer:** Draft sensitive timelines offline and seal selected records into a standalone `.vahren-counsel` file that opens only with the key you hand them.
> 4. **Quiet composure on the road (zero dongles required):** Your Mac alone already uses quantum-resistant 256-bit encryption. For an extra mathematical wall, keep the second half of chosen records on your own `vahren-node` Home Box over private LAN/Tailscale (or via our open `vahren-ios` iPhone SDK, or an optional USB folder). Disconnected, your laptop holds mathematically 0 bits of those entries. Includes an ordinary **Travel Decoy** notebook and instant `⌘⇧L` Touch ID lockdown.
>
> **Links (quiet software: zero cookies, zero trackers, open and begin):**
> - Site (including plain-English *"Who could try to get in, and why the walls hold"*): https://vahren.rall.digital
> - Plain-English Guide + live 2-of-2 physical-split simulator: https://vahren.rall.digital/guide/
> - Source & 16-finding Internal Review: https://github.com/ericrall/vahren (`security/INTERNAL-SECURITY-REVIEW.md`)
> - Apple-notarized `.dmg` & CLI binaries: https://github.com/ericrall/vahren/releases/tag/v0.2.0-alpha

---

## 3. r/rust, r/cryptography & Lobste.rs (Adversarial Code Review Post)

**Title:**
`Vahren: Pure-Rust (forbid(unsafe_code), zero-RSA) NIST Category 5 local sanctuary, FIPS 203/205 core, macOS Data Protection Keychain bridge & internal review`

**Body:**
> Sharing **Vahren** (`Apache-2.0`), an open-source local encrypted sanctuary (`vahren-core` + `vahren-app` 8-crate Rust workspace + Swift 6.2 `vahren-ios` SDK) for adversarial review.
>
> **Architecture (`cargo test --release` passes across all crates with `clippy --all-targets -- -D warnings`, no legacy RSA crates in `Cargo.lock`):**
> - **`vahren-core`:**
>   - `hybrid_kem.rs`: `X-Wing`-style IND-CCA triple-hybrid (`x25519-dalek` with `was_contributory()` checks + RustCrypto `fips203` `ML-KEM-1024` + 256-bit `PSK`) behind a pluggable `PostQuantumKem` agility trait.
>   - `root_trust.rs`: `fips205` `SLH-DSA-SHAKE-256f` root signing amortized via RFC 6962 domain-separated Merkle inclusion proofs (index-bound).
>   - `pbee.rs`: 2-of-2 XOR physical split (`S_node = M XOR S_token`) with keyed BLAKE3 MAC and `ZeroizeOnDrop` handles.
>   - `heirloom.rs`: Constant-time `GF(256)` Shamir 3-of-5 recovery with domain-separated chamber keys and strict isolation between primary and optional shared folders.
>   - `privacy_pass.rs`: RFC 9576 Split-Attester Blinded Token PoC (`ML-KEM-1024 + XChaCha20-Poly1305` sealed commitment + `SLH-DSA` attester signature + epoch verification).
> - **`vahren-vault` + `vahren-macos-keychain` + `vahren-ffi`:**
>   - Bounded Argon2id KDF (`4 MiB..256 MiB`, `t=1..10`, `p=1..4`), `XChaCha20-Poly1305` padded SQLite records, atomic `BEGIN IMMEDIATE` root key rotation + stale `.touchid-wrap` rejection, and `vahren-cli inspect` zero-passphrase forensic verification.
>   - Objective-C `kSecUseDataProtectionKeychain` + `SecAccessControlCreateWithFlags(.biometryCurrentSet)` KEK wrapper (zeroized on drop, `OSStatus` propagated on `⌘⇧L` lockdown).
>   - Handle-registry `Arc<Mutex<SanctuaryVault>>` C-FFI (`catch_unwind` + freed-string zeroization).
>
> Full line-by-line internal review with all 16 remediated findings and honest trade-offs: [security/INTERNAL-SECURITY-REVIEW.md](https://github.com/ericrall/vahren/blob/main/security/INTERNAL-SECURITY-REVIEW.md).
>
> Repo: https://github.com/ericrall/vahren · Site: https://vahren.rall.digital  
> Looking for critique on the SQLite plausible-deniability schema, the `X-Wing` combiner, and the macOS Data Protection Keychain / Tauri IPC boundary.

---

## 4. X / Bluesky / Mastodon Thread (4 Posts)

- **1/4:** Your digital home, with real walls. I built **Vahren**, a native Apple-notarized macOS sanctuary where you keep your writing, vital records, voice memos, and a private on-device AI wholly on your Mac, open in 1 second with Touch ID. https://vahren.rall.digital
- **2/4:** What opens up when the walls are real:
  1. Candid writing + indoors on-device AI (`127.0.0.1`) that remembers years of your history
  2. Health, therapy & locally transcribed voice memos off Spotlight
  3. Sealed `.vahren-counsel` letters for your doctor or lawyer
  4. Quiet composure anywhere: zero-dongle Home Box / iPhone splitting, Travel Decoy & `⌘⇧L`
- **3/4:** Built for the next fifty years in memory-safe Rust on NIST's highest post-quantum tier (Category 5: `ML-KEM-1024` and `SLH-DSA`). Add optional zero-dongle two-half splitting with your Home Box or iPhone, and a stolen laptop alone is mathematically impossible to decode even with infinite compute. Try the live simulator: https://vahren.rall.digital/guide/
- **4/4:** 100% open-source (`Apache-2.0`), wholly on your Mac, open and begin. Read the code and our 16-finding internal engineering review directly on GitHub: https://github.com/ericrall/vahren
