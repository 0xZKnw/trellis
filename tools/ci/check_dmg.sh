#!/bin/bash
# Exercise the installer layout without touching the actual Applications folder.
set -euo pipefail
dist=${1:-desktop/dist}
app="$dist/Trellis Desktop.app"
info="$app/Contents/Info.plist"
version=$(plutil -extract CFBundleShortVersionString raw "$info")
build=$(plutil -extract CFBundleVersion raw "$info")
name="Trellis-Desktop-v$version-b$build-arm64.dmg"
if [[ -n ${TRELLIS_UPGRADE_ARCHIVE:-} ]]; then
    name="MLXL3-Desktop-v$version-b$build-Apple-Silicon.dmg"
fi
dmg="$dist/$name"
(cd "$dist" && shasum -a 256 -c "$name.sha256")
hdiutil verify "$dmg"
mount=$(mktemp -d "${TMPDIR:-/tmp}/trellis-dmg-check.XXXXXXXX")
trap 'rmdir "$mount"' EXIT
hdiutil attach -nobrowse -noautoopen -readonly -mountpoint "$mount" "$dmg"
trap 'hdiutil detach "$mount" && rmdir "$mount"' EXIT
[[ $(readlink "$mount/Applications") == /Applications ]]
copy="$mount/Trellis Desktop.app"
codesign --verify --deep --strict "$copy"
[[ $(readlink "$copy/Contents/MacOS/trellis") == MLXL3Studio ]]
for bin in MLXL3Studio trellis-server lfm3_blood; do
    [[ -x "$copy/Contents/MacOS/$bin" ]]
    lipo "$copy/Contents/MacOS/$bin" -verify_arch arm64
    if [[ -z ${TRELLIS_UPGRADE_ARCHIVE:-} || $bin != MLXL3Studio ]]; then
        cmp "$app/Contents/MacOS/$bin" "$copy/Contents/MacOS/$bin"
    fi
done
for file in pi trellis-tools.mjs photon_rs_bg.wasm native/darwin/prebuilds/darwin-arm64/darwin-platform.node; do
    cmp "$app/Contents/Resources/pi/$file" "$copy/Contents/Resources/pi/$file"
done
if [[ -n ${TRELLIS_UPGRADE_ARCHIVE:-} ]]; then
    python3 -B desktop/packaging/desktop_upgrade.py verify "$TRELLIS_UPGRADE_ARCHIVE" "$app" "$copy"
    if [[ ${TRELLIS_TEST_LEGACY_RUNTIME:-0} == 1 ]]; then
        # Same two probes as the 3.0.9 updater. Use a disposable profile.
        (
            sandbox=$(mktemp -d)
            trap 'rm -rf "$sandbox"' EXIT
            export HOME="$sandbox"
            runtime="$copy/Contents/Resources/runtime/mlxl3"
            "$runtime" list --json > "$HOME/list.json"
            "$runtime" runtime-info > "$HOME/info.json"
            python3 -c 'import json,sys; assert json.load(open(sys.argv[1]))["version"] == "3.0.6"' "$HOME/info.json"
        )
    fi
else
    cmp "$info" "$copy/Contents/Info.plist"
    python3 -B desktop/packaging/audit_macho.py --otool otool "$copy"
fi
echo "Verified $name"
