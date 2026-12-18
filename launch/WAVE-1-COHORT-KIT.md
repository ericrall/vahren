# Vahren Wave 1 Launch Kit (Days 1 to 7: Soft Validation with 10 to 20 Testers)

**Live Artifacts Ready for Wave 1:**
- **macOS `v0.15.0` (Build `21`, Apple-Notarized):** https://github.com/ericrall/vahren/releases/download/v0.15.0/Vahren-v0.15.0-macos-arm64.dmg (or `brew install --cask ericrall/vahren/vahren`)
- **iOS `v1.8.0` (Build `10`):** TestFlight (`Wave 1 Testers`, 50 seats, Beta App Review submitted): https://testflight.apple.com/join/2mt4f4Hs *(legacy `v1.0.0` switched to `MANUAL` release in App Store Connect)*
- **Site & Security Transparency:** https://vahren.rall.digital · https://vahren.rall.digital/security/ · https://vahren.rall.digital/guide/
- **2-Minute Tester Scorecard Form:** https://github.com/ericrall/vahren/issues/new?template=wave1_tester_report.yml
- **Public Tester Discussion Thread:** https://github.com/ericrall/vahren/discussions/1

---

## 1. Wave 1 Pass Criteria (Gate Before Wave 2 Show HN)

Do not move to Wave 2 (`Show HN`, `r/LocalLLaMA`, `r/MacApps`, `r/privacy`, `r/rust`) until ALL five criteria pass cleanly across 10 to 20 testers:
1. **100% clean macOS Gatekeeper launch** (zero signing/notarization warnings, Touch ID unlocks on first try where enrolled).
2. **Under 2 minutes from `.dmg` open to first private AI answer** (instant 0-byte Apple AI on macOS 26+, or smooth 8-way parallel resumable download / Load Custom `.gguf` on macOS 13 to 25).
3. **Zero data loss** across Lock/Relaunch, Ephemeral RAM Burn, Trash/Permanent Delete, Local Folder Auto-Backup restore, and Mac <-> iPhone iCloud Drive E2EE sync.
4. **Zero unexpected outbound packets** verified independently by at least 2 testers running Little Snitch / LuLu against the 4-row table on `https://vahren.rall.digital/security/`.
5. **All critical/high UX friction bugs fixed** and shipped cleanly via Sparkle 2 auto-update (proving the live EdDSA update flow works end-to-end before Wave 2 traffic arrives).

---

## 2. Tailored Direct-Message Invites for the 4 Wave 1 Cohorts

### Cohort A: Local LLM Tinkerers (3 to 5 people)
> Hey [Name], I just cut `v0.15.0` of **Vahren** (open-source Apache-2.0, Apple-notarized Mac app) and I am doing a small 1-week stress test before posting publicly.
>
> It bundles a signed Metal `llama-server` (`--ngl 99`, 16K/32K context) + macOS 26 Apple On-Device AI directly inside a Touch ID-locked `XChaCha20-Poly1305` encrypted vault (no plaintext JSON/SQLite chats on disk), with an 8-way parallel resumable downloader pinned to immutable Hugging Face commit SHAs, **Load Custom `.gguf`**, in-RAM PDF RAG, and a new RAM-only **Ephemeral Chat** mode.
>
> Would you be willing to beat on it for 5 minutes and tell me what annoys you?
> - Direct `.dmg`: https://github.com/ericrall/vahren/releases/download/v0.15.0/Vahren-v0.15.0-macos-arm64.dmg (or `brew install --cask ericrall/vahren/vahren`)
> - 2-min feedback form: https://github.com/ericrall/vahren/issues/new?template=wave1_tester_report.yml

