# Vahren — First 100 Design Partners Outreach Pack & Zero-Telemetry Interview Rubric

> **Strategic Goal:** Recruit 100 real users across 4 cohorts over Weeks 1–8 to validate `v0.2.0` against our **Day-60 Go / Pivot / Stop** thresholds (`product/GTM-PRICING-AND-TRUST-GAP-AUDIT.md`) **before** spending capital on Swiss *Stiftung* incorporation or cloud sync infrastructure.
> **Zero-Telemetry Rule:** Never add analytics or tracking pixels. Measure retention honestly via observed Day-0 onboarding, Day-14/Day-30 Mom-Test interviews, and the opt-in local-only **Sanctuary Pulse** summary card inside Vahren (`Security & Backup → Copy Anonymous Study Summary`).

---

## 1. Cohort Breakdown (`100` Target Partners)

| Cohort | Size | Exact Profile | Primary Thing We Are Testing |
| :---: | :---: | :--- | :--- |
| **D** | **25** | Rust systems engineers, cryptographers, Tails/VeraCrypt/Privacy Guides contributors | Forensic holes in `vault.db`, `vahren-core` combiner & Split PQ-KVAC critique (Weeks 1–2 — **before HN**). |
| **A** | **25** | Solo criminal-defense / family-law attorneys, private therapists, investigative journalists | Post-*U.S. v. Heppner* private AI anxiety, Travel Decoy realism, `⌘⇧L` Lockdown clarity (Weeks 3–4). |
| **C** | **25** | "Bus-Factor" family stewards (35–55, 1Password/Obsidian users with spouse/kids) | `Family & Life` PDF attachments, 5 personalized guardian packets, **< 5 min unassisted heir recovery** with a real spouse/partner (Weeks 3–6). |
| **B** | **25** | Daily Obsidian / Day One / Ollama / LM Studio writers | Evening habit loop, Write/Preview Markdown, `#tags`, `⌘K`, streaming 3-lens local AI + Weekly Thread (Weeks 1–6). |

---

## 2. Personalized Outreach Templates (Direct Email / DM / Forum)

### Cohort D — Rust / Cryptography / Privacy Forensic Teardown (Weeks 1–2)
> **Subject:** Can you try to break my zero-plaintext SQLite + zero-RSA Rust vault (`vahren-vault`)?
>
> Hi [Name],
>
> I've followed your work on [specific project/post] and would genuinely value 15 minutes of ruthless adversarial critique before I take this wider.
>
> I built an open-source, unaudited pure-Rust local vault (`vahren-vault`, `#![forbid(unsafe_code)]`, zero RSA crates in `Cargo.lock`) wrapped in a zero-Node Tauri v2 desktop app (`vahren-app/`, CSP `connect-src 'none'`). It uses 3 identical-length Argon2id header slots (Real, Travel Decoy, 24-word Emergency Recovery), zero plaintext `settings` or PBEE flag columns, 8 constant-size chaff rows, 512 B / 4 KiB padded `XChaCha20-Poly1305`, USB-folder XOR splitting, and real 3-of-5 `GF(256)` Shamir recovery isolating `INCINERATE` journals from `BEQUEATH` family PDFs.
>
> **Specific ask:** Would you tear apart `vahren-app/crates/vahren-vault/src/store.rs` or `vahren-core/src/privacy_pass.rs` and tell me the #1 forensic or cryptographic weakness you'd fix first before commissioning an external audit?
>
> Repo: `https://github.com/ericrall/vahren` (zero trackers, `cargo test --release` passes 8/8 in `vahren-core` & 9/9 in `vahren-vault`).
>
> Thanks either way — happy to credit every finding publicly.

### Cohort A — Solo Attorneys, Therapists & Journalists (Post-*Heppner* Wedge, Weeks 3–4)
> **Subject:** Quick question on *U.S. v. Heppner* & offline private thinking tools
>
> Hi [Name],
>
> After *U.S. v. Heppner* confirmed that consumer AI chats carry zero privilege (and can actively waive existing privilege), I've been interviewing solo [attorneys / clinicians / journalists] about where they actually capture raw private notes or think through sensitive cases without touching cloud servers.
>
> I built an open-source, strictly offline macOS desktop app (**Vahren**, pre-audit alpha, zero internet access, zero accounts) that pairs a zero-plaintext encrypted notebook with optional 100% local AI (`127.0.0.1` Ollama), encrypted PDF attachments, and a zero-tell Travel Decoy mode for border crossings.
>
> Would you be open to a 20-minute sandbox walkthrough (using throwaway test text only — never real client data) to tell me what feels trustworthy versus what would still block you from ever using a tool like this?

### Cohort C — "Bus-Factor" Family Stewards (Heirloom Fire-Drill Pair, Weeks 3–6)
> **Subject:** Testing a fix for the "hit-by-a-bus without exposing my private journal" problem
>
> Hi [Name],
>
> Saw your post on [Bogleheads / r/1Password / r/selfhosted] about handing off family accounts and deeds to a non-technical spouse if something happens to you.
>
> I ran into the exact same frustration — tools like Apple Legacy Contact and shared vault master passwords are all-or-nothing (your spouse either gets locked out or inherits your rawest private diaries).
>
> I built an open-source macOS app (**Vahren**, `$0` forever locally, pre-audit alpha) that separates two lockboxes mathematically: **Inner Hearth** stays private to you forever, while **Family & Life** (notes + encrypted PDF wills/deeds) splits into 5 personalized guardian packets with 1-page printable instructions. Any 3 shards unlock and export a clean Family Pack folder directly from a locked vault — zero passphrase required.
>
> Would you (and optionally your partner) want to run a 10-minute fire drill with dummy test PDFs and tell me where a non-technical family member gets confused?

