#!/bin/bash
# Fetch only the requested, immutable inputs. Never replace an existing checkout.
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
dest="${1:-$root/..}"
mode="${2:-all}"
case "$mode" in all|server|engine|assets) ;; *) echo "usage: $0 [destination] [all|server|engine|assets]" >&2; exit 2 ;; esac
# The desktop resources ship with Trellis. Checking them is entirely offline.
if [[ "$mode" == assets || "$mode" == all ]]; then
  make -C "$root/desktop" check-assets
  if [[ "$mode" == assets ]]; then exit 0; fi
fi
mkdir -p "$dest"
fetch_revision() {
  local name="$1" path="$dest/$2" sha="$3"
  if [[ -e "$path" ]]; then
    [[ "$(git -C "$path" rev-parse HEAD)" == "$sha" ]] && git -C "$path" diff --quiet HEAD -- && return
    echo "$path already exists and differs from $sha. Preserving it." >&2
    exit 1
  fi
  local stage
  stage=$(mktemp -d "$dest/.trellis-stage.XXXXXXXX")
  (
    trap 'rm -rf "$stage"' EXIT
    git init -q "$stage"
    git -C "$stage" remote add origin "https://github.com/0xZKnw/$name.git"
    git -C "$stage" fetch -q --depth=1 origin "$sha"
    git -C "$stage" checkout -q --detach "$sha"
    mv "$stage" "$path"
  )
}
while read -r repo revision; do
  if [[ "$mode" == server && "$repo" != blood-llm-api ]] || [[ "$mode" == engine && "$repo" == blood-llm-api ]]; then continue; fi
  fetch_revision "$repo" "$repo" "$revision"
done < "$root/tools/build/blood-deps.lock"
