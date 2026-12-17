#!/usr/bin/env bash
set -euo pipefail

# Builds a drag-to-Applications macOS .dmg installer for Vahren.
#
# Modes:
#   1. Default (no Developer ID identity / notary credentials):
#        Builds an ad-hoc signed Early Preview .dmg.
#   2. Production Signed & Apple-Notarized Release:
#        Works either with standard env vars:
#          APPLE_SIGNING_IDENTITY="Developer ID Application: ... (TEAMID)"
#          APPLE_ID="you@example.com"
#          APPLE_TEAM_ID="TEAMID"
#          APPLE_APP_PASSWORD="app-specific-password"
#        OR directly via Doppler (e.g. `doppler run --no-check-version -p shared-apple -c prd -- ./scripts/build-dmg.sh`),
#        which injects NOTARY_APPLE_ID, NOTARY_TEAM_ID, NOTARY_PASSWORD (and optional DEVID_P12_BASE64 / DEVID_P12_PASSWORD).
#
# Signing security guarantees:
#   - Signs inside-out (nested Mach-O helpers first, then main binary, then .app bundle) with Hardened Runtime + secure timestamp.
#   - Resolves Developer ID Application identity by SHA-1 hash to avoid ambiguous keychain matches.
#   - Stores notarytool credentials in a throwaway ephemeral keychain (torn down & overwritten on EXIT) so passwords stay off argv.
#   - Notarizes & staples Vahren.app BEFORE creating the .dmg, then signs, notarizes & staples the .dmg itself so BOTH work offline.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APP_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
BUNDLE_DIR="$APP_ROOT/Vahren.app"
ENTITLEMENTS="$APP_ROOT/src-tauri/entitlements.plist"
SIGNED_ENTITLEMENTS="$APP_ROOT/src-tauri/entitlements-signed.plist"
PROVISION_PROFILE="${VAHREN_PROVISIONING_PROFILE:-$HOME/.apple-signing-archive/vahren-devid.provisionprofile}"
VERSION="${VAHREN_VERSION:-0.13.0}"
ARCH="$(uname -m)"
OUT_DIR="${VAHREN_DMG_OUT_DIR:-$APP_ROOT/dist}"
DMG_NAME="Vahren-v${VERSION}-macos-${ARCH}.dmg"
DMG_PATH="$OUT_DIR/$DMG_NAME"

# Normalize env vars across standard Apple names & Doppler shared-apple/prd names
_APPLE_ID="${APPLE_ID:-${NOTARY_APPLE_ID:-}}"
_APPLE_TEAM_ID="${APPLE_TEAM_ID:-${NOTARY_TEAM_ID:-}}"
_APPLE_APP_PASSWORD="${APPLE_APP_PASSWORD:-${NOTARY_PASSWORD:-}}"
_SIGN_ID="${APPLE_SIGNING_IDENTITY:-}"

TMP_WORK="$(mktemp -d)"
NOTARY_KC=""
NOTARY_PROFILE=""
SIGN_KC=""

cleanup() {
  { set +x; } 2>/dev/null || true
  if [ -n "$NOTARY_KC" ] && [ -f "$NOTARY_KC" ]; then
    security delete-keychain "$NOTARY_KC" 2>/dev/null || true
  fi
  if [ -n "$SIGN_KC" ] && [ -f "$SIGN_KC" ]; then
    security delete-keychain "$SIGN_KC" 2>/dev/null || true
  fi
  if [ -d "$TMP_WORK" ]; then
    find "$TMP_WORK" -type f -exec /bin/rm -P -f {} + 2>/dev/null || true
    rm -rf "$TMP_WORK" 2>/dev/null || true
  fi
}
trap cleanup EXIT

"$SCRIPT_DIR/bundle-macos.sh"

# Auto-resolve Developer ID Application identity SHA-1 from local keychain if team ID is known
if [ -z "$_SIGN_ID" ] && [ -n "$_APPLE_TEAM_ID" ]; then
  _SIGN_ID="$(security find-identity -v -p codesigning 2>/dev/null \
    | awk -v team="($_APPLE_TEAM_ID)" '/Developer ID Application:/ && index($0, team) { print $2; exit }')"
fi

