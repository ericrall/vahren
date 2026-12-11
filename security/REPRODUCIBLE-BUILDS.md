# Vahren — Reproducible Build & Multi-Platform Release Verification Specification

**Applies to:** `vahren-cli`, `vahren-core`, `vahren-vault`, `vahren-sync` (NLnet Milestone M5)  
**CI Workflow:** [.github/workflows/release.yml](../.github/workflows/release.yml)

---

## 1. Why Reproducible Builds Matter for Implicit Trust

Publishing open-source Rust code is necessary, but **insufficient** if users and heirs must blindly trust that a precompiled binary matches the audited commit. Reproducible builds ensure that any independent witness — an auditor, a journalist, or an heir verifying `vahren-cli` decades from now — can rebuild the release binary from the tagged Git commit and compare SHA-256 checksums directly against the published `SHA256SUMS.txt`.

---

## 2. Deterministic Build Flags Enforced by Release CI

Every automated release build in [.github/workflows/release.yml](../.github/workflows/release.yml) enforces:

1. **Locked Dependency Graph (`--locked`):** Cargo refuses to resolve or drift any crate version beyond the exact committed `vahren-app/Cargo.lock`.
2. **Zero-RSA Gate Before Compilation:** `cargo tree -p vahren-cli -p vahren-vault -p vahren-sync` must contain zero RSA crates.
3. **Path Remapping (`--remap-path-prefix`):** Strips absolute runner/developer home directory paths from embedded debug/panic strings so build paths do not alter output hashes:
   ```bash
   export RUSTFLAGS="--remap-path-prefix=$PWD=/vahren-src --remap-path-prefix=$HOME=/home/builder"
   ```
4. **Deterministic Timestamps (`SOURCE_DATE_EPOCH`):** Anchored to the exact Git commit timestamp (`git log -1 --pretty=%ct`) for archive metadata (`--mtime="@$SOURCE_DATE_EPOCH"` with sorted file order and zeroed UID/GID on Linux GNU `tar`).
5. **Single Codegen Unit + Stripped Release Profile (`CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1`, `CARGO_PROFILE_RELEASE_STRIP=symbols`):** Eliminates parallel LLVM codegen nondeterminism and strips host-specific symbol paths.

---

## 3. Rebuilding & Verifying `vahren-cli` Yourself

### Linux (`x86_64` or `aarch64`)
```bash
git clone https://github.com/ericrall/vahren.git
cd vahren
git checkout v0.2.0-alpha

export SOURCE_DATE_EPOCH="$(git log -1 --pretty=%ct)"
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
export CARGO_PROFILE_RELEASE_STRIP=symbols
export RUSTFLAGS="--remap-path-prefix=$PWD=/vahren-src --remap-path-prefix=$HOME=/home/builder"

cd vahren-app
cargo build --release --locked -p vahren-cli
sha256sum target/release/vahren-cli
```

### macOS (`Apple Silicon / arm64`)
```bash
git clone https://github.com/ericrall/vahren.git
cd vahren
git checkout v0.2.0-alpha

export SOURCE_DATE_EPOCH="$(git log -1 --pretty=%ct)"
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
export CARGO_PROFILE_RELEASE_STRIP=symbols
export RUSTFLAGS="--remap-path-prefix=$PWD=/vahren-src --remap-path-prefix=$HOME=/home/builder"

cd vahren-app
cargo build --release --locked -p vahren-cli
shasum -a 256 target/release/vahren-cli
```

### Verifying Published Release Checksums
```bash
# Linux
sha256sum -c SHA256SUMS.txt

# macOS
shasum -a 256 -c SHA256SUMS.txt
```

---

## 4. Current Scope & Planned Hardening Toward Bit-for-Bit Universality

| Dimension | Shipped Today (`v0.2.0-alpha`) | Planned Before `v1.0` Production |
| :--- | :--- | :--- |
| **Locked Rust Graph (`--locked`)** | Enforced in CI & Release workflows | Maintained + `cargo-auditable` embedded dependency SBOM |
| **Linux `x86_64` & `aarch64` `vahren-cli`** | Built natively in GitHub Actions (`ubuntu-latest` + `ubuntu-24.04-arm`) with `SOURCE_DATE_EPOCH` + `--remap-path-prefix` | Containerized Nix / Docker pinned-glibc build recipe so any Linux host matches bit-for-bit |
| **macOS `arm64` `vahren-cli` & `Vahren.app`** | Built natively (`macos-latest`), ad-hoc signed (`codesign --sign -`) | Apple Developer ID notarized bundle + `SLH-DSA` Binary Transparency Log Merkle inclusion proof |
| **Witness Attestations** | Automated CI SHA-256 artifacts | Multi-party independent witness signatures + `FIPS 205 SLH-DSA` transparency root |
