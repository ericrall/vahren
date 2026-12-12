# Five-Family Weekend Inheritance Rehearsal Protocol

> **Why this exists:** Before spending a single day optimizing theoretical Day-30 retention curves or pricing funnels, Vahren's core bet — *"your personal diary dies with you, your family folder doesn't"* — needs empirical validation with **five real non-technical families** running a live printed-envelope recovery rehearsal with **zero technical coaching**.

---

## 1. Recruiting Criteria (5 Households)

Recruit 5 non-technical Mac users (parents, caregivers, small-business owners, retirees — nobody who writes code for a living) plus 3 trusted family members or friends per household who will act as envelope holders during a 45-minute weekend session.

## 2. Materials Prepared Beforehand

- Direct link to the notarized macOS installer: `https://vahren.rall.digital/`
- Home printer + 5 physical envelopes + pen
- A test PDF (sample dummy insurance/will sheet — **never real sensitive documents** during the pre-audit alpha rehearsal!)
- Stopwatch + paper observation sheet (do **not** touch the keyboard or explain steps unless the participant completely stalls for > 90 seconds; log every stall as a product bug!)

---

## 3. Exact 45-Minute Uncoached Script

### Part A — Owner Setup & Daily Feel (15 minutes)
1. **Install:** Ask the owner to visit `vahren.rall.digital`, download the `.dmg`, drag `Vahren.app` to Applications, and open it.
   - *Pass criterion:* Opens cleanly with zero Gatekeeper confusion and zero terminal use.
2. **Onboarding:** Complete the 3-step Welcome Wizard (password, Touch ID, print 1-page Backup Key).
   - *Observe:* Does Touch ID prompt cleanly? Do they understand the difference between the **Personal Backup Key** and **Family Envelopes**?
3. **Create Two Spaces:**
   - Write 1 private test entry in **My Journal** containing a secret canary phrase (e.g., `"PRIVATE_DIARY_TEST_99"`).
   - Add 1 practical note + attach the sample test PDF in **Family Folder**.
4. **Generate & Print 5 Family Envelopes:**
   - Go to **Family Folder → Family Envelopes**, name 5 people/locations, generate the 5 guardian packets, and print 3 of the 1-page guardian sheets (containing the `VHRN-<idx>-...` Paper Envelope Codes).
   - Also note where `vault.db` lives (or save an encrypted vault backup copy onto a USB stick / shared family folder).
5. **Lock & Close Vahren.**

### Part B — Live Family Inheritance Rehearsal (20 minutes, Owner Leaves the Room!)
Hand the 3 printed guardian sheets + the computer (with Vahren locked) to the **family members** (who have never seen Vahren before). Give them ONE prompt:
> *"Pretend [Owner] is unavailable and you need to open their Family Folder using these 3 envelopes."*

1. **Test 2-of-5 Boundary First:** Ask them to try opening with only **2** printed Paper Envelope Codes (confirm Vahren refuses cleanly with an understandable message).
2. **Complete 3-of-5 Recovery:** Enter the 3rd Paper Envelope Code (`VHRN-...`), generate the recovered Family Binder, and double-click **`Open-Family-Folder.html`**.
3. **Verify Both Halves of the Promise:**
   - Can the family read the practical note and open the attached PDF?
   - Is `"PRIVATE_DIARY_TEST_99"` completely absent and inaccessible?
   - Do they understand what happened without anyone mentioning "Shamir", "GF(256)", or "keys"?

### Part C — 10-Minute Debrief Questions
1. *Where did you hesitate, re-read, or almost give up?*
2. *Did anything feel scary, untrustworthy, or overly technical?*
3. *Would you actually hand these printed envelopes to your real family once the security audit is done? Why or why not?*
4. *How would your family actually find the `vault.db` file if your laptop were lost or locked behind your macOS login password?* *(Crucial real-world gap check for v0.2a encrypted backup!)*

---

## 4. Pass/Fail Gate & Friction Log

**Release Gate:** At least **4 of 5 families** complete Part A + Part B end-to-end with **zero keyboard intervention**, zero confusion between Personal Backup Key and Family Envelopes, and full comprehension of the opened Family Binder. Every single stall > 30 seconds goes straight to the top of the `v0.2.1` bug queue before any growth, pricing, or marketing push.

| Household # | Install Time | Setup Stalls | 3-of-5 Paper Code Typos / Retries | Family Opened Binder Unassisted? | Top Friction Bug to Fix |
| :-: | :-: | :--- | :-: | :-: | :--- |
| 1 | | | | | |
| 2 | | | | | |
| 3 | | | | | |
| 4 | | | | | |
| 5 | | | | | |
