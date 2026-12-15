# Vahren Agent Rules

## Always Push Latest to Site (`https://vahren.rall.digital/`)

Every release or user-facing feature change ships to the public website in the same push.

1. Update `site/index.html`, `site/guide/index.html`, `site/privacy/index.html`, and the EdDSA-signed `site/appcast.xml` (via `scripts/update-appcast.py`, passing `--critical` for security patches) to reflect the latest shipped macOS version (`vahren-app/src-tauri/tauri.conf.json`), iOS version (`vahren-ios/project.yml`), download URLs, and user-facing capabilities.
2. Run `python3 scripts/check-site-sync.py` and confirm it exits `0` (enforces Mac + iOS version parity, latest DMG/release/appcast URLs & EdDSA signature, zero external trackers, and copy rules across `site/` and `prototype/vahren-prototype.html`).
3. Push `main` so `.github/workflows/pages.yml` deploys to `https://vahren.rall.digital/` (and `/appcast.xml`), then verify the Pages workflow run succeeds and the live HTTPS responses serve the new version string.

Completion criterion: `scripts/check-site-sync.py` passes, `Deploy Zero-Tracker Site & Prototype to GitHub Pages` succeeds on GitHub Actions, and `https://vahren.rall.digital/` serves the released Mac and iOS versions.

## Copy Style

- Write plain, positive, human prose in Everyday views; tuck protocol IDs and crypto details behind Technical / Proof Mode (`⌘I`).
- Use colons, commas, or parentheses instead of em dashes everywhere (UI, docs, site, and replies).
- Check `scripts/check-site-sync.py` for the enforced list of copy guardrails.