### Cohort B: Privacy, Legal, Medical & Journalism Professionals (3 to 5 people)
> Hey [Name], I built **Vahren** (`v0.15.0`, Apache-2.0, free forever locally) as a sovereign private AI chat and encrypted vault for Mac and iPhone. Zero accounts, zero cloud servers, Spotlight-invisible local storage, RAM-only **Ephemeral Chat**, automatic encrypted backups to any local/external folder (no cloud required), and standalone `.vahren-counsel` sealed packets.
>
> We published a blunt transparency page covering what software can and cannot do post-*U.S. v. Heppner* (https://vahren.rall.digital/security/). I am doing a small private Wave 1 test this week and would really value 5 minutes of honest feedback on whether the trust boundaries and daily workflow feel clear:
> - Site & download: https://vahren.rall.digital
> - 2-min feedback form: https://github.com/ericrall/vahren/issues/new?template=wave1_tester_report.yml

### Cohort C: Rust & Security Engineers (Little Snitch / Audit Lens, 3 to 5 people)
> Hey [Name], looking for 5 minutes of blunt adversarial review on **Vahren** (`v0.15.0`, Apache-2.0 Rust + SwiftUI, pre-external-audit) before Wave 2 Show HN next week.
>
> Everything we claim is documented on https://vahren.rall.digital/security/ (exact 4-row outbound network table, active 256-bit `XChaCha20-Poly1305` AEAD vs. `vahren-core` FIPS 203/205 modules, Data Protection Keychain `.biometryCurrentSet` random-KEK wrap, `#![forbid(unsafe_code)]`, zero RSA crates in `Cargo.lock`).
>
> If you have 5 minutes to run `cargo test --release --workspace`, inspect a real `vault.db` with `vahren-cli inspect`, or watch it in Little Snitch / LuLu, I would love any critique you find:
> - Repo: https://github.com/ericrall/vahren
> - Audit scope & internal review: https://github.com/ericrall/vahren/blob/main/security/AUDIT-SCOPE.md

### Cohort D: Everyday Non-Technical Mac + iPhone Users (3 to 5 people)
> Hey [Name], I am testing a new private AI and personal notes app I built for Mac and iPhone called **Vahren**. It unlocks in 1 second with Touch ID / Face ID, keeps everything privately on your own devices with zero cloud account, and lets you ask AI questions offline (including an Ephemeral mode that leaves zero trace).
>
> Could you try installing it on your Mac (and optionally iPhone via TestFlight) and tell me the very first moment anything feels confusing or slow? You do not need any technical background; that is actually the exact perspective I need most.
> - Mac download: https://vahren.rall.digital
> - TestFlight invite (activates once Apple Beta App Review clears): https://testflight.apple.com/join/2mt4f4Hs
> - Quick feedback: reply directly to me or drop a note at https://github.com/ericrall/vahren/issues/new?template=wave1_tester_report.yml

---

## 3. 5-Minute Tester Guided Script

1. **Install & Open (0:00 - 1:00):** Drag `Vahren.app` to Applications, launch (verify zero Gatekeeper errors), click **Continue with Touch ID**.
2. **First Private AI Reply (1:00 - 2:00):** Ask one question in Private Chat (instant Apple On-Device AI on macOS 26+, or download `Qwen3 1.7B` / `Qwen3 4B` / load an existing `.gguf`).
3. **Ephemeral RAM Chat (2:00 - 3:00):** Click **Ephemeral** in the chat toolbar, send a prompt, click **Burn Now** (confirm zero saved thread appears in the sidebar).
4. **Vault + Backup (3:00 - 4:30):** Save one note in **Vault**, return to **Chat**, open `+ -> Vault Memory` and ask about that note (verify clickable citation chip). Open **Settings -> More backup options** and test either **Automatic Local Folder Backup (No Cloud)** or **iCloud Drive Encrypted Sync** (Mac <-> iPhone TestFlight).
5. **Lock & Verify (4:30 - 5:00):** Click **Lock**, unlock again with Touch ID, confirm zero data loss. *(Optional technical check: run `vahren-cli inspect` on `vault.db` and check Little Snitch against the 4-row table at `vahren.rall.digital/security/`.)*

---

## 4. Day-by-Day Wave 1 Execution Schedule

- **Day 1 (Today):** Send 10 to 20 direct invites across Cohorts A-D; open the welcome thread in GitHub Discussions; submit [NLNET-NGI0-PROPOSAL.md](./NLNET-NGI0-PROPOSAL.md) at https://nlnet.nl/propose to start the independent Radically Open Security audit pipeline early.
- **Days 2 to 4:** Triage every friction point, Little Snitch finding, and UX snag in real time.
- **Days 5 to 6:** Ship any Wave 1 hotfixes as `v0.15.1` (Mac) / `v1.8.1` (iOS TestFlight) and verify Sparkle 2 EdDSA auto-update delivers smoothly to existing Wave 1 testers.
- **Day 7:** Confirm all 5 Wave 1 Pass Criteria are green, lock final screenshots, and schedule Wave 2 staggered posts (`Show HN` Day 8 -> `r/LocalLLaMA` Day 9 -> `r/MacApps` Day 10 -> `r/privacy` Day 11 -> `r/rust` Day 12) from [LAUNCH-POSTS.md](./LAUNCH-POSTS.md).