# If a full name was passed, prefer its SHA-1 hash from keychain when resolvable
if [ -n "$_SIGN_ID" ] && ! [[ "$_SIGN_ID" =~ ^[0-9A-Fa-f]{40}$ ]]; then
  _HASH="$(security find-identity -v -p codesigning 2>/dev/null \
    | awk -v pat="$_SIGN_ID" 'index($0, pat) { print $2; exit }')"
  if [ -n "$_HASH" ]; then
    _SIGN_ID="$_HASH"
  fi
fi

# Optional CI fallback: import DEVID_P12_BASE64 into an ephemeral keychain if no local identity matched
if [ -z "$_SIGN_ID" ] && [ -n "${DEVID_P12_BASE64:-}" ] && [ -n "${DEVID_P12_PASSWORD:-}" ]; then
  echo "Importing Developer ID certificate into ephemeral keychain..."
  SIGN_KC="$TMP_WORK/signing.keychain-db"
  _KC_PW="$(/usr/bin/openssl rand -hex 24)"
  _P12="$TMP_WORK/devid.p12"
  printf '%s' "$DEVID_P12_BASE64" | tr -d '[:space:]' | base64 --decode > "$_P12"
  security create-keychain -p "$_KC_PW" "$SIGN_KC"
  security set-keychain-settings "$SIGN_KC"
  security unlock-keychain -p "$_KC_PW" "$SIGN_KC"
  security import "$_P12" -k "$SIGN_KC" -P "$DEVID_P12_PASSWORD" -T /usr/bin/codesign -T /usr/bin/xcrun >/dev/null
  /bin/rm -P -f "$_P12" 2>/dev/null || true
  security find-certificate -a -c "Apple Root CA" -p /System/Library/Keychains/SystemRootCertificates.keychain > "$TMP_WORK/AppleRootCA.pem" 2>/dev/null || true
  [ -s "$TMP_WORK/AppleRootCA.pem" ] && security import "$TMP_WORK/AppleRootCA.pem" -k "$SIGN_KC" >/dev/null 2>&1 || true
  security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$_KC_PW" "$SIGN_KC" >/dev/null
  _ORIG_LIST="$(security list-keychains -d user | sed -e 's/^[[:space:]]*"//' -e 's/"[[:space:]]*$//')"
  security list-keychains -d user -s "$SIGN_KC" $_ORIG_LIST >/dev/null 2>&1 || true
  unset _KC_PW
  _SIGN_ID="$(security find-identity -p codesigning "$SIGN_KC" 2>/dev/null | awk '/Developer ID Application/{print $2; exit}')"
fi

NOTARY_READY=0
if [ -n "$_SIGN_ID" ] && [ -n "$_APPLE_ID" ] && [ -n "$_APPLE_TEAM_ID" ] && [ -n "$_APPLE_APP_PASSWORD" ]; then
  NOTARY_KC="$TMP_WORK/notary.keychain-db"
  _NKC_PW="$(/usr/bin/openssl rand -hex 24)"
  security create-keychain -p "$_NKC_PW" "$NOTARY_KC"
  security set-keychain-settings "$NOTARY_KC"
  security unlock-keychain -p "$_NKC_PW" "$NOTARY_KC"
  NOTARY_PROFILE="vahren-notary"
  if xcrun notarytool store-credentials "$NOTARY_PROFILE" \
      --apple-id "$_APPLE_ID" \
      --team-id "$_APPLE_TEAM_ID" \
      --password "$_APPLE_APP_PASSWORD" \
      --keychain "$NOTARY_KC" \
      --no-validate >/dev/null 2>&1; then
    NOTARY_READY=1
    echo "Prepared ephemeral notarytool keychain profile (team: $_APPLE_TEAM_ID)."
  else
    echo "Warning: notarytool store-credentials failed; falling back to inline credentials." >&2
    NOTARY_PROFILE=""
    NOTARY_READY=1
  fi
  unset _NKC_PW
fi

notarize_artifact() {
  local target="$1"
  local label="$2"
  echo "Submitting $label to Apple Notary Service..."
  if [ -n "$NOTARY_PROFILE" ] && [ -n "$NOTARY_KC" ]; then
    xcrun notarytool submit "$target" \
      --keychain-profile "$NOTARY_PROFILE" \
      --keychain "$NOTARY_KC" \
      --wait
  else
    xcrun notarytool submit "$target" \
      --apple-id "$_APPLE_ID" \
      --team-id "$_APPLE_TEAM_ID" \
      --password "$_APPLE_APP_PASSWORD" \
      --wait
  fi
}

