# Trellis Desktop 3.0.6 · build 142

**Mistral 5 Nano reuses context after Agent tool calls.** The included [Engine 3.0.3](https://github.com/0xZKnw/trellis/releases/tag/engine-v3.0.3) also speeds up long prompts and 2.60 bpw replies on compatible M5 Macs.

## Chat and Agent

- Both turboderp SC versions can reuse the unchanged beginning of a conversation while the model remains loaded. If you edit an earlier message, the engine checks which tokens still match. Reloading the model clears this cache.
- Compatible M5 Macs process prompts longer than 2,048 tokens in blocks of 128. Shorter prompts keep the sequential path. Block processing can change the answer. To use sequential processing for all prompts, set `TRELLIS_NANO_BLOCK=0` before launch. Prefix reuse still works.
- On M5 Macs with at least 24 GiB, the default decoder now groups experts for 2.60 bpw as well as 2.12 bpw. This uses more memory. Set `MLXL3_NEMO_DECODE=reference` before launch to use individual projections.

## Fixes

The Mac engine now distinguishes cached tokens from newly processed tokens when reporting prompt speed. It also reserves more space for the larger 2.60 bpw weights before each decoding step.

## Performance

In separate engine tests on an M5 Mac with 24 GiB, MLX 0.32.2 and AC power:

- **SC 2.60 bpw:** median generation rose from **4.50 to 13.52 tokens/s**. Peak process memory rose from 3.25 to 7.30 GB. The CLI test used one 26-token prompt, 64 output tokens, thinking off, one warm-up per build and six runs per build in alternating order. All 12 replies matched. The final memory guard was adjusted after this test.
- **SC 2.12 bpw:** a [4,251-token test](https://github.com/0xZKnw/trellis/blob/dce79a8dcfdbc8454f1f849dfe3e85eb4a692635/docs/performance/general/nano-sc-prefill-20261219.md) reached the first token in **24.27 and 23.91 seconds** with blocks, compared with one sequential run of **186.76 seconds**, excluding model loading. After a simulated file read, the engine reused 4,224 of 4,270 tokens. Only 46 needed processing.

These development tests cover two specific prompts. They do not measure the Desktop window, an entire Agent session or the additional effect of grouping the last few prompt tokens.

## Installation and compatibility

Use **Settings → Updates → Search** or [download the Apple Silicon DMG](https://github.com/0xZKnw/trellis/releases/download/v3.0.6/MLXL3-Desktop-v3.0.6-b142-Apple-Silicon.dmg). The Mac app requires macOS 26.2 or newer. It is ad-hoc signed and not notarized. The [Windows x64 installer](https://github.com/0xZKnw/trellis/releases/download/v3.0.6/MLXL3-Desktop-v3.0.6-Windows-x64-setup.exe) uses a separate runtime. These Nano changes apply to Mac.

Under **Models → Hugging Face → Recommended → Mistral → Mistral 5 Nano**, 2.12 bpw remains the default. Choose `sc_2.60bpw` under **Version** for the higher-precision export. Existing Henk0o models stay available. SC is experimental and supports text only, without images or MTP.

## Verification and limits

The local Rune suite passed 383 tests with 35 ignored by default. On the mounted DMG, both SC exports issued the expected file-read request and returned the exact simulated file contents. The bundled engine matched the standalone archive byte for byte.

Three integration tests ran separately on an M5 Mac. Chat produced thinking and a final reply with both SC 2.12 and Henk0o 2.045 bpw. In a five-turn Agent session, the bundled pi 1.8.0 and SC 2.12 read and edited a temporary file. The test verified the edit on disk and completed the last turn with thinking off. The Agent fixture supplied the SC checkpoint directly and used the MCG family setting in Rune. It did not exercise the model picker. Finder launch and Windows inference were not tested.

The long-prompt test used a synthetic project file list. The full 131,072-token context was not tested. If a reply stops during thinking, raise the output limit or choose **No thinking**.

The [Windows packaging workflow](https://github.com/0xZKnw/trellis/actions/runs/50514787081) passed all four jobs. The downloaded installer matched both the checksum file and GitHub’s SHA-256 digest.

## Artifacts

- Source [`dce79a8dcfdbc8454f1f849dfe3e85eb4a692635`](https://github.com/0xZKnw/trellis/commit/dce79a8dcfdbc8454f1f849dfe3e85eb4a692635), tag `v3.0.6`.
- `mlxl3` (18,299,632 bytes), SHA-256 `0c3ef9decdd512f56f771dc6f424f8cd86347b84b982c79a12ed3046dd4d19af`.
- `MLXL3-Desktop-v3.0.6-b142-Apple-Silicon.dmg` (165,525,494 bytes), SHA-256 `1ad3393f9eef7d00209543951735672b8d9dde90da4024dc39df47894045829b`.
- `MLXL3-Desktop-v3.0.6-b142-Apple-Silicon.dmg.sha256` (110 bytes), SHA-256 `80a66dabf561616e2fd3a7f090e182de2b9f5fc19a7e970b25e820670f756178`.
- `MLXL3-Desktop-v3.0.6-Windows-x64-setup.exe` (26,014,063 bytes), SHA-256 `a561fc8ef4589148097444fb3c92c857e44e8b51b03b4adbdfe16857edef7a56`.
- `MLXL3-Desktop-v3.0.6-Windows-x64-setup.exe.sha256` (108 bytes), SHA-256 `0330dce4bec6c1191b0063e15f2d10df079ea597dca8a4152900f5e715378fc0`.

## Acknowledgements

Thanks to [0xZKnw](https://github.com/0xZKnw) for integration and testing, [Mistral AI](https://huggingface.co/mistralai) for Nano, [turboderp](https://huggingface.co/turboderp) and [Henk0o](https://huggingface.co/Henk0o) for the quantized models, [Rune](https://github.com/anomalyco/rune) for the interface, [pi](https://github.com/earendil-works/pi) for Agent and [Apple MLX](https://github.com/ml-explore/mlx) for inference.
