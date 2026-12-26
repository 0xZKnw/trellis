#!/usr/bin/env bash
# Builds a signed (ad-hoc by default, or Developer ID via SIGN_IDENTITY)
# distributable DMG + SHA-256 checksum for Trellis Desktop.app.
# Never publishes externally and never touches /Applications.
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/.." && pwd)"
APP="${1:-$ROOT/dist/Trellis Desktop.app}"
OUT_DIR="${4:-$ROOT/dist}"
SIGN_IDENTITY="${SIGN_IDENTITY:--}"

[[ -d "$APP" ]] || { echo "build_dmg: missing app bundle: $APP" >&2; exit 1; }
[[ -x "$APP/Contents/MacOS/trellis" ]] || { echo "build_dmg: missing executable inside $APP" >&2; exit 1; }

INFO="$APP/Contents/Info.plist"
VERSION="${2:-$(plutil -extract CFBundleShortVersionString raw "$INFO")}"
BUILD="${3:-$(plutil -extract CFBundleVersion raw "$INFO")}"
python3 "$HERE/audit_macho.py" --otool otool "$APP"

mkdir -p "$OUT_DIR"
DMG_NAME="Trellis-Desktop-v${VERSION}-b${BUILD}-arm64.dmg"
DMG_PATH="$OUT_DIR/$DMG_NAME"
SHA_PATH="${DMG_PATH}.sha256"

STAGE="$(mktemp -d "${TMPDIR:-/tmp}/trellis-blood-dmg.XXXXXX")"
trap 'rm -rf "$STAGE"' EXIT

/usr/bin/ditto "$APP" "$STAGE/Trellis Desktop.app"
ln -s /Applications "$STAGE/Applications"

codesign --force --deep --sign "$SIGN_IDENTITY" "$STAGE/Trellis Desktop.app"
codesign --verify --deep --strict "$STAGE/Trellis Desktop.app"

rm -f "$DMG_PATH" "$SHA_PATH"
hdiutil create -volname "Trellis Desktop ${VERSION}" -srcfolder "$STAGE" -ov -format UDZO "$DMG_PATH" >/dev/null
if [[ "$SIGN_IDENTITY" != "-" ]]; then
  codesign --force --sign "$SIGN_IDENTITY" "$DMG_PATH"
fi

(cd "$OUT_DIR" && shasum -a 256 "$DMG_NAME" > "${DMG_NAME}.sha256")
echo "build_dmg: created $DMG_PATH"
cat "$SHA_PATH"
