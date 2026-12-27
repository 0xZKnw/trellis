# Trellis Desktop 3.1.3 · build 150

LFM3, Qwen4, Mistral 5 Nano and Muse started answering sooner on our M5 tests. Muse can now sample with DFlash2, and Desktop redraws less often while Pi waits for output.

On Apple silicon, open **Settings → Updates** or [download the native Mac image](https://github.com/0xZKnw/trellis/releases/download/v3.1.3/Trellis-Desktop-v3.1.3-b150-arm64.dmg). Desktop includes Blood Engine 3.1.3, the CLI, the server and Pi 1.8.0. You only need the Desktop update to get all four.

Back up your chats before upgrading. Keep your existing model weights, assistants and settings. The release includes two disk images so the 3.0.9 updater can migrate older Mac installs.

## What's new

- **Muse.** Keep the matching assistant loaded when changing sampling settings. Try seven proposals for sampled text. The default width remains 15. Existing preferences take precedence.
- **LFM3, Qwen4 and Nano.** LFM3 verifies short draft batches with less work. Qwen4 prepares its prediction cache in batches. Nano can reuse a matching prefix on shorter follow-up turns. When too few predictions are accepted, Qwen4 can shorten a sampled draft and Nano can stop speculating for the turn.
- **Desktop and agent tools.** Pi output wakes the app when it arrives. Active operations share a timer. Local model discovery reads shard indexes incrementally, and search tools scan long UTF-8 lines in bounded chunks.

## Fixes

- The performance panel associates timing and accepted proposals with the final assistant reply after a summary or tool call.
- Desktop preserves the process exit details when an engine closes its output pipe first.
- LFM3 handles draft projections with an eight-column tail. Nano checks cache writes at the end of the available buffer.

## Performance

These are median rates in tokens per second on one **Apple M5 with 24 GB**, macOS 27.2, on AC power. We ran two warmed pairs in opposite orders per workload using the same mode, weights and generated length. The comparison is between [3.1.2](https://github.com/0xZKnw/trellis/tree/5e4273ac9b8717257ea4550ffe69a818df7a9145) and the signed development build with the changes in this release, before the version bump. The bridge ran without a window, using greedy decoding and a context of 2,048 tokens except for LFM3 at 8,192.

| Model and mode | Prompt / output tokens | Prefill | Decode | Time to first token |
| --- | ---: | ---: | ---: | ---: |
| LFM3 1.7B v2, 5 bpw, ordinary text | 512 / 128 | 2,184.5 → 2,828.6 | 100.2 → 100.5 | 235 → 182 ms |
| Qwen4 35B-A3B v3, 12 GB, MTP ×1, text | 523 / 64 | 282.6 → 348.9 | 38.5 → 41.6 | 1,856 → 1,504 ms |
| Mistral 5 Nano 95B-A7B, WynnD QAD 2.12 bpw, MTP ×2, code | 324 / 64 | 86.0 → 110.1 | 21.9 → 25.6 | 3,769 → 2,944 ms |
| Muse Glimmer 1.5 30B, 3 bpw, ordinary text | 650 / 32 | 138.4 → 193.3 | 7.3 → 7.4 | 4,696 → 3,363 ms |

In a separate Muse conversation at temperature 0.7, enabling the assistant at width seven on the same build took a 101-token code answer from **14.55 to 5.64 seconds**. Two French replies took **5.42 and 13.33 seconds**, down from 10.43 and 23.88. All 342 response tokens matched. The assistant used about 1.4 GB of additional memory in the paired synthetic tests. Low acceptance can slow down generation. MTP is optional and Nano MTP remains experimental and off by default.

In a separate offscreen Desktop test with Pi, the app drew 32–72% fewer frames than an earlier development build. On warm turns the measured decode rate ranged from 3.6% below to 1.3% above a direct replay of the same requests. The whole turn still took an extra 0.21–0.43 seconds. This test used an intermediate engine and did not measure power or the final DMG on a visible display. See the [measurements, protocols and regressions](https://github.com/0xZKnw/trellis/blob/v3.1.3/docs/research/2026-12-27/resultats-m5.md).

## Installation and compatibility

For manual installation, [verify the checksum](https://github.com/0xZKnw/trellis/blob/v3.1.3/docs/MIGRATION.md#verify-the-download), quit Trellis and drag **Trellis Desktop.app** into Applications. Choose one image. Both apps use ad hoc signatures, both disk images are unsigned and Apple has not notarized this release. macOS may block the first launch.

- New installs and Desktop 3.1.0 through 3.1.2 use the **native image** on Apple silicon with macOS 15 or later. Standalone Blood build 146 users can install it manually.
- Desktop 3.0.9 on Apple silicon with macOS 26.2 or later selects the [migration image](https://github.com/0xZKnw/trellis/releases/download/v3.1.3/MLXL3-Desktop-v3.1.3-b150-Apple-Silicon.dmg). It includes the [legacy 3.0.6 runtime](https://github.com/0xZKnw/trellis/releases/tag/engine-v3.0.6) for the older updater.
- Model weights and assistants are separate. Hardware and memory requirements vary by model. [Windows remains on 3.0.9](https://github.com/0xZKnw/trellis/releases/tag/v3.0.9).

## Verification and limits

[Build source](https://github.com/0xZKnw/trellis/tree/68ad2754c0b2684c30a113f65d4ab2d2fc48a360) `68ad2754c0b2684c30a113f65d4ab2d2fc48a360` with Blood 0.0.24. Subsequent commits add documentation and evidence. [All seven source CI jobs passed](https://github.com/0xZKnw/trellis/actions/runs/52099142885). The suites passed 695 Desktop, 107 server, 382 engine and 182 Python tests. The Desktop sanitizer selection passed 114 tests each under ASan and UBSan.

Both images passed read-only mount, resource, signature and architecture checks. Temporary macOS installs exercised relaunch, rollback and engine selection. The packaged CLI and server passed registration, conversion, shutdown and local API tests. The released engine reproduced all 840,512 finite scores at the four tested prefixes bit for bit. These checks cover selected checkpoints and inputs. Only the standard Qwen4 model was run. See the [package validation record](https://github.com/0xZKnw/trellis/blob/v3.1.3/docs/research/2026-12-27/desktop-engine-313.md) for the test boundaries and remaining lint warnings.

## Artifacts

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| `Trellis-Desktop-v3.1.3-b150-arm64.dmg` | 60,948,608 | `77e0e67bfa506ea86d57e7f0eb3fc2189db642629f0ee7c5d0714fd81075bd05` |
| `Trellis-Desktop-v3.1.3-b150-arm64.dmg.sha256` | 104 | `82b1201fb237e7d12985bea58ae6c5a257c1e580c4acda7aadf3eff09c5e595c` |
| `MLXL3-Desktop-v3.1.3-b150-Apple-Silicon.dmg` | 142,012,766 | `e32759ab4d107c3d7ac78cf61a4d86a9b3dd928a8a01ca0ea01dd42d7a6dac7b` |
| `MLXL3-Desktop-v3.1.3-b150-Apple-Silicon.dmg.sha256` | 110 | `d5b7e28291720aaa8b5bd3aaa20096d15ced4238ffa1e9aff168a628fb1c7186` |

### Executables in the native image

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| `MLXL3Studio` | 6,494,448 | `10b035b7cdce6c6fea82f993eb4e22be93502bd2d9a1e717c2a4f9324b85bc4b` |
| `lfm3_blood` | 5,310,080 | `828d2432d59981e3ca75e0d01217f66ae70acbf2f6bdc9fd4edfa1e1cb04d5ea` |
| `trellis-server` | 1,406,528 | `c077e205830cd1fd1bdd2ed41dcb08ec63bf6ac7df2f8695d0f2baaf3df260ef` |
| `pi` | 103,038,528 | `e14723c0a78c91204762d56dc53fdbc29d2517481c1c23aec38115295ed4a0c0` |

## Acknowledgements

Thanks to [0xZKnw](https://github.com/0xZKnw) for [Desktop scheduling](https://github.com/0xZKnw/trellis/commit/d06656280eb387aaa430c5a8b15c3ad4cdc5b105), [reply statistics](https://github.com/0xZKnw/trellis/commit/354753f28faa4f018932bd72e634a4867dc0c989) and the model work. Thanks to [Anomaly](https://github.com/anomalyco) for Blood and [Rune](https://github.com/anomalyco/rune), [Earendil Works](https://github.com/earendil-works/pi) for Pi and the [MLX team](https://github.com/ml-explore/mlx) for Metal research and the runtime used during migration.

[Full comparison](https://github.com/0xZKnw/trellis/compare/v3.1.2...v3.1.3) · [Standalone engine](https://github.com/0xZKnw/trellis/releases/tag/blood-engine-v3.1.3) · [Licenses and notices](https://github.com/0xZKnw/trellis/blob/v3.1.3/docs/BUILD_AND_LICENSES.md#licenses-and-notices)
