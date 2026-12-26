#!/bin/bash
# Same signed-off Pi release as Rune. No Node installation or global Pi config.
set -euo pipefail
version=1.8.0
sha=d5e34f47eea56ec0aad6ef1a3bebb7256dc33392cae5b642f51a35a8443604c4
cache=${1:?cache directory}
res=${2:?staged Resources directory}
mkdir -p "$cache"
archive="$cache/pi-$version-darwin-arm64.tar.gz"
if [[ ! -f "$archive" ]]; then
    tmp=$(mktemp "$cache/download.XXXXXXXX")
    curl -fsSL --retry 3 --max-time 180 -o "$tmp" \
        "https://github.com/earendil-works/pi/releases/download/v$version/pi-darwin-arm64.tar.gz"
    echo "$sha  $tmp" | shasum -a 256 -c -
    mv "$tmp" "$archive"
fi
echo "$sha  $archive" | shasum -a 256 -c -
tar -xzf "$archive" -C "$res" pi/pi pi/package.json pi/photon_rs_bg.wasm pi/native
[[ $("$res/pi/pi" --version) == "$version" ]]
/usr/bin/install -m 644 "$(dirname "$0")/trellis-tools.mjs" "$res/pi/trellis-tools.mjs"
