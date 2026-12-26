# Trellis Desktop 3.1.1 · build 148

Trellis now brings your previous chats into the workspace automatically, including when you already have conversations in the new app. You can start a task in an empty folder, attach files with the macOS picker and follow several tool calls in a single turn.

On Apple silicon, open **Settings → Updates** in Desktop 3.1.0 or 3.0.9. For a fresh install, choose the [native Mac download](https://github.com/0xZKnw/trellis/releases/download/v3.1.1/Trellis-Desktop-v3.1.1-b148-arm64.dmg).

## What's new

- **Chat history.** Trellis adds missing conversations from Desktop 3.0.9 and the Rune prototype. It preserves current drafts, selections and deletions. The original files stay intact. Only previously authorized folders can reconnect to a project. Shell permissions and private agent sessions stay in their original profiles.
- **Project navigation.** Click **+** beside **Projects** to choose a folder, beside a project to start a task there, or beside **Recent** to start in a new private folder. Use the eject button next to the model to unload it.
- **Agent sessions.** Bundled Pi 1.8.0 manages session history and context compaction through a private local server. A single model reply now counts as one tool round. Trellis can execute up to eight calls per reply and reports each excess call separately. After the last round, Pi asks for a final answer with tools disabled.
- **Context and sampling.** Replies can use the space left after the prompt. **Apply recommended settings** restores the selected model's sampling defaults where available. **Use maximum** stages a context change until you choose **Apply and reload**.

## Fixes

- The window remembers its size and position. The inspector floats over narrow conversations and docks in wider windows.
- A failed file operation stays visible alongside successful results. The model can correct its next request without repeating the entire batch.
- The Metal build now checks the SDK before using the Apple11 device family constant. This restores compilation with SDK 26.

## Installation and compatibility

Back up your workspace before updating. For manual installation, verify the SHA-256 below, quit Trellis and drag **Trellis Desktop.app** into Applications. The app is signed ad hoc and has no Apple notarization. macOS may block the first launch. Model weights are separate.

- **Desktop 3.1.0 and new installations** use the native image on Apple silicon with macOS 15 or later.
- **Desktop 3.0.9** selects the [upgrade image](https://github.com/0xZKnw/trellis/releases/download/v3.1.1/MLXL3-Desktop-v3.1.1-b148-Apple-Silicon.dmg) on macOS 26.2 or later. It includes the legacy [3.0.6 runtime](https://github.com/0xZKnw/trellis/releases/tag/engine-v3.0.6) required by that updater. Both images run the bundled Blood engine 3.1.1. Install only one.
- **Standalone Blood build 146** users should install the native image manually. [Windows remains on 3.0.9](https://github.com/0xZKnw/trellis/releases/tag/v3.0.9). This release has no standalone engine update.

Set `TRELLIS_IMPORT_RUST_HISTORY=0` before launch to disable automatic history import. Review **Agent → Configure tools** before opening an unfamiliar project. Allowed tools run automatically, and shell commands run with your macOS account's permissions.

## Performance

Pi ships inside the app, increasing the native download from 12.0 MB to 60.9 MB. No separate Node.js installation is required. This release has no new inference speed or memory measurements.

## Verification and limits

Local checks passed for 617 desktop tests, 106 server tests and 346 engine tests, plus 17 packaging tests. All 11 updater tests passed with memory guards, AddressSanitizer and UndefinedBehaviorSanitizer in separate runs. The bundled Pi client completed a session against a test model. The local HTTP test completed 36 requests without unexpected failures.

Both DMGs passed checksum and read-only mount checks. The apps inside passed arm64, ad hoc signature and payload checks. The DMG containers are unsigned. Disposable LaunchServices tests covered app and engine installation, relaunch and rollback.

With the uploaded files and a simulated release feed, 3.0.9 accepted the migration image, 3.1.0 selected the native image and 3.1.1 offered no update. All 24 ordinary legacy updater tests passed. A separate comparison against the historical Swift app still finds 16 differences in 15,248 cases. These concern the wording of error codes 23 and 26. The version and build fields agree.

The [updated bridge check](https://github.com/0xZKnw/trellis/commit/9cc487a0ba37ef054526fc33c4e3bbf38ac7d0b0) passed on an M5 with 24 GB using the packaged engine and LFM3 1.7B EXL3 v2 5 bpw. The test now requests prefix reuse explicitly and separates reasoning from the visible answer. The second turn reused 35 of 53 prompt tokens. Changing the conversation or disabling reuse produced the same answer with zero tokens reused. The [full run](https://github.com/0xZKnw/trellis/blob/9cc487a0ba37ef054526fc33c4e3bbf38ac7d0b0/docs/research/2026-12-27/desktop-311-bridge.md) also covered cancellation, recovery, structured calls and seeded sampling.

[CI for the release source](https://github.com/0xZKnw/trellis/actions/runs/52023403995) includes [bounded checks](https://github.com/0xZKnw/trellis/blob/a18f71b4ac79def1d4a9949f9a2299a58e5b775e/tools/proofs/README.md) for selected properties. These tests do not establish numerical parity on physical GPUs or cover every model and macOS version.

## Artifacts

The app was built from [`a18f71b4ac79def1d4a9949f9a2299a58e5b775e`](https://github.com/0xZKnw/trellis/tree/a18f71b4ac79def1d4a9949f9a2299a58e5b775e) with Blood 0.0.24 and the macOS 27.2 SDK. The release tag also includes the [test fix](https://github.com/0xZKnw/trellis/commit/9cc487a0ba37ef054526fc33c4e3bbf38ac7d0b0) and documentation. These changes leave the app, engine, server and packaging inputs unchanged. The first four rows are downloads. The remaining rows identify executables in the native image. The migration image has a separately signed app bundle.

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| [`Trellis-Desktop-v3.1.1-b148-arm64.dmg`](https://github.com/0xZKnw/trellis/releases/download/v3.1.1/Trellis-Desktop-v3.1.1-b148-arm64.dmg) | 60,915,991 | `dcdf9f5b246ff7a555880a316b40a82e784836a4c93ae2e4c1bde7d37b31c09d` |
| [`Trellis-Desktop-v3.1.1-b148-arm64.dmg.sha256`](https://github.com/0xZKnw/trellis/releases/download/v3.1.1/Trellis-Desktop-v3.1.1-b148-arm64.dmg.sha256) | 104 | `69351ef050e7ede36bea4d948258ac40c7db2250b76e4d5f09d84698600ff0db` |
| [`MLXL3-Desktop-v3.1.1-b148-Apple-Silicon.dmg`](https://github.com/0xZKnw/trellis/releases/download/v3.1.1/MLXL3-Desktop-v3.1.1-b148-Apple-Silicon.dmg) | 141,892,900 | `7ca6c321f56988b143d6f640f31f9f328e0c8b526325a26da97e4f717159e1ac` |
| [`MLXL3-Desktop-v3.1.1-b148-Apple-Silicon.dmg.sha256`](https://github.com/0xZKnw/trellis/releases/download/v3.1.1/MLXL3-Desktop-v3.1.1-b148-Apple-Silicon.dmg.sha256) | 110 | `aa6afb7d9525a620938be7c5fe3e87cd5fd6e42b6611d326dda14713db67f215` |
| `MLXL3Studio` | 6,379,360 | `b16e7fcf8629141a8ded4556dd21f00e04fbbbddc2df029bc561c6a8bb39c234` |
| `lfm3_blood` | 5,260,800 | `816567d5b8a865b6a43194ca581ab9a30f484be5bf47989727f18ee0dc9433a9` |
| `trellis-server` | 1,406,528 | `349b951026ae0c77f5925ac10ebbce993f118c6cb5b5e9fb87ebdd43ecc452d3` |
| `pi` | 103,038,528 | `e14723c0a78c91204762d56dc53fdbc29d2517481c1c23aec38115295ed4a0c0` |

## Acknowledgements

Thanks to [0xZKnw](https://github.com/0xZKnw) for the [Pi integration and desktop changes](https://github.com/0xZKnw/trellis/commit/9bbd1beaff4bb5ef1d5f49817422160e05fdf74d) and [PR #333](https://github.com/0xZKnw/trellis/pull/333) for the SDK and updater fixes. Thanks to [Earendil Works](https://github.com/earendil-works/pi) for Pi, [Anomaly](https://github.com/anomalyco) for Blood, [turboderp](https://github.com/turboderp-org/exllamav3) for EXL3 and the [Apple MLX team](https://github.com/ml-explore/mlx) for the legacy runtime used during migration.

[Full comparison with 3.1.0](https://github.com/0xZKnw/trellis/compare/v3.1.0...v3.1.1) · [Licenses and notices](https://github.com/0xZKnw/trellis/blob/a18f71b4ac79def1d4a9949f9a2299a58e5b775e/docs/BUILD_AND_LICENSES.md#licenses-and-notices)
