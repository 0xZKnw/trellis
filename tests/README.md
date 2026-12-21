# Tests and workflow checks

Run `scripts/check-e2e.sh --regression-only` for the regression suite.
Use `cargo test --locked --manifest-path tests/rust/Cargo.toml --test regression`
to run just the Rust regressions. They require a Unix host with Clang, zsh,
Git, and the project's Python environment for the tools under test.
`MLXL3_TEST_PYTHON` selects the interpreter; the default is `.venv/bin/python`
when available, then `python3`.
The launcher also runs pytest if this checkout contains additional `test_*.py`
or `*_test.py` modules under `tests/`. In that case it runs both suites
concurrently. `MLXL3_PYTEST_JOBS=0` runs them serially with one Rust test thread.
`--pytest-only` remains an alias for `--regression-only`. Set
`MLXL3_TEST_MLX_ENGINE` to an MLX engine to include the two metallib checks.
The launcher detects Torch and Transformers in the selected interpreter.
For direct Cargo runs, use `--features torch` or `--features transformers`
(includes Torch) to enable those tests, and `--features metallib` for
the metallib checks with `MLXL3_TEST_MLX_ENGINE` set.
The launcher enables `--features ling` when `models/source/Ling-3.0-tiny-HF`
exists. The test reads its `config.json` with the installed `mlx_lm` parser.

- `rust/`: CPU tests for QMM, bridge protocols, Desktop packaging, release announcements, shaders, inventories, memory guards, Flash profiles, converter expectations, physical checkers with simulated responses, and the research journal. The test binary runs disposable Rust fixtures and checks the production tools' results.
- `fixtures/archived_flash_drafts.py`: historical pytest input for the archived Flash supervisors. `scripts/check-python-tools.sh` restores the expected path in their disposable checkout. Current Flash tests run under `flash::drafts::`.
- `*-check.swift`: Desktop and interface checks; `fake-*-engine.py` supplies simulated engines for some workflows.
- `physical_*.py`: harnesses for explicit checks on compatible hardware and models; their presence does not mean they run by default.
- `*.rs`: targeted native contracts and proofs.
- [fixtures/](fixtures/README.md): preserved test corpora and data.

Commands used in practice are in [check.yml](../.github/workflows/check.yml), [rust.yml](../.github/workflows/rust.yml), and [scripts/check-e2e.sh](../scripts/check-e2e.sh). The full E2E suite also runs Desktop checks; review its dependencies and hardware conditions before running it. Skipped tests remain unexecuted.
