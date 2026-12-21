#!/bin/zsh
set -euo pipefail
cd "${0:A:h:h}"
# Usage: check-e2e.sh [--regression-only | check-desktop.sh arguments]
#   --regression-only  Rust and any additional pytest modules, without Desktop.
#   --pytest-only      legacy alias, includes all migrated tests.
# Other arguments go to check-desktop.sh (--preferences-only, --skip-preferences).
regression_only=0
if [[ "${1:-}" == --regression-only || "${1:-}" == --pytest-only ]]; then
    if (( $# != 1 )); then
        print -u2 "Usage: $0 [--regression-only | --preferences-only | --skip-preferences]"
        exit 2
    fi
    regression_only=1
    shift
fi

python_bin="${MLXL3_TEST_PYTHON:-}"
if [[ -z "${python_bin}" ]]; then
    if [[ -x .venv/bin/python ]]; then
        python_bin="$PWD/.venv/bin/python"
    else
        python_bin="$(command -v python3)"
    fi
fi
export PYTHONPATH="$PWD/src${PYTHONPATH:+:$PYTHONPATH}"
"${python_bin}" -c 'from pathlib import Path; import mlxl3_quantizer; assert Path(mlxl3_quantizer.__file__).resolve().is_relative_to((Path.cwd() / "src").resolve()), "Tests resolved a different checkout"'
"${python_bin}" -m compileall -q src
python_bin="$(command -v "$python_bin")"
export MLXL3_TEST_PYTHON="${python_bin:a}"
cargo_bin="$(command -v cargo || print -r -- "$HOME/.cargo/bin/cargo")"
rust_args=(test --locked --manifest-path tests/rust/Cargo.toml --test regression)
# Keep optional groups independent: an MLX binary says nothing about Torch.
optional="$("${python_bin}" -c '
from importlib.util import find_spec
if find_spec("torch") is not None:
    print("transformers" if find_spec("transformers") is not None else "torch")
')"
if [[ -n "$optional" ]]; then
    rust_args+=(--features "$optional")
fi
if [[ -n "${MLXL3_TEST_MLX_ENGINE:-}" ]]; then
    rust_args+=(--features metallib)
fi
if [[ -d models/source/Ling-3.0-tiny-HF ]]; then
    rust_args+=(--features ling)
fi
# The tracked regressions now live in Cargo. Still run any additional Python
# tests in this checkout, and propagate collection errors (including exit 5).
py_modules=(tests/**/(test_*.py|*_test.py)(N))
pytest_args=(-q)
if (( ${#py_modules} )) && "${python_bin}" -c 'import xdist' 2>/dev/null; then
    # Long subprocess tests cluster by file. Refill each worker one test at
    # a time so the next free worker can take the next case.
    pytest_args+=(-n "${MLXL3_PYTEST_JOBS:-auto}" --maxschedchunk=1)
fi
if [[ "${MLXL3_PYTEST_JOBS:-auto}" == 0 ]]; then
    RUST_TEST_THREADS=1 "${cargo_bin}" "${rust_args[@]}"
    if (( ${#py_modules} )); then
        "${python_bin}" -m pytest "${pytest_args[@]}"
    fi
elif (( ! ${#py_modules} )); then
    "${cargo_bin}" "${rust_args[@]}"
else
    # Both suites spend much of their time waiting on disposable processes.
    # Always join the Rust suite, even when pytest fails during collection.
    rust_log="$(mktemp "${TMPDIR:-/tmp}/mlxl3-regression.XXXXXXXX")"
    trap 'rm -f -- "$rust_log"' EXIT
    "${cargo_bin}" "${rust_args[@]}" >"$rust_log" 2>&1 &
    rust_pid=$!
    py_status=0
    rust_status=0
    "${python_bin}" -m pytest "${pytest_args[@]}" || py_status=$?
    wait "$rust_pid" || rust_status=$?
    cat "$rust_log"
    rm -f -- "$rust_log"
    trap - EXIT
    if (( rust_status != 0 )); then
        exit "$rust_status"
    fi
    if (( py_status != 0 )); then
        exit "$py_status"
    fi
fi
if [[ -n "${MLXL3_FLASH_ENGINE:-}" && -n "${MLXL3_FLASH_MODEL:-}" ]]; then
    # One physical engine at a time, after the CPU tests have joined.
    "${cargo_bin}" "${rust_args[@]}" -- --exact --ignored --nocapture \
        flash::request::physical_budget | awk '{ print } /^test result: ok\. 1 passed; 0 failed;/ { ok=1 } END { exit !ok }'
fi
if (( regression_only )); then
    print "MLXL3 regression suites passed"
    exit 0
fi
scripts/check-desktop.sh "$@"
print "MLXL3 full E2E suite passed"
