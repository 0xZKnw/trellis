# Trellis Engine 3.0.4

Mistral 5 Nano SC now groups more work into each Metal dispatch on M5. At 2.12 bpw, the engine can also prepare the next GPU operations while it reads expert weights. The router still selects ten experts per layer. SC generates one token at a time with speculative decoding disabled.

## What changed

- Both [2.12 bpw](https://huggingface.co/turboderp/NemoChonk-Nano-95B-A7B-Preview-exl3/tree/df4cf9ec9e3922fc3b4ec87c92054971679649f3) and [2.60 bpw](https://huggingface.co/turboderp/NemoChonk-Nano-95B-A7B-Preview-exl3/tree/e92fe3db7ecb052d952d619c8f533dbe530f6a40) use specialized projection, recurrent state and residual kernels. Each projection retains its own scales.
- At 2.12 bpw, each missing expert’s two projections share one contiguous read. A Metal event holds dependent work until the read finishes. The engine reuses a prepared MLX operation only when the stream, shapes, types and dispatch dimensions match. Every call binds the current inputs.

## Error handling

If a read fails, the worker clears the buffers before releasing the GPU. The engine reports the error and keeps the failed batch out of the expert cache.

## Performance

On a 24 GiB Apple M5, the packaged engine decoded Mistral 5 Nano SC 2.12 bpw at **22.64 tokens/s**, up **11.9%** from 20.23 tokens/s on the fixed local reference. All six pairs favored 3.0.4.

| Metric | Local reference | Engine 3.0.4 |
|---|---:|---:|
| Median time to first token after loading | 1.892 s | 1.593 s |
| Median model load | 2.837 s | 2.808 s |
| Maximum process footprint | 6.418 GB | 6.283 GB |
| Maximum MLX allocation | 6.128 GB | 6.004 GB |

The CLI ran on AC power with macOS 27.2, MLX 0.32.2 and a 12 GB budget. One warm-up per binary preceded three rounds in reference, release, release, reference order. Each run used the same 26-token French prompt and produced the same 64 token IDs and text. Decode speed covers the 63 intervals after the first token. All speculative counters were zero. First-to-last drift was −0.72% and +0.12%, respectively. Four profiling runs were excluded from timing.

The reference was the local build used to qualify the previous Nano changes (`a0f0d1497d72-dirty`, SHA-256 `3bda7a8ee91cefa825659e9f9331e6334f914c0ba85f1b4e143deab3baf7e570`). This comparison covers the combined changes on one prompt. It does not measure the published 3.0.3 archive, other models or 2.60 bpw throughput.

## Installation and compatibility

[Desktop 3.0.7](https://github.com/0xZKnw/trellis/releases/tag/v3.0.7) includes this engine. On Apple Silicon with macOS 26.2 or newer, use **Settings → Updates → Search** and reload your model. Existing Henk0o downloads remain usable.

The new path activates automatically on compatible M5 Macs with at least 24 GiB of unified memory, all 28 packed expert layers and default decoding settings. The 12 GB engine budget and adaptive cache policy are unchanged. SC remains experimental and text only. Leave `MLXL3_NEMO_MTP_HEAD` unset. Use `MLXL3_NEMO_DECODE=reference` for individual projections or `TRELLIS_NANO_BLOCK=0` for sequential prompt processing.

## Verification and limits

On an M5, both SC exports and Henk0o 2.045 bpw matched individual expert evaluation bit for bit across 89 positions, each with 262,144 finite logits. The tests also compared 313 projection plans and checked model states at five positions per checkpoint. The 2.12 bpw test injected a failed read and verified that the cache stayed empty before a successful retry.

The packaged CLI and streaming bridge matched their reference replies on all three checkpoints. Both SC exports called `read` and returned `CEDAR-42` after the tool response. They reused 128 of 259 prompt tokens in the short case and 4,224 of 4,270 in the long case.

The extracted archive passed the macOS updater’s isolated installation, relocation, launch and fallback checks. All four files matched the manifest. The local MLX/chat library, binary and Nano CLI suites passed 1,089 tests, with 582 ignored by default.

Kani checked 18 Nano harnesses on CPU, including the ten-expert read plan. CBMC checked 24 indexing properties. The C++ worker passed address, undefined-behavior and thread sanitizer tests. CBMC could not parse the C++ standard library for the worker and operation reuse tests. These checks do not prove GPU synchronization or model accuracy.

## Artifacts

- Source [`c97b2ccbc153038042053cbf282de0e82acf2cb0`](https://github.com/0xZKnw/trellis/commit/c97b2ccbc153038042053cbf282de0e82acf2cb0), tag `engine-v3.0.4`.
- [MLXL3-Engine-v3.0.4-arm64.tar.gz](https://github.com/0xZKnw/trellis/releases/download/engine-v3.0.4/MLXL3-Engine-v3.0.4-arm64.tar.gz) (70,633,277 bytes), SHA-256 `40c818d7b3e596ac3a58f2141c072a2370fd165c80c9ccfe41169662edfc8fb0`.
- `mlxl3` inside the archive (18,413,024 bytes), SHA-256 `0d0a1a45a41fc7c633bdf3b6190755fae7d86bfe882f77067867e38406c08237`.

## Acknowledgements

Thanks to [0xZKnw](https://github.com/0xZKnw) for integration and M5 testing, [Mistral AI](https://huggingface.co/mistralai) for Nano, [turboderp](https://huggingface.co/turboderp) for EXL3 and both SC exports, [Henk0o](https://huggingface.co/Henk0o) for the MCG regression checkpoint and [Apple MLX](https://github.com/ml-explore/mlx) for Apple Silicon inference.
