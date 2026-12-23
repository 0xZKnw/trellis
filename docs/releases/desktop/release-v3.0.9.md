# Trellis Desktop 3.0.9 · build 145

LFM3 can now use DFlash2 in Agent while keeping temperature, top-k and repetition penalties. On a supported M5 Mac, the bundled Blood engine handles LFM3 1.7B EXL3 v2 5 bpw generation while Pi reads and writes files with its usual tools. The 8 bpw model uses MLX.

## What changed

- **Enable it per model.** Load LFM3 with the matching `LFM3-1.7B-DFlash2-2e542886` draft in the managed Drafts directory. In Agent, open **Generation settings → DFlash2 acceleration → Enable DFlash2**. The switch is off until you enable it. Changes take effect on the next turn without restarting the server.
- **Keep sampling.** The target samples each token in order. A draft mismatch ends the block without consuming random draws for discarded proposals. The fast greedy path remains available.
- **Tool calls.** Trellis renders the model's chat template with Pi's tool definitions and history. It recognizes LFM3 function calls after prose and keeps the call markup out of the streamed answer. Pi handles tool execution.
- **Width.** Blood uses three proposals by default and fixes the width when the model loads. The 1–15 slider appears for MLX, which can change width between turns. Switching engines preserves the MLX preference.

## Performance

Median decode speed with the signed Blood executable from the mounted DMG, Apple M5 on AC power, macOS 27.2, LFM3 1.7B EXL3 v2 5 bpw:

| 96-token workload | Blood alone | Blood + DFlash2 (width 3) | Accepted proposals |
| --- | ---: | ---: | ---: |
| Python code | 70.5 tok/s | 136.9 tok/s | 60/103 |
| French prose | 70.7 tok/s | 88.1 tok/s | 41/157 |

Four alternating pairs per prompt after warm-up, temperature 0.2, top-k 80, repetition penalty 1.05, seed 411. Outputs matched within each pair. The first token took about 2–3 ms longer with DFlash2. These short-prompt results depend on how often the draft agrees with the target.

In two Agent runs per engine, the same three Pi tasks took a combined 6.47–6.89 seconds with Blood and 10.62–11.10 seconds with MLX, summing the three turn times per run. Both ran with tools enabled, with DFlash2 switched off for the last turn. Blood reused more cached tokens; proposal widths and reply lengths also differed. These times describe the tested workflow, not an isolated engine speedup.

## Installation and compatibility

Use **Settings → Updates → Search** or [download the Apple Silicon DMG](https://github.com/0xZKnw/trellis/releases/download/v3.0.9/MLXL3-Desktop-v3.0.9-b145-Apple-Silicon.dmg). Requires macOS 26.2 or newer. The Mac app is ad-hoc signed and has not been notarized. Windows uses a separate runtime. The changes above apply to Mac.

The app includes [Engine 3.0.6](https://github.com/0xZKnw/trellis/releases/tag/engine-v3.0.6) and a separate `lfm3_blood` executable. The in-app engine updater leaves Blood unchanged. CLI users can [download both executables together](https://github.com/0xZKnw/trellis/releases/download/engine-v3.0.6/Trellis-Standalone-v3.0.6-macOS-arm64.zip). Set `MLXL3_LFM3_BACKEND=rust` before launching Desktop to select MLX, or `MLXL3_LFM3_WIDTH=1` through `6` to change the Blood width. Blood speculation stops at the 32,768-token draft boundary. Longer generations continue on the target.

## Verification and limits

Local test results: Rune 392 passed, 37 ignored; native library 1,011 passed, 602 ignored; native binary 133 passed, 21 ignored; Rust regression suite 388 passed, 26 ignored; packaging 4 passed. Blood passed 19 LFM3 and 15 Metal sampling tests. Across 39 fixed-seed comparisons on the release build, sampled and greedy checks covered widths 1–6, stop strings, short budgets, cache reuse, penalties and top-k values up to and beyond 128.

The mounted DMG passed image and strict code-signature verification. Its build manifest reports a clean source checkout and matches both executable hashes. The packaged engine matches the standalone archive byte for byte. With Pi 1.8.0, Blood 5 bpw and MLX 5 and 8 bpw each read a known value, wrote two files with the expected contents and switched DFlash2 off on the same server. Blood reported 54 accepted proposals out of 93 on the read turn, 59 of 93 on the first write and zero proposals on the final write with speculation off.

On an instrumented build, all 128,000 target scores matched the sequential reference at each of 24 sampled steps, including two steps after rejected suffixes. This short run does not cover every prompt or GPU. Windows inference, other Macs and long-context quality were not measured.

## Artifacts

- Trellis source [`8defdde5494e81ed124a896e4c17b4c6875cf9c8`](https://github.com/0xZKnw/trellis/commit/8defdde5494e81ed124a896e4c17b4c6875cf9c8), tag `v3.0.9`.
- `MLXL3-Desktop-v3.0.9-b145-Apple-Silicon.dmg` (166,597,869 bytes), SHA-256 `1c66a46db7161922483591d15b0ddc0514d2437b8cb2992854a62987fe4117d9`.
- `MLXL3-Desktop-v3.0.9-b145-Apple-Silicon.dmg.sha256` (110 bytes), SHA-256 `9bb3811b7686be4518c93ea764c4783365f9285d6d47d184f982efd14d8c50f6`.
- Bundled `mlxl3` (19,132,992 bytes), SHA-256 `51d865b7c825a08532e010798875837021519ad93acaec28d15c16f99a353b3d`.
- Bundled `lfm3_blood` (1,470,272 bytes), SHA-256 `69edde752b3896d3a426ef327620ae5be0dcef7ebf5c791b0c3afa9841e05498`.
- **Blood source supplement:** [68 source files](https://github.com/0xZKnw/trellis/tree/b4423e6169fe742454b79217e5ef4ff53d2e72a4/native/blood) and [build instructions](https://github.com/0xZKnw/trellis/blob/b4423e6169fe742454b79217e5ef4ff53d2e72a4/native/README.md#building-the-blood-sidecar). The original tag predates this import. A clean clone of `b4423e6169fe742454b79217e5ef4ff53d2e72a4` reproduced the signed Blood executable byte for byte with the original toolchain. All 129 selected CPU tests passed.

## Acknowledgements

Thanks to [0xZKnw](https://github.com/0xZKnw) for integration and testing on M5, [Liquid AI](https://huggingface.co/LiquidAI) for LFM3, [turboderp](https://github.com/turboderp-org/exllamav3) for EXL3, [Anomaly](https://github.com/anomalyco) for Blood and [Rune](https://github.com/anomalyco/rune), [pi](https://github.com/earendil-works/pi) for the Agent tools and [Apple MLX](https://github.com/ml-explore/mlx) for native inference.
