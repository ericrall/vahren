# Vahren — Trust-in-Packaging Audit, Year-1 Economics & GTM Playbook

> **Purpose:** Protect Vahren's founding credibility before any public launch, keep claims tightly aligned with shipped code, and validate the core estate-handoff workflow with real families ([FIVE-FAMILY-REHEARSAL-PROTOCOL.md](./FIVE-FAMILY-REHEARSAL-PROTOCOL.md)) before chasing day-two retention or monetization targets.
>
> **Status Update:** Google Fonts CDN, pre-audit download warnings, forensic SQLite fixes, notarized macOS `.dmg` (`RALL DIGITAL LLC`), in-process `.biometryCurrentSet` Touch ID KEK wrapping, and RFC 9576 Split-Attester Blinded Token naming fixes have been completed. All theoretical D30 retention / 35% PMF targets below are explicitly **deferred** until 5 real non-technical families complete the printed Family Binder inheritance rehearsal unassisted.

---

## 1. Truth-in-Packaging Audit (Shipped Today vs. Planned Blueprint)

### 1.1 Empirical Reality Matrix

| Domain | Built & Verified Today | NOT Yet Built / Incorporated (Must Never Be Framed Present-Tense) |
| :--- | :--- | :--- |
| **Legal Structure & Mission-Lock** | Open blueprint ([01-organizational-and-legal-charter.md](../docs/blueprint/01-organizational-and-legal-charter.md)) + model clauses. | **Zero entities incorporated.** No Swiss Art. 80 *Stiftung*, no Wyoming PPT, no Delaware PBC, no Golden Share Council, no foundation domain (`vahren.rall.digital` is personal + GitHub Pages). |
| **Trademark (`Vahren`)** | Preliminary screening ([naming-and-trademark-research.md](../research/naming-and-trademark-research.md)). | Ranked #5 of 5 due to U.S. phonetic collision with **Varen Technologies** (federal cybersecurity contractor, Class 9 & 42). **Mandatory `$3.5k–$5k` U.S. *DuPont* + Swiss IGE clearance before scaling** (fallback: `#1 Aldum`). |
| **Open-Source License** | `LICENSE` (Apache-2.0 + CC-BY-SA 4.0); `vahren-app/Cargo.toml` (`Apache-2.0`). | Charter `01:112` commits clients/OS/enclaves to **AGPLv3** — reconcile license decision explicitly and include `vahren-app/` in `LICENSE`. |
| **Audits & Transparency** | 8 Rust tests (`vahren-core`), 5 tests (`vahren-vault`), GitHub Actions CI, zero `unsafe`, zero RSA crates. | **Zero independent external crypto audits**, zero reproducible build witness network, zero live Binary Transparency Log, zero live Warrant Canaries, zero 5-of-7 `SLH-DSA` threshold signing. |
| **Desktop App (`vahren-app`)** | Native Tauri v2 + SQLite app: Argon2id, 2-slot header, 512B padded `XChaCha20-Poly1305`, USB XOR split, 3-of-5 `.vahren-shard` recovery, `127.0.0.1` AI, `.md`/`.json` export. | No iOS app, no notarized `.dmg` yet, no `mlock()` (JS heap in WebKit), forensic SQLite leaks (`pbee_token_dir` plaintext + `pbee_sealed` column), hardcoded `PresenceProof` in `crypto.rs:393–397`, local Shard 5 labeled `Swiss HSM`. |
| **Cloud / HSM / *Kovel* / Hardware** | Interactive HTML simulation + Rust reference structs. | **Zero live servers or hardware:** No Swiss/Icelandic relays, no Swiss HSM Shard 5, no OHTTP/TEE GPU cluster, no live PQ-KVAC billing, no *Kovel* counsel network, no OpenTitan Cube. |

### 1.2 Mandatory Week-0 Pre-Flight Fixes (DO NOT Launch Publicly Until Complete)

