#!/bin/zsh
set -euo pipefail

script_dir="${0:A:h}"
repo_dir="${script_dir:h}"
runtime_dist_dir="${repo_dir}/build/rust-runtime"
mlx_root="${MLXL3_MLX_ROOT:-}"
cargo_bin="${MLXL3_CARGO:-${HOME}/.cargo/bin/cargo}"

if [[ -z "${MLXL3_MACOS_SDK:-}" && -d /Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk ]]; then
    export MLXL3_MACOS_SDK=/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk
fi

if [[ "$(uname -m)" != "arm64" ]]; then
    print -u2 "Le moteur doit être construit sur un Mac Apple Silicon."
    exit 2
fi
if [[ ! -x "${cargo_bin}" ]]; then
    cargo_bin="$(command -v cargo || true)"
fi
if [[ ! -x "${cargo_bin}" ]]; then
    print -u2 "Cargo introuvable. Installe Rust avec rustup."
    exit 2
fi

case "${MLXL3_ENGINE_BACKEND:-mlx}" in
    mlx) ;;
    metal|hybrid)
        print -u2 "Les moteurs metal et hybrid sont désactivés. Utilise MLXL3_ENGINE_BACKEND=mlx."
        exit 2
        ;;
    *) print -u2 "MLXL3_ENGINE_BACKEND doit être mlx."; exit 2 ;;
esac

if [[ -z "${mlx_root}" ]]; then
    mlx_candidates=("${repo_dir}"/.venv/lib/python*/site-packages/mlx(N))
    mlx_root="${mlx_candidates[1]:-}"
fi
dylibs=(libmlx.dylib libjaccl.dylib)
for file in "${dylibs[@]}" mlx.metallib; do
    if [[ -z "${mlx_root}" || ! -f "${mlx_root}/lib/${file}" ]]; then
        print -u2 "MLX natif introuvable (${file}). Définis MLXL3_MLX_ROOT vers le paquet MLX 0.32.2."
        exit 2
    fi
done

engine_binary="${CARGO_TARGET_DIR:-${repo_dir}/target}/release/mlxl3-rs"
MLXL3_MLX_ROOT="${mlx_root}" MACOSX_DEPLOYMENT_TARGET=26.2 \
    "${cargo_bin}" build --release --locked --no-default-features --features mlx,chat --bin mlxl3-rs --manifest-path "${repo_dir}/Cargo.toml"
rm -rf "${runtime_dist_dir}"
install -d "${runtime_dist_dir}"
install -m 755 "${engine_binary}" "${runtime_dist_dir}/mlxl3"
for file in "${dylibs[@]}"; do
    install -m 755 "${mlx_root}/lib/${file}" "${runtime_dist_dir}/${file}"
done
install -m 644 "${mlx_root}/lib/mlx.metallib" "${runtime_dist_dir}/mlx.metallib"
for component in mlxl3 "${dylibs[@]}"; do
    codesign --force --sign - "${runtime_dist_dir}/${component}"
    lipo "${runtime_dist_dir}/${component}" -verify_arch arm64
done
identity_args=()
if [[ -n "${MLXL3_ENGINE_RELEASE_TAG:-}" ]]; then
    identity_args+=(--release-tag "${MLXL3_ENGINE_RELEASE_TAG}")
fi
"${cargo_bin}" run --quiet --locked --manifest-path "${script_dir}/packaging/Cargo.toml" -- \
    engine "${runtime_dist_dir}" "${repo_dir}/dist" --backend mlx "${identity_args[@]}"
