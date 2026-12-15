#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APP_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
BUNDLE_DIR="$APP_ROOT/Vahren.app"

echo "Building Vahren v0.6.0 release binaries (desktop + standalone CLI + Home Box node)..."
(cd "$APP_ROOT" && cargo build --release -p vahren-desktop -p vahren-cli -p vahren-node)

echo "Assembling $BUNDLE_DIR..."
rm -rf "$BUNDLE_DIR"
mkdir -p "$BUNDLE_DIR/Contents/MacOS" "$BUNDLE_DIR/Contents/Resources"

cp "$APP_ROOT/target/release/vahren-desktop" "$BUNDLE_DIR/Contents/MacOS/Vahren"
chmod +x "$BUNDLE_DIR/Contents/MacOS/Vahren"
cp "$APP_ROOT/src-tauri/icons/icon.icns" "$BUNDLE_DIR/Contents/Resources/icon.icns"

# Touch ID Data Protection Keychain (.biometryCurrentSet) bridge is linked in-process
# into Contents/MacOS/Vahren via vahren-macos-keychain (no stdout helper CLI).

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
  <string>0.6.0</string>
  <key>CFBundleVersion</key>
  <string>6</string>
  <key>LSMinimumSystemVersion</key>
  <string>13.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>NSBonjourServices</key>
  <array>
    <string>_vahren-pbee._tcp</string>
  </array>
  <key>NSLocalNetworkUsageDescription</key>
  <string>Vahren uses your local Wi-Fi network only when you scan for a nearby iPhone Mac Key or connect to your own Home Box (vahren-node).</string>
  <key>NSCameraUsageDescription</key>
  <string>Vahren uses your Mac camera strictly offline to scan zero-radio VUR1 optical QR notes and backups from a Cold Phone.</string>
  <key>NSMicrophoneUsageDescription</key>
  <string>Vahren uses your microphone strictly offline to record private voice memos encrypted on your Mac.</string>
</dict>
</plist>
PLIST

codesign --force --deep --sign - "$BUNDLE_DIR"
echo "Built & signed: $BUNDLE_DIR"
echo "Launch with: open \"$BUNDLE_DIR\""
