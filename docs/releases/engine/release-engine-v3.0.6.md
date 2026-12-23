# Trellis Engine 3.0.6

This Apple Silicon engine adds LFM3 DFlash2 support to Desktop's Pi server and connects it to the sampled Blood bridge bundled with Desktop 3.0.9. The standalone archive continues to ship MLX and the Trellis engine. Install [Desktop 3.0.9](https://github.com/0xZKnw/trellis/releases/tag/v3.0.9) for the updated Blood executable and Agent controls.

## Changes

- **Agent and DFlash2.** The native LFM3 path supports a per-turn proposal width of 1–15 with the managed draft on eligible 8 bpw and M5 5 bpw text checkpoints. Desktop supplies the 5 bpw discovery flag when unset. Discovery does not turn on speculation.
- **Blood bridge.** A compatible sidecar advertises sampled verification and rendered prompt support. The private Pi server renders tool definitions and history using the model's template, filters LFM3 calls during streaming and returns structured calls to Pi. An older sidecar without rendered prompt support falls back to MLX for Agent before the first turn.
- **Sampling and reporting.** Blood fixes its proposal width at startup (default 3, range 1–6). The server rejects requests for a different width. Desktop collects proposed and accepted token counts across tool rounds when every round reports them. The OpenAI usage response is unchanged.

## Installation and compatibility

Use the Desktop engine updater or [download the arm64 archive](https://github.com/0xZKnw/trellis/releases/download/engine-v3.0.6/MLXL3-Engine-v3.0.6-arm64.tar.gz). The archive contains `engine.json`, `mlxl3`, `libmlx.dylib`, `libjaccl.dylib` and `mlx.metallib`. It requires macOS 26.2 or newer. The runtime is ad-hoc signed.

The general-purpose `serve` command stays on the native bridge. Leave `MLXL3_LFM3_AGENT` unset outside Desktop's Pi server. `MLXL3_LFM3_BACKEND=rust` selects MLX. Blood remains limited to the supported LFM3 1.7B EXL3 5 bpw text geometry. Images, structured responses, nonzero frequency penalties and MTP are outside its scope.

## Performance and verification

The [Desktop measurements](https://github.com/0xZKnw/trellis/releases/tag/v3.0.9) use the separate Blood executable. They do not measure an upgrade to this standalone archive alone.

Local tests: 1,011 native library tests passed with 602 ignored, 133 binary tests passed with 21 ignored, and 388 regression tests passed with 26 ignored. The three targeted Kani checks of the proxy verified width bounds, activation conditions and output-budget validity with symbolic Rust inputs. These checks do not cover Metal synchronization or prove model output equivalence.

The runtime files matched the mounted Desktop 3.0.9 build byte for byte. Pi 1.8.0 completed read and write tasks using Blood 5 bpw and MLX 5 and 8 bpw. Private HTTP checks covered fixed widths 1, 3 and 6, rejection of mismatched requests and repeatable output at the maximum unsigned 64-bit seed. Other Macs and Windows inference were not tested.

## Artifacts

- Source [`8defdde5494e81ed124a896e4c17b4c6875cf9c8`](https://github.com/0xZKnw/trellis/commit/8defdde5494e81ed124a896e4c17b4c6875cf9c8), tag `engine-v3.0.6`.
- `MLXL3-Engine-v3.0.6-arm64.tar.gz` (70,872,073 bytes), SHA-256 `faa341d81ea5be11bd366594f370476ee42abed947d6cebb69c73f2e898a2313`.
- `mlxl3` inside the archive (19,132,992 bytes), SHA-256 `51d865b7c825a08532e010798875837021519ad93acaec28d15c16f99a353b3d`.

## Acknowledgements

Thanks to [0xZKnw](https://github.com/0xZKnw) for integration and M5 validation, [Liquid AI](https://huggingface.co/LiquidAI) for LFM3, [turboderp](https://github.com/turboderp-org/exllamav3) for EXL3, [Apple MLX](https://github.com/ml-explore/mlx) for inference, [Anomaly](https://github.com/anomalyco) for Blood and [pi](https://github.com/earendil-works/pi) for the Agent tools.