### Cohort B — Obsidian / Day One / LocalLLaMA Evening Writers (Weeks 1–6)
> **Subject:** Open-source offline journal with streaming 127.0.0.1 Ollama lenses + Obsidian/ChatGPT import
>
> Hi [Name],
>
> If you journal locally in Obsidian or run local models via Ollama, I'd love your honest take on an open-source Rust desktop app I just built (**Vahren v0.2**, zero Node/npm, zero trackers, pre-audit alpha).
>
> Unlike plain Markdown folders, everything stays zero-plaintext encrypted on disk (with Markdown preview, `#tags`, `⌘K` search, encrypted voice memos, 1-click Obsidian/ChatGPT import, and 1-click open Markdown export so there's zero lock-in). It streams local reflections over `127.0.0.1` across 3 lenses (*Quiet Mirror*, *Clarify a Decision*, *Socratic*) plus a Weekly Thread digest across your last 7 entries.
>
> Looking for 25 daily writers to try it for 2 weeks and tell me brutally what's missing before we freeze `v0.2` for an external audit: `https://github.com/ericrall/vahren/tree/main/vahren-app`

---

## 3. Structured Zero-Telemetry Interview Rubric

### Session 1 — Observed Day-0 Sandbox Onboarding (`25 min`, throwaway text ONLY)
Record in local spreadsheet (`partner_id`, `cohort`, `os`, `ollama_installed`):
1. **Cold install → first encrypted entry saved:** `___ min` *(Target: `< 3 min`)*
2. **24-Word Emergency Recovery Sheet clarity:** Did they understand how Slot 2 differs from 3-of-5 Family Handoff shards? (`Y / Confused / N`)
3. **Travel Decoy test:** Did they successfully unlock Slot 1 and spot zero Vahren tells? (`Y / N`)
4. **USB Safety Key (PBEE) unplug drill:** Did they grasp unplug → hidden, replug → restored? (`Y / N`)
5. **Unassisted 3-of-5 Heirloom Fire Drill (bonus if spouse/partner runs it!):** Time to unlock dummy `Family & Life` PDF and save Recovered Family Pack: `___ min` *(Target: `< 5 min`)*
6. **Top friction point observed (exact quote):** `"..."`

### Session 2 — Day-14 & Day-30 Mom-Test Call (`30 min`)
1. **Past Behavior (never hypotheticals):** *"How many days in the last 14 days did you actually open Vahren? If you want, feel free to share the anonymous 1-line `Sanctuary Pulse` summary — never any entry content."*
2. **Trust Blocker Forced-Rank (1 = biggest blocker to real-secret use):**
   - `[ ]` Independent external crypto audit (Audit #1)
   - `[ ]` Swiss *Stiftung* incorporated
   - `[ ]` iOS mobile companion app
   - `[ ]` Notarized auto-updates / reproducible builds
   - `[ ]` Bundled 1-click local LLM (no Ollama setup)
3. **Single Killer Feature Forced-Choice (pick ONLY ONE):**
   - `[ ]` Post-*Heppner* offline AI journal & Weekly Thread
   - `[ ]` Zero-tell Travel Decoy & `⌘⇧L` Lockdown
   - `[ ]` Heirloom `INCINERATE` vs `BEQUEATH` 3-of-5 Family Pack
   - `[ ]` USB Safety Key (Tier-0 PBEE)
4. **Real-Wallet WTP Check:**
   - *"Would `$6/mo` (`$60/yr`) for 25 GB Swiss/Icelandic multi-device Sync (macOS + iOS) + Swiss 30-day Liveness HSM Shard 5 feel fair, cheap, or expensive?"*
   - *"If we open a refundable `$99` Founding Patron seat (100% earmarked for Audit #1 + 24 months of `v0.2a` Sync, full refund if not shipped in 18 months), would you back it today — or what's still missing?"*
5. **Sean Ellis PMF Question:** *"How would you feel if Vahren disappeared tomorrow?"* (`Very disappointed` / `Somewhat disappointed` / `Not disappointed`).

---

## 4. Day-60 Go / Pivot / Stop Scorecard

| Gate | Threshold (`N ≥ 60` onboarded, `N ≥ 35` Day-30 interviews) | Action |
| :---: | :--- | :--- |
| **GREEN** | `≥ 40%` D30 active return · `≥ 35%` *"Very disappointed"* in `≥ 1` cohort · `≥ 75%` `< 5 min` heir recovery · `≥ 25` paid Founding Patrons (or NLnet advances) · `0` unfixable forensic blockers | Submit NLnet NGI0 + launch `$35k–$50k` Founding Patron round → fund Audit #1 → build `v0.2a` iOS + `$6/mo` Swiss Sync → incorporate Swiss *Stiftung* & WY PPT. |
| **YELLOW** | `15%–39%` D30 return or lopsided single-wedge pull (e.g. `>60%` Heirloom-only, `>50%` blocked on iOS, `>70%` never install Ollama) | Run one focused 30-day pivot sprint (`Days 61–90`) before incorporating legal entities or commissioning `$55k+` Audit #1. |
| **RED** | `< 15%` D30 return across all cohorts AND `< 10` paid Founding Patrons AND zero grant traction | Polish and archive `vahren-core` & `vahren-app` cleanly as high-craft `Apache-2.0` OSS reference artifacts. |
