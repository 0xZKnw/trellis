# Trellis Engine 3.0.2

**Mistral 5 Nano now runs with turboderp’s EXL3-SC weights.** Choose 2.12 bpw for faster decoding on a supported M5 Mac or 2.60 bpw for the higher-precision export. Existing Henk0o models continue to work.

## What changed

- The model browser, command line and Desktop bridge recognize the two text checkpoints. On M5 Macs with at least 24 GiB of memory, default settings enable grouped decoding for the published 2.12 bpw layout. The engine reads each missing expert’s weights and scales together and keeps recently used experts in memory. The 2.60 bpw model uses individual projections.
- For Henk0o MCG conversations, the bridge can reuse an earlier 2,048-token prefix when a new branch no longer matches the latest complete block. It checks token IDs and attention mode before reuse. Partial blocks are recomputed. The experimental `MLXL3_NEMO_PIPELINE=warm` setting can carry expert weights from prompt processing into decoding with 32 slots. It remains off by default.

## Installation and compatibility

On Apple Silicon with macOS 26.2 or newer, use **Settings → Updates → Search** and reload your model. [Desktop 3.0.5](https://github.com/0xZKnw/trellis/releases/tag/v3.0.5) includes this engine and the updated model recommendation. For CLI use, download [2.12 bpw](https://huggingface.co/turboderp/NemoChonk-Nano-95B-A7B-Preview-exl3/tree/df4cf9ec9e3922fc3b4ec87c92054971679649f3) or [2.60 bpw](https://huggingface.co/turboderp/NemoChonk-Nano-95B-A7B-Preview-exl3/tree/e92fe3db7ecb052d952d619c8f533dbe530f6a40), then run `trellis nemo /path/to/snapshot -p "Hello" -n 64`.

SC support is experimental and text only. Prompt processing is sequential, with no block reuse or MTP. Leave `TRELLIS_NANO_BLOCK` and `MLXL3_NEMO_MTP_HEAD` unset. Set `MLXL3_NEMO_DECODE=reference` to use individual projections on 2.12 bpw.

## Performance and limits

In a [development comparison](https://github.com/0xZKnw/trellis/blob/3cab5e5aa11d4d021cb09d6d09177464c24b89ab/docs/modeles/nemochonk.md), grouped decoding reached a median **20.55 tokens/s**, up from **6.78** with individual projections on the same SC 2.12 checkpoint. Median time to first token after loading fell from 4.83 to 1.73 seconds. Peak process memory rose from 3.15 to 6.42 GB.

The test ran on an M5 Mac with 24 GiB, on battery, using MLX 0.32.2. Each build had one warm-up and six measured CLI runs in three ABBA sequences. The French prompt used 26 input tokens and 64 output tokens with thinking off. All 12 outputs matched in text and token IDs. A separate numerical check matched all 262,144 finite logits bit for bit at 89 positions and sampled internal states at five positions. These results cover one short prompt. They do not measure an upgrade from Engine 3.0.1, long conversations or tool use.

## Verification

The local MLX/chat Rust library, engine binary and Nano CLI suites passed 1,078 tests with 574 ignored. A Kani check covered the six reads for each of the ten expert slots and rejected out-of-range slots. It checks CPU offsets and bounds only. GPU execution and file I/O were tested separately.

The extracted archive passed the macOS updater’s installation, relocation, execution and fallback checks. Both SC models matched their reference replies through the CLI and the streaming bridge. The 2.12 bpw model also matched the 64 token IDs and text from the longer CLI check. The runtime matched the mounted Desktop DMG byte for byte. In a separate five-turn Henk0o Agent test, pi read and edited a temporary file and returned a final reply with thinking disabled.

## Artifacts

- Source [`3cab5e5aa11d4d021cb09d6d09177464c24b89ab`](https://github.com/0xZKnw/trellis/commit/3cab5e5aa11d4d021cb09d6d09177464c24b89ab), tag `engine-v3.0.2`.
- `MLXL3-Engine-v3.0.2-arm64.tar.gz` (70,580,590 bytes), SHA-256 `cf7bc2fa7869bbdf239143fc08359b85404a5afe0c496d32b6a38beaf7385094`.
- `mlxl3` (18,284,256 bytes), SHA-256 `846ccfb39582211469c55a6286e255b59dcfe9961e8c2d1f4bc30805277d7781`.

## Acknowledgements

Thanks to [0xZKnw](https://github.com/0xZKnw) for the engine changes and Mac testing, [Mistral AI](https://huggingface.co/mistralai) for Nano, [turboderp](https://huggingface.co/turboderp) for the SC exports and EXL3, [Henk0o](https://huggingface.co/Henk0o) for the MCG checkpoint and [Apple MLX](https://github.com/ml-explore/mlx) for Apple Silicon inference.
