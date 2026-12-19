# Trellis Desktop 3.0.7 · build 143

This update brings [Engine 3.0.4](https://github.com/0xZKnw/trellis/releases/tag/engine-v3.0.4) to Chat and Agent on Mac. Mistral 5 Nano SC 2.12 bpw can now prepare GPU work while loading the experts it needs. It still uses all ten selected experts per layer and generates one token at a time.

## What changed

On compatible M5 Macs with at least 24 GiB of unified memory, both SC versions now combine several calculations in each GPU operation. The 2.12 bpw version also reads each missing expert’s weights in one pass and reuses prepared GPU operations. The default settings enable these changes automatically.

## Reliability

If an expert read fails, the engine discards the affected batch and reports the error. The adaptive cache and 12 GB engine budget stay unchanged.

## Performance

On a 24 GiB Apple M5, the bundled engine reached **22.64 tokens/s** with Mistral 5 Nano SC 2.12 bpw, up **11.9%** from 20.23 tokens/s on the fixed local reference. Median time to first token after loading fell from 1.89 to 1.59 seconds.

These are CLI results on AC power with macOS 27.2 and MLX 0.32.2. After one warm-up per binary, we alternated six runs per binary using the same 26-token French prompt. Both generated the same 64 tokens without speculation. Speed covers the 63 intervals after the first token. The [engine notes](https://github.com/0xZKnw/trellis/releases/tag/engine-v3.0.4) identify the local reference and full protocol. Desktop interaction time, the previous public archive and 2.60 bpw throughput were not benchmarked.

## Installation and compatibility

Use **Settings → Updates → Search** or [download the Apple Silicon DMG](https://github.com/0xZKnw/trellis/releases/download/v3.0.7/MLXL3-Desktop-v3.0.7-b143-Apple-Silicon.dmg). The app requires macOS 26.2 or newer. It is ad-hoc signed and has not been notarized. Windows uses a separate runtime. The Nano changes apply to Mac.

Under **Models → Hugging Face → Recommended → Mistral → Mistral 5 Nano**, 2.12 bpw remains the default. Choose `sc_2.60bpw` under **Version** for the higher-precision export. Existing Henk0o downloads remain usable. SC is experimental and text only, with speculative decoding disabled.

## Verification and limits

On an M5, Chat produced a reply with SC 2.12 and Henk0o 2.045 bpw. In a five-turn Agent session, the bundled pi 1.8.0 and SC 2.12 read and edited a temporary file. The test checked the edit on disk and finished with thinking off. It passed the SC checkpoint directly using the fixture’s MCG family setting. The model picker, Finder launch and Windows inference were not tested.

The local Rune suite passed 383 tests, with 35 ignored by default. The three packaged tests above ran separately. Both SC exports also completed short and long tool requests through the engine bridge, reusing 128 and 4,224 prompt tokens respectively.

The disk image passed verification. The mounted app passed strict code signature checks, and its runtime matched the standalone Engine 3.0.4 archive byte for byte.

## Artifacts

- Source [`c97b2ccbc153038042053cbf282de0e82acf2cb0`](https://github.com/0xZKnw/trellis/commit/c97b2ccbc153038042053cbf282de0e82acf2cb0), tag `v3.0.7`.
- `MLXL3-Desktop-v3.0.7-b143-Apple-Silicon.dmg` (165,627,316 bytes), SHA-256 `ffcd59eb76d69c62bbbe6a547c346a299b20f1d72bb358b1be1854226e5beec3`.
- `MLXL3-Desktop-v3.0.7-b143-Apple-Silicon.dmg.sha256` (110 bytes), SHA-256 `adffe4a39256cd8a60d391fe372fa2d471964953095761849b533f4b1feafa2b`.
- Bundled `mlxl3` (18,413,024 bytes), SHA-256 `0d0a1a45a41fc7c633bdf3b6190755fae7d86bfe882f77067867e38406c08237`.

## Acknowledgements

Thanks to [0xZKnw](https://github.com/0xZKnw) for integration and M5 testing, [Mistral AI](https://huggingface.co/mistralai) for Nano, [turboderp](https://huggingface.co/turboderp) and [Henk0o](https://huggingface.co/Henk0o) for the quantized models, [Rune](https://github.com/anomalyco/rune) for the interface, [pi](https://github.com/earendil-works/pi) for Agent and [Apple MLX](https://github.com/ml-explore/mlx) for inference.
