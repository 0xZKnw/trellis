# Trellis Blood 3.1.0 · build 146

Trellis now runs the workspace, local server, inference engine and EXL3 converter in Blood. Open a project, keep several chats in tabs and follow tool calls in a compact activity view. If a tool encounters a binary file, the agent can continue with the next file.

## Installation and compatibility

[Download the disk image](https://github.com/0xZKnw/trellis/releases/download/blood-v3.1.0/Trellis-Blood-v3.1.0-b146-Apple-Silicon.dmg) for Apple silicon running **macOS 15 or later**. The app is ad hoc signed, without Apple notarization. macOS may block it. Verify the checksum before installing. Read the chat import instructions before your first launch.

You can keep Trellis Desktop 3.0.9 alongside Blood. The [conversation import guide](https://github.com/0xZKnw/trellis/blob/386aa0cdbe9ad3fc44e5caae42c189541a3c967b/docs/MIGRATION.md#import-conversations) explains how to copy your history once. The apps can share model files and keep separate chat histories. Model weights and draft assistants are separate downloads. [Source builds](https://github.com/0xZKnw/trellis/blob/386aa0cdbe9ad3fc44e5caae42c189541a3c967b/docs/BUILD_AND_LICENSES.md) are also available.

This is the stable `blood-v3.1.0` desktop release. It includes engine and server 3.1.0. There is no separate engine update or Windows build in this release. The [previous desktop downloads](https://github.com/0xZKnw/trellis/releases/tag/v3.0.9) remain available.

## What's new

- **Workbench.** Open a folder from the composer, find a command with ⌘K and switch chats with ⌃Tab. Reasoning starts enabled for LFM3, Qwen4, Nano and Muse. Expand the activity view for the full sequence of tool calls. Allowed project tools run automatically. Review **Tools** before granting shell access.
- **Models.** Run compatible LFM3, Qwen4, Cyber-Frost, Mistral 5 Nano and Muse-Glimmer exports. New Muse profiles request maximum context and greedy sampling. DFlash2 uses a matching assistant and defaults to width 15 on Muse. Nano multi-token prediction remains experimental and off by default. See the [model guide](https://github.com/0xZKnw/trellis/blob/77e6357ff664fe38443c7b083fb1235d4b4f6fb9/docs/CLI.md#sharded-text-models).
- **Local development.** Use the bundled CLI, connect an editor through the loopback API or convert LFM3 1.7B BF16 weights in Quantization Studio. The converter uses Metal and Accelerate.

## Fixes

- The agent keeps completed tool results in order and reports recoverable failures on the affected row. It can retry a truncated request once without executing an incomplete batch. Cancellation and revoked permissions take priority.
- Conversation import stops before saving a partial workspace if an attachment cannot be restored. The previous chat file stays intact.
- The bundle now declares the macOS 15 deployment target required by all three executables. Packaging checks that target and the release versions.

## Performance

In [five paired pre-release runs](https://github.com/0xZKnw/trellis/blob/386aa0cdbe9ad3fc44e5caae42c189541a3c967b/docs/research/2026-12-26/nightshift/RESULTS.md) on an Apple M5 with 24 GB on AC power, Muse-Glimmer 1.5 30B EXL3 3 bpw processed 642 input tokens and generated 128 tokens per turn. With TensorOps prefill, median time to first token fell from 14.50 to 4.72 seconds and total time from 32.13 to 22.57 seconds. Median decode speed went from 7.18 to 7.12 tokens/s.

Both runs in each pair used temperature 0, seed 42 and no prefix reuse. The configured limit was 1,048,576 positions. Actual capacity depends on memory. These measurements compare Blood development builds with the same workload. The release DMG has no fresh GPU benchmark.

## Verification and limits

[Build checks](https://github.com/0xZKnw/trellis/actions/runs/52008584434) covered 589 desktop, 101 server, 346 engine and 13 packaging tests. A focused suite of 107 tests passed under each of AddressSanitizer and UndefinedBehaviorSanitizer. Disposable app bundles exercised application and engine updates, relaunch and rollback.

CrossHair confirmed 27 Python contracts. CBMC checked 4,904 properties across 19 harnesses and reached 413 coverage goals. [Scopes and bounds](https://github.com/0xZKnw/trellis/blob/386aa0cdbe9ad3fc44e5caae42c189541a3c967b/tools/proofs/README.md) include a single Muse verification cycle with at most 15 proposals. These checks cover specific properties. They cannot establish correctness for all models or inputs.

The disk image passed checksum and image verification. The mounted copy passed strict code-signature verification and matched all three executables byte for byte. All 30 linked dependencies are system libraries or frameworks. See the [hardware validation report](https://github.com/0xZKnw/trellis/blob/386aa0cdbe9ad3fc44e5caae42c189541a3c967b/docs/research/2026-12-26/nightshift/MORNING_REPORT.md) for previous live tests and limitations.

## Artifacts

Built with Blood 0.0.23 from [`386aa0cdbe9ad3fc44e5caae42c189541a3c967b`](https://github.com/0xZKnw/trellis/tree/386aa0cdbe9ad3fc44e5caae42c189541a3c967b). The last three rows identify executables inside `Trellis Blood.app/Contents/MacOS/`.

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| [`Trellis-Blood-v3.1.0-b146-Apple-Silicon.dmg`](https://github.com/0xZKnw/trellis/releases/download/blood-v3.1.0/Trellis-Blood-v3.1.0-b146-Apple-Silicon.dmg) | 11,968,912 | `df9da838b46d308fd7b4db84e48af2cc4efa94c149ef7460c5982697ef34330c` |
| [`Trellis-Blood-v3.1.0-b146-Apple-Silicon.dmg.sha256`](https://github.com/0xZKnw/trellis/releases/download/blood-v3.1.0/Trellis-Blood-v3.1.0-b146-Apple-Silicon.dmg.sha256) | 110 | `53758633f68085030de7516aaeb49c00451995207e0c6a93e43bde67c51a20fd` |
| `trellis` | 6,395,440 | `e3db16ab7df1f1e0f742e92d5feb75afdf9f76eb5f2c1adf61ed685dde1b710d` |
| `trellis-server` | 1,439,312 | `836ab340d3033124257271b3d67b175a3d29a56919506aad745ee3c6abf65076` |
| `lfm3_blood` | 5,408,592 | `24497a87b9e589950894b272dbde68b8921a2f9cd35d9408a13432d593b3ef01` |

## Acknowledgements

Thanks to [0xZKnw](https://github.com/0xZKnw) for the Blood migration and testing on M5, and to [HENK0O](https://github.com/0xZKnw/trellis/pull/329) for the Muse-Glimmer reference implementation. Thanks to [Anomaly](https://github.com/anomalyco) for Blood, [Liquid AI](https://huggingface.co/LiquidAI) for LFM3, [Honkware](https://huggingface.co/Honkware) for the Muse exports, [turboderp](https://github.com/turboderp-org/exllamav3) for EXL3 and [Pi](https://github.com/earendil-works/pi) for the agent tool design. See [licenses and notices](https://github.com/0xZKnw/trellis/blob/386aa0cdbe9ad3fc44e5caae42c189541a3c967b/docs/BUILD_AND_LICENSES.md#licenses-and-notices).
