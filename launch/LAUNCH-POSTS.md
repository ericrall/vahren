# Vahren: Launch & Outreach Kit (`v0.15.0` Mac / `v1.8.0` iOS TestFlight)

> **Live URLs:** https://vahren.rall.digital · Security & Threat Model: https://vahren.rall.digital/security/ · Plain-English Guide: https://vahren.rall.digital/guide/ · Source: https://github.com/ericrall/vahren · Signed & Apple-Notarized macOS `.dmg`: https://github.com/ericrall/vahren/releases/tag/v0.15.0  
> **Zero-Tracker Site:** Wholly self-contained HTML/CSS. Zero cookies, zero external scripts or fonts, zero analytics.

---

## 1. Hacker News (`Show HN`)

**Title:**
`Show HN: Vahren: Sovereign local-first encrypted AI chat and vault for Mac (Rust, Apache-2.0)`

**URL:** `https://github.com/ericrall/vahren` *(or `https://vahren.rall.digital` with real screenshots and `/security/`)*

**Top-Level Author Comment (post immediately after submission):**
> Hi HN. I built **Vahren** (`Apache-2.0`, Apple-notarized Apple Silicon `.dmg` + Homebrew cask), a sovereign local-first desktop app and native SwiftUI iOS companion that combines **private offline AI chat** with an **encrypted personal vault** (notes, PDFs, voice memos) inside one uniform `XChaCha20-Poly1305` SQLite container.
>
> **Why I built it (and where existing tools already shine):**
> - If you want 70B+ cloud frontier speed and trust TEE attestation or Swiss no-log servers, tools like **Confer**, **Maple AI**, **Tinfoil**, and **Proton Lumo** already do that well.
> - If you want a developer model workbench or plugin-heavy Markdown graph, **LM Studio**, **Ollama**, and **Obsidian** are fantastic, though LM Studio, Ollama Desktop, and Jan store chat histories in plaintext JSON/SQLite on disk.
> - If you want battle-tested Cure53-audited cross-platform encrypted notes with zero AI, **Standard Notes** is the gold standard.
> - The gap I kept hitting in 2026: after *U.S. v. Heppner* (where consumer Claude exchanges seized from home devices had zero privilege) and *NYT v. OpenAI* (court preservation overriding Temporary Chats), I wanted one open-source, biometric-locked workspace where both my local AI chats and my sensitive notes/PDFs live encrypted on my own hardware, with **0** vendor servers in the middle.
>
> **What is actually shipped in `v0.15.0` (verify locally in 60s):**
> - **Bundled local AI + True Ephemeral Chat:** Opens straight into 0-byte offline Apple Foundation Models on macOS 26+ (`vahren-apple-ai`, bound strictly to local `SystemLanguageModel.default`), plus a bundled Apple-notarized Metal `llama-server` (`127.0.0.1`) with 8-way parallel resumable downloads pinned to immutable Hugging Face commit SHAs + compiled-in SHA-256 hashes (`Qwen3` 1.7B/4B/8B/14B) and `Load Custom .gguf`. Toggle **Ephemeral Chat** for strictly RAM-only chats (zero SQLite writes, zero sync frames, instant burn or auto-wipe on lock).
> - **Volatile in-RAM Vault & PDF RAG:** Pin private notes or PDFs (pure-Rust in-RAM extraction, zero temp files, zero disk index) or import your ChatGPT/Claude `conversations.json` history completely offline.
> - **Honest Cryptography (no PQC-washing):** Active local storage, `VHRNCHAT1` chat rows, opt-in iCloud Drive E2EE `.vframe` sync (works even in the UK without Apple ADP), Local Folder Auto-Backup, and `VUR1` optical QR use **256-bit symmetric AEAD (`XChaCha20-Poly1305` + `Argon2id` + `BLAKE3`)**, which retains 128-bit security under Grover's bound with zero RSA/ECC wrap at rest. Our pure-Rust `vahren-core` / `burst_ai` / `hsm_gate` modules implement NIST FIPS 203 (`ML-KEM-1024` + `X25519`) and FIPS 205 (`SLH-DSA-SHAKE-256f`) for asymmetric envelopes/signatures, with zero legacy RSA crates in `Cargo.lock`.
> - **Touch ID + `⌘⇧L` Lockdown + Travel Decoy + Paired/Offline Phone:** Random 32B KEK in Apple Data Protection Keychain (`.biometryCurrentSet`, raw passphrase never stored). `⌘⇧L` deletes the Keychain KEK (`SecItemDelete`). Optional Paired Phone mode caps decrypted UI state to 1 note at a time with physical tap approval on iPhone (`HTTP 429` flood guard); Offline Phone exchanges notes via camera-only `VUR1` QR.
>
> **Exact Outbound Network Surface (before you open Little Snitch):**
> The Tauri WebView enforces `connect-src 'none'`. Native code has exactly four bounded paths: (1) Sparkle 2 checks `https://vahren.rall.digital/appcast.xml` (EdDSA-signed, `SUEnableSystemProfiling = false`, toggleable off in Settings), (2) user-clicked model downloads hit pinned `huggingface.co` commits, (3) opt-in iCloud Drive E2EE writes ciphertext frames to Apple's Ubiquity Container, and (4) opt-in Paired Phone / Private Home Server (`vahren-node`) runs over your LAN/Tailscale.
>
> **Explicit Pre-Audit Status & Non-Goals:**
> Vahren has **not** had an independent third-party audit yet (do not rely on it for life-critical secrets prior to Audit #1). We published our Phase 1 & 2 internal review (`security/INTERNAL-SECURITY-REVIEW.md`), `security/AUDIT-SCOPE.md`, and full non-goals (`https://vahren.rall.digital/security/`), including that no userland app stops kernel spyware or macOS 15+ `ScreenCaptureKit` on the single note open on screen, and software encryption never creates statutory attorney-client privilege.
>
> Verify locally: `cargo test --release --workspace`, `spctl --assess --type execute -vv /Applications/Vahren.app`, and `vahren-cli inspect vault.db --json`. Would love blunt critique on the SQLite padding layout, Rust <-> Swift sync wire format, and Keychain/IPC boundary.

---

## 2. `r/LocalLLaMA`

**Title:**
`I built an open-source macOS app that bundles Metal llama-server inside an encrypted vault (no plaintext JSON/SQLite chats, RAM-only Ephemeral mode, in-RAM PDF RAG, custom .gguf)`

**Body:**
> Most local LLM desktop apps (LM Studio, Ollama Desktop, Jan) are awesome developer workbenches, but they store chat logs in plaintext JSON or plaintext SQLite on disk, readable by Spotlight, Time Machine, and any userland process once your Mac is logged in.
>
> I built **Vahren** (`Apache-2.0`, Apple-notarized Apple Silicon `.dmg`, zero Homebrew or terminal needed) to put local AI directly inside a biometric-locked encrypted vault alongside your private notes and PDFs:
>
> - **Instant 0-byte start + bundled Metal `llama-server`:** Uses macOS 26+ on-device Apple Foundation Models (`SystemLanguageModel.default`, zero cloud) immediately on launch, and bundles signed Metal `llama-server` (`--ngl 99`, dynamic 16K/32K context) for offline `Qwen3` 1.7B / 4B / 8B / 14B models.
> - **8-way parallel resumable downloader with immutable pins:** Downloads in 8 concurrent 32 MiB Range chunks with Pause/Resume, pinned to immutable Hugging Face commit SHAs + compiled-in SHA-256 verification before execution, plus **Load Custom `.gguf`** and an opt-in local model scanner (LM Studio / HF cache / Downloads).
> - **True RAM-Only Ephemeral Chat:** Toggle Ephemeral mode to run chats strictly in volatile memory (zero SQLite writes, zero sync frames, instant burn or auto-wipe on lock).
> - **Encrypted `VHRNCHAT1` threads + Volatile in-RAM PDF RAG:** Saved chats live inside 512 B padded `XChaCha20-Poly1305` SQLite rows. Attach private notes or PDFs (extracted strictly in RAM, zero disk index), import ChatGPT/Claude `conversations.json` offline, or offload bigger models (32B-120B+) to your own desktop GPU over LAN/Tailscale via `vahren-node`.
>
> Honest status: pre-external-audit alpha (`Apache-2.0`), macOS Apple Silicon + iOS TestFlight today (Linux CLI/Home Box/desktop CI already building).
>
> - Repo & source: https://github.com/ericrall/vahren
> - Signed `.dmg` (`v0.15.0`) & checksums: https://github.com/ericrall/vahren/releases/tag/v0.15.0
> - Threat model & network touchpoints: https://vahren.rall.digital/security/

---

## 3. `r/MacApps`

**Title:**
`Vahren (Free, Open-Source, Apple-Notarized): Sovereign private AI chat + encrypted notes, PDFs, and voice vault for Apple Silicon with Touch ID and Spotlight exclusion`

**Body:**
> I built **Vahren** (`v0.15.0`, `Apache-2.0`, free forever for local use) for Mac users who want a clean Paper Light / Obsidian Dark home for both private AI chats and sensitive notes, PDFs, and voice memos without creating a cloud account.
>
> **Highlights:**
> - **1-second Touch ID unlock** (stores only a random 32B hardware-gated key in Apple Data Protection Keychain; press `⌘⇧L` for instant lockdown).
> - **Works offline out of the box:** Instant 0-byte Apple On-Device AI on macOS 26+, or 1-click SHA-256-verified `Qwen3` models running locally on Apple Silicon Metal (no Homebrew or terminal setup).
> - **True Ephemeral Chat:** 1-click RAM-only chat mode that never touches disk and wipes cleanly on lock.
> - **Private notes, PDFs & offline voice memos:** Hidden from Spotlight, attach files to chat strictly in RAM, import ChatGPT/Claude exports offline, export readable Markdown anytime.
> - **Sovereign backup choices:** Turn on client-side encrypted iCloud Drive sync (Mac <-> iPhone TestFlight), point automatic encrypted snapshots to any local folder/external drive with zero cloud, or print a 24-word Backup Key.
>
> Install via Apple-notarized `.dmg` or Homebrew (`brew install --cask ericrall/vahren/vahren`):
> - Site & screenshots: https://vahren.rall.digital
> - Plain-English Privacy Guide: https://vahren.rall.digital/guide/
> - Source & pre-audit security page: https://vahren.rall.digital/security/

---

## 4. `r/privacy`

**Title:**
`Vahren (Apache-2.0, pre-audit): Sovereign local-first encrypted AI chat + personal vault with explicit threat model, 4-row network disclosure, and zero cloud accounts`

**Body:**
> Sharing **Vahren** (`v0.15.0` macOS / `v1.8.0` iOS TestFlight, `Apache-2.0`) for candid review.
>
> **Where other tools win (no hype):** If you need Cure53-audited cross-platform notes today with zero AI, use **Standard Notes** (or **Notesnook**). If you need 70B+ frontier cloud speed and trust TEE hardware attestation, look at **Confer**, **Maple AI**, or **Tinfoil** (or **Proton Lumo** for Swiss no-log servers).
>
> **What Vahren focuses on:** One sovereign, open-source container uniting local offline AI (plus RAM-only **Ephemeral Chat** with zero disk writes) and encrypted notes/PDFs/voice memos behind Touch ID/Face ID and Spotlight exclusion:
> - **Client-side E2EE before any cloud touches it:** Optional iCloud Drive sync encrypts 4 KiB `XChaCha20-Poly1305` frames locally first (so E2EE still holds in the UK without Apple ADP), with a 1-click **Zero-Apple 2-of-2 Split Backup Key**, or zero-cloud **Local Folder Auto-Backup** / self-hosted `vahren-node`.
> - **Exact 4 outbound network touchpoints** (WebView CSP is `connect-src 'none'`): (1) Sparkle 2 EdDSA `appcast.xml` (zero profiling, toggleable off), (2) user-clicked commit-pinned + SHA-256-verified Hugging Face downloads, (3) opt-in iCloud Drive E2EE, (4) opt-in LAN Paired Phone / Home Server.
> - **Explicit non-goals:** Pre-external-audit (do not use for life-critical secrets yet); software encryption never creates attorney-client privilege (*U.S. v. Heppner*); no userland app defeats kernel spyware or macOS 15+ `ScreenCaptureKit` on the single note open on screen (use Offline Phone + `VUR1` camera QR for air-gap separation).
>
> Full security & threat-model page: https://vahren.rall.digital/security/  
> GitHub (`Apache-2.0`): https://github.com/ericrall/vahren

---

## 5. `r/rust` & Lobste.rs (Engineering & Cryptography Critique)

**Title:**
`Vahren: Open-source local encrypted vault & AI chat in Rust (#![forbid(unsafe_code)], zero-RSA, XChaCha20-Poly1305 SQLite, Data Protection Keychain FFI, proptest)`

**Body:**
> Sharing **Vahren** (`Apache-2.0`), an open-source Rust workspace (`vahren-core`, `vahren-vault`, `vahren-sync`, `vahren-cli`, `vahren-relay`, `vahren-node`, `vahren-ffi`, `vahren-macos-keychain`, `vahren-desktop`) plus a wire-compatible zero-dependency Swift 6.2 iOS package (`vahren-ios`) for engineering and cryptographic critique.
>
> **Highlights:**
> - `#![forbid(unsafe_code)]` across all core crypto, SQLite storage, sync, relay, CLI, and desktop crates; zero legacy RSA crates in `Cargo.lock` (CI-enforced).
> - **Storage (`vahren-vault`):** Bounded Argon2id 3-slot uniform headers (Real / Travel Decoy / 24-word Backup Key), 512 B / 4 KiB bucket-padded `XChaCha20-Poly1305` SQLite with `PRAGMA secure_delete = ON`, `wal_checkpoint(TRUNCATE)` on lock, 8 chaff rows, permanent-delete sync tombstones, atomic root-key rotation (`BEGIN IMMEDIATE`), RAM-only Ephemeral Chat, and pure-Rust in-RAM PDF extraction.
> - **Sync & Air-Gap (`vahren-sync`, `ur_qr.rs`):** 4 KiB hash-chained E2EE `.vframe` deltas with associative/commutative causal-frontier + `VHRNCHAT1` message-union merge (verified via live Rust <-> Swift interop tests) plus rateless Luby/XOR fountain-coded `VUR1` animated QR + `rqrr` webcam decoding.
> - **PQ Protocol Crates (`vahren-core`, `burst_ai.rs`, `hsm_gate.rs`):** Active at-rest/sync data uses 256-bit symmetric AEAD (`2^128` Grover bound); asymmetric protocol crates use RustCrypto `fips203` (`ML-KEM-1024`) + `x25519-dalek` contributory hybrid KEM and `fips205` (`SLH-DSA-SHAKE-256f`) + Merkle inclusion proofs.
>
> Pre-audit scope & Phase 2 internal review: https://github.com/ericrall/vahren/blob/main/security/AUDIT-SCOPE.md  
> Security page: https://vahren.rall.digital/security/

---

## 6. X / Bluesky / Mastodon Thread (4 Posts)

- **1/4:** Own your AI and your archive, do not rent them. I built **Vahren** (`v0.15.0`, `Apache-2.0`, Apple-notarized Mac app): sovereign private AI chat + encrypted notes, PDFs, and voice memos wholly on your own devices. https://vahren.rall.digital
- **2/4:** Why it is different from cloud AI and plaintext local wrappers:
  1. Bundled offline Apple Silicon AI + 0-byte macOS 26 Apple AI
  2. True RAM-only **Ephemeral Chat** (0 disk writes, wipes on lock)
  3. Notes, PDFs & chats sealed in one 512B-padded `XChaCha20-Poly1305` container behind Touch ID
  4. Optional client-side E2EE iCloud Drive sync (even in UK without ADP) or zero-cloud Local Auto-Backup
- **3/4:** Radical honesty upfront: pre-external-audit open source, exact 4-row outbound network table (no Little Snitch surprises), active 256-bit symmetric crypto clearly separated from PQ protocol modules, and a fair guide to when Standard Notes, Obsidian, LM Studio, or Confer is the better pick. https://vahren.rall.digital/security/
- **4/4:** Free forever for local use, `Apache-2.0`, zero cookies or trackers. Install via `.dmg` or `brew install --cask ericrall/vahren/vahren`, and inspect every line of Rust & Swift on GitHub: https://github.com/ericrall/vahren
