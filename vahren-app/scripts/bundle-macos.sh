#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APP_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
BUNDLE_DIR="$APP_ROOT/Vahren.app"

SPARKLE_VERSION="2.11.0"
SPARKLE_SHA256="34940e60a4f8a0b1c3bcbb8a6ecc15a0708b55d0b667e9a3bfc732df354bb89e"
SPARKLE_CACHE="$APP_ROOT/.sparkle-cache/$SPARKLE_VERSION"
SPARKLE_URL="https://github.com/sparkle-project/Sparkle/releases/download/${SPARKLE_VERSION}/Sparkle-${SPARKLE_VERSION}.tar.xz"

LLAMA_TAG="b13385"
LLAMA_TARBALL="llama-${LLAMA_TAG}-bin-macos-arm64.tar.gz"
LLAMA_SHA256="7452697d8b16dade819838c5c66aa9b71da2b31a6db9208ccbb06eaed6454d25"
LLAMA_CACHE="$APP_ROOT/.llama-cache/$LLAMA_TAG"
LLAMA_URL="https://github.com/ggml-org/llama.cpp/releases/download/${LLAMA_TAG}/${LLAMA_TARBALL}"

if [ ! -d "$SPARKLE_CACHE/Sparkle.framework" ]; then
  echo "Fetching pinned Sparkle ${SPARKLE_VERSION} framework..."
  mkdir -p "$SPARKLE_CACHE"
  curl -fsSL "$SPARKLE_URL" -o "$SPARKLE_CACHE/Sparkle-${SPARKLE_VERSION}.tar.xz"
  ACTUAL_SHA="$(shasum -a 256 "$SPARKLE_CACHE/Sparkle-${SPARKLE_VERSION}.tar.xz" | awk '{print $1}')"
  if [ "$ACTUAL_SHA" != "$SPARKLE_SHA256" ]; then
    echo "ERROR: Sparkle ${SPARKLE_VERSION} SHA-256 mismatch! Expected $SPARKLE_SHA256, got $ACTUAL_SHA" >&2
    exit 1
  fi
  tar -xf "$SPARKLE_CACHE/Sparkle-${SPARKLE_VERSION}.tar.xz" -C "$SPARKLE_CACHE"
fi

if [ "$(uname -m)" = "arm64" ] && [ ! -f "$LLAMA_CACHE/llama-${LLAMA_TAG}/llama-server" ]; then
  echo "Fetching pinned Apple Silicon Metal llama-server (${LLAMA_TAG})..."
  mkdir -p "$LLAMA_CACHE"
  curl -fsSL "$LLAMA_URL" -o "$LLAMA_CACHE/$LLAMA_TARBALL"
  ACTUAL_LLAMA_SHA="$(shasum -a 256 "$LLAMA_CACHE/$LLAMA_TARBALL" | awk '{print $1}')"
  if [ "$ACTUAL_LLAMA_SHA" != "$LLAMA_SHA256" ]; then
    echo "ERROR: llama.cpp ${LLAMA_TAG} SHA-256 mismatch! Expected $LLAMA_SHA256, got $ACTUAL_LLAMA_SHA" >&2
    exit 1
  fi
  tar -xzf "$LLAMA_CACHE/$LLAMA_TARBALL" -C "$LLAMA_CACHE"
fi

echo "Building Vahren v0.17.0 release binaries (desktop + standalone CLI + Home Box node)..."
(cd "$APP_ROOT" && cargo build --release -p vahren-desktop -p vahren-cli -p vahren-node)

echo "Assembling $BUNDLE_DIR..."
rm -rf "$BUNDLE_DIR"
mkdir -p "$BUNDLE_DIR/Contents/MacOS" "$BUNDLE_DIR/Contents/Resources" "$BUNDLE_DIR/Contents/Frameworks"

cp "$APP_ROOT/target/release/vahren-desktop" "$BUNDLE_DIR/Contents/MacOS/Vahren"
chmod +x "$BUNDLE_DIR/Contents/MacOS/Vahren"
cp "$APP_ROOT/src-tauri/icons/icon.icns" "$BUNDLE_DIR/Contents/Resources/icon.icns"

echo "Embedding Sparkle ${SPARKLE_VERSION} framework (EdDSA-verified auto critical updates)..."
ditto "$SPARKLE_CACHE/Sparkle.framework" "$BUNDLE_DIR/Contents/Frameworks/Sparkle.framework"

# Touch ID Data Protection Keychain (.biometryCurrentSet) and Sparkle 2 bridges are linked
# in-process into Contents/MacOS/Vahren via vahren-macos-keychain & vahren-macos-updater.

