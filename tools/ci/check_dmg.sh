#!/bin/bash
# Exercise the installer layout without touching the actual Applications folder.
set -euo pipefail
app="desktop/dist/Trellis Blood.app"
info="$app/Contents/Info.plist"
version=$(plutil -extract CFBundleShortVersionString raw "$info")
build=$(plutil -extract CFBundleVersion raw "$info")
name="Trellis-Blood-v$version-b$build-Apple-Silicon.dmg"
dmg="desktop/dist/$name"
(cd desktop/dist && shasum -a 256 -c "$name.sha256")
hdiutil verify "$dmg"
mount=$(mktemp -d "${TMPDIR:-/tmp}/trellis-dmg-check.XXXXXXXX")
trap 'rmdir "$mount"' EXIT
hdiutil attach -nobrowse -readonly -mountpoint "$mount" "$dmg"
trap 'hdiutil detach "$mount" && rmdir "$mount"' EXIT
[[ $(readlink "$mount/Applications") == /Applications ]]
copy="$mount/Trellis Blood.app"
codesign --verify --deep --strict "$copy"
cmp "$info" "$copy/Contents/Info.plist"
for bin in trellis trellis-server lfm3_blood; do
    [[ -x "$copy/Contents/MacOS/$bin" ]]
    cmp "$app/Contents/MacOS/$bin" "$copy/Contents/MacOS/$bin"
done
python3 -B desktop/packaging/audit_macho.py --otool otool "$copy"
echo "Verified $name"
