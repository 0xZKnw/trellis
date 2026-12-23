# Trellis Engine 3.0.6

This Apple Silicon engine adds LFM3 DFlash2 support to Desktop's Pi server. [Download the standalone ZIP with MLX and Blood](https://github.com/0xZKnw/trellis/releases/download/engine-v3.0.6/Trellis-Standalone-v3.0.6-macOS-arm64.zip), or install [Desktop 3.0.9](https://github.com/0xZKnw/trellis/releases/tag/v3.0.9) for the app, Pi tools and Agent controls.

## Changes

- **Agent and DFlash2.** The native LFM3 path supports a per-turn proposal width of 1–15 with the managed draft on eligible 8 bpw and M5 5 bpw text checkpoints. Desktop supplies the 5 bpw discovery flag when unset. Discovery does not turn on speculation.
- **Blood bridge.** A compatible sidecar advertises sampled verification and rendered prompt support. The private Pi server renders tool definitions and history using the model's template, filters LFM3 calls during streaming and returns structured calls to Pi. An older sidecar without rendered prompt support falls back to MLX for Agent before the first turn.
- **Sampling and reporting.** Blood fixes its proposal width at startup (default 3, range 1–6). The server rejects requests for a different width. Desktop collects proposed and accepted token counts across tool rounds when every round reports them. The OpenAI usage response is unchanged.

## Installation and compatibility

Both downloads require Apple Silicon and macOS 26.2 or newer. The executables are ad-hoc signed and have not been notarized.

- **Standalone CLI with Blood:** extract the ZIP and keep the files together. From the extracted folder, run `shasum -a 256 -c SHA256SUMS`, `./mlxl3 runtime-info` and `./lfm3_blood runtime-info`. The CLI looks for `lfm3_blood` next to `mlxl3`. Model weights, DFlash2 drafts and Pi are separate.
- **Desktop engine updater:** the [original arm64 archive](https://github.com/0xZKnw/trellis/releases/download/engine-v3.0.6/MLXL3-Engine-v3.0.6-arm64.tar.gz) contains `engine.json`, `mlxl3`, `libmlx.dylib`, `libjaccl.dylib` and `mlx.metallib`. Existing clients require exactly these files. The updater leaves Desktop's bundled Blood executable unchanged.

The general-purpose `serve` command stays on the native bridge. Leave `MLXL3_LFM3_AGENT` unset outside Desktop's Pi server. `MLXL3_LFM3_BACKEND=rust` selects MLX. Blood remains limited to the supported LFM3 1.7B EXL3 5 bpw text geometry. Images, structured responses, nonzero frequency penalties and MTP are outside its scope.

## Performance and verification

The [Desktop measurements](https://github.com/0xZKnw/trellis/releases/tag/v3.0.9) use the same Blood executable as the ZIP. They were collected in Desktop and on its bundled executable.

Local tests: 1,011 native library tests passed with 602 ignored, 133 binary tests passed with 21 ignored, and 388 regression tests passed with 26 ignored. The three targeted Kani checks of the proxy verified width bounds, activation conditions and output-budget validity with symbolic Rust inputs. These checks do not cover Metal synchronization or prove model output equivalence.

The runtime files matched the mounted Desktop 3.0.9 build byte for byte. Pi 1.8.0 completed read and write tasks using Blood 5 bpw and MLX 5 and 8 bpw. Private HTTP checks covered fixed widths 1, 3 and 6, rejection of mismatched requests and repeatable output at the maximum unsigned 64-bit seed. Other Macs and Windows inference were not tested.

## Artifacts

- Source [`8defdde5494e81ed124a896e4c17b4c6875cf9c8`](https://github.com/0xZKnw/trellis/commit/8defdde5494e81ed124a896e4c17b4c6875cf9c8), tag `engine-v3.0.6`.
- `MLXL3-Engine-v3.0.6-arm64.tar.gz` (70,872,073 bytes), SHA-256 `faa341d81ea5be11bd366594f370476ee42abed947d6cebb69c73f2e898a2313`.
- `mlxl3` inside the archive (19,132,992 bytes), SHA-256 `51d865b7c825a08532e010798875837021519ad93acaec28d15c16f99a353b3d`.
- `Trellis-Standalone-v3.0.6-macOS-arm64.zip` (72,116,599 bytes), SHA-256 `16c7de5b727ebaf47c1490de3eea7d1407d8ec9c7ff23044806aec8d9f690813`. Added after the original release, with the same five runtime files, `lfm3_blood`, licenses, notices and checksums.
- `lfm3_blood` in the ZIP (1,470,272 bytes), SHA-256 `69edde752b3896d3a426ef327620ae5be0dcef7ebf5c791b0c3afa9841e05498`.
- **Blood source supplement:** [68 source files](https://github.com/0xZKnw/trellis/tree/b4423e6169fe742454b79217e5ef4ff53d2e72a4/native/blood) and [build instructions](https://github.com/0xZKnw/trellis/blob/b4423e6169fe742454b79217e5ef4ff53d2e72a4/native/README.md#building-the-blood-sidecar). A clean clone of `b4423e6169fe742454b79217e5ef4ff53d2e72a4` reproduced the signed Blood executable byte for byte with the original toolchain. The original engine tag and updater archive are unchanged.

## Acknowledgements

Thanks to [0xZKnw](https://github.com/0xZKnw) for integration and M5 validation, [Liquid AI](https://huggingface.co/LiquidAI) for LFM3, [turboderp](https://github.com/turboderp-org/exllamav3) for EXL3, [Apple MLX](https://github.com/ml-explore/mlx) for inference, [Anomaly](https://github.com/anomalyco) for Blood and [pi](https://github.com/earendil-works/pi) for the Agent tools.
