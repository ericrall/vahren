# Changelog

All notable releases of Vahren (macOS desktop, standalone CLI, self-hosted Home Box `vahren-node`, and native SwiftUI iOS app) are documented here.

## [v0.7.0] (macOS) / 1.4.0 Build 6 (iOS TestFlight) - 2026-12-15
### Changed
- **3-Level Protection Picker (Both Mac & iOS):** Collapsed fragmented security toggles into one plain-English picker (**Everyday**, **Paired Phone**, and **Offline Phone**), tucking Home Box sync, manual URL pairing, Travel Decoy, and cryptographic inspection cleanly into Advanced / More Options.
- **One Universal "Scan" Button:** Replaced 4 separate QR flows with a single auto-detecting scanner on iPhone (`UniversalQRScannerSheet`, also available right on first launch) and Mac (`Scan`) that handles Wi-Fi device links, zero-password single notes, and whole-vault camera transfers seamlessly.
- **Unified "Move Whole Vault" Flow & Plain-English Copy:** Merged device transfer into a single 2-tab sheet (**Same Wi-Fi** vs **Camera Only**) and moved protocol codes (`VUR1`, `VHRNNT01`, `VHRNBK01`, `BLAKE3`, block counts) strictly into Proof Mode (`⌘I`).

## [v0.6.0] (macOS) / 1.3.0 Build 5 (iOS TestFlight) - 2026-12-14
### Added
- **iOS Cold Phone Mode (Offline Kernel Separation):**
  - Added `RadioSafetyMonitor` (`NWPathMonitor`) with a live top red **Radio Detected** alarm banner and quick **Lock** button whenever Wi-Fi, Cellular, or Ethernet is active in Cold Phone Mode.
  - Hard-blocked all network paths (`Mac Key`, Home Box sync, Wi-Fi QR transfer, and Home Box recovery) when Cold Phone Mode is enabled, with an offline emerald banner and quick **Scan QR** action in My Vault.
- **Bidirectional Single-Note & Backup Optical QR (`Mac <-> Cold iPhone`, `VHRNNT01` + `VHRNBK01` + `VUR1`):**
  - Added vault-root-authenticated single-note optical envelopes (`VHRNNT01`, `XChaCha20-Poly1305` keyed via `BLAKE3_keyed(primary_root, "VAHREN-OPTICAL-NOTE-KEY-v1")`) wire-compatible between Swift and Rust for instant 2-second single-note optical exchange with zero password prompts.
  - Added Mac webcam `VUR1` optical QR scanner inside `Vahren.app` powered by pure-Rust `rqrr` (`forbid(unsafe_code)`, zero RSA, Hardened Runtime `com.apple.security.device.camera` + `NSCameraUsageDescription`) supporting both `VHRNNT01` single notes and `VHRNBK01` backups plus a manual paste fallback.
  - Added 1-click **Optical QR** toolbar actions on both macOS and iOS note editors (`Send via Optical QR` / `Scan QR`).

## [v0.5.0] (macOS) / 1.2.0 Build 4 (iOS TestFlight) - 2026-12-14
### Added
- **Assume-Spyware Mode (Tier 1 Blast-Radius Containment):**
  - macOS High-Isolation Mode keeps at most 1 decrypted note body in UI memory at a time, defers PBEE split-note materialization until a single note is clicked (`open_record`), clears editor memory on switch/blur, pauses bulk in-RAM memory indexing, and sets OS window capture protection (`setContentProtected`, with honest macOS 15+ `ScreenCaptureKit` caveat).
  - iPhone Mac Key per-note physical tap approval (`Approve 1 Note` / `Deny`) across all tabs on `GET /v1/pbee/{slot_hex}` with immediate `HTTP 429` rejection of concurrent bulk scraping requests.
  - iOS 17+ `@Environment(\.isSceneCaptured)` instant blur curtain during screen recording or mirroring.
- **Zero-Radio Optical Air-Gap QR Bridge (Tier 2 `VUR1` + `VHRNBK01`):**
  - Pure-Rust (`vahren-vault::ur_qr`) and pure-Swift (`AnimatedURBridge`) wire-compatible rateless Luby/XOR fountain-coded animated QR protocol in QR Alphanumeric Mode, surviving arbitrary dropped camera frames.
  - Pure-Rust RFC 2898 `PBKDF2-HMAC-SHA256` + `XChaCha20-Poly1305` `.vahren-backup` (`VHRNBK01`) archive sealing/opening interoperable with iOS `EncryptedBackupArchive`.
  - macOS looping SVG optical QR player and iOS continuous `AVFoundation` optical scanner + player.
- **Endpoint-Compromise Research Dossier:** Published 63-source primary research in `research/assume-spyware-architecture.md`.

### Fixed
- Upgraded GitHub Pages workflow to `actions/upload-pages-artifact@v4`.
- Scoped `isRemotePresence` inside `buildEntryListInnerHtml()` and `renderJournalSplit()` in `vahren-app/ui/app.js`.
- Prevented `inspect_disk_proof` (`inspect_location`) from issuing extra `GET /v1/pbee/{slot}` requests on remote companions.

## [v0.4.0] (macOS) / 1.1.0 Build 3 (iOS TestFlight) - 2026-12-13
### Added
- Single-use 120s local Wi-Fi QR vault transfer (`Mac <-> iPhone` and `Phone <-> Phone`) encrypted with `XChaCha20-Poly1305` (Travel Decoy strictly excluded).
- Cross-platform passphrase-encrypted `.vahren-backup` (`VHRNBK01`) export/import plus explicit `isExcludedFromBackup = true` iCloud Backup exclusion on iOS.
- 24-word Home Box (`vahren-node`) disaster restore capsules (`VHRNRC01`) verified live against Rust `vahren-node`.

## [v0.3.0] (macOS) / 1.0.0 Build 1 & 1.0.1 Build 2 (iOS) - 2026-12-13
### Added
- Native SwiftUI iOS 18+ app (`vahren-ios/`) submitted to Apple App Review (`1.0.0`, Data Not Collected) and Internal TestFlight (`1.0.1` Build `2` with 1-tap Face ID-first onboarding and 6-word passphrase generator).
- 1-click Bonjour (`_vahren-pbee._tcp`) discovery on macOS for nearby iPhone Mac Key companions and Home Boxes.
- Pure-Swift BLAKE3 + `HChaCha20` + `XChaCha20-Poly1305` encrypted sync interoperable with Rust `vahren-node`.
- Official Homebrew tap (`ericrall/homebrew-vahren`) for `Vahren.app` cask, `vahren-cli`, and `vahren-node`.

## [v0.2.0-alpha] (macOS) - 2026-12-11
### Added
- Developer ID-signed and Apple-notarized `Vahren.app` (Tauri v2, `connect-src 'none'`), `vahren-core` (FIPS 203 `ML-KEM-1024`, FIPS 205 `SLH-DSA`, `X25519`), `vahren-vault`, `vahren-cli`, `vahren-sync`, `vahren-relay`, `vahren-node`, `vahren-ffi`, and `vahren-macos-keychain` (`.biometryCurrentSet` random 32B KEK wrap).
- Internal security review (`security/INTERNAL-SECURITY-REVIEW.md`, 16 findings remediated) and plain-English privacy guide (`https://vahren.rall.digital/guide/`).
