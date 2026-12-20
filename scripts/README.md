# Development and delivery scripts

- `build-*.sh` and `packaging/`: build and package Desktop, engine, or quantizer artifacts.
- `rust-tools/`: verify Cargo summaries and run isolated Kani mutations.
- `check-*.sh` and `check_*.py`: targeted checks for Desktop, bridge, model, and native coverage paths.
- `profile_*`, `analyze_*`, `benchmark*`, and `replay_*`: Flash or engine profiling, diagnostics, and measurements.
- `quantization_studio.py`, `calibrate_*`, `capture_*`, `evaluate_*`: quantization conversion (through the engine's `mlxl3-convert`) and qualification.
- `kani_ci.py` and `kani_obligations.json`: CI proof orchestration and inventory.
- `git/agent-attribution.sh`: removes or detects coding-agent attribution in commit messages (used by `.githooks/commit-msg` and the `Commit attribution` workflow); `git/test-agent-attribution.sh` is its self-test.

Check each script's arguments and effects before running it: some build artifacts, download models, or run GPU workloads. Optimization protocols are in the [research journal](../docs/research/README.md).

From the repository root, run the same Rust tools as the builders:

```sh
cargo run --locked --manifest-path scripts/packaging/Cargo.toml -- engine build/rust-runtime dist
cargo run --locked --manifest-path scripts/packaging/Cargo.toml -- desktop "$resources/build-info.json"
cargo run --locked --manifest-path scripts/rust-tools/Cargo.toml --bin check-test-counts -- build/ci/mlx-tests.log --suites 2 --min-passed 900
```

`resources` must point to a disposable app's `Contents/Resources` directory
containing `runtime/`. The engine command writes `engine.json` into its input
directory and replaces the corresponding archive in `dist`. The Python
packaging implementations remain as reference oracles for the tests.
