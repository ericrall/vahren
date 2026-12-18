# Vahren Autonomous Growth & Verified Outreach Pipeline

**Last Verified:** 2026-12-18
**Release Baseline:** macOS `v0.15.0` (Build `21`, Developer ID signed & notarized Universal DMG + Homebrew Cask `brew install --cask ericrall/vahren/vahren`) | iOS `v1.8.0` (Build `10`, public TestFlight `https://testflight.apple.com/join/2mt4f4Hs`) | Linux Desktop CI + CLI + `vahren-node` | `Apache-2.0`
**Architecture Accuracy Rule (CRITICAL for technical reviewers):**
- **macOS & Linux:** Rust cryptographic core (`vahren-core` + `vahren-vault`) + non-Electron Tauri v2 (`WKWebView` / WebKitGTK, ~15 MB, zero-network CSP `connect-src 'none'`, native Swift Keychain / Touch ID helper) + bundled Apple Silicon Metal `llama-server`.
- **iOS:** Native SwiftUI + Rust (`UniFFI`) + on-device `MLX Swift` + Face ID Secure Enclave.
- Never describe macOS as "SwiftUI on macOS" to Apple engineers or journalists.

---

## 1. What Is Already Live & Running Autonomously

### A. 24/7 Zero-Tracker SEO & AI-Search (GEO) Pages (`https://vahren.rall.digital/`)
Every page returns HTTP 200 OK, ships JSON-LD `SoftwareApplication` metadata, zero trackers, and is indexed via `robots.txt`, `sitemap.xml`, and `feed.xml` (RSS 2.0):
- Home + JSON-LD + RSS autodiscovery: `https://vahren.rall.digital/`
- Security & Pre-Audit Transparency: `https://vahren.rall.digital/security/`
- Local AI Privacy Comparison (LM Studio vs. Ollama vs. Jan vs. Vahren): `https://vahren.rall.digital/compare/local-ai-privacy/`
- Encrypted Notes Comparison (Standard Notes vs. Obsidian vs. Apple Notes vs. Vahren): `https://vahren.rall.digital/compare/encrypted-notes/`
- Post-*U.S. v. Heppner* & *NYT v. OpenAI* Private AI Brief: `https://vahren.rall.digital/use-cases/private-ai-after-heppner/`
- UK Client-Side E2EE iCloud Drive Brief (Post-ADP): `https://vahren.rall.digital/use-cases/uk-icloud-encryption/`
- Machine Discovery: `https://vahren.rall.digital/robots.txt`, `https://vahren.rall.digital/sitemap.xml`, `https://vahren.rall.digital/feed.xml`

