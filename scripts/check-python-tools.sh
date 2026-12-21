#!/usr/bin/env bash
# CPU-only lint and self-checks of the Python tooling that the regression suite
# (scripts/check-e2e.sh) does not cover: Ruff over the reviewed tool list,
# archived measurement scripts (stored as .py or .txt) and their self-checks,
# supervisor guards and the bundled
# Image21 worker copy. Every test under tests/ already runs in check-e2e.sh.
set -euo pipefail
cd "$(dirname "$0")/.."
python="${MLXL3_TEST_PYTHON:-python3}"
ruff=("$python" -m ruff)

# Files formatted and linted with the repository Ruff settings.
formatted=(
    scripts/copy-test-runtime.py
    scripts/nemo_mtp.py
    apps/MLXL3Studio/Resources/Image21/edit_vision.py
    apps/MLXL3Studio/Resources/Image21/render.py
    benchmarks/analyze_smallm_profile.py
    benchmarks/benchmark_decode_tiles.py
    benchmarks/benchmark_flash_memory.py
    benchmarks/benchmark_gdn_norm_gate.py
    benchmarks/benchmark_idle_memory.py
    benchmarks/benchmark_smallm.py
    benchmarks/benchmark_smallm_bridge.py
    benchmarks/benchmark_smallm_gdn.py
    benchmarks/benchmark_smallm_inventory.py
    benchmarks/benchmark_smallm_reuse.py
    benchmarks/benchmark_smallm_tensor.py
    benchmarks/compare_native.py
    benchmarks/eval_lfm25_quality.py
    benchmarks/qwen4_mtp_compare.py
    benchmarks/v2_snapshot.py
    docs/measurements/adaptive-memory-20261009/bridge-boundaries-capture.py
    docs/measurements/decode-profile-20261031/capture.py
    docs/measurements/decode-profile-20261031/natural-r2/attribution-partial/analyze-partial.py
    docs/measurements/decode-profile-20261031/natural-r2/attribution-partial/async-analysis.py
    docs/measurements/decode-profile-20261031/natural-r2/attribution-partial/test_analysis_contracts.py
    docs/measurements/decode-profile-20261031/natural-r3/attribution-partial/analyze-partial.py
    docs/measurements/decode-profile-20261031/natural-r3/attribution-partial/async-analysis.py
    docs/measurements/decode-profile-20261031/natural-r3/attribution-partial/test_analysis_contracts.py
    docs/measurements/flash-next-ssd-impl/opt-54-qmv/qualify-micro.py
    docs/measurements/flash-next-ssd-impl/opt-56-hybrid-hot/bench.py
    docs/measurements/flash-next-ssd-impl/opt-60-splash-dflash/qualify.py
    docs/measurements/flash-next-ssd-impl/opt-65-grouped-exl3/qualify.py
    docs/measurements/issue58-20261029/pool-speed-driver.py
    docs/measurements/memory-saver/check-transitions.py
    docs/measurements/post-p08-cold-ready-20261101/analyze-diagnostic.py
    docs/measurements/post-p08-cold-ready-20261101/benchmark-inspection.py
    docs/measurements/post-p08-cold-ready-20261101/gpu-diagnostic-runner.py
    docs/measurements/post-p08-cold-ready-20261101/gpu-runner.py
    docs/measurements/post-p08-cold-ready-20261101/gpu_runner_selftest.py
    docs/measurements/post-p08-cold-ready-20261101/inspection_selftest.py
    docs/measurements/post-p08-cold-ready-20261101/p2/ablation/compose-inspection.py
    docs/measurements/post-p08-cold-ready-20261101/p2/ablation/gpu-runner.py
    docs/measurements/post-p08-cold-ready-20261101/p2/ablation/inspection.py
    docs/measurements/post-p08-cold-ready-20261101/p2/ablation/inspection_selftest.py
    docs/measurements/post-p08-cold-ready-20261101/p2/finalist/inspection.py
    docs/measurements/post-p08-cold-ready-20261101/p2/finalist/inspection_selftest.py
    docs/measurements/post-p08-cold-ready-20261101/p2/inspection.py
    docs/measurements/post-p08-cold-ready-20261101/p2/inspection_selftest.py
    docs/measurements/post-p08-cold-ready-20261101/p2/integration/inspection.py
    docs/measurements/post-p08-cold-ready-20261101/p2/integration/inspection_selftest.py
    docs/measurements/post-p08-cold-ready-20261101/readiness.py
    docs/measurements/post-p08-compose-20261101/benchmark-inspection.py
    docs/measurements/post-p08-compose-20261101/inspection_selftest.py
    docs/measurements/post-p08-dense-epilogue-20261031/benchmark-inspection.py
    docs/measurements/post-p08-dense-epilogue-20261031/bounded-gpu-runner.py
    docs/measurements/post-p08-dense-epilogue-20261031/bounded_guard_selftest.py
    docs/measurements/post-p08-dense-epilogue-20261031/inspection_selftest.py
    docs/measurements/post-sushi-20261028/gpu-runner.py
    docs/measurements/slotstream-20261026/supervisor.py
    docs/measurements/tune-feedback-20261010/diagnose-tune.py
    docs/measurements/ultra-profile-20261027/attribution/analyze.py
    native/check_qmm_tiles.py
    scripts/analyze_flash_cache_width.py
    scripts/analyze_flash_cycle_cache.py
    scripts/analyze_flash_process_memory.py
    scripts/analyze_native_ar_profile.py
    scripts/analyze_native_metal_trace.py
    scripts/benchmark-flash-bridge.py
    scripts/benchmark_flash_modes.py
    scripts/build_manifest.py
    scripts/calibrate_flash_draft.py
    scripts/check-mtp-model-switch.py
    scripts/check-mtp-reference.py
    scripts/check_dflash2.py
    scripts/check_flash_drafts.py
    scripts/check_flash_fixed_width.py
    scripts/copy-test-runtime.py
    scripts/discord_release.py
    scripts/experimental-draft-head.py
    scripts/kani_ci.py
    scripts/mlxl3_publish.py
    scripts/native_json_process.py
    scripts/package_engine.py
    scripts/profile_flash.py
    scripts/profile_native_ar.py
    scripts/replay_flash_cache53.py
    scripts/summarize_flash_profile.py
    scripts/telegram_release.py
    src/mlxl3_quantizer/capture.py
    src/mlxl3_quantizer/transforms.py
    tests/cold_legacy_contracts.py
    tests/fixtures/q4_wire.py
    tests/image21-metal.py
    tests/physical_flash_ar_bridge.py
    tests/physical_flash_nt2.py
    tests/physical_model_ops.py
    tests/physical_qwen_bridge.py
    tests/physical_qwen35_quality.py
    tests/fixtures/archived_flash_drafts.py
    tests/fixtures/image_worker.py
    tests/fixtures/studio_inputs.py
    tests/native_trace_contracts.py
)
# Linted only (kept unformatted on purpose).
lint_only=(
    docs/measurements/decode-profile-p09-20261101/analyze.py
    docs/measurements/decode-profile-p09-20261101/run-mtp-head.py
    docs/measurements/decode-profile-p09-20261101/run.py
)
"${ruff[@]}" format --check "${formatted[@]}"
"${ruff[@]}" check "${formatted[@]}" "${lint_only[@]}"
"${ruff[@]}" check --select F,E9 tests/fake-desktop-engine.py

