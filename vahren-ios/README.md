# Vahren for iPhone (`vahren-ios` / `VahrenMobileKit`)

Native Swift 6.2 + SwiftUI iOS 18+ sovereign local-first Private AI Chat, encrypted personal vault, and Mac Presence Key companion (`digital.rall.vahren`), with zero third-party Swift dependencies, zero cloud servers, and `Data Not Collected` App Store privacy posture.

## Shipped Capabilities (`v1.8.0` Build `10` TestFlight / App Store Candidate)

> **App Store Release Note:** The initial `v1.0.0` submission is held for Manual Release so the first public App Store release ships with full `v1.8.0+` Private AI Chat, Ephemeral Chat, and Mac <-> iPhone E2EE iCloud Drive sync parity.

- **Private Encrypted AI Chat + True RAM-Only Ephemeral Mode:** Multi-turn encrypted `VHRNCHAT1` threads stored uniformly in local encrypted storage and synced zero-conflict with `Vahren.app` on Mac, plus 1-tap **Ephemeral Chat** kept strictly in volatile Swift memory (zero disk writes, zero sync frames, wiped automatically on lock or background). Supports **Apple Foundation Models** (`iOS 26+` strictly on-device `SystemLanguageModel.default`), **Private Home Server** LAN GPU streaming offload, volatile in-RAM Vault Memory + pinned notes, and a `LocalMLXEngineProtocol` architecture seam ready for offline MLX Swift models (`Qwen3 1.7B/4B`).
- **1-Tap Face ID Onboarding & Progressive Disclosure (`OnboardingJourney`):** Generates a CSPRNG 256-bit vault root behind Apple Keychain `.biometryCurrentSet`, opens directly into an adaptive 3-tab Refined Editorial Paper Light / Obsidian Dark workspace (`Chat`, `Vault`, `Settings`, revealing `Mac Key` only when Paired Phone mode is enabled), and keeps power/security tools cleanly under `AdvancedSettingsView`.
- **Native Wire-Compatible Cryptography (`CryptoKitVaultEngine` + `Blake3AndXChaCha`):** 256-bit Apple `CryptoKit` `ChaChaPoly` local vault encryption, pure-Swift `BLAKE3` + `HChaCha20` + `XChaCha20-Poly1305` wire-compatible with Rust `vahren-sync` (`UniformSyncEnvelope` 4 KiB hash-chained frames), Travel Decoy plausible deniability, and `isExcludedFromBackup = true`.
- **Opt-In Shared Mac <-> iPhone iCloud Drive E2EE Sync (`iCloud.digital.rall.vahren`):** Client-side `XChaCha20-Poly1305` frames + `VHRNICBK1` Hybrid Backup Key (Mode A iCloud Keychain E2EE or Mode B Zero-Apple 2-of-2 Split Backup Key) + offline `Vahren-Backup-Key.html`, retaining full E2EE even in jurisdictions without Apple ADP.
- **Assume-Spyware Mac Key (`LocalPresenceServer`, `_vahren-pbee._tcp`):** Advertises over local Bonjour so `Vahren.app` discovers your iPhone in 1 click, holding random one-time-pad second halves (`VHRNTK01`) behind per-note physical tap approval (`Approve 1 Note` / `Deny`) and `HTTP 429` flood blocking.
- **Cold Phone Mode (Offline Kernel Separation) & Bidirectional Optical QR (`VUR1`):** Live `NWPathMonitor` radio alarm (`RadioSafetyMonitor.swift`), hard network blocking, `@Environment(\.isSceneCaptured)` blur curtain, and wire-compatible rateless fountain-coded `VUR1` camera QR transfer (`VHRNNT01` single notes and `VHRNBK01` encrypted backups).

## Run Swift Tests & Build Locally

```bash
cd vahren-ios
swift test

# Regenerate Xcode project from project.yml and build for iOS Simulator
xcodegen generate
xcodebuild -project Vahren.xcodeproj -scheme Vahren -destination 'generic/platform=iOS Simulator' build CODE_SIGNING_ALLOWED=NO
```
