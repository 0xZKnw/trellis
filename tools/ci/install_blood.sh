#!/bin/bash
# Keep the compiler and its store outside the checkout and the user's toolchains.
set -euo pipefail
: "${RUNNER_TEMP:?}" "${GITHUB_ENV:?}" "${GITHUB_PATH:?}"
[[ $(uname -sm) == 'Darwin arm64' ]]
version=$(python3 -B -c 'from tools.build.build_lfm3 import BLOOD_VERSION; print(BLOOD_VERSION)')
[[ "$version" == 0.0.24 ]]
for project in desktop server; do
    grep -Fq "toolchain: \"$version\"" "$project/workspace.blood"
done

dest=$(mktemp -d "$RUNNER_TEMP/blood.XXXXXXXX")
archive="blood-$version-macos-arm64.tar.gz"
digest=092cfc0b1a1b47b59e237d0ccf419a0c39ccc57e2f88b348fea947490574fac7
curl -fsSL --retry 3 --max-time 120 -o "$dest/$archive" \
    "https://github.com/anomalyco/blood/releases/download/v$version/$archive"
echo "$digest  $dest/$archive" | shasum -a 256 -c -
tar -xzf "$dest/$archive" -C "$dest"
"$dest/blood" --version | grep -F "blood $version (store vintage #e480e909)"
echo "$dest" >> "$GITHUB_PATH"
echo "BLOOD=$dest/blood" >> "$GITHUB_ENV"
echo "BLOOD_TOOLCHAIN=$version" >> "$GITHUB_ENV"
