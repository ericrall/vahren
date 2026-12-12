# Vahren — Ready-to-Post Launch & Outreach Kit (`v0.2.0`)

> **Live URLs:** https://vahren.rall.digital · Plain-English Guide: https://vahren.rall.digital/guide/ · Repo: https://github.com/ericrall/vahren · Signed & Apple-Notarized macOS `.dmg`: https://github.com/ericrall/vahren/releases/tag/v0.2.0-alpha  
> **Zero trackers:** Zero third-party network requests, zero Google Fonts, zero cookies, zero analytics.

---

## 1. Hacker News (`Show HN`)

**Title:**
`Show HN: Vahren – Post-quantum local vault for macOS with 2-of-2 USB splitting and 127.0.0.1 AI`

**URL:** `https://vahren.rall.digital` *(or `https://github.com/ericrall/vahren`)*

**Top-Level Author Comment (post immediately after submission):**
> Hi HN — I built **Vahren** (`Apache-2.0`, Apple Silicon signed & notarized `.dmg`), a zero-cloud local encrypted vault for macOS designed for the thoughts and records you don't want sitting on someone else's server or in a plain Spotlight-indexed folder:
>
> - **Private thinking with on-device AI (`127.0.0.1`):** Think through big decisions with a local model (`llama-server` or Ollama) without sending prompts to cloud GPUs (especially relevant after *U.S. v. Heppner* in Feb 2026 confirmed consumer cloud AI chats carry zero automatic privilege).
> - **Health, therapy & medical notes:** Keep session prep, PDFs, and offline voice notes (`whisper-cli`) off Spotlight, iCloud, and third-party servers.
> - **Sensitive work, founder & legal prep:** Draft offline and export standalone encrypted `*.vahren-counsel` packets (with an authenticated Legal Reality Notice) when sharing material with a retained attorney or clinician.
> - **Travel & border defense:** Optionally split ultra-sensitive records 2-of-2 across your Mac + a paired USB drive (`S_node = C XOR S_token` — unplugging leaves mathematically 0 bits on either half), keep a zero-tell **Travel Decoy** workspace on a second passphrase, and wipe the Touch ID key wrap immediately with `⌘⇧L`.
>
> **What's under the hood (pure Rust, `forbid(unsafe_code)`, zero RSA crates in `Cargo.lock`):**
> - **`vahren-vault` + `Vahren.app` (Tauri v2, CSP `connect-src 'none'`):** Argon2id (bounded KDF params) dual-slot headers, `XChaCha20-Poly1305` with 512B/4KiB bucket padding in SQLite (`PRAGMA secure_delete = ON`, `wal_checkpoint(TRUNCATE)` on lock), atomic Re-Key & Compact crypto-shredding, and a read-only `vahren-cli inspect vault.db --json` forensic proof tool.
> - **Hardware-gated Touch ID (`vahren-macos-keychain`):** In-process Objective-C bridge storing a random 32-byte KEK in Apple's Data Protection Keychain (`kSecUseDataProtectionKeychain` + `.biometryCurrentSet`) wrapping the vault roots — raw passphrase is never stored, and unsigned builds disable Touch ID instead of downgrading.
> - **Post-quantum core (`vahren-core`):** RustCrypto `fips203` (`ML-KEM-1024`) + `x25519-dalek` contributory triple-hybrid KEM, `fips205` (`SLH-DSA`) Merkle inclusion proofs, 2-of-2 XOR splitting, and an RFC 9576 Split-Attester Blinded Token PoC.
> - **Zero-tracker Plain-English Guide:** https://vahren.rall.digital/guide/ (includes a clickable 2-of-2 physical-split simulator explaining what actually matters in 2026 without fear-mongering).
>
> We just finished a full line-by-line internal security review across all 9 Rust crates, Objective-C Keychain bridge, C-FFI, Tauri IPC, and frontend JS, fixing 16 findings and documenting every one transparently in `security/INTERNAL-SECURITY-REVIEW.md`. Source is 100% Apache-2.0 — tear it apart and tell me what breaks.

---

## 2. r/privacy & r/LocalLLaMA

**Title:**
`I built an open-source, zero-cloud encrypted vault for macOS with 2-of-2 USB physical splitting, Travel Decoy, and strictly 127.0.0.1 local AI (signed & notarized)`

