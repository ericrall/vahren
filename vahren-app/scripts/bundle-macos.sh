#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APP_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
BUNDLE_DIR="$APP_ROOT/Vahren.app"

SPARKLE_VERSION="2.11.0"
SPARKLE_SHA256="34940e60a4f8a0b1c3bcbb8a6ecc15a0708b55d0b667e9a3bfc732df354bb89e"
SPARKLE_CACHE="$APP_ROOT/.sparkle-cache/$SPARKLE_VERSION"
SPARKLE_URL="https://github.com/sparkle-project/Sparkle/releases/download/${SPARKLE_VERSION}/Sparkle-${SPARKLE_VERSION}.tar.xz"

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

echo "Building Vahren v0.11.0 release binaries (desktop + standalone CLI + Home Box node)..."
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

# Bundle optional offline AI / voice engines if present on the build host
for helper in llama-server whisper-cli; do
  if HELPER_PATH="$(command -v "$helper" 2>/dev/null)"; then
    echo "Bundling offline sidecar: $helper ($HELPER_PATH)"
    cp "$HELPER_PATH" "$BUNDLE_DIR/Contents/MacOS/$helper"
    chmod +x "$BUNDLE_DIR/Contents/MacOS/$helper"
  fi
done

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
  <string>0.11.0</string>
  <key>CFBundleVersion</key>
  <string>13</string>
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