# Archived measurement drivers saved as .txt: format and syntax/undefined names.
lint_stdin() {
    local name=$1 source
    shift
    for source in "$@"; do
        "${ruff[@]}" format --check --stdin-filename "$name" < "$source"
        "${ruff[@]}" check --select F,E9 --stdin-filename "$name" < "$source"
    done
}
measurements=docs/measurements/flash-next-ssd-impl
lint_stdin extract-current.py docs/measurements/issue58-20261029/extract-current.txt
lint_stdin flash-les-verification.py \
    "$measurements"/opt-30-les/*supervisor.txt "$measurements"/opt-32-les-async/*supervisor.txt \
    "$measurements"/opt-33-les-admission/*supervisor.txt "$measurements"/opt-34-les-ready/*supervisor.txt \
    "$measurements"/opt-38-les-gpu/*supervisor.txt "$measurements"/opt-39a-les-lru/*supervisor.txt \
    "$measurements"/opt-41-les-critical-path/*supervisor.txt "$measurements"/opt-41-les-critical-path/*/*supervisor.txt \
    "$measurements"/opt-43-mtp-route-head/*/*supervisor.txt
lint_stdin flash-draft-verification.py \
    "$measurements"/opt-44-draft-scheduler/quality1/*supervisor.txt \
    "$measurements"/opt-44-draft-scheduler/calibration-off/*supervisor.txt \
    "$measurements"/opt-44-draft-scheduler/mutations/*supervisor.txt \
    "$measurements"/opt-44-draft-scheduler/speed-*/*supervisor.txt
lint_stdin flash-audit45.py "$measurements"/opt-45-audit-prerequisites/run-supervisor.txt
lint_stdin flash-slot46.py "$measurements"/opt-46-slot-nt2/speed-final/speed-supervisor.txt
lint_stdin flash-bridge46.py "$measurements"/opt-46-slot-nt2/speed-final/bridge-driver.txt
lint_stdin flash-calibration47.py "$measurements"/opt-47-layer-cache/calibration-bridge.txt
lint_stdin flash-cache47.py "$measurements"/opt-47-layer-cache/runtime/speed-supervisor.txt
lint_stdin flash-pair48.py "$measurements"/opt-48-paired-experts/qualify-micro.txt
lint_stdin flash-gate49.py "$measurements"/opt-49-resident-gates/qualify-micro.txt
lint_stdin flash-variance49.py "$measurements"/opt-49-variance-diagnostic/sample-system.txt
lint_stdin flash-cache50.py "$measurements"/opt-50-larger-cache/bench.txt

