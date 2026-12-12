# Vahren iOS / iPadOS Companion (`VahrenMobileKit` + `vahren-ffi`)

Swift 6.2 + SwiftUI companion package designed for effortless nightly mobile journaling, Face ID 1-second unlock, offline Family Folder access, and zero-knowledge encrypted sync (`vahren-sync`) with your Mac.

## Architecture

- **Core Cryptography (`vahren-app/crates/vahren-ffi`):** Compiles the exact same zero-RSA Rust `vahren-vault` + `vahren-sync` engine as `Vahren.app` into a C-ABI static library (`libvahren_ffi.a`) with header [vahren_ffi.h](../vahren-app/crates/vahren-ffi/include/vahren_ffi.h).
- **SwiftUI Layer (`VahrenMobileKit`):** Modern Swift 6.2 (`@Observable`, `NavigationStack`, `LocalAuthentication` Face ID, Warm Linen Paper aesthetic, Dynamic Type, VoiceOver labels, zero third-party Swift dependencies).

## Run Swift Verification Tests Locally

```bash
cd vahren-ios
swift test
```

## Build `vahren-ffi` Static Library for iOS (`arm64`)

```bash
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
cd vahren-app
cargo build --release --target aarch64-apple-ios -p vahren-ffi
# Output: target/aarch64-apple-ios/release/libvahren_ffi.a
```

Add `VahrenMobileKit` as a local Swift Package in your Xcode iOS App target and link `libvahren_ffi.a` + `vahren_ffi.h` via an XCFramework.