IS_NOTARIZED=0
if [ -n "$_SIGN_ID" ]; then
  SIGN_KC_ARGS=()
  if [ -n "$SIGN_KC" ]; then
    SIGN_KC_ARGS=(--keychain "$SIGN_KC")
  fi

  # macOS 27 cold-trustd primer: warm the Developer ID chain once before --timestamp signing
  cp /bin/ls "$TMP_WORK/chain-primer"
  codesign --force ${SIGN_KC_ARGS[@]+"${SIGN_KC_ARGS[@]}"} --sign "$_SIGN_ID" "$TMP_WORK/chain-primer" >/dev/null
  codesign --force ${SIGN_KC_ARGS[@]+"${SIGN_KC_ARGS[@]}"} --timestamp --sign "$_SIGN_ID" "$TMP_WORK/chain-primer" >/dev/null
  rm -f "$TMP_WORK/chain-primer"

  ACTIVE_ENTITLEMENTS="$ENTITLEMENTS"
  if [ -f "$PROVISION_PROFILE" ] && [ -f "$SIGNED_ENTITLEMENTS" ]; then
    echo "Embedding Developer ID provisioning profile (enables Data Protection Keychain .biometryCurrentSet)..."
    cp "$PROVISION_PROFILE" "$BUNDLE_DIR/Contents/embedded.provisionprofile"
    chmod 644 "$BUNDLE_DIR/Contents/embedded.provisionprofile"
    ACTIVE_ENTITLEMENTS="$SIGNED_ENTITLEMENTS"
  else
    echo "Warning: No Developer ID provisioning profile found at $PROVISION_PROFILE — signing without Data Protection Keychain entitlements."
  fi

  echo "Signing Vahren.app inside-out with Developer ID + Hardened Runtime..."
  # 1a. Sign bundled dylibs inside Contents/Frameworks first (skipping symlinks)
  for dylib in "$BUNDLE_DIR/Contents/Frameworks/"*.dylib; do
    [ -f "$dylib" ] && [ ! -L "$dylib" ] || continue
    codesign --force --timestamp --options runtime \
      ${SIGN_KC_ARGS[@]+"${SIGN_KC_ARGS[@]}"} \
      --sign "$_SIGN_ID" "$dylib"
  done
  # 1b. Sign embedded Sparkle.framework XPC services, helpers, and bundle inside-out
  SPARKLE_FW="$BUNDLE_DIR/Contents/Frameworks/Sparkle.framework"
  if [ -d "$SPARKLE_FW" ]; then
    echo "Signing embedded Sparkle.framework inside-out..."
    for sparkle_part in \
      "$SPARKLE_FW/Versions/B/XPCServices/Downloader.xpc" \
      "$SPARKLE_FW/Versions/B/XPCServices/Installer.xpc" \
      "$SPARKLE_FW/Versions/B/Autoupdate" \
      "$SPARKLE_FW/Versions/B/Updater.app" \
      "$SPARKLE_FW/Versions/B" \
      "$SPARKLE_FW"; do
      if [ -e "$sparkle_part" ]; then
        codesign --force --timestamp --options runtime \
          ${SIGN_KC_ARGS[@]+"${SIGN_KC_ARGS[@]}"} \
          --sign "$_SIGN_ID" "$sparkle_part"
      fi
    done
  fi
  # 1c. Sign nested executables in Contents/MacOS (llama-server, whisper-cli) after Frameworks
  for bin in "$BUNDLE_DIR/Contents/MacOS/"*; do
    [ -f "$bin" ] || continue
    if [ "$(basename "$bin")" = "Vahren" ]; then
      continue
    fi
    codesign --force --timestamp --options runtime \
      ${SIGN_KC_ARGS[@]+"${SIGN_KC_ARGS[@]}"} \
      --sign "$_SIGN_ID" "$bin"
  done
  # 2. Sign main executable with Hardened Runtime + entitlements
  codesign --force --timestamp --options runtime \
    ${SIGN_KC_ARGS[@]+"${SIGN_KC_ARGS[@]}"} \
    --entitlements "$ACTIVE_ENTITLEMENTS" \
    --sign "$_SIGN_ID" "$BUNDLE_DIR/Contents/MacOS/Vahren"
  # 3. Sign outer .app bundle
  codesign --force --timestamp --options runtime \
    ${SIGN_KC_ARGS[@]+"${SIGN_KC_ARGS[@]}"} \
    --entitlements "$ACTIVE_ENTITLEMENTS" \
    --sign "$_SIGN_ID" "$BUNDLE_DIR"

  codesign --verify --deep --strict --verbose=2 "$BUNDLE_DIR"

  if [ "$NOTARY_READY" -eq 1 ]; then
    APP_ZIP="$TMP_WORK/Vahren-app.zip"
    ditto -c -k --keepParent "$BUNDLE_DIR" "$APP_ZIP"
    notarize_artifact "$APP_ZIP" "Vahren.app"
    echo "Stapling notarization ticket to Vahren.app (for offline Gatekeeper verification)..."
    xcrun stapler staple "$BUNDLE_DIR"
    xcrun stapler validate "$BUNDLE_DIR"
    spctl -a -vvv -t exec "$BUNDLE_DIR"
    IS_NOTARIZED=1
  fi