# Modules imported by the physical GPU tests (not in the Ruff list).
"$python" -m py_compile tests/physical_flash_projection.py tests/physical_qwen_gdn.py \
    tests/physical_mapped_expert.py tests/physical_projection_group.py tests/physical_flash_nt2.py

# Supervisor guards of the archived Flash campaigns. They write their verdicts
# next to the archived evidence (repository-relative paths), so they run in a
# disposable copy of what they read and never rewrite the committed results.
# They mostly wait on child timeouts, so four run at a time (each bounds its own
# children at 15 s); xargs fails if any guard exits non-zero.
scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
guards=(
    "$measurements"/opt-34-les-ready "$measurements"/opt-38-les-gpu "$measurements"/opt-39a-les-lru
    "$measurements"/opt-41-les-critical-path
    "$measurements"/opt-43-mtp-route-head/{profile,components,gates,speed,speed-mtp,heads,heads-les,speed-heads,drafts4-quality,drafts-speed}
    "$measurements"/opt-44-draft-scheduler/{quality1,calibration-off,speed-off,speed-on}
)
copy_tree=(cp -R)
[[ "$(uname)" == Darwin ]] && copy_tree=(cp -cR) # APFS clones: no data copied
mkdir -p "$scratch/guards/$(dirname "$measurements")" "$scratch/guards/tests"
"${copy_tree[@]}" benchmarks scripts src "$scratch/guards/"
# The archived draft supervisors parse diagnostic_fixture from the old path
# and require at least 24 actual pytest passes. Restore it only in this copy.
"${copy_tree[@]}" tests/*.py tests/fixtures "$scratch/guards/tests/"
cp tests/fixtures/archived_flash_drafts.py "$scratch/guards/tests/test_flash_drafts.py"
"${copy_tree[@]}" "$measurements" "$scratch/guards/$measurements"
(
    cd "$scratch/guards"
    printf '%s\0' "${guards[@]}" |
        xargs -0 -n 1 -P "${MLXL3_GUARD_JOBS:-4}" sh -c '"$0" < "$1/guards-supervisor.txt"' "$python"
)

# Self-checks of archived analysis and runner scripts.
cold=docs/measurements/post-p08-cold-ready-20261101
"$python" docs/measurements/decode-profile-p09-20261101/analyze.py --self-check
"$python" docs/measurements/post-p08-dense-epilogue-20261031/inspection_selftest.py
"$python" docs/measurements/post-p08-compose-20261101/inspection_selftest.py
"$python" "$cold"/readiness.py --self-check
"$python" "$cold"/gpu-diagnostic-runner.py --self-check
"$python" "$cold"/analyze-diagnostic.py --self-check
"$python" "$cold"/inspection_selftest.py
"$python" "$cold"/p2/inspection_selftest.py
"$python" "$cold"/p2/ablation/inspection_selftest.py
"$python" "$cold"/p2/ablation/gpu-runner.py --self-check
"$python" "$cold"/p2/finalist/inspection_selftest.py
"$python" "$cold"/p2/integration/inspection_selftest.py
"$python" docs/measurements/ultra-profile-20261027/attribution/analyze.py --self-check
for phase in natural-r2 natural-r3; do
    "$python" "docs/measurements/decode-profile-20261031/$phase/attribution-partial/analyze-partial.py" --self-check
done
"$python" docs/measurements/tune-feedback-20261010/diagnose-tune.py --self-test
"$python" -B docs/measurements/flashnext-agent-cache-2026-11-26/test_flash_agent_trial.py
"$python" -B -m unittest discover -s docs/measurements/flashnext-dflash2-agent-cache-2026-11-27 -p 'test_*.py'
"$python" -m pytest -q -p no:cacheprovider --import-mode=importlib \
    docs/measurements/post-p08-dense-epilogue-20261031/bounded_guard_selftest.py \
    "$cold"/gpu_runner_selftest.py \
    docs/measurements/decode-profile-20261031/natural-r2/attribution-partial/test_analysis_contracts.py \
    docs/measurements/decode-profile-20261031/natural-r3/attribution-partial/test_analysis_contracts.py

# Reviewed MLX dependency inventory and the Image21 worker bundled into the app.
"$python" scripts/check_native_coverage.py
bundle="$scratch/Studio Resources/Image21"
sh scripts/copy-image21-resources.sh "$bundle"
for name in image-models.json render.py edit_vision.py; do
    cmp "apps/MLXL3Studio/Resources/Image21/$name" "$bundle/$name"
done
cmp docs/images/studio-image21-m5.png "$bundle/studio-image21-m5.png"
for shader in _qmm_tensor_kernel.metal _qmm_tensor_window_kernel.metal; do
    cmp "native/shaders/$shader" "$bundle/$shader"
done
echo "Python tool checks passed"
