# Vahren: Reproducible Build & Multi-Platform Release Verification Specification

**Applies to:** `vahren-cli`, `vahren-node`, `vahren-core`, `vahren-vault`, `vahren-sync`, and `vahren-desktop` (`v0.15.0+`)  
**CI Workflows:** [.github/workflows/ci.yml](../.github/workflows/ci.yml) | [.github/workflows/release.yml](../.github/workflows/release.yml)

---

## 1. Why Reproducible Builds Matter for Sovereign Trust

Publishing open-source Rust code is necessary, but insufficient if users must blindly trust that a precompiled binary matches the audited Git commit. Reproducible builds ensure that any independent witness (an auditor, a journalist, or an heir verifying `vahren-cli` years from now) can rebuild the release binary from the tagged Git commit and compare SHA-256 checksums directly against the published `SHA256SUMS-v0.15.0.txt`.

---

## 2. Deterministic Build Flags Enforced by Release CI

Every automated release build in [.github/workflows/release.yml](../.github/workflows/release.yml) enforces:

1. **Locked Dependency Graph (`--locked`):** Cargo refuses to resolve or drift any crate version beyond the exact committed `vahren-app/Cargo.lock`.
2. **Zero-RSA Gate Before Compilation:** `cargo tree` across workspace crates must contain zero legacy RSA crates.
3. **Path Remapping (`--remap-path-prefix`):** Strips absolute runner/developer home directory paths from embedded debug/panic strings so build paths do not alter output hashes:
   ```bash
   export RUSTFLAGS="--remap-path-prefix=$PWD=/vahren-src --remap-path-prefix=$HOME=/home/builder"
   ```
4. **Deterministic Timestamps (`SOURCE_DATE_EPOCH`):** Anchored to the exact Git commit timestamp (`git log -1 --pretty=%ct`) for archive metadata (`--mtime="@$SOURCE_DATE_EPOCH"` with sorted file order and zeroed UID/GID on Linux GNU `tar`).
5. **Single Codegen Unit + Stripped Release Profile (`CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1`, `CARGO_PROFILE_RELEASE_STRIP=symbols`):** Eliminates parallel LLVM codegen nondeterminism and strips host-specific symbol paths.

---

## 3. Rebuilding & Verifying `vahren-cli` and `vahren-node` Yourself

### Linux (`x86_64` or `aarch64`)
```bash
git clone https://github.com/ericrall/vahren.git
cd vahren
git checkout v0.15.0

export SOURCE_DATE_EPOCH="$(git log -1 --pretty=%ct)"
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
export CARGO_PROFILE_RELEASE_STRIP=symbols
export RUSTFLAGS="--remap-path-prefix=$PWD=/vahren-src --remap-path-prefix=$HOME=/home/builder"

cd vahren-app
cargo build --release --locked -p vahren-cli -p vahren-node
sha256sum target/release/vahren-cli target/release/vahren-node
```

### macOS (`Apple Silicon / arm64`)
```bash
git clone https://github.com/ericrall/vahren.git
cd vahren
git checkout v0.15.0

export SOURCE_DATE_EPOCH="$(git log -1 --pretty=%ct)"
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
export CARGO_PROFILE_RELEASE_STRIP=symbols
export RUSTFLAGS="--remap-path-prefix=$PWD=/vahren-src --remap-path-prefix=$HOME=/home/builder"

cd vahren-app
cargo build --release --locked -p vahren-cli -p vahren-node
shasum -a 256 target/release/vahren-cli target/release/vahren-node
```

### Verifying Published Release Checksums & Apple Notarization
```bash
# Linux
sha256sum -c SHA256SUMS-v0.15.0.txt

# macOS
shasum -a 256 -c SHA256SUMS-v0.15.0.txt
codesign --verify --deep --strict --verbose=2 /Applications/Vahren.app
spctl --assess --type execute --verbose=4 /Applications/Vahren.app
```

---

## 4. Current Scope & Hardening Roadmap

| Dimension | Shipped Today (`v0.15.0`) | Planned Before `v1.0` Audited Release |
| :--- | :--- | :--- |
| **Locked Rust Graph (`--locked`)** | Enforced in CI & Release workflows | Maintained + `cargo-auditable` embedded dependency SBOM |
| **Linux `x86_64` & `aarch64` CLI + Home Box** | Built deterministically in GitHub Actions (`ubuntu-latest` + `ubuntu-24.04-arm`) with `SOURCE_DATE_EPOCH` + `--remap-path-prefix` | Containerized Nix / Docker pinned-glibc build recipe for bit-for-bit host matching |
| **Linux Desktop (`vahren-desktop`)** | Cross-platform `cargo check` / `tauri.conf.json` Linux bundle config (`deb` + `appimage`) verified in CI | Signed reproducible `.AppImage` / `.deb` / Flatpak release assets |
| **macOS `arm64` `Vahren.app` + Sparkle 2** | Apple Developer ID signed, hardened-runtime notarized, Gatekeeper stapled (`RALL DIGITAL LLC`), EdDSA-signed `appcast.xml` | Independent witness attestations + `FIPS 205 SLH-DSA` binary transparency inclusion proof |
| **iOS `vahren-ios` (`v1.8.0`)** | Zero-dependency Swift 6.2 package tested via `swift test` + Xcode Archive | Published reproducible source-to-IPA verification notes |
