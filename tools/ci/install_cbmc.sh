#!/bin/bash
# Read public Homebrew bottles into a disposable directory. No Homebrew updates.
set -euo pipefail
: "${RUNNER_TEMP:?}" "${GITHUB_ENV:?}"
[[ $(uname -sm) == 'Darwin arm64' ]]
root=$(mktemp -d "$RUNNER_TEMP/trellis-cbmc.XXXXXXXX")
get_bottle() {
    local name="$1" digest="$2" token
    mkdir "$root/$name"
    token=$(curl --retry 3 --max-time 30 -fsSL \
        "https://ghcr.io/token?service=ghcr.io&scope=repository:homebrew/core/$name:pull" |
        python3 -c 'import json, sys; print(json.load(sys.stdin)["token"])')
    curl --retry 3 --max-time 120 -fsSL -o "$root/$name.tgz" -H "Authorization: Bearer $token" \
        "https://ghcr.io/v2/homebrew/core/$name/blobs/sha256:$digest"
    echo "$digest  $root/$name.tgz" | shasum -a 256 -c -
    tar -xzf "$root/$name.tgz" --strip-components=2 -C "$root/$name"
}
get_bottle cbmc 20d38a72fe8c736391948ce7e49ce404482785583df044fced51ff9dab67c2b5
get_bottle minisat 51d6da8d2981eb278732b5a8659d525d2f3442c77698f68596bdfbbd35dfa026
cat > "$root/prove" <<'SH'
#!/bin/sh
root=$(dirname "$0")
export DYLD_LIBRARY_PATH="$root/minisat/lib"
exec "$root/cbmc/bin/cbmc" "$@"
SH
chmod +x "$root/prove"
"$root/prove" --version | grep -F '6.11.0'
echo "CBMC=$root/prove" >> "$GITHUB_ENV"