**Body:**
> Most of us keep either (a) our most sensitive thoughts in cloud notes / cloud AI chats where a breach, policy change, or subpoena exposes them, or (b) plain Markdown files on disk that Spotlight, backups, or anyone holding an unlocked laptop can read.
>
> I built **Vahren** (`Apache-2.0`, signed & Apple-notarized `.dmg` for Apple Silicon) to feel as calm as a paper notebook while backing it with verifiable local Rust cryptography:
>
> **4 real things you can use it for today:**
> 1. **Unfiltered thinking with local AI:** Connect strictly over raw loopback `127.0.0.1` to managed `llama-server` (`18434`/`1234`) or Ollama (`11434`). The WebView CSP sets `connect-src 'none'`, so zero prompts ever leave your Mac.
> 2. **Therapy, health & voice notes:** Record encrypted voice notes with optional offline `whisper-cli` transcription, plus encrypted PDF/image attachments — never indexed by Spotlight or uploaded anywhere.
> 3. **Sensitive career / legal prep:** Draft offline and export standalone password-encrypted `*.vahren-counsel` files when you need to send records to a lawyer or doctor.
> 4. **Travel & border crossings:** Pair any USB stick for **2-of-2 physical splitting** (`S_node = C XOR S_token` — unplug the stick and your Mac's copy leaks mathematically 0 bits), set a **Travel Decoy** workspace on a second passphrase, and hit `⌘⇧L` to purge Touch ID wrapping from Apple's Data Protection Keychain instantly.
>
> **Links (zero trackers, zero Google Fonts, zero accounts):**
> - Site & interactive demo: https://vahren.rall.digital
> - Plain-English Guide (*What "Truly Secure" Means in 2026* + live 2-of-2 USB split simulator): https://vahren.rall.digital/guide/
> - Source + our 16-item internal security review: https://github.com/ericrall/vahren (`security/INTERNAL-SECURITY-REVIEW.md`)
> - macOS `.dmg` & CLI binaries: https://github.com/ericrall/vahren/releases/tag/v0.2.0-alpha
>
> Happy to answer questions on the SQLite encryption layout, local AI integration, or trade-offs!

---

## 3. r/rust, r/cryptography & Lobste.rs (Adversarial Code Review Post)

**Title:**
`Vahren: Pure-Rust (forbid(unsafe_code), zero-RSA) post-quantum local vault, FIPS 203/205 core, macOS Data Protection Keychain bridge & internal security review`

**Body:**
> Sharing **Vahren** (`Apache-2.0`), an open-source local encrypted vault (`vahren-core` + `vahren-app` 8-crate Rust workspace + Swift 6.2 `vahren-ios` SDK) for adversarial review.
>
> **Highlights (`cargo test --release` passes across all crates with `clippy --all-targets -- -D warnings`, zero RSA crates anywhere in `Cargo.lock`):**
> - **`vahren-core`:**
>   - `hybrid_kem.rs`: `X-Wing`-style IND-CCA triple-hybrid (`x25519-dalek` with `was_contributory()` checks + RustCrypto `fips203` `ML-KEM-1024` + 256-bit `PSK`) behind a pluggable `PostQuantumKem` agility trait.
>   - `root_trust.rs`: `fips205` `SLH-DSA-SHAKE-256f` root signing amortized via RFC 6962 domain-separated Merkle inclusion proofs (index-bound).
>   - `pbee.rs`: 2-of-2 XOR physical split (`S_node = M XOR S_token`) with keyed BLAKE3 MAC and `ZeroizeOnDrop` handles.
>   - `heirloom.rs`: Constant-time `GF(256)` Shamir 3-of-5 recovery with domain-separated chamber keys and cryptographic isolation between primary and optional shared folders.
>   - `privacy_pass.rs`: RFC 9576 Split-Attester Blinded Token PoC (`ML-KEM-1024 + XChaCha20-Poly1305` sealed commitment + `SLH-DSA` attester signature + epoch verification).
> - **`vahren-vault` + `vahren-macos-keychain` + `vahren-ffi`:**
>   - Bounded Argon2id KDF (`4 MiB..256 MiB`, `t=1..10`, `p=1..4`), `XChaCha20-Poly1305` padded SQLite records, atomic `BEGIN IMMEDIATE` root key rotation + stale `.touchid-wrap` rejection, and `vahren-cli inspect` zero-passphrase forensic verification.
>   - Objective-C `kSecUseDataProtectionKeychain` + `SecAccessControlCreateWithFlags(.biometryCurrentSet)` KEK wrapper (zeroized on drop, `OSStatus` propagated on lockdown).
>   - Handle-registry `Arc<Mutex<SanctuaryVault>>` C-FFI (`catch_unwind` + string zeroization on free).
>
> We published our own line-by-line internal code review with all 16 remediated findings and known architectural trade-offs in [security/INTERNAL-SECURITY-REVIEW.md](https://github.com/ericrall/vahren/blob/main/security/INTERNAL-SECURITY-REVIEW.md).
>
> Repo: https://github.com/ericrall/vahren · Site: https://vahren.rall.digital  
> Specifically interested in critique on the SQLite plausible-deniability schema, the `X-Wing` combiner, and the macOS Data Protection Keychain / Tauri IPC boundary.

---

## 4. X / Bluesky / Mastodon Thread (4 Posts)

- **1/4:** Your password keeps strangers off your account — not the company holding the master key. After *U.S. v. Heppner* (2026) confirmed cloud AI chats carry zero courtroom privilege, I built **Vahren**: a post-quantum, zero-cloud encrypted vault for macOS that feels like a paper notebook. https://vahren.rall.digital
- **2/4:** Built for the four things you can't put in the cloud:
  1. Unfiltered thinking with 100% on-device AI (`127.0.0.1`)
  2. Health, therapy & offline voice notes off Spotlight
  3. Sensitive legal/career prep + encrypted `.vahren-counsel` handoff
  4. Travel defense: 2-of-2 USB splitting (0 bits leaked when separated), Travel Decoy & `⌘⇧L` Lockdown
- **3/4:** Not sure what actually changed in personal security in 2026? I also wrote a calm, zero-tracker 5-minute plain-English guide with a clickable 2-of-2 physical-split simulator — no jargon, no sales pitch: https://vahren.rall.digital/guide/
- **4/4:** 100% open-source (`Apache-2.0`), pure Rust (`forbid(unsafe_code)`, zero RSA, NIST `FIPS 203/205`), Developer ID signed & Apple-notarized `.dmg`, plus our full 16-finding internal security review right in the repo. Inspect every line: https://github.com/ericrall/vahren
