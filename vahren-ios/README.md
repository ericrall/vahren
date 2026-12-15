# Vahren for iPhone (`vahren-ios` / `VahrenMobileKit`)

Native Swift 6.2 + SwiftUI iOS 18+ local-first encrypted sanctuary and Mac Presence Key companion (`digital.rall.vahren`), with zero third-party Swift dependencies, zero cloud servers, and `Data Not Collected` App Store privacy posture.

## Shipped Capabilities (`v1.0.0` App Store Review / `v1.2.0` Build `4` TestFlight)

- **Native Cryptography (`CryptoKitVaultEngine` + `Blake3AndXChaCha`):** 256-bit Apple `CryptoKit` `ChaChaPoly` local vault encryption, pure-Swift `BLAKE3` + `HChaCha20` + `XChaCha20-Poly1305` wire-compatible with Rust `vahren-sync` (`UniformSyncEnvelope` 4 KiB hash-chained frames), Travel Decoy plausible deniability, and `isExcludedFromBackup = true` so iCloud Backup never copies vault files off-device.
- **1-Tap Face ID-First Onboarding:** Generates a CSPRNG 256-bit vault root behind Apple Keychain `.biometryCurrentSet` with zero brute-forceable password slot until the user adds a 6-word Backup Passphrase (`.textContentType(nil)` so iCloud Passwords never intercepts it).
- **Assume-Spyware Mac Key (`LocalPresenceServer`, `_vahren-pbee._tcp`):** Advertises over local Bonjour so `Vahren.app` discovers your iPhone in 1 click. Holds random one-time-pad second halves (`VHRNTK01`) and enforces per-note physical human confirmation (`Approve 1 Note` / `Deny`) across all tabs while rejecting concurrent bulk scraping requests with `HTTP 429`.
- **Screen-Capture Blur Curtain:** Uses `@Environment(\.isSceneCaptured)` on iOS 17+ to obscure open vault text immediately during screen recording or mirroring.
- **Zero-Cloud Transfer & Zero-Radio Optical Air-Gap (`VUR1` + `VHRNBK01` + `VHRNRC01`):**
  - Single-use 120s local Wi-Fi QR transfer (`Mac <-> iPhone` and `Phone <-> Phone`).
  - Passphrase-encrypted `.vahren-backup` (`VHRNBK01`) export/import via AirDrop/Files or zero-radio rateless fountain-coded `VUR1` animated optical QR playback and continuous `AVFoundation` scanning (`AnimatedURBridge.swift`).
  - 24-word checksummed Home Box disaster restore (`VHRNRC01`) against your own `vahren-node` with zero old device required.

## Run Swift Tests & Build Locally

```bash
cd vahren-ios
swift test

# Regenerate Xcode project from project.yml and build for iOS Simulator
xcodegen generate
xcodebuild -project Vahren.xcodeproj -scheme Vahren -destination 'generic/platform=iOS Simulator' build CODE_SIGNING_ALLOWED=NO
```
