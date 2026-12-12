#!/usr/bin/env bash
set -euo pipefail

# Builds a drag-to-Applications macOS .dmg installer for Vahren.
#
# Modes:
#   1. Default (no APPLE_SIGNING_IDENTITY): builds an ad-hoc signed Early Preview .dmg.
#   2. Production Notarized Release: set
#        APPLE_SIGNING_IDENTITY="Developer ID Application: Your Name (TEAMID)"
#        APPLE_ID="you@example.com"
#        APPLE_TEAM_ID="TEAMID"
#        APPLE_APP_PASSWORD="app-specific-password"
#      to Hardened-Runtime sign, submit to Apple Notary Service, and staple automatically.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APP_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
BUNDLE_DIR="$APP_ROOT/Vahren.app"
ENTITLEMENTS="$APP_ROOT/src-tauri/entitlements.plist"
VERSION="${VAHREN_VERSION:-0.2.0-alpha}"
ARCH="$(uname -m)"
OUT_DIR="${VAHREN_DMG_OUT_DIR:-$APP_ROOT/dist}"
DMG_NAME="Vahren-v${VERSION}-macos-${ARCH}.dmg"
DMG_PATH="$OUT_DIR/$DMG_NAME"

"$SCRIPT_DIR/bundle-macos.sh"

if [ -n "${APPLE_SIGNING_IDENTITY:-}" ]; then
  echo "Signing Vahren.app with Developer ID + Hardened Runtime..."
  for bin in "$BUNDLE_DIR/Contents/MacOS/"*; do
    codesign --force --timestamp --options runtime \
      --entitlements "$ENTITLEMENTS" \
      --sign "$APPLE_SIGNING_IDENTITY" "$bin"
  done
  codesign --force --deep --timestamp --options runtime \
    --entitlements "$ENTITLEMENTS" \
    --sign "$APPLE_SIGNING_IDENTITY" "$BUNDLE_DIR"
  codesign --verify --deep --strict --verbose=2 "$BUNDLE_DIR"
else
  echo "Note: APPLE_SIGNING_IDENTITY not set — packaging ad-hoc signed Early Preview .dmg."
fi

STAGE_DIR="$(mktemp -d)"
trap 'rm -rf "$STAGE_DIR"' EXIT

cp -R "$BUNDLE_DIR" "$STAGE_DIR/Vahren.app"
ln -s /Applications "$STAGE_DIR/Applications"
cat > "$STAGE_DIR/How to Install.txt" <<'TXT'
Welcome to Vahren — Vault-Grade Privacy, Paper-Notebook Simplicity.

1. Drag Vahren.app into the Applications folder.
2. Open Vahren from Applications (or Spotlight).

Early Preview Note (Pre-Notarized Builds):
If macOS says Vahren cannot be verified yet, open System Settings ->
Privacy & Security, scroll down, and click "Open Anyway".
Once signed with an Apple Developer ID, this prompt disappears completely.
TXT

mkdir -p "$OUT_DIR"
rm -f "$DMG_PATH"

echo "Creating compressed drag-to-Applications disk image: $DMG_PATH"
hdiutil create \
  -volname "Vahren" \
  -srcfolder "$STAGE_DIR" \
  -ov \
  -format UDZO \
  "$DMG_PATH"

if [ -n "${APPLE_SIGNING_IDENTITY:-}" ]; then
  codesign --force --timestamp --sign "$APPLE_SIGNING_IDENTITY" "$DMG_PATH"
  if [ -n "${APPLE_ID:-}" ] && [ -n "${APPLE_TEAM_ID:-}" ] && [ -n "${APPLE_APP_PASSWORD:-}" ]; then
    echo "Submitting $DMG_NAME to Apple Notary Service..."
    xcrun notarytool submit "$DMG_PATH" \
      --apple-id "$APPLE_ID" \
      --team-id "$APPLE_TEAM_ID" \
      --password "$APPLE_APP_PASSWORD" \
      --wait
    echo "Stapling notarization ticket..."
    xcrun stapler staple "$DMG_PATH"
    spctl -a -t open --context context:primary-signature -v "$DMG_PATH"
  fi
fi

shasum -a 256 "$DMG_PATH"
echo "Built DMG: $DMG_PATH"