# Bundle pinned Apple Silicon Metal llama-server + its required dylibs (zero Homebrew required)
LLAMA_STAGE="$LLAMA_CACHE/llama-${LLAMA_TAG}"
if [ "$(uname -m)" = "arm64" ] && [ -f "$LLAMA_STAGE/llama-server" ]; then
  echo "Bundling pinned Metal llama-server (${LLAMA_TAG}) and ggml/llama dylibs..."
  cp "$LLAMA_STAGE/llama-server" "$BUNDLE_DIR/Contents/MacOS/llama-server"
  chmod +x "$BUNDLE_DIR/Contents/MacOS/llama-server"
  install_name_tool -add_rpath "@loader_path/../Frameworks" "$BUNDLE_DIR/Contents/MacOS/llama-server" 2>/dev/null || true
  for dylib in \
    libllama-server-impl.dylib \
    libllama-common.1.2.0.dylib libllama-common.1.dylib \
    libmtmd.1.2.0.dylib libmtmd.1.dylib \
    libllama.1.2.0.dylib libllama.1.dylib \
    libggml.1.3.0.dylib libggml.1.dylib \
    libggml-cpu.1.3.0.dylib libggml-cpu.1.dylib \
    libggml-blas.1.3.0.dylib libggml-blas.1.dylib \
    libggml-metal.1.3.0.dylib libggml-metal.1.dylib \
    libggml-rpc.1.3.0.dylib libggml-rpc.1.dylib \
    libggml-base.1.3.0.dylib libggml-base.1.dylib; do
    if [ -e "$LLAMA_STAGE/$dylib" ] || [ -L "$LLAMA_STAGE/$dylib" ]; then
      cp -a "$LLAMA_STAGE/$dylib" "$BUNDLE_DIR/Contents/Frameworks/$dylib"
    fi
  done
elif HELPER_PATH="$(command -v llama-server 2>/dev/null)"; then
  echo "Bundling host llama-server ($HELPER_PATH)"
  cp "$HELPER_PATH" "$BUNDLE_DIR/Contents/MacOS/llama-server"
  chmod +x "$BUNDLE_DIR/Contents/MacOS/llama-server"
fi

# Compile & bundle native macOS 26+ Apple Foundation Models helper (weak-linked for macOS 13+ compatibility)
if [ -f "$SCRIPT_DIR/vahren-apple-ai.swift" ] && command -v swiftc >/dev/null 2>&1; then
  ARCH_NOW="$(uname -m)"
  echo "Compiling zero-download Apple Foundation Models helper (vahren-apple-ai, ${ARCH_NOW})..."
  swiftc -O -parse-as-library \
    -target "${ARCH_NOW}-apple-macos13.0" \
    "$SCRIPT_DIR/vahren-apple-ai.swift" \
    -o "$BUNDLE_DIR/Contents/MacOS/vahren-apple-ai"
  chmod +x "$BUNDLE_DIR/Contents/MacOS/vahren-apple-ai"
fi

# Bundle optional offline voice engine if present on the build host
if HELPER_PATH="$(command -v whisper-cli 2>/dev/null)"; then
  echo "Bundling offline sidecar: whisper-cli ($HELPER_PATH)"
  cp "$HELPER_PATH" "$BUNDLE_DIR/Contents/MacOS/whisper-cli"
  chmod +x "$BUNDLE_DIR/Contents/MacOS/whisper-cli"
fi

cat > "$BUNDLE_DIR/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>en</string>
  <key>CFBundleDisplayName</key>
  <string>Vahren</string>
  <key>CFBundleExecutable</key>
  <string>Vahren</string>
  <key>CFBundleIconFile</key>
  <string>icon.icns</string>
  <key>CFBundleIdentifier</key>
  <string>digital.rall.vahren</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>Vahren</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>0.17.0</string>
  <key>CFBundleVersion</key>
  <string>24</string>
  <key>LSMinimumSystemVersion</key>
  <string>13.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>SUFeedURL</key>
  <string>https://vahren.rall.digital/appcast.xml</string>
  <key>SUPublicEDKey</key>
  <string>HfGo64LViQBbctUrvJewUFREuR509NUTkNIhHlIVLaU=</string>
  <key>SUEnableAutomaticChecks</key>
  <true/>
  <key>SUAutomaticallyUpdate</key>
  <true/>
  <key>SUAllowsAutomaticUpdates</key>
  <true/>
  <key>SUScheduledCheckInterval</key>
  <integer>21600</integer>
  <key>SUEnableSystemProfiling</key>
  <false/>
  <key>NSBonjourServices</key>
  <array>
    <string>_vahren-pbee._tcp</string>
  </array>
  <key>NSLocalNetworkUsageDescription</key>
  <string>Vahren uses your local Wi-Fi network only when you connect to a Paired Phone, transfer notes over Same Wi-Fi, or sync with your own Home Box.</string>
  <key>NSCameraUsageDescription</key>
  <string>Vahren uses your Mac camera strictly offline to scan QR codes from an iPhone or Offline Phone.</string>
  <key>NSMicrophoneUsageDescription</key>
  <string>Vahren uses your microphone strictly offline to record private voice memos encrypted on your Mac.</string>
  <key>NSUbiquitousContainers</key>
  <dict>
    <key>iCloud.digital.rall.vahren</key>
    <dict>
      <key>NSUbiquitousContainerIsDocumentScopePublic</key>
      <true/>
      <key>NSUbiquitousContainerName</key>
      <string>Vahren</string>
      <key>NSUbiquitousContainerSupportedFolderLevels</key>
      <string>Any</string>
    </dict>
  </dict>
</dict>
</plist>
PLIST

codesign --force --deep --sign - "$BUNDLE_DIR"
echo "Built & signed: $BUNDLE_DIR"
echo "Launch with: open \"$BUNDLE_DIR\""
