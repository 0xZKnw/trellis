#!/usr/bin/env bash
# Builds the LFM3 Blood sidecar from an isolated copy of native/blood/ with the
# pinned Blood 0.0.19 toolchain. Only the source files listed in SHA256SUMS are
# copied (no .blood store, caches or other checkout files), and the build store
# lives inside that temporary copy. No model weights, network or GPU are used.
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
repo_dir="$(cd -- "${script_dir}/.." && pwd -P)"
source_dir="${repo_dir}/native/blood"
manifest="${source_dir}/SHA256SUMS"
dest_dir="${repo_dir}/build/blood"
dest="${dest_dir}/lfm3_blood"

fail() {
    printf '%s\n' "$1" >&2
    exit "${2:-1}"
}

if [[ "$(uname -s)" != "Darwin" || "$(uname -m)" != "arm64" ]]; then
    fail "Blood sidecar requires a macOS arm64 (Apple Silicon) host."
fi

# Preserve a compatible system linker. Older Command Line Tools lack
# MTLGPUFamilyApple11, so try the Desktop Xcode when no override was given.
has_metal_sdk() {
    local sdk
    sdk="$(xcrun --sdk macosx --show-sdk-version 2>/dev/null)" || return 1
    [[ "${sdk}" =~ ^[0-9]+\. ]] && (( ${sdk%%.*} >= 27 ))
}
if ! has_metal_sdk; then
    if [[ -z "${DEVELOPER_DIR:-}" ]]; then
        export DEVELOPER_DIR="${MLXL3_XCODE_DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
    fi
    has_metal_sdk || fail "Blood requires macOS SDK 27 or later. Set DEVELOPER_DIR to Xcode 27's Contents/Developer."
fi

blood_bin="${BLOOD_BIN:-}"
if [[ -z "${blood_bin}" ]]; then
    for candidate in \
        "${HOME}/.blood/toolchains/v0.0.19/blood" \
        "${HOME}/.blood/bin/blood"; do
        if [[ -x "${candidate}" ]]; then
            blood_bin="${candidate}"
            break
        fi
    done
fi
if [[ -z "${blood_bin}" ]]; then
    blood_bin="$(command -v blood 2>/dev/null || true)"
fi
if [[ -z "${blood_bin}" || ! -x "${blood_bin}" ]]; then
    fail "Blood 0.0.19 is required to build ${dest}. Install it (see native/README.md#building-the-blood-sidecar) or set MLXL3_LFM3_BLOOD to an existing lfm3_blood binary."
fi
version="$("${blood_bin}" --version 2>&1 || true)"
case "${version}" in
    "blood 0.0.19 "*) ;;
    *)
        fail "Blood 0.0.19 is required, got: ${version:-unknown} (${blood_bin})"
        ;;
esac

if [[ ! -f "${manifest}" || -L "${manifest}" || -L "${source_dir}" ]]; then
    fail "Missing Blood source manifest: ${manifest}"
fi
if [[ -n "$(find "${source_dir}" -name .blood -prune -o -type l -print -quit)" ]]; then
    fail "Blood source directories and files must not be symlinks."
fi

work="$(mktemp -d "${TMPDIR:-/tmp}/mlxl3-blood.XXXXXX")"
staging=""
cleanup() {
    rm -rf "${work}"
    if [[ -n "${staging}" ]]; then
        rm -f "${staging}"
    fi
}
trap cleanup EXIT

src_copy="${work}/src"
mkdir -p "${src_copy}"

# Copy only the manifest-listed source snapshot. Paths are validated so the
# isolated tree cannot pull in a cache, a symlink target or an external file.
while IFS= read -r line || [[ -n "${line}" ]]; do
    [[ "${line}" =~ ^[0-9a-f]{64}\ \ [a-z0-9_/]+\.(blood|h|m)$ ]] || fail "Malformed SHA256SUMS entry: ${line}"
    rel="${line#*  }"
    [[ "/${rel}" != *//* ]] || fail "Unsafe SHA256SUMS path: ${rel}"
    [[ ! -e "${src_copy}/${rel}" ]] || fail "Duplicate Blood source: ${rel}"
    [[ -f "${source_dir}/${rel}" ]] || fail "Missing Blood source file: ${rel}"
    mkdir -p "${src_copy}/$(dirname -- "${rel}")"
    cp "${source_dir}/${rel}" "${src_copy}/${rel}"
done < "${manifest}"
cp "${manifest}" "${src_copy}/SHA256SUMS"

if ! (cd "${src_copy}" && shasum -a 256 -c SHA256SUMS > "${work}/checksums.log" 2>&1); then
    cat "${work}/checksums.log" >&2
    fail "Blood source checksums do not match SHA256SUMS."
fi

mkdir -p "${work}/home" "${work}/tmp" "${work}/db"
# The linker uses the output basename for the Mach-O identifier and UUID.
# Keep the original Desktop 3.0.9 link name, then install as lfm3_blood.
output="${work}/lfm3_release"
if ! (
    cd "${src_copy}" &&
    HOME="${work}/home" TMPDIR="${work}/tmp" \
        "${blood_bin}" --db "${work}/db" build lfm3.main --release -o "${output}"
); then
    fail "Blood build failed for lfm3.main."
fi

[[ -x "${output}" ]] || fail "Blood build did not produce an executable."
lipo "${output}" -verify_arch arm64 >/dev/null
info="$("${output}" runtime-info)"
case "${info}" in
    *'"runtime_version":"lfm3-blood"'* ) ;;
    *) fail "Built lfm3_blood returned unexpected runtime-info: ${info}" ;;
esac

mkdir -p "${dest_dir}"
staging="$(mktemp "${dest_dir}/.lfm3_blood.XXXXXX")"
cp "${output}" "${staging}"
chmod 755 "${staging}"
mv -f "${staging}" "${dest}"
staging=""

printf 'Blood LFM3 sidecar built: %s\n' "${dest}"