else
  echo "Note: No Developer ID identity resolved — packaging ad-hoc signed Early Preview .dmg."
fi

mkdir -p "$OUT_DIR"
SPARKLE_ZIP_NAME="Vahren-v${VERSION}-macos-${ARCH}.zip"
SPARKLE_ZIP_PATH="$OUT_DIR/$SPARKLE_ZIP_NAME"
rm -f "$SPARKLE_ZIP_PATH"
ditto -c -k --sequesterRsrc --keepParent "$BUNDLE_DIR" "$SPARKLE_ZIP_PATH"
shasum -a 256 "$SPARKLE_ZIP_PATH"
echo "Built Sparkle ZIP: $SPARKLE_ZIP_PATH"

STAGE_DIR="$TMP_WORK/dmg-stage"
mkdir -p "$STAGE_DIR"
cp -R "$BUNDLE_DIR" "$STAGE_DIR/Vahren.app"
ln -s /Applications "$STAGE_DIR/Applications"

if [ "$IS_NOTARIZED" -eq 1 ]; then
  cat > "$STAGE_DIR/How to Install.txt" <<'TXT'
Welcome to Vahren: Your digital home, with real walls.

1. Drag Vahren.app into the Applications folder.
2. Open Vahren from Applications (or Spotlight).

Signed with Apple Developer ID and notarized by Apple (RALL DIGITAL LLC).
Your vault stays 100% local on your Mac: no account, no cloud, no tracking.
TXT
else
  cat > "$STAGE_DIR/How to Install.txt" <<'TXT'
Welcome to Vahren: Your digital home, with real walls.

1. Drag Vahren.app into the Applications folder.
2. Open Vahren from Applications (or Spotlight).

Early Preview Note (Pre-Notarized Builds):
If macOS says Vahren cannot be verified yet, open System Settings ->
Privacy & Security, scroll down, and click "Open Anyway".
Once signed with an Apple Developer ID, this prompt disappears completely.
TXT
fi

mkdir -p "$OUT_DIR"
rm -f "$DMG_PATH"

echo "Creating compressed drag-to-Applications disk image: $DMG_PATH"
hdiutil create \
  -volname "Vahren" \
  -srcfolder "$STAGE_DIR" \
  -ov \
  -format UDZO \
  "$DMG_PATH"

if [ -n "$_SIGN_ID" ]; then
  SIGN_KC_ARGS=()
  if [ -n "$SIGN_KC" ]; then
    SIGN_KC_ARGS=(--keychain "$SIGN_KC")
  fi
  codesign --force --timestamp ${SIGN_KC_ARGS[@]+"${SIGN_KC_ARGS[@]}"} --sign "$_SIGN_ID" "$DMG_PATH"
  if [ "$NOTARY_READY" -eq 1 ]; then
    notarize_artifact "$DMG_PATH" "$DMG_NAME"
    echo "Stapling notarization ticket to $DMG_NAME..."
    xcrun stapler staple "$DMG_PATH"
    xcrun stapler validate "$DMG_PATH"
    spctl -a -t open --context context:primary-signature -v "$DMG_PATH"
  fi
fi

shasum -a 256 "$DMG_PATH"
echo "Built DMG: $DMG_PATH"