1. **CRITICAL — Remove Google Fonts CDN (`site/index.html:16–18` & `prototype/vahren-prototype.html:7–9`):** Loading `fonts.googleapis.com` / `fonts.gstatic.com` leaks visitor IP/UA to Google while the page claims `"Zero Trackers"`. Switch to self-hosted WOFF2 or native system stacks immediately.
2. **CRITICAL — Add Pre-Incorporation & Pre-Audit Status Banners:** Add a clear, non-buried banner to `site/index.html`, `launch/MANIFESTO.md` (top, not line 67), `vahren-app/README.md`, and `vahren-app/ui/app.js` onboarding: *"Pre-Audit Local Alpha · Open Architectural RFC · Swiss Stiftung & Legal Entities Not Yet Incorporated — Do Not Rely On For Life-Critical Secrets Until Audit #1."*
3. **CRITICAL — Convert Present-Tense Vaporware Claims to Future/Architectural Tense:** Fix `site/index.html` (`L7, L567, L604–642, L660`), `launch/MANIFESTO.md` (`L25–52`), and `launch/LAUNCH-POSTS.md` (`L78–82` social thread). Clarify `v0.1` is **macOS/Linux desktop** (iOS planned in `v0.2a`) with Markdown/JSON export.
4. **CRITICAL — Cut HN Backlash Triggers in `launch/LAUNCH-POSTS.md`:**
   - Delete `"I spent the past few days..."` (`L15`) — triggers instant "AI vaporware" dismissal. Own solo-founder origin cleanly instead of alternating "we"/"I".
   - Clarify PBEE `I(M; S_node) = 0` holds strictly with hardware TRNG pads (`OsRng` CSPRNG in software PoC).
   - Frame `vahren-core/src/privacy_pass.rs` as *"inspired by RFC 9576 Split Attester/Issuer"*, and refactor `SwissEpochMint::issue_credential` to accept only `commitment` (never `&ClientTokenSecret`!).
   - Nuance legal claims in `01`/`02`: `11 U.S.C. § 541(d)` intangible digital bailment should be reinforced with express custodial-trust terms; *Kovel* chambers support counsel-directed workflows rather than guaranteeing courtroom privilege; replace fragile 24-hr automated canaries with monthly human-signed transparency reports.
5. **CRITICAL — Patch `vahren-app/` Forensic Holes (`V11-2` in PRD)** and run the **`$3.5k–$5k` U.S. *DuPont* Trademark Knockout** (`Vahren` vs. `Varen Technologies`) before scaling outreach.

---

## 2. Realistic Year-1 Capital & Legal Sequencing (`~$220k–$340k` Bridge)

