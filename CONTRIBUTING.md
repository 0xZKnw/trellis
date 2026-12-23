# Contributing to Trellis

Bug reports, focused fixes, documentation and reproducible measurements are
welcome. Issues and pull requests can be written in **English or French**.
Participation follows our [Code of Conduct](CODE_OF_CONDUCT.md).

## Choose the right place

- [Report a bug](https://github.com/0xZKnw/trellis/issues/new/choose), including
  installation, Desktop, Agent, downloads or engine failures.
- Use the performance form for a speed or memory regression. Include the
  baseline and the workload; an unexplained tokens/s number is hard to compare.
- Describe the problem a feature would solve before proposing an implementation.
  Discuss substantial changes in an issue before starting a large pull request.
- Use [Discord](https://discord.gg/9hU46NVNnY) for usage questions. Report
  vulnerabilities **privately**, following [SECURITY.md](SECURITY.md).

Search existing issues and the [documentation index](docs/README.md) first.
Desktop and engine versions are independent: include both when relevant.

## Set up a development checkout

For macOS development, use Apple Silicon, macOS 26.2 or later, Xcode 27,
Python 3.12 and rustup with the pinned Rune toolchain. The pinned
release environment uses MLX 0.32.2.

```sh
git clone https://github.com/0xZKnw/trellis.git
cd trellis
python3.12 -m venv .venv
.venv/bin/python -m pip install -e '.[dev]' -c packaging/constraints-macos.txt
(cd apps/MLXL3Rune && cargo build --locked --bin mlxl3-rune-prototype)
```

See [Packaging](#packaging) for engine, converter and DMG
packaging. Do not download large checkpoints just to change documentation or
work on a CPU-only component. Use existing local models and small, redistributable
fixtures. Keep credentials, personal conversations and model weights out of commits.

## Packaging

### macOS

From the checkout above, install the bundle dependencies in the same environment.
The default build creates a local disk image without replacing your installed app.
Install Blood 0.0.19 for Apple Silicon to build the [LFM3 executable](native/README.md#building-the-blood-sidecar)
from this checkout. `scripts/build-engine.sh` alone builds the MLX updater
archive, whose file list is fixed by existing Desktop clients.

```sh
.venv/bin/python -m pip install -e '.[dev,bundle]' -c packaging/constraints-macos.txt
export MLXL3_BUILD_PYTHON="$PWD/.venv/bin/python"
export MLXL3_MLX_ROOT="$PWD/.venv/lib/python3.12/site-packages/mlx"
export MLXL3_ENGINE_BACKEND=mlx
scripts/build-rune-dmg.sh         # Trellis Desktop → dist/rune/*.dmg
```

### Windows

Use Bun, Node.js, Rust and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for Windows. The installer bundles pinned, hash-checked `uv` binaries that set up the engine runtime. The [`windows-desktop`](.github/workflows/windows-desktop.yml) workflow is the reference build and shows how they are fetched.

```sh
cd apps/MLXL3Windows
bun install --no-save
bun run build                     # NSIS installer
```

Check the workflow for installer tests and release attachment conditions.

## Run the checks relevant to your change

For quick iterations on the CPU modules listed in `fast-contracts/lib.rs`,
run their tests directly from the production sources, without building the
engine, its dependencies or the MLX bridge:

```sh
cargo test --locked --offline --manifest-path fast-contracts/Cargo.toml
cargo kani --manifest-path fast-contracts/Cargo.toml --lib --harness circular_writes_are
cargo kani --manifest-path fast-contracts/Cargo.toml --lib --harness speculation_plan::proofs
cargo run --locked --manifest-path scripts/rust-tools/Cargo.toml --bin kani-mutations
```

The Kani commands require version 0.68.0. They check the circular KV write
plan for every signed 32-bit start and row count, then check speculative
depth selection and accounting. To run just the memory policy tests, append
`memory_policy::` to the `cargo test` command.
The mutation check verifies four unmodified modules and requires a specific
failed assertion on each faulty copy. It works in temporary directories and
requires `timeout` and Kani on Linux or macOS.

The macOS builders use `scripts/packaging` to create the engine archive and
verify the packaged runtime before writing `build-info.json`. Run its checks
with `cargo test --locked --manifest-path scripts/packaging/Cargo.toml`.

The standalone crate has no engine features. Run the engine checks below
before submitting changes to catch integration and feature-specific issues.

Portable Rust checks do not require an Apple GPU or an MLX installation:

```sh
cargo fmt --check
cargo clippy --locked --all-targets --no-default-features --features chat -- -D warnings
cargo test --locked --no-default-features --features chat
```

On a Mac with the Python dependencies installed:

```sh
export MLXL3_MLX_ROOT="$(.venv/bin/python -c 'import importlib.util; print(next(iter(importlib.util.find_spec("mlx").submodule_search_locations)))')"
cargo test --locked --no-default-features --features mlx,chat --lib -- --test-threads=1
MLXL3_TEST_PYTHON="$PWD/.venv/bin/python" scripts/check-e2e.sh
```

`native/bridge-build` compiles the native archives. Cargo reuses them across
Rust edits while the engine refreshes its Git revision. FFI edits, MLX header
changes, feature changes and changes to the SDK environment may rebuild them.
Keep `SDKROOT` and `MLXL3_MLX_ROOT` consistent between invocations. Use
`cargo build -v` to see why Cargo considers `mlxl3-bridge` dirty.

The E2E script runs Python and the native Desktop/protocol checks. For a focused
Desktop preferences change, `scripts/check-desktop.sh --preferences-only` is also
available. Desktop builds and checks use Xcode 27 and the macOS 27 SDK: with
Command Line Tools selected, `scripts/desktop-swift-toolchain.sh` switches to
`/Applications/Xcode.app` (their SwiftUI macro plugin is missing), and
`DEVELOPER_DIR` picks another Xcode. `MLXL3_MACOS_SDK` still forces a specific
installed SDK, such as 26.5.

Add a regression that fails before a bug fix and exercises the production path.
Test boundaries and errors as well as the successful case. Rust logic changes
must attempt Kani on the actual implementation, following [AGENTS.md](AGENTS.md).
State which properties and bounds were checked; a timeout is not a proof.

CPU tests and hosted CI do not qualify physical GPU behavior. Run affected
physical tests explicitly, one at a time, with the required model and hardware.
List skipped or unavailable checks in the PR instead of treating them as passed.
Documentation-only changes need link and format checks, not an inference run.

## Commit messages

Commits and pull requests carry no coding-agent attribution: no
`Co-authored-by` trailer for an agent or bot address (Claude Code, Devin, Codex,
Cursor, Copilot...) and no "Generated with [Agent]" line. Real human co-authors
are welcome. Enable the repository hook once per clone; it removes those lines
before each commit:

```sh
git config core.hooksPath .githooks
```

If you already use hooks in `.git/hooks`, copy `.githooks/commit-msg` there
instead. The `Commit attribution` workflow fails a pull request whose commits
still contain such a line; amend or rebase the branch to fix the messages.

## Engine, numerical and performance changes

Search the [research journal](docs/research/README.md) and read the relevant
reports before proposing or benchmarking an optimization. Preregister the
experiment in `docs/research/YYYY-MM-DD/topic.md` using the
[template](docs/research/modele.md). Link the note from the monthly index
and record results in the same file, including failed and inconclusive attempts.

Check correctness before measuring speed. For numerical or cache changes,
exercise the real CLI/bridge and the relevant logits or state against an
independent reference. Record the source revision, checkpoint and quantization,
hardware, context, output budget, sampling and acceleration settings. Compare
the same workload; separate prefill, decode, TTFT, total latency and memory.
Report noise and regressions, and keep GPU measurements separate from builds,
proof runs and other inference. A kernel result alone is not an app-level gain.

## Submit a pull request

Keep the change focused and explain the user-visible problem, resulting behavior
and validation. Link the related issue when there is one. For UI changes, add
screenshots of the affected states and relevant window sizes. For engine changes,
include correctness evidence and any applicable measurement or proof report.

Use the PR template to record commands, outcomes, skipped checks and limitations.
Do not add unrelated dependency upgrades or generated release artifacts. Follow
the existing license and preserve upstream notices when adapting code. Maintainers
review and decide releases separately from contributions; no release or response
schedule is guaranteed.
