#!/bin/bash
# Fetch only the requested, immutable inputs. Never replace an existing checkout.
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
dest="${1:-$root/..}"
mode="${2:-all}"
case "$mode" in all|server|engine|assets) ;; *) echo "usage: $0 [destination] [all|server|engine|assets]" >&2; exit 2 ;; esac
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
    if [[ "$name" == trellis ]]; then
      git -C "$stage" config remote.origin.promisor true
      git -C "$stage" config remote.origin.partialclonefilter blob:none
      git -C "$stage" sparse-checkout set apps/MLXL3Studio/Resources apps/MLXL3Rune native/calibration
      git -C "$stage" fetch -q --depth=1 --filter=blob:none origin "$sha"
    else
      git -C "$stage" fetch -q --depth=1 origin "$sha"
    fi
    git -C "$stage" checkout -q --detach "$sha"
    mv "$stage" "$path"
  )
}
if [[ "$mode" != assets ]]; then
  while read -r repo revision; do
    if [[ "$mode" == server && "$repo" != blood-llm-api ]] || [[ "$mode" == engine && "$repo" == blood-llm-api ]]; then continue; fi
    fetch_revision "$repo" "$repo" "$revision"
  done < "$root/tools/build/blood-deps.lock"
fi
if [[ "$mode" == all || "$mode" == assets ]]; then
  fetch_revision trellis mix-stq1_0 bc0dff5bab2745eb86b1b15cdc264600f15041ba
fi