Incorporating a Swiss Art. 80 *Stiftung* (`CHF 50k` locked capital + `$28k–$62k` legal + `$15k–$30k/yr` ops) and Wyoming PPT (`$45k–$95k` legal) **before proving PMF** burns `$180k+` on legal wrappers for an unvalidated app. Meanwhile, **skip OTF grants** (U.S. government funding contradicts Vahren's non-Five-Eyes positioning), and recognize **Sovereign Tech Fund** only funds widely deployed infrastructure.

| Phase | Months | Legal Wrapper | Realistic Capital Sources | Deployment & Audit Gate |
| :--- | :---: | :--- | :--- | :--- |
| **0A: Pre-Flight & Brand** | **M0–M2** | Solo OSS repo + interim European fiscal/IP host (**The Commons Conservancy** or **Open Source Collective**, `~$0` setup) | **`$10k–$15k`** founder bootstrap | `$5k` formal U.S./CH trademark opinion (`Vahren` vs. `Varen`, fallback `Aldum`); `$1k` Apple Dev ID + domains (`.org`/`.ch`); ship `v0.1.1` notarized `.dmg` + zero-tracker site. |
| **0B: Grant + Founding Patrons** | **M2–M6** | Interim non-profit custodian + lightweight Delaware PBC (with **public notarized Steward Conversion Covenant** triggered at `$100k` revenue or M9) | **`€50k` NLnet NGI0 Commons grant** (funds individuals directly + includes **subsidized Radically Open Security pre-audit**!) + **`$35k–$50k` Founding Patrons** (`250–400` early believers) | Sustains lean founder + part-time Rust crypto contractor; executes `v0.2.0` (Attachments, 1-Click Local AI, Touch ID, Voice, Importers) and Day-60 PMF gate. |
| **0C: Audit #1 + Steward Bridge** | **M6–M9** | Draft dual-jurisdiction charter **only after Day-60 GREEN gate** | **`$200k–$300k` 3x-Capped Non-Voting Steward Bridge** (15–20% net surplus sweep starting M18; zero voting seats; Purpose Evergreen / impact privacy angels) | **`$55k–$75k` independent Audit #1** (Least Authority / Cure53 / Quarkslab) published unredacted; build `v0.2a` iOS + 25 GB Swiss Sync. |
| **0D: Steward Cathedral Lock** | **M9–M12** | Incorporate **Swiss Art. 80 *Stiftung*** + **Wyoming PPT** taking 100% PBC voting stock + initial 3-seat Trust Protector Council | Drawn from Steward Bridge + live `v0.2a` Sync patron MRR | `$57k` Swiss endowment + `$35k` CH legal + `$50k` WY PPT conversion + `$1k/mo` initial Swiss/Icelandic bare-metal relays. Publish filed Zefix Deed & WY Charter. |

---

## 3. Re-Underwritten Zero-Coercion Pricing & Founding Patron Offer

**Immutable Safety Covenant:** Local vault, 1-Tap Lockdown, Travel Decoy, USB PBEE, 3-of-5 Heirloom shard generation & recovery, `127.0.0.1` local AI, and 1-click Markdown/JSON export remain **`$0` forever**. Zero upsell modals, zero entry caps, zero tracking.

| Tier | Re-Underwritten Price | What Is Included | Honest Unit Economics |
| :--- | :--- | :--- | :--- |
| **Stage 0: Sovereign Local Core** (`v0.1–v0.2.0`) | **`$0` Forever** | Full local app (desktop + local AI + attachments + PBEE + Travel Decoy + 3-of-5 Heirloom + open export). | `$0` marginal server cost. |
| **Stage 1: Sanctuary Sync & Continuity** (`v0.2a`) | **`$6/mo`** or **`$60/yr`** | **25 GB** geo-redundant Swiss + Icelandic E2EE sync (macOS, Linux, iOS) + **Swiss 30-Day Liveness HSM (Shard 5)**. *(Archive add-ons priced transparently cost-plus: 250 GB `+$4/mo`, 1 TB `+$10/mo`, 2 TB `+$18/mo`.)* | COGS `~$0.45/mo` → **~80% gross margin** (fixes the negative-margin `$7/mo` for 2 TB mistake). Sold via web checkout to avoid 30% Apple IAP fee & Apple ID linkage. |
| **Stage 2: Confidential Frontier AI** (`v0.2b`) | **`$19/mo`** or **`$190/yr`** | Stage 1 Sync (`$6`) + **`$10/mo` metered TEE compute allowance** (anonymous PQ-KVAC tokens on elastic attested 70B–120B+ GPUs) + optional `$10`/`$25` PAYG top-ups. | Strictly metered — eliminates anonymous scraper abuse & `$20k/mo` fixed idle GPU burn. |
| **Stage 3: Physical Hardware** (`v0.3` → `v1.0`) | **`$69`** Presence Key (`v0.3`)<br>**`$449–$549`** 8B Cube Standard<br>**`$1,299–$1,699`** 64 GB Cube Studio (`v1.0`) | Ship high-margin NFC/USB-C Presence Key + free Vahren Home OS image first; defer custom OpenTitan silicon until funded by self-sustaining patron reserves + honest BOM pricing. | Zero fatal hardware NRE in Years 1–2. |

### Ethical "Founding Patron" Offer (`v0.1` Era — Zero Feature Gating)
* **Founding Patron (`$99` one-time, capped at 1,000 seats):** 100% earmarked publicly for Audit #1 & Swiss *Stiftung* incorporation. Receives an **unlinkable prepaid voucher for 24 months of `v0.2a` Sanctuary Sync** (`$120` value) + anonymous Founding Steward ballot for electing user seats on the Trust Protector Council. **100% unconditional refund guarantee** held in a segregated account if Audit #1 or `v0.2a` Sync fails to ship within 18 months.
* **Audit Sustainer (`$350` one-time, capped at 150 seats):** 36 months Sync + `$100` anonymous Confidential AI voucher + optional credit in `AUDIT-SPONSORS.md` + Batch-1 priority slot (zero hardware deposit collected).

---

## 4. First 100 Design Partners Playbook (Weeks 1–8)

### Cohort Mix (`100` Partners)
* **25 Post-*Heppner* Legal, Clinical & Journalism Pros** (solo defense/family attorneys, private therapists, investigative journalists).
* **25 Privacy Power Users & Local-AI Tinkerers** (Obsidian + Ollama + Proton/Mullvad users).
* **25 "Bus-Factor" Family Stewards** (parents 35–55 using 1Password who need `INCINERATE`/`BEQUEATH` estate handoff).
* **25 Cryptographers, Rust Systems Engineers & Steward Counsel** (adversarial reviewers of `vahren-core` & `vahren-vault`).

### Sequenced 8-Week Outreach Plan
* **Weeks 1–2 (Adversarial Hardening First):** 40 direct invites to Rust crypto authors, Privacy Guides forum regulars, and Tails/VeraCrypt contributors + **Lobste.rs** & **Privacy Guides Forum** RFC + **Obsidian Forum / `r/LocalLLaMA`** (focused strictly on zero-plaintext SQLite + `127.0.0.1` Ollama + open export). Catch remaining forensic/crypto bugs *before* HN.
* **Weeks 3–4 (High-Pain Human Cohorts):** 25 personalized intros to solo criminal-defense/privacy attorneys (NACDL/EFF/Lawyerist) & press-freedom digital-security trainers (leading with *U.S. v. Heppner* + Travel Decoy demo) + Bogleheads / `r/1Password` / `r/selfhosted` "digital estate / bus factor" threads inviting pairs to test the live 3-of-5 Heirloom drill with a spouse/partner.
* **Weeks 5–6 (Disciplined `Show HN` Launch — ONLY After W1–W4 Fixes):** Launch signed `v0.1.1` binary, public changelog of bugs fixed from Cohort D teardown, self-hosted zero-tracker page, and explicit "Pre-Audit Alpha / Seeking 100 Design Partners" framing. Run "Heirloom Fire-Drill Pair" loop with real non-technical heirs.
* **Weeks 7–8 (Retention & Wallet Truth):** Day-30 Mom-Test interviews + live refundable `$99` Founding Patron wallet test + Day-60 Go/Pivot/Stop decision.

### Zero-Telemetry Interview Rubric
1. **Day-0 Observed Sandbox Onboarding (25 min, throwaway text only):** Time to first saved entry (`<3 min`), Travel Decoy clarity, USB PBEE unplug drill, unassisted 3-of-5 Heirloom recovery (`<5 min`), Local AI reaction.
2. **Day-14 & Day-30 Mom-Test Call (30 min):** Actual open count & entries written (past behavior, not hypotheticals); forced-rank trust blockers (`Audit #1`, `Swiss Stiftung`, `iOS app`, `Signed updates`, `Reproducible builds`); forced-choice #1 killer feature (`Offline AI` vs `Travel Decoy` vs `Heirloom` vs `USB PBEE`); non-technical heir friction; real-wallet `$99` Founding Patron test; Sean Ellis PMF score.

---

## 5. Day-60 Go / Pivot / Stop Thresholds (`N ≥ 60` Onboarded, `N ≥ 35` Day-30 Interviews)

| Gate | Quantitative Bar at Day 60 | Immediate Decision |
| :---: | :--- | :--- |
| **GREEN — GO** | `≥ 40%` Day-30 active return (`≥ 24` users) · `≥ 35%` Sean Ellis *"Very disappointed"* in `≥ 1` core cohort · `≥ 75%` unassisted Heirloom recovery pass rate in `< 5 min` · `≥ 25` paid Founding Patrons (`$2,500+` real cash) OR NLnet grant advances · `0` unfixable crypto blockers | Green-light **Phase 0B/0C**: Founding Patron campaign (`$35k–$50k`), NLnet NGI0 + ROS audit submission, `v0.2a` iOS + 25 GB Swiss Sync, and `$200k–$300k` 3x-capped Steward Bridge for Audit #1 & *Stiftung*. |
| **YELLOW — PIVOT** *(Hold legal spend!)* | `15%–39%` Day-30 retention, OR lopsided single-wedge pull:<br>• Heirloom `>60%` #1 pick, journaling `<15%` → **Pivot A: "Vahren Heirloom"** (standalone mortality/estate vault).<br>• `>50%` cite "no iOS" as #1 blocker → **Pivot B: iOS Companion First**.<br>• `>70%` never install Ollama → **Pivot C: Bundled 1-Click Local LLM**.<br>• Trademark counsel flags `Vahren` vs. `Varen` → **Pivot D: Rebrand to `Aldum`**. | Execute one focused 30-day pivot sprint (`Days 61–90`) and re-test against GREEN thresholds before spending on Swiss *Stiftung* incorporation or Audit #1. |
| **RED — ARCHIVE** | `< 15%` Day-30 retention across all 4 cohorts **AND** `< 10` real paid Founding Patrons **AND** zero grant traction. | Do **not** incorporate Swiss *Stiftung* or raise bridge notes. Polish and archive `vahren-core` & `vahren-app` cleanly as high-craft Apache-2.0 reference engineering. |
