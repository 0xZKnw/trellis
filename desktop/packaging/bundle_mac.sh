#!/bin/bash
# Assemble, sign (ad hoc), audit and atomically publish Trellis Blood.app.
#
# Usage:
#   packaging/bundle_mac.sh <trellis-binary> <lfm3_blood-binary> \
#       <trellis-server-binary> <Trellis-resources-dir> [output.app]
#
# The Trellis resources are read-only local sources:
#   .../mix-stq1_0/apps/MLXL3Studio/Resources
# The bundle is built in a hidden sibling of the destination, then published
# with rename(2)/renamex_np(RENAME_SWAP) so a failure leaves any previous app
# untouched and no partial bundle is ever visible at the output path.
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/.." && pwd)"

if (( $# < 4 || $# > 5 )); then
  echo "usage: $0 <trellis-binary> <lfm3_blood-binary> <trellis-server-binary> <Trellis-resources-dir> [output.app]" >&2
  exit 2
fi

APP_BIN="$1"
ENGINE_BIN="$2"
SERVER_BIN="$3"
RES="$4"
OUT="${5:-$ROOT/dist/Trellis Blood.app}"
PYTHON="${PYTHON:-python3}"
OTOOL="${OTOOL:-otool}"
CODESIGN="${CODESIGN:-/usr/bin/codesign}"
SIPS="${SIPS:-/usr/bin/sips}"
ICONUTIL="${ICONUTIL:-/usr/bin/iconutil}"
PLISTBUDDY="${PLISTBUDDY:-/usr/libexec/PlistBuddy}"

die() {
  echo "bundle_mac: $*" >&2
  exit 1
}

[[ -f "$APP_BIN" && -x "$APP_BIN" ]] || die "missing executable app binary: $APP_BIN (run 'make build')"
[[ -f "$ENGINE_BIN" && -x "$ENGINE_BIN" ]] || die "missing executable engine binary: $ENGINE_BIN (run 'make engine')"
[[ -f "$SERVER_BIN" && -x "$SERVER_BIN" ]] || die "missing executable server binary: $SERVER_BIN (run 'make server')"
[[ -d "$RES" ]] || die "missing local Trellis resources: $RES"
RES="$(cd "$RES" && pwd)"
[[ -f "$HERE/Info.plist" ]] || die "missing $HERE/Info.plist"
[[ -f "$HERE/audit_macho.py" ]] || die "missing $HERE/audit_macho.py"
[[ -f "$HERE/atomic_swap.py" ]] || die "missing $HERE/atomic_swap.py"

DOCK_ICON="$RES/AppDockIcon.png"
APP_ICON="$RES/AppIcon.png"
FONT_SRC="$RES/Fonts"
[[ -f "$DOCK_ICON" ]] || die "missing Trellis icon source: $DOCK_ICON"
[[ -f "$APP_ICON" ]] || die "missing Trellis icon resource: $APP_ICON"
[[ -d "$FONT_SRC" ]] || die "missing Trellis fonts: $FONT_SRC"

# The nine faces embedded by Trellis Desktop (apps/MLXL3Rune/src/main.rs).
FONTS=(
  SchibstedGrotesk.ttf
  SchibstedGrotesk-Italic.ttf
  OpenMono-Regular.ttf
  OpenMono-Medium.ttf
  OpenMono-SemiBold.ttf
  OpenMono-Bold.ttf
  OpenMono-MediumItalic.ttf
  OpenMono-BoldItalic.ttf
  OpenMonoNerd-Regular.ttf
)
for font in "${FONTS[@]}"; do
  [[ -f "$FONT_SRC/$font" ]] || die "missing Trellis font: $FONT_SRC/$font"
done

OUT_PARENT="$(dirname "$OUT")"
mkdir -p "$OUT_PARENT"
OUT_PARENT="$(cd "$OUT_PARENT" && pwd)"
OUT="$OUT_PARENT/$(basename "$OUT")"
[[ "$(basename "$OUT")" == *.app ]] || die "output must end in .app: $OUT"

STAGE="$(mktemp -d "$OUT_PARENT/.trellis-blood-stage.XXXXXX")"
trap 'rm -rf "$STAGE"' EXIT
STAGE_APP="$STAGE/$(basename "$OUT")"
mkdir -p "$STAGE_APP/Contents/MacOS" "$STAGE_APP/Contents/Resources/Fonts"

# 1. Binaries and metadata.
/usr/bin/install -m 755 "$APP_BIN" "$STAGE_APP/Contents/MacOS/trellis"
/usr/bin/install -m 755 "$ENGINE_BIN" "$STAGE_APP/Contents/MacOS/lfm3_blood"
/usr/bin/install -m 755 "$SERVER_BIN" "$STAGE_APP/Contents/MacOS/trellis-server"
/usr/bin/install -m 644 "$HERE/Info.plist" "$STAGE_APP/Contents/Info.plist"
printf 'APPL????' > "$STAGE_APP/Contents/PkgInfo"

# Conversion uses the same licensed, offline WikiText-2 excerpt as Trellis.
CALIBRATION="$RES/../../../native/calibration"
mkdir -p "$STAGE_APP/Contents/Resources/calibration"
for file in NOTICE wikitext2.txt; do
  /usr/bin/install -m 644 "$CALIBRATION/$file" "$STAGE_APP/Contents/Resources/calibration/$file"
done

# 2. Same icon and fonts as Trellis, copied/generated from local sources only.
/usr/bin/install -m 644 "$APP_ICON" "$STAGE_APP/Contents/Resources/AppIcon.png"
cp -R "$FONT_SRC/." "$STAGE_APP/Contents/Resources/Fonts/"
"$PYTHON" -B "$HERE/settings_fonts.py" "$RES" "$STAGE_APP/Contents/Resources/Fonts"
"$PYTHON" -B "$HERE/test_icon_coverage.py" "$STAGE_APP/Contents/Resources/Fonts"
/usr/bin/install -m 644 "$ROOT/../../blood-exl3/exl3/NOTICE.md" "$STAGE_APP/Contents/Resources/EXL3-NOTICE.md"
/usr/bin/install -m 644 "$ROOT/../engine/sampling_metal/LICENSE" "$STAGE_APP/Contents/Resources/Sampling-Metal-LICENSE"
/usr/bin/install -m 644 "$ROOT/../server/vendor/llm_api/LICENSE" "$STAGE_APP/Contents/Resources/LLM-API-LICENSE"

ICON_REF="${TRELLIS_ICNS:-$ROOT/../../mix-stq1_0/dist/rune/Trellis Desktop.app/Contents/Resources/MLXL3DockV2.icns}"
if [[ -f "$ICON_REF" ]]; then
  /usr/bin/install -m 644 "$ICON_REF" "$STAGE_APP/Contents/Resources/MLXL3DockV2.icns"
else
ICON_WORK="$STAGE/icon-work"
ICONSET="$ICON_WORK/AppIcon.iconset"
mkdir -p "$ICONSET"
width="$("$SIPS" -g pixelWidth "$DOCK_ICON" | awk '/pixelWidth/ { print $2 }')"
height="$("$SIPS" -g pixelHeight "$DOCK_ICON" | awk '/pixelHeight/ { print $2 }')"
[[ -n "$width" && "$width" == "$height" && "$width" =~ ^[0-9]+$ && "$width" -ge 32 ]] \
  || die "Trellis icon source must be square and at least 32 pixels"
"$SIPS" -z 1024 1024 "$DOCK_ICON" --out "$ICON_WORK/icon-1024.png" >/dev/null
for size in 16 32 128 256 512; do
  "$SIPS" -z "$size" "$size" "$ICON_WORK/icon-1024.png" \
    --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
  double_size=$((size * 2))
  "$SIPS" -z "$double_size" "$double_size" "$ICON_WORK/icon-1024.png" \
    --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
done
"$ICONUTIL" -c icns "$ICONSET" \
  -o "$STAGE_APP/Contents/Resources/MLXL3DockV2.icns"
fi

# 3. Bundle contract: independent identity and executable name.
PLIST="$STAGE_APP/Contents/Info.plist"
[[ "$("$PLISTBUDDY" -c 'Print :CFBundleExecutable' "$PLIST")" == "trellis" ]] \
  || die "unexpected CFBundleExecutable in $HERE/Info.plist"
[[ "$("$PLISTBUDDY" -c 'Print :CFBundleIdentifier' "$PLIST")" == "com.0xzknw.trellis-blood" ]] \
  || die "unexpected CFBundleIdentifier in $HERE/Info.plist"
[[ "$("$PLISTBUDDY" -c 'Print :CFBundleIconFile' "$PLIST")" == "MLXL3DockV2.icns" ]] \
  || die "unexpected CFBundleIconFile in $HERE/Info.plist"

# 4. Ad-hoc signature: the three executables first, then the enclosing bundle.
"$CODESIGN" --force --sign - "$STAGE_APP/Contents/MacOS/trellis"
"$CODESIGN" --force --sign - "$STAGE_APP/Contents/MacOS/lfm3_blood"
"$CODESIGN" --force --sign - "$STAGE_APP/Contents/MacOS/trellis-server"
"$CODESIGN" --force --sign - "$STAGE_APP"
"$CODESIGN" --verify --deep --strict "$STAGE_APP"

# 5. Refuse MLX, Rune, pi, Python or any other non-system runtime dependency
#    in all three executables.
"$PYTHON" "$HERE/audit_macho.py" --otool "$OTOOL" "$STAGE_APP"

# 6. Publish atomically; a failed build never replaces the previous bundle.
"$PYTHON" "$HERE/atomic_swap.py" "$STAGE_APP" "$OUT"
"$CODESIGN" --verify --deep --strict "$OUT"
echo "bundle_mac: built $OUT"
