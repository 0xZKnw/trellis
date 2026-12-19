# Trellis Engine 3.0.3

**Mistral 5 Nano reuses context after tool calls on both turboderp EXL3-SC models.** Compatible M5 Macs also get faster long prompts and grouped decoding for 2.60 bpw.

## What changed

- The bridge saves a matching prefix in the loaded model, including in sequential mode. It checks token IDs, attention mode and prompt processing mode before reuse. An edited prompt can fall back to an earlier checkpoint. Reloading the model clears the cache.
- With the published SC layouts and compatible M5 Metal operations, prompts over 2,048 tokens use blocks of 128 by default. Shorter prompts stay sequential. Block processing changes the order of floating-point operations and can change the answer.
- On M5 Macs with at least 24 GiB and the default decoding settings, the engine groups the ten selected experts per layer for 2.60 bpw as well as 2.12 bpw. A new Metal kernel reads the fractional 2.5-bit weights. The grouped decoder can also keep experts from the end of a prompt for the first generated tokens.

## Fixes

- The bridge reports `cached_prompt_tokens` and `evaluated_prompt_tokens` separately. Prompt throughput counts only newly evaluated tokens.
- The 2.60 bpw grouped path reserves 568,852,480 bytes before a step to accommodate a fully cold set of experts. The engine budget remains 12 GB.

## Performance and trade-offs

These are separate development tests on an M5 Mac with 24 GiB, MLX 0.32.2 and AC power. Times to first token exclude model loading.

- **[SC 2.60 decoding](https://github.com/0xZKnw/trellis/blob/dce79a8dcfdbc8454f1f849dfe3e85eb4a692635/docs/modeles/nemochonk.md): 4.50 → 13.52 tokens/s** with grouped projections. Median time to first token fell from 6.99 to 2.49 seconds. Peak process memory rose from 3.25 to 7.30 GB. One French CLI prompt used 26 input and 64 output tokens, with thinking and MTP off. Each build had one warm-up and six measured runs in three ABBA sequences. All 12 outputs matched in text and token IDs. These timings precede the final memory guard adjustment.
- **[SC 2.12 long prompt](https://github.com/0xZKnw/trellis/blob/dce79a8dcfdbc8454f1f849dfe3e85eb4a692635/docs/performance/general/nano-sc-prefill-20261219.md): 186.76 seconds sequentially, 24.27 and 23.91 seconds with blocks** to the first token of a synthetic 4,251-token request. This pilot had one sequential run and two block runs, with uncontrolled file caching. After a simulated tool result, the bridge reused 4,224 of 4,270 tokens and evaluated 46. The pilot preceded the grouped prompt-tail change. Its incremental speedup and the long-prompt speedup on 2.60 remain unmeasured.

## Installation and compatibility

On Apple Silicon with macOS 26.2 or newer, open **Settings → Updates → Search** and reload the model. [Desktop 3.0.6](https://github.com/0xZKnw/trellis/releases/tag/v3.0.6) includes this engine. Existing Henk0o downloads remain usable. The changes above apply to turboderp [2.12 bpw](https://huggingface.co/turboderp/NemoChonk-Nano-95B-A7B-Preview-exl3/tree/df4cf9ec9e3922fc3b4ec87c92054971679649f3) and [2.60 bpw](https://huggingface.co/turboderp/NemoChonk-Nano-95B-A7B-Preview-exl3/tree/e92fe3db7ecb052d952d619c8f533dbe530f6a40).

SC remains experimental and text only. Leave `MLXL3_NEMO_MTP_HEAD` unset. Set `TRELLIS_NANO_BLOCK=0` to keep sequential prompt processing with prefix reuse, or `MLXL3_NEMO_DECODE=reference` for individual projections. Forcing blocks on short prompts can interfere with tool calls.

## Verification and limits

The extracted archive passed the macOS updater’s installation, relocation, execution and fallback checks. The runtime identified itself as 3.0.3 with MLX and chat enabled. All four runtime files matched the manifest hashes.

The local MLX/chat library, binary and Nano CLI suites passed 1,084 tests with 580 ignored by default. The packaged CLI and streaming bridge matched their reference replies on both SC exports. On the mounted Desktop image, each export requested `read` on `key.txt`, reused 4,224 tokens and returned `CEDAR-42`. The bundled runtime matched the extracted archive byte for byte.

On the short test, grouped and individual decoding matched all 262,144 finite logits bit for bit at 89 positions on each SC model, plus internal states at five positions. Both 2.60 paths needed the same FP32 retry at position 49. The separate comparison of block and sequential prompt processing showed numerical differences. The full 131,072-token context was not tested.

## Artifacts

- Source [`dce79a8dcfdbc8454f1f849dfe3e85eb4a692635`](https://github.com/0xZKnw/trellis/commit/dce79a8dcfdbc8454f1f849dfe3e85eb4a692635), tag `engine-v3.0.3`.
- `MLXL3-Engine-v3.0.3-arm64.tar.gz` (70,587,973 bytes), SHA-256 `668454ef358972a9f92847e3caf749c6196c3c90303451bcb48aecff2da6ac80`.
- `mlxl3` (18,299,632 bytes), SHA-256 `0c3ef9decdd512f56f771dc6f424f8cd86347b84b982c79a12ed3046dd4d19af`.

## Acknowledgements

Thanks to [0xZKnw](https://github.com/0xZKnw) for the engine changes and Mac testing, [Mistral AI](https://huggingface.co/mistralai) for Nano, [turboderp](https://huggingface.co/turboderp) for EXL3 and both SC exports, [Henk0o](https://huggingface.co/Henk0o) for the MCG checkpoint used in regression tests and [Apple MLX](https://github.com/ml-explore/mlx) for Apple Silicon inference.