### B. Live Open-Source Directory & Newsletter Pull Requests (182,000+ Combined GitHub Stars)
All five PRs follow each repository's `CONTRIBUTING.md` format, alphabetization, badges, and length limits:
1. **`jaywcjlove/awesome-mac` (121.2K stars, 4 languages EN/ZH/JA/KO):** https://github.com/jaywcjlove/awesome-mac/pull/6205
2. **`serhii-londar/open-source-mac-os-apps` (52.4K stars):** https://github.com/serhii-londar/open-source-mac-os-apps/pull/3093
3. **`rust-lang/this-week-in-rust` (Issue #683, 2026-12-23 Rust Walkthroughs):** https://github.com/rust-lang/this-week-in-rust/pull/9202
4. **`rafska/awesome-local-llm` (3.1K stars):** https://github.com/rafska/awesome-local-llm/pull/529
5. **`msb-msb/awesome-local-ai` (344 stars):** https://github.com/msb-msb/awesome-local-ai/pull/163

**Intentionally Deferred (Strict Rule Compliance, Tracked Automatically by `growth-radar.yml`):**
- `rust-unofficial/awesome-rust` (61.6K stars): unlocks automatically once Vahren reaches `50+` GitHub stars.
- `pluja/awesome-privacy` (20.5K stars): unlocks at 6 months maturity + active user base.
- `Lissy93/awesome-privacy` (10.2K stars): submit once past alpha/beta milestone.
- `rust-lang/this-week-in-rust`: no longer accepts bare tool links (issue #8575); submit a PR once we publish an engineering walkthrough (e.g., RustCrypto `fips203` + `UniFFI` + `MLX Swift` + RAM-only zeroization).
- `awesome-selfhosted` & `awesome-tauri`: permanently excluded (ineligible by repo rules).

### C. Wired Outreach & Publishing Infrastructure
1. **Cloudflare Email Service (`vahren.rall.digital`):**
   - Domain `vahren.rall.digital` onboarded (`status: ready`, `errors: []`) with SPF, DKIM, MX bounce, and `DMARC p=reject` provisioned on sub-labels (zero conflict with Fastmail on root `rall.digital` or GitHub Pages CNAME on `vahren.rall.digital`).
   - Live delivery verified from `hello@vahren.rall.digital` to `eric@rall.digital`.
   - CLI sender: `scripts/send-vahren-email.py` (multipart text+HTML, dedup log `launch/.outreach-sent.jsonl`, 15/day safety cap, `--dry-run`, `--check-limits`).
2. **Direct Bluesky (ATProto) + Mastodon (REST API) Publisher:**
   - CLI publisher: `scripts/publish-social.py` (zero third-party deps, PNG image upload + aspect ratio, UTF-8 byte-offset URL/hashtag facets, chained threads, `--preset wave1` verified <= 300 chars).
   - GitHub Actions workflow: `.github/workflows/social-release.yml` (auto-posts on every published GitHub Release + manual `workflow_dispatch`).
3. **Daily Autonomous Growth & Distribution Radar:**
   - Script: `scripts/growth-radar.py`
   - GitHub Actions cron: `.github/workflows/growth-radar.yml` (runs daily at 14:00 UTC + manual trigger; monitors GitHub stars/gate unlocks, Wave 1 issues, all 4 upstream PRs, HTTP 200 across all 9 live site URLs, and HN Algolia mentions; emails `eric@rall.digital` free via Cloudflare Email Service once `CLOUDFLARE_EMAIL_TOKEN` is set).

---

## 2. Platform Switch Status

1. **Email Sending (DONE - LIVE VERIFIED):**
   - **Daily Cloud Radar Digest (`radar@vahren.rall.digital` -> `eric@rall.digital`):** Scoped Cloudflare Account API Token (`vahren-email-sending`, `Email Sending Read/Write` only) minted and stored as `CLOUDFLARE_EMAIL_TOKEN` + `CLOUDFLARE_ACCOUNT_ID` in Doppler (`shared-cf/prd`) and GitHub Repo Secrets (`ericrall/vahren`). Verified live cloud delivery in GitHub Actions run `50381382951`.
   - **External 1:1 Press & Reviewer Outreach (`eric@rall.digital` or `vahren@rall.digital`):** Wired via existing `FASTMAIL_SEND_TOKEN` (`urn:ietf:params:jmap:submission`, stored in Doppler `shared-cf/prd`) inside `scripts/send-vahren-email.py --provider auto|fastmail`, sending directly to ANY external recipient at \$0/mo with real SPF/DKIM/DMARC on `rall.digital` and automatic Sent folder archiving. (Upgrading Cloudflare to Workers Paid \$5/mo is now optional unless you specifically want Cloudflare Email Service to send externally from `hello@vahren.rall.digital`.)
2. **Bluesky Auto-Publishing (NEEDS ONE-TIME SIGN-IN / ACCOUNT CREATION):**
   - Sign in or create a Bluesky account at `https://bsky.app` (already opened in the browser pane), then generate an App Password in Settings -> App Passwords (and optionally link custom domain handle `@vahren.rall.digital` via `_atproto.vahren.rall.digital` TXT DNS).
   - Store `BLUESKY_HANDLE` and `BLUESKY_APP_PASSWORD` in GitHub Repo Secrets and Doppler (`shared-cf/prd`), then run `.github/workflows/social-release.yml` (`preset: wave1`, `dry_run: false`).
3. **Mastodon Auto-Publishing (NEEDS ONE-TIME SIGN-IN / ACCOUNT CREATION):**
   - Sign in or create a Mastodon account (e.g. `https://mastodon.social` or `https://infosec.exchange`, `mastodon.social` sign-in tab is already open in the browser pane), then create an Application token (`write:statuses`, `write:media`) in Settings -> Development.
   - Store `MASTODON_INSTANCE` and `MASTODON_ACCESS_TOKEN` in GitHub Repo Secrets and Doppler (`shared-cf/prd`).

---

## 3. Verified Outreach Target Roster (Verified 2026-12-18)

Every contact below was verified directly against live official pages or public APIs. Zero guessed emails.

### Tier 1: Direct 1:1 Email / Social Press & Newsletters

| Publication / Creator | Verified Contact | Bluesky / Mastodon | Policy & Guardrails |
| :--- | :--- | :--- | :--- |
| **MacStories** | `viticci@macstories.net`, `johnvoorhees@macstories.net` | `@macstories.net` / `@macstories@mastodon.macstories.net` | 1:1 email allowed; highlight Mac + iOS TestFlight companion + screenshots. |
| **Six Colors** | `jsnell@sixcolors.com`, `dan@sixcolors.com` | `@snell.zone`, `@dmoren.com` / `@sixcolors@zeppelin.flights` | 1:1 email allowed; short Apple Silicon local AI + client-side E2EE iCloud angle. |
| **TidBITS** | `ace@tidbits.com` | `@tidbits.com` / `@TidBITS@mastodon.social` | **Human review required.** Bans press releases; NEVER use words "honest" or "genuine". |
| **Daring Fireball** | `comments@daringfireball.net` | `@gruber.foo` / `@gruber@mastodon.social` | **Mastodon mention preferred.** Non-Electron Mac packaging + native iOS SwiftUI craft. |
| **Eclectic Light Company** | `h.oakley@btconnect.com` | RSS only | **100% HUMAN-WRITTEN ONLY (zero AI drafting).** Focus strictly on macOS notarization, `biometryCurrentSet`, and RAM zeroization. |
| **Techlore / Surveillance Report** | `contact@techlore.tech` | `@techlore.tech` / `@techlore@social.lol`, `@hen@social.lol` | 1:1 email allowed; tie to cloud AI retention leaks & `/security/` transparency page. |
| **The New Oil** | `thenewoil@proton.me` or `thenewoil@tuta.com` | `@thenewoil@mastodon.thenewoil.org` | Prefers Mastodon or encrypted email; Apache-2.0 + threat-model clarity. |
| **Console.dev** | `hello@console.dev` | `@console.dev` | 1:1 email allowed; explicitly features fresh 1-2 week old self-service dev tools (`brew install --cask`). |
| **LWN.net** | `lwn@lwn.net` | `@LWN@lwn.net` | Plain text only; lead with Apache-2.0 Rust core, Linux desktop/CLI, and FIPS 203/205 + XChaCha20-Poly1305 vault. |
| **Risky Business** | `editorial@risky.biz` | `@patrick.risky.biz` / `@riskybiz@infosec.exchange` | High infosec bar; anchor in post-*Heppner* shadow-AI prompt exfiltration controls. |
| **Latent Space / AINews** | `tips@latent.space` | `@swyx.io` | AI engineering angle: Metal `llama-server` + `MLX Swift` + SHA-pinned HF downloads + encrypted memory. |
| **Rustacean Station** | `hello@rustacean-station.org` | GitHub / Discord | Maintainer interview pitch: RustCrypto `fips203`/`fips205`, `UniFFI` Swift bindings, zeroization. |
| **Simon Willison** | Mention directly on Bluesky/Mastodon | `@simonwillison.net` / `@simon@simonwillison.net` | Zero PR boilerplate; share concrete repo + SHA pinning + RAM-only mode on social. |

### Tier 2: Consumer Apple News, Privacy Creators & Web Directories

| Outlet / Directory | Verified Contact / URL | Bluesky / Mastodon | Notes |
| :--- | :--- | :--- | :--- |
| **9to5Mac** | `tips@9to5mac.com` / `https://9to5mac.com/contact/` | `@9to5mac.com` | Launch tip (macOS `v0.15.0` + iOS TestFlight `v1.8.0`). |
| **MacRumors** | `tips@macrumors.com` | `@macrumors.bsky.social` / `@macrumors@mastodon.social` | Free Apache-2.0 notarized Mac + iOS TestFlight angle. |
| **Cult of Mac** | `reviews@cultofmac.com`, `news@cultofmac.com` | `@cultofmac.com` / `@cultofmac@mastodon.social` | Dedicated review inbox; include screenshots + TestFlight link. |
| **Schneier on Security** | `schneier@schneier.com` | `@schneier.com` | Human review; ultra-brief pointer to post-*Heppner* local-AI analysis. |
| **Naomi Brockwell / NBTV** | `https://naomibrockwell.com/contact` | `@naomibrockwell.bsky.social` | Web form only; consumer privacy tutorial angle. |
| **Objective-See** | `obts@objective-see.com` / Discord | X only | Security talk CFP / Discord architecture share only. |
| **AlternativeTo** | `https://alternativeto.net/manage-item` | `@alternativeto.net` | Objective listing as alternative to ChatGPT, Claude, LM Studio, Jan, Standard Notes. |
| **OpenAlternative** | `https://openalternative.co/submit` | `@openalternative.co` / `@openalternative@mastodon.social` | Submit GitHub repo `ericrall/vahren` (`Apache-2.0`). |
| **PrivacyTools Discussions** | `https://github.com/privacytoolsIO/PrivacyTools.io/discussions` | `@privacytools@fosstodon.org` | Community nomination referencing `/security/`. |
| **r/LocalLLaMA** | `https://www.reddit.com/r/LocalLLaMA/` | N/A | Technical self-post with Metal/MLX benchmarks, RAM footprint, SHA pinning, and Apache-2.0 repo. |
| **Hugging Face Community Blog** | `https://huggingface.co/new-blog` | `@hf.co` | Technical post on immutable commit-SHA pinning for local GGUF/MLX downloads. |

---

## 4. Ready-to-Send 1:1 Outreach Templates (Send via `scripts/send-vahren-email.py`)

All templates below are plain-text, concise, non-hype, contain zero banned clichés, and state the real architecture and pre-audit status clearly.

### Template A: Apple Ecosystem Editors (MacStories / Six Colors / 9to5Mac / Cult of Mac)

```text
Subject: Vahren v0.15.0 (notarized macOS) + iOS TestFlight: Apache-2.0 local AI + encrypted vault

Hi [Name],

Quick note on a new open-source (Apache-2.0) Mac and iPhone app I just shipped: Vahren.

Most local LLM tools (Ollama, LM Studio, Jan) run models offline, but still store chat histories as plaintext on disk and leave mobile out. Vahren combines a Rust cryptographic core with a lightweight non-Electron macOS app (Tauri v2 + native Swift Keychain/Touch ID helper + bundled Apple Silicon Metal llama-server) and a native SwiftUI + MLX Swift iOS TestFlight companion.

Three details Apple Silicon users tend to care about:
1. RAM-only Ephemeral Chat: sensitive prompts stay strictly in memory and wipe on close without touching disk.
2. Encrypted Vault + Zero-Cloud or Client-Side E2EE Sync: chats, notes, PDFs, and voice memos are encrypted locally with XChaCha20-Poly1305 (wrapped by hybrid ML-KEM-1024 + X25519), with optional rolling local folder backups or client-side E2EE iCloud Drive sync (usable even in the UK without Apple ADP).
3. Immutable Model Pinning: every curated GGUF/MLX download is pinned to an immutable Hugging Face commit SHA.

Everything is free, zero-telemetry, and transparent about being pre-external-audit:
- Site & screenshots: https://vahren.rall.digital/
- Security transparency page: https://vahren.rall.digital/security/
- Notarized macOS Universal DMG (or `brew install --cask ericrall/vahren/vahren`): https://github.com/ericrall/vahren/releases/tag/v0.15.0
- Public iOS TestFlight: https://testflight.apple.com/join/2mt4f4Hs

Happy to answer any technical questions if this fits a roundup or quick link.

Best,
Eric Rall
Rall Digital LLC
```

### Template B: Developer & Systems Newsletters (Console.dev / LWN / Latent Space)

```text
Subject: Vahren v0.15.0 (Apache-2.0): Rust local AI client with SHA-pinned models and RAM-only ephemeral mode

Hi [Name],

Sharing a fresh self-service open-source release (Apache-2.0) in case it fits an upcoming issue: Vahren v0.15.0 (macOS, Linux desktop CI + CLI) and v1.8.0 (iOS TestFlight).

Why we built it: local AI runners keep prompts off vendor servers, but still write plaintext history to disk and fetch floating `main` model tags. Vahren puts a Rust core (`vahren-core` + `vahren-vault`, `forbid(unsafe_code)`, RustCrypto `fips203`/`fips205` + `X25519` + `XChaCha20-Poly1305`) underneath a zero-network desktop shell (`connect-src 'none'`) and native SwiftUI + MLX Swift iOS app.

Key engineering pieces:
- Bundled Apple Silicon Metal `llama-server` on macOS and on-device `MLX Swift` on iOS
- RAM-only Ephemeral Chat mode (zero disk persistence, zeroized on exit)
- Immutable Hugging Face commit-SHA pinning across all 7 curated models
- Zero-cloud rolling local folder auto-backup plus optional client-side E2EE sync
- Install in one command: `brew install --cask ericrall/vahren/vahren`

Links (all zero-tracker, pre-external-audit status documented openly):
- GitHub: https://github.com/ericrall/vahren
- Security & Threat Model: https://vahren.rall.digital/security/
- Local AI Privacy Comparison: https://vahren.rall.digital/compare/local-ai-privacy/

Thanks for reading,
Eric Rall
```

### Template C: Privacy & Security Voices (Techlore / The New Oil / Risky Business)

```text
Subject: Open-source post-Heppner local AI + RAM-only ephemeral chat (Vahren v0.15.0, Apache-2.0)

Hi [Name],

Following recent cloud AI retention orders (NYT v. OpenAI, U.S. v. Heppner) and the UK Advanced Data Protection removal, I wanted to share Vahren v0.15.0 (Apache-2.0, notarized macOS + iOS TestFlight + Linux CLI).

It solves two gaps in existing local AI tools:
- Plaintext disk persistence: Vahren adds a RAM-only Ephemeral Chat toggle plus an encrypted local vault (`ML-KEM-1024` + `X25519` + `XChaCha20-Poly1305`, `Argon2id` KDF, macOS `kSecAccessControlBiometryCurrentSet` KEK wrapping).
- Supply-chain & UI network drift: curated Hugging Face models are pinned to immutable commit SHAs, and the desktop webview enforces `connect-src 'none'` with zero telemetry.

We explicitly mark Vahren as pre-external-audit and publish our exact threat model, legal boundaries, and audit scope at https://vahren.rall.digital/security/ (plus our post-Heppner brief at https://vahren.rall.digital/use-cases/private-ai-after-heppner/).

GitHub: https://github.com/ericrall/vahren
TestFlight: https://testflight.apple.com/join/2mt4f4Hs

No rush and no follow-up spam. Just wanted it on your radar.

Best,
Eric Rall
```

### Example Dry-Run & Live 1:1 Send Command

```bash
# Dry-run first (always inspect rendered subject & body):
python3 scripts/send-vahren-email.py \
  --to hello@console.dev \
  --subject "Vahren v0.15.0 (Apache-2.0): Rust local AI client with SHA-pinned models and RAM-only ephemeral mode" \
  --body-file /path/to/rendered-pitch.txt \
  --dry-run

# Live send (after Cloudflare Workers Paid + CLOUDFLARE_EMAIL_TOKEN are configured):
doppler run --no-check-version -p shared-cf -c prd -- \
  python3 scripts/send-vahren-email.py \
    --to hello@console.dev \
    --subject "Vahren v0.15.0 (Apache-2.0): Rust local AI client with SHA-pinned models and RAM-only ephemeral mode" \
    --body-file /path/to/rendered-pitch.txt
```
