# Trellis Desktop 3.1.0 · build 147

Trellis Desktop 3.0.9 can now find and install the new Blood version through Settings → Updates. The app keeps its name, its macOS identity and its place in Applications. Blood now runs the workspace, inference engine, local server and EXL3 converter.

## Which download should I use?

- **Updating 3.0.9** on Apple silicon with macOS 26.2 or later? Use **Settings → Updates**. The app selects the MLXL3 upgrade image automatically.
- **Installing from scratch** on Apple silicon with macOS 15 or later? Choose the smaller Trellis Desktop image.

Both images contain an ad hoc signed app without Apple notarization. macOS may block it. Verify the SHA-256 below first.

[Native download](https://github.com/0xZKnw/trellis/releases/download/v3.1.0/Trellis-Desktop-v3.1.0-b147-arm64.dmg) · [Upgrade from 3.0.9](https://github.com/0xZKnw/trellis/releases/download/v3.1.0/MLXL3-Desktop-v3.1.0-b147-Apple-Silicon.dmg) · [Windows 3.0.9](https://github.com/0xZKnw/trellis/releases/tag/v3.0.9)

## Installation and compatibility

The two images install the same **Trellis Desktop.app**. Install only one. For a manual installation, verify the SHA-256, quit the previous app and drag Trellis Desktop into Applications. Model weights are separate. No Windows update or standalone engine release is included.

The 3.0.9 updater requires a signed MLX runtime and checks its manifest before opening the new app. Only the larger upgrade image includes that exact [3.0.6 runtime](https://github.com/0xZKnw/trellis/releases/tag/engine-v3.0.6). Both images run the native Blood 3.1.0 engine. The standalone `blood-v3.1.0` build 146 used a separate updater and bundle identifier. Use this standard release to move to Trellis Desktop.

**Chat history.** Back up your chats before upgrading. Existing Blood workspaces take priority. The 3.0.9 conversation file stays untouched. For a first import with no existing Blood workspace, install manually and run the following command before opening the new app.

```sh
TRELLIS_IMPORT_RUST_HISTORY=1 "/Applications/Trellis Desktop.app/Contents/MacOS/trellis"
```

## What's new

- **Workbench** keeps drafts in tabs. Open a project folder from the composer, find commands with ⌘K and expand the activity panel for reasoning and tool calls. Allowed project tools run automatically. Review **Tools** before granting shell access.
- **Models** include compatible LFM3, Qwen4, Cyber-Frost, Mistral 5 Nano and Muse-Glimmer exports. New Muse profiles request maximum context and greedy sampling. DFlash2 uses a matching assistant and defaults to width 15 on Muse. Nano multi-token prediction remains experimental and off by default.
- **Local development** includes the `trellis` CLI, a loopback API and conversion of LFM3 1.7B BF16 checkpoints to EXL3 using Metal and Accelerate.

## Fixes

- The standard release tag and dedicated migration asset resolve the incorrect “up to date” result in 3.0.9. The native updater selects the smaller image.
- A failed file read can return a diagnostic to the agent and let it continue. The app preserves completed tool results and discards truncated requests before execution.
- Import stops before saving a partial workspace if an attachment cannot be restored. Package checks compare the deployment target of each native executable with the advertised macOS minimum.

## Performance

In [five paired pre-release runs](https://github.com/0xZKnw/trellis/blob/dc8db352d7d61585bc774ae6321638530f9f13c9/docs/research/2026-12-26/nightshift/RESULTS.md) on an Apple M5 with 24 GB on AC power, Muse-Glimmer 1.5 30B EXL3 3 bpw processed 642 input tokens and generated 128 tokens per turn. With TensorOps prefill, median time to first token fell from 14.50 to 4.72 seconds and total time from 32.13 to 22.57 seconds. Median decode speed went from 7.18 to 7.12 tokens/s.

Both builds used temperature 0, seed 42, no prefix reuse and a limit of 1,048,576 positions. Actual capacity depends on memory. These measurements compare Blood development builds. There is no fresh GPU benchmark for the release images.

## Verification and limits

A test using the original 3.0.9 updater reproduced the missing update with the previous feed. Against the public GitHub release, the same code detected build 147, downloaded the upgrade image and verified its signature, architecture, version, application identity and runtime manifest. The native updater selected the smaller image and correctly reported no update when already on 3.1.0. Both mounted images passed integrity checks.

35 focused desktop tests and 17 packaging tests passed locally. Both downloads were built with the macOS 27.2 SDK. The [first CI build](https://github.com/0xZKnw/trellis/actions/runs/52012763073) exposed a missing Apple11 enum on SDK 26. [PR #333](https://github.com/0xZKnw/trellis/pull/333) restores the SDK 26 fallback and tests the device family mapping without a physical GPU. The [PR checks](https://github.com/0xZKnw/trellis/pull/333/checks) include model-free tests, installer probes, rollback and [bounded checks](https://github.com/0xZKnw/trellis/blob/dc8db352d7d61585bc774ae6321638530f9f13c9/tools/proofs/README.md). These checks cover selected properties only.

## Artifacts

Built with Blood 0.0.23 from [`dc8db352d7d61585bc774ae6321638530f9f13c9`](https://github.com/0xZKnw/trellis/tree/dc8db352d7d61585bc774ae6321638530f9f13c9). The last three rows identify executables from the native image. The compatibility image has a separately signed app envelope.

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| [`Trellis-Desktop-v3.1.0-b147-arm64.dmg`](https://github.com/0xZKnw/trellis/releases/download/v3.1.0/Trellis-Desktop-v3.1.0-b147-arm64.dmg) | 11,982,727 | `8d5176985d8cdffafd901756146a76a678b6b8275b4b64fba3516dea52aba278` |
| [`Trellis-Desktop-v3.1.0-b147-arm64.dmg.sha256`](https://github.com/0xZKnw/trellis/releases/download/v3.1.0/Trellis-Desktop-v3.1.0-b147-arm64.dmg.sha256) | 104 | `ac80a6b9f12c210b8c1c2216cc128667dc8808b660ff13d97d679f73b5f41255` |
| [`MLXL3-Desktop-v3.1.0-b147-Apple-Silicon.dmg`](https://github.com/0xZKnw/trellis/releases/download/v3.1.0/MLXL3-Desktop-v3.1.0-b147-Apple-Silicon.dmg) | 95,374,468 | `9e3ac7ab6227d2ca19bd76164052b3d8685c53616017769cf9fa8612f5a2842f` |
| [`MLXL3-Desktop-v3.1.0-b147-Apple-Silicon.dmg.sha256`](https://github.com/0xZKnw/trellis/releases/download/v3.1.0/MLXL3-Desktop-v3.1.0-b147-Apple-Silicon.dmg.sha256) | 110 | `34e00dea0196ef62b7fdc35cc9e1d0971b1eaa0d50cb53d8770ffac8647f686d` |
| `MLXL3Studio` | 6,395,424 | `2e7cc5aa64997bde88daca036785442cc6ae859166230683a20df5cddea94eab` |
| `lfm3_blood` | 5,408,592 | `14273885cbed25df05c97f064a3606503b139a95a9baa6396110048a8bd48b99` |
| `trellis-server` | 1,439,312 | `6b168caf8e18722c5223d8a5626d2a1d3175191e1554a0e00741e9c2f77af466` |

## Acknowledgements

Thanks to [0xZKnw](https://github.com/0xZKnw) for integration and testing on M5, [HENK0O](https://github.com/0xZKnw/trellis/pull/329) for the Muse-Glimmer reference, [Anomaly](https://github.com/anomalyco) for Blood, [Liquid AI](https://huggingface.co/LiquidAI) for LFM3, [Honkware](https://huggingface.co/Honkware) for the Muse exports, [turboderp](https://github.com/turboderp-org/exllamav3) for EXL3, [Pi](https://github.com/earendil-works/pi) for the agent tools and [Apple MLX](https://github.com/ml-explore/mlx) for the legacy runtime. See [licenses and notices](https://github.com/0xZKnw/trellis/blob/dc8db352d7d61585bc774ae6321638530f9f13c9/docs/BUILD_AND_LICENSES.md#licenses-and-notices).
