# Native Trellis runtime

Trellis Desktop and the CLI use the native Rust/C++/MLX/Metal runtime. The
application does not start or embed Python for inference. This is the current
runtime, not an unmerged rewrite. Building it creates local artifacts; it does
not install an app, change model weights, or publish a release.

This document describes the source tree reviewed on 16 October 2026. A source
capability, a tested local package, a published engine and the installed app are
separate states. Use `mlxl3-rs runtime-info`, Desktop's loaded-engine identity and
the relevant release report to identify the executable actually used.
The [previous README is archived verbatim](../docs/engine/native-runtime-readme-before-audit-2026-10-16.md).
The [audit status matrix](../docs/performance/general/audit-api-lfm-status.md) records remaining work
and its acceptance conditions; planned features there are not current support.

## Components and capabilities

| Component | Current behavior and limits |
|---|---|
| Rust CLI | Registry, EXL3, QTIP, EXLR8, GLQ-trellis, FITQ and MLX affine checkpoint inspection, downloads, authentication, codec oracle, native text chat, resident bridge and HTTP service. Removing a registration retains the model files. |
| CPU codec | Trellis packing/unpacking, permutations and procedural codebooks for K1–K8; CPU operation does not require MLX. |
| QTIP, EXLR8, GLQ trellis, FITQ | Native Metal projections on packed weights, with format-specific rotations, scales, and codebooks. Tested checkpoints and supported layouts are listed in the [native format table](#native-checkpoint-formats). |
| EXL3 execution | Decode QMV, eligible small batches, grouped projections and TensorOps QMM selected by supported shapes/device. CUDA optimizations and unrelated Metal quantized formats are not interchangeable with this representation. |
| LFM2 / LFM2 MoE | Text inference with attention and short-convolution states, including the LFM2.5-24B-A2B 64-expert router. Dense LFM can use eligible multi-token prefill; MoE remains serial by default. An opt-in V2 K4/MCG microblock path has passed the registered numerical matrix; the two final timing orders did not meet stability criteria, so no speedup is claimed. LFM has no native MTP or DFlash2 support. |
| Qwen3.5/3.6/3.8 | Supported dense/MoE text layouts, attention/recurrent states, prefill paths, prefix checkpoints and optional matching MTP heads. Exact eligibility depends on the target/head configuration. |
| Gemma 4 / Ling 3 | Native text paths and architecture-specific tool-call handling. This does not imply image/audio support or universal checkpoint qualification. See the model validation reports. |
| Desktop bridge | JSON-lines readiness, capabilities, context usage, streaming phases, tools, completion statistics, configuration and cooperative cancellation. Model/runtime capabilities control acceleration eligibility. |
| MCP | Native stdio/HTTP discovery and tool execution through configured servers. This is distinct from HTTP Chat Completions tool calling. |
| Memory | Bounded prompt checkpoints (256 MiB default), conservative retained-component accounting and conditional exact compaction. The optional Memory saving policy releases saved checkpoints/unused buffers, not weights or history. |

LFM and Qwen expose logical context-memory profiles. These estimate persistent
states; they exclude retained backing, allocator caches, temporary work and other
processes. MLX peak allocation, process footprint and checkpoint file size are
different quantities. The initial `resident_gb` checkpoint field is a file-size
estimate; it is not a complete RAM measurement.

Desktop distinguishes saved MTP/DFlash preference from eligibility for the
selected model. An incompatible LFM keeps ordinary sampling editable and OFF
accessible. For an eligible greedy acceleration mode, the request uses 0/1/1
while preserving the user's ordinary temperature/Top K/repetition settings.
This correction is locally validated; its publication/install state is recorded
in the [LFM UI report](../docs/measurements/lfm-mtp-ui-20261016/README.md).

## Native checkpoint formats

| Format | Native coverage |
| --- | --- |
| EXL3 | Integer K1–K8 with the default, mcg or mul1 codebook. Mul1 also supports K1.5, K2.5 and K3.5. Dense layers and routed experts can use different rates. Mixed banks carry offsets, strides, tile widths and codebooks per matrix on the GPU. |
| MLX affine | U32 weights with matching scales and biases, 2/3/4/5/6/8 bits and groups of 32/64/128. Supports per-matrix overrides in the quantization descriptor, separate projections and stacked expert arrays. |
| QTIP | Cornell bitshift checkpoints with 16 × 16 tiles, including lookup tables, symmetric HYB, 1mad, 2mad, 3inst and per-shard Hadamard rotations. Checked with Llama 2 7B at 2 bits. |
| EXLR8 | Dense text layers using mcg, mul1, pmcgx and pmul1x, their FP16 profiles, and fractional widths for pair codebooks. The loader selects the weights named by the manifest. Checked with the 64-layer Qwen3.8 27B bit235 release. Separate expert matrices use the dense reader. The Qwen4 expert store accepts one matching Kindling manifest with K2/K3 mul1 or K4/K4.5 pmul1x-f16 banks. Gate and up share a width. Down may differ. Mixed downloads can require multiple full banks. Validation covers published manifest headers and synthetic Metal projections, with full-model checks still pending for new widths. |
| GLQ trellis | Block-diagonal HYB and 3inst, natural and kernel tile layouts, and stacked residual rates through 8 bits per weight. Checked with SmolLM2 360M at 6 bits. GLQ E8P uses a different representation. |
| FITQ | FITQ 1.0 containers and GPTQModel FITQ safetensors. Metal reads all seven code types from 2 to 6 bits, including half-bit rates, row tables and plain8 heads. Checked with [LFM3 1.7B at 4 bits](https://huggingface.co/needmorevramog/LFM3-1.7B-FITQ-4.0bpw/tree/a2b4aa06efc6cc295d91a09062fb2ba54291fbfc). |

The MLX loader checks the architecture and the matrix encoding separately. A supported architecture in the catalog is only a first check. The model still needs compatible tensor names, shapes, rotations, embeddings and auxiliary files. A bit count alone cannot identify a codebook. Unsupported layouts and inconsistent descriptors fail explicitly.

Routed layers keep their specialized kernels for matching banks. Individually stored projections can also run through their respective matrix readers, including FITQ fused gate/up matrices. This fallback reads the route IDs on the host, batches tokens per active expert and restores the original order before weighting. It can cost more time than a specialized kernel. Some model loaders materialize affine embeddings in FP16. The GPU tests cover synthetic matrices and reference vectors, not every published checkpoint. Windows uses its existing EXL3 backend.

## Build and run

Run from the repository root. The Rust package is defined by the root
`Cargo.toml`, with sources in `native/`; there is no separate native manifest.
The CPU CLI builds on Linux/macOS without Python or MLX:

```sh
cargo build --release --locked
./target/release/mlxl3-rs runtime-info
./target/release/mlxl3-rs list --json
./target/release/mlxl3-rs inspect /path/to/exl3-model
```

The default registry is `~/.config/mlxl3/models.json`, or beneath `MLXL3_HOME`
when configured. Use an isolated registry for experiments:

```sh
./target/release/mlxl3-rs --registry /tmp/mlxl3-demo-models.json register demo /path/to/exl3-model
./target/release/mlxl3-rs --registry /tmp/mlxl3-demo-models.json list
./target/release/mlxl3-rs --registry /tmp/mlxl3-demo-models.json remove demo
```

Native inference requires Apple Silicon, macOS 26.2+, compatible Metal SDK tools,
and MLX headers/libraries **0.32.2**. Set `MLXL3_MLX_ROOT` to that MLX package:

```sh
MLXL3_MLX_ROOT=/path/to/site-packages/mlx MACOSX_DEPLOYMENT_TARGET=26.2 \
  cargo build --release --locked --features mlx,chat
./target/release/mlxl3-rs run /path/to/exl3-model --prompt 'Bonjour !' --max-tokens 256
./target/release/mlxl3-rs bridge /path/to/exl3-model --context-length 4096
```

Interactive `run` supports `/clear` and `/exit` and remains greedy. Its default
output budget is 128; `--max-tokens 0` continues until EOS or the context limit.
The Desktop bridge provides the broader sampling/MCP controls. Chat templates
and tokenization use local model files; unsupported layouts fail explicitly.
EXL3 conversion runs in the engine itself (`convert-model`, `capture-calibration`,
`teacher-logits`; Desktop ships it as `mlxl3-convert`), without PonyExl3 or Python.

`scripts/build-macos-app.sh` builds Rust with `mlx,chat`, builds Swift, bundles
`mlxl3`, `libmlx.dylib`, `libjaccl.dylib` and `mlx.metallib`, and signs local
artifacts ad-hoc. `scripts/build-macos-dmg.sh` packages that app. Neither command
installs it into `/Applications`. Developer ID signing/notarization is not
provided by these scripts.

### LFM3 Blood delegation (optional sidecar)

Plain LFM3 1.7B EXL3 5 bpw text checkpoints whose `config.json` matches the
exact LFM3-1.7B geometry can delegate one-shot `run --prompt` and the text-only
`bridge` to an optional `lfm3_blood` sidecar. Every other checkpoint
(`lfm3_vl`, `lfm3_omni`, 8 bpw, other families), images, interactive `run`,
`--max-tokens 0`, and the general-purpose API server stay on the native
engine. In automatic mode an unavailable sidecar falls back to MLX before
`ready`. Desktop's private Pi server can delegate Agent turns to a sidecar
that advertises rendered prompt support. The Rust host renders the checkpoint
template with Pi's tool definitions and history, filters streamed tool calls
and returns structured calls to Pi. Pi continues to execute the tools.

| Variable | Effect |
| --- | --- |
| `MLXL3_LFM3_BACKEND` | `auto` (default), `blood` (require the sidecar), or `rust` (disable delegation). General-purpose `serve` sets `rust` for its child bridge. |
| `MLXL3_LFM3_AGENT` | Private Desktop switch set to `1` for the Pi server. Leave unset for the public API. Older sidecars without rendered prompt support fall back to MLX for Pi. |
| `MLXL3_LFM3_BLOOD` | Path to the `lfm3_blood` executable. When found it takes precedence over bundled and development locations. |
| `TRELLIS_BLOOD_DFLASH2` | Existing LFM3 DFlash2 draft directory passed to the Blood bridge as `--dflash2`. |
| `MLXL3_LFM3_Q5_DFLASH2=1` | With an M5 GPU, allows the managed `LFM3-1.7B-DFlash2-2e542886` draft for 5 bpw checkpoints in the bridge, mirroring the native gate. |
| `MLXL3_LFM3_DFLASH2` | Existing DFlash2 draft directory for delegated one-shot `run` (native `run` also reads it). |
| `MLXL3_LFM3_WIDTH` | DFlash2 proposal width for Blood, 1 to 6 (default 3; larger values are clamped to 6 with a warning). |

Binary discovery tries `MLXL3_LFM3_BLOOD`, then `lfm3_blood` beside the
current executable, beside its parent directory (for example the bundled
`Contents/Resources/runtime/mlxl3` finds `Contents/Resources/lfm3_blood`),
two levels up, and finally `../trellis-blood/lfm3_blood` relative to the
working directory and repository ancestors. Desktop packages the executable
at `Contents/Resources/lfm3_blood`. Existing engine updaters accept only
the four MLX runtime files and their manifest.

The bundled bridge supports greedy and sampled DFlash2. For `top_k` 1–128
it ranks penalized target scores on Metal; other supported values use the
full vocabulary. The draft can propose up to the 32,768-token boundary.
`ready` reports `dflash_sampling_supported` and `lfm3_fixed_width` when
a compatible draft is loaded. Pi can switch DFlash2 on or off between
turns. Changing the Blood width requires a reload.

The plain bridge does not accept tools. Agent supports client tools via
the private adapter. Images, response schemas, nonzero frequency penalties,
MTP and native memory-saver controls remain outside Blood's scope. Blood
uses its own prefix cache and omits `token_hash`.

### Building the Blood sidecar

[The workspace](blood/workspace.blood) contains the source snapshot used
to build `lfm3_blood` for Desktop 3.0.9: 66 Blood files across 13 packages
and the [Objective-C Metal shim](blood/metal/shim/). All package dependencies
resolve locally. The compiler, Apple SDK and model weights are external.
The original `v3.0.9` and `engine-v3.0.6` tags predate this source import.
Use the source revision linked in the release notes to reproduce it.

On Apple Silicon, install Xcode 27.2 and [Blood 0.0.19](https://github.com/anomalyco/blood/releases/tag/v0.0.19)
(compiler `54f5e63e`, store `c0ae8ad1`). Keep the toolchain files together
and put `blood` on `PATH`. The [CI setup](../.github/workflows/blood.yml)
pins the arm64 archive and its checksum. The Metal shim uses `MTLGPUFamilyApple11`,
which requires the macOS 27 SDK to build. If `xcrun --sdk macosx --show-sdk-version`
reports 26.x, set `DEVELOPER_DIR` to the `Contents/Developer` directory of
Xcode 27.2. Run from the Trellis root:

```sh
(cd native/blood && shasum -a 256 -c SHA256SUMS)
scripts/build-lfm3-blood.sh
build/blood/lfm3_blood runtime-info
```

For comparison with the 3.0.9 binary, the original build used the macOS
27.2 Command Line Tools (`DEVELOPER_DIR=/Library/Developer/CommandLineTools`,
linker 27106.1). Copy the result to a file named `lfm3_blood` and sign it
with `codesign --force --sign - lfm3_blood`. A different linker or link
output name can change the UUID and the signature.

The Desktop packagers build this workspace by default and ad-hoc sign the
result. To use an already compiled executable, set `MLXL3_LFM3_BLOOD` to
its absolute path. See the [complete DMG build](../CONTRIBUTING.md#macos).
For standalone use, put `lfm3_blood` beside `mlxl3` or set the same variable.
The [Rust adapter](src/blood_lfm3.rs) negotiates capabilities at startup.

The host tests exercise request parsing, seeds, rejection and sampling.
The second suite requires a physical Apple GPU:

```sh
cd native/blood
blood test lfm3 --release
blood test sampling_metal --release
```

The separate upstream tokenizer and safetensors test suites refer to fixtures
outside the build snapshot. See [component notices](../THIRD_PARTY_NOTICES.md)
and the [Unicode license](../LICENSES/Unicode-V3.txt). Measurements and
validation limits are in the [research log](../docs/research/2026-12-23/blood-sampling.md).

## Acceleration and state reuse

### Experimental Nano SC speculation

On M5 with at least 24 GiB, the 2.12 bpw SC model with a bundled head
(including WynnD QAD) supports these opt-in windows. Ordinary decoding
remains the default. Set `MLXL3_NEMO_MTP_HEAD=bundled` for one proposal
with the existing `compact-io` window, or additionally select:

| `MLXL3_NEMO_MTP_WINDOW` | Bridge `mtp_depth` | Behavior |
|---|---:|---|
| `hybrid` | 1 | Adapt the expert cache per layer and reduce full target logits on the GPU. |
| `mtp2` | 2 | Verify up to two proposals in a three-row pass, reusing staged expert weights. |
| `mtp2-k2` | 2 | Also group repeated K2 expert projections across the three rows. |

```sh
MLXL3_NEMO_MTP_HEAD=bundled MLXL3_NEMO_MTP_WINDOW=mtp2-k2 \
  ./target/release/mlxl3-rs nemo "$MODEL" -p "Explique la formation d’un arc-en-ciel." -n 128
```

Use automatic SC settings. The bridge requires `mtp: true`, matching depth,
no tools and reasoning effort `none`. By default, MTP also requires greedy
sampling with repetition penalty 1 and zero presence and frequency penalties.
Requests with a different depth, a single output token or a prompt plus
output budget above 2,048 tokens use ordinary decoding. The target checks
proposals in order and discards the suffix from the first mismatch.
`mtp_triple_prefix` counts
three-row windows with zero, one or two accepted proposals. `mtp_bonus`
can exceed the number of windows at depth two. Speed depends on the prompt
and acceptance rate; short or unpredictable prose may slow down.

For experimental **bridge sampling**, set `MLXL3_NEMO_MTP_COUPLED=1` at
load time with `MLXL3_NEMO_MTP_HEAD=bundled` and `MLXL3_NEMO_MTP_WINDOW`
set to `hybrid` or `mtp2-k2`. Other combinations with `COUPLED=1` fail at
load time. This mode uses the ordinary bridge sampler for each eligible
position, including greedy requests. Discarded rows consume no random
draws. The standalone `nemo` command keeps its greedy selector. See the
[M5 checks and throughput limits](../docs/research/2026-12-21/nano-mtp-couplage.md).

### Managed heads and prefix reuse

Managed MTP heads are pinned to supported Qwen targets; target weights are not
downloaded by the head command. For example:

```sh
./target/release/mlxl3-rs mtp-head --target /path/to/Qwen3.8-27B-EXL3
./target/release/mlxl3-rs mtp-head --target /path/to/Qwen3.6-35B-A3B-EXL3
```

The bridge loads/unloads heads explicitly and Tune compares eligible modes
against ordinary decoding. DFlash2 has a separate matching-draft loader and Tune
path for the supported 27B/35B configurations. MTP and DFlash2 are mutually
exclusive; proposals are target-verified. These paths are greedy, not a general
implementation of stochastic speculative sampling.

Prefix reuse, prefill checkpoints, QMM and capacity-managed Qwen KV storage
already exist. They are architecture-specific; hybrid states cannot be restored
from KV alone. LFM baseline attention concatenates KV and short-convolution
state may retain a larger backing allocation.

`MLXL3_LFM_MOE_PREFILL=1` opts into microblocks of at most eight tokens only for
qualified LFM2.5-24B-A2B V2 geometry and mapped K4/MCG expert projections.
The default, `0`, and invalid explicit values keep the canonical serial path.
Attention, convolution, norms, residuals, gates and the final head keep canonical
M1 shapes; only independent MoE FFN rows are grouped. This path remains experimental
because the complete performance campaign was interrupted by host sleep and a
concurrent graphics workload. No qualified speedup is claimed for this release.
The [LFM report](../docs/measurements/audit-api-lfm-20261016/lfm-final.md) records
the numerical matrix, T600 checks and real bridge/API checks with this path active.
These are bounded validations, not an all-position proof or BF16 quality measurement.
The capacity-cache prototype was removed after a screen showed no useful benefit;
LFM keeps concatenated KV.

Adaptive MTP and several fused/alternative paths are experimental and off by
default. In particular, `MLXL3_MTP_FUSED_NORM=1` and
`MLXL3_QWEN_FUSED_NORM=1` opt into eligible add/RMSNorm variants; the historical
M5 results do not establish a general gain. Do not infer default behavior or
throughput from a branch-specific experiment. Flash Next SSD work and its
long-context qualification remain separate from this stable-source baseline.

## Local HTTP API

Build with `mlx,chat`, then serve a registered model or supported model path:

```sh
./target/release/mlxl3-rs serve my-model --host 127.0.0.1 --port 8000 --api-key local-secret
```

The API provides text `/v1/chat/completions`, including streaming, `/v1/models`
and `/v1/capabilities`, Anthropic `/v1/messages` (translated to the same bridge
request, answered as Anthropic JSON or SSE) and the Ollama `/api/chat`,
`/api/generate`, `/api/tags`, `/api/ps`, `/api/show` and `/api/version` (NDJSON).
`x-api-key` is accepted like a bearer key. Capabilities separate HTTP-adapter
support from public bridge metadata. Function tools (`tools`, `tool_choice` `auto`/`none`,
`parallel_tool_calls`) are offered to the chat template; the first step that
calls them ends the turn with OpenAI `tool_calls` and `finish_reason:
tool_calls`, and the engine never runs them (the client sends `tool` results
back). Forced tool choices and unsupported sampling options are explicitly
rejected; MCP tools in the app are separate from these client tools.

Stop sequences are watched by the bridge on the visible answer and end the round
like an end token, so the prompt cache stays valid; the server holds back any tail
that could still become a stop sequence and cuts the answer before the first match.
`seed` resets the bridge's sampler state (SplitMix64) for that request.
`serve --mtp-head DIR [--mtp-depth N]` or `--dflash-draft DIR [--dflash-mode N]`
adds speculation to every generation; DFlash2 is added only to greedy requests
unless the bridge reports `dflash_sampling_supported`.

An `Lfm2BidirectionalModel` checkpoint (LFM2.5-Embedding-350M) is served by an
embedding bridge instead: non-causal attention, centred short convolutions, the
final norm on the first (CLS) token, unit vectors, at most `max_seq_length` (512)
tokens per text. It answers `/v1/embeddings`, `/api/embed` and `/api/embeddings`
and refuses chat endpoints; a chat model refuses the embedding endpoints. `reasoning_effort` is
passed to the chat template; `/v1/capabilities` lists under
`bridge.reasoning_effort_template_levels` the levels the loaded template does not
reject.

`/health` returns HTTP200 while the server is alive and reports `ready`, `busy`
and `bridge_healthy`. `/ready` returns503 when the bridge is busy, dead or
invalidated. One generation runs at a time; others wait in arrival order (at most
16 waiting, 600 s each) before their body is read, and further requests receive
429 with `Retry-After: 1`. EOS maps to `finish_reason: stop`; output and
context limits map to `length`. Malformed terminal reasons or token counts are
errors rather than successful completions.

A non-loopback bind requires an API key. CLI clients without Origin work; an
Origin must be HTTP(S) loopback and is reflected only after validation. Without
a key, a present Host must also name loopback; with a key, authenticated network
Host values work. IPv6 listen addresses accept `::1` and `[::1]`.

Body/event/output sizes and waits are bounded. Client closure is observed before
the first delta, cancellation is drained before bridge reuse, and an uncertain
bridge is invalidated. A separate socket write-phase deadline bounds stalled
Hyper writes; it is not a total connection-lifetime or connection-count limit.
Signals are registered before model startup, and all startup/server exits reap
the child and join stderr or report an unconfirmed cleanup.

The [API report](../docs/measurements/audit-api-lfm-20261016/api.md) records
33 passing CPU transport fixtures, three detected/restored protection mutations
and the bounded source checks. They do not establish all concurrent network
interleavings or real-model integration; the exact shipped build and GitHub CI
remain separate release gates.

## Verification and numerical scope

The ordinary CI workflows run on pushes and pull requests. `rust.yml` runs CPU
contracts, codec/transport regressions, Kani and macOS compilation of the shipped
`mlx,chat` variant; `check.yml` runs Desktop/protocol checks. Hosted compilation
is not a numerical GPU test. Relevant local commands include:

```sh
cargo fmt --check
cargo clippy --locked --all-targets --features chat -- -D warnings
cargo test --locked --features chat
cargo build --locked --features chat
python3 -m pytest -q native/test_streaming_parity.py native/test_kernel_sources.py
```

With the pinned MLX environment, also compile/lint `--features mlx,chat`.
Physical GPU checks must be selected explicitly and run separately from builds,
proof tools and other model loads. Examples of existing tools are:

```sh
PYTHONPATH=src .venv/bin/python native/check_parity.py --binary target/release/mlxl3-rs --mlx
PYTHONPATH=src .venv/bin/python native/check_model_parity.py /path/to/LFM2-EXL3 --binary target/release/mlxl3-rs
```

Those commands can load models/use the GPU; they are examples, not checks run by
this documentation update. Existing reports contain bounded differential
validation for LFM, Qwen and Gemma and identify incomplete Ling qualification.
Do not turn a small imposed-token parity test into a universal quality claim,
add overlapping test counts, or treat Kani CPU properties as proof of Metal,
MLX, allocation or concurrency. Quantized-vs-BF16 quality and native-vs-reference
runtime parity are separate comparisons.

Read the [research journal](../docs/research/README.md) before optimization work. It preserves rejected
experiments, exact protocols, source identities and actual integration status.
For release validation use the matching `docs/release-*.md` and linked manifests,
not the historical counts in the archived README. This documentation update does
not publish a release or replace the installed application.

## Flash Next AR defaults on Apple M5

The qualified PR132 AR10 composition is enabled by default on exactly Apple M5. The thirteen individual switches are listed in `docs/measurements/flash-ar10-20261105/plan-final.json` arm `all`; set a switch to `0` to disable that path for diagnostics. Invalid values remain errors. Existing shape, dtype, buffer, capability and SSD scheduling guards still select fallbacks. CPU/non-M5 reader defaults, L1/MoE and other experimental paths retain their prior defaults. This activation does not include AR20, HC L3/L5, MTP or DFlash. See the dated default-selection revision in the AR10 measurement report for validation status and the historical composition measurement.
