# Trellis Desktop 3.1.2 · build 149

The message box now moves with you as you open a conversation or return home. Downloads show what has arrived, how fast it is moving and when you can resume. These changes apply across all six desktop styles in light and dark mode.

On Apple silicon, choose **Settings → Updates** in Desktop 3.0.9, 3.1.0 or 3.1.1. For a new installation, [download Trellis Desktop for Mac](https://github.com/0xZKnw/trellis/releases/download/v3.1.2/Trellis-Desktop-v3.1.2-b149-arm64.dmg).

## What's new

- **Home and chat.** Reopen a task, press ⌘N or start typing during the transition. The editor stays active and its menus follow it. Tabs, recent tasks, side panels and reasoning details respond as you move between them. The Stop button works as soon as a reply starts.
- **Downloads.** The Hugging Face Hub and app updater show transferred bytes, transfer speed and progress. When the total size is unknown, the indicator shows activity until a percentage is available. You can pause and resume a partial download.
- **Update checks.** The installed app checks GitHub once in the background at launch. It fetches release information only. A dot on Settings opens the available updates. Turn off **Check at launch** under **Settings → Updates** to check manually.

## Fixes

- The macOS window controls stay clear of dividers, tabs and search as the sidebar opens and closes. Compact layouts leave space for long titles, model names and larger text.
- Opening a result in the current conversation closes the compact search panel. Returning from a model page keeps your Hub query.
- Resumed transfers measure speed from the new bytes received. A failed check, a rate limit or an unreadable response no longer reports that the app is up to date.
- Server settings reject an invalid port before starting the server or showing a URL.

## Installation and compatibility

Back up your chats and verify the checksum before installing manually. Quit Trellis, open the disk image and drag **Trellis Desktop.app** into Applications. Choose one image. The apps are signed ad hoc, the DMG containers are unsigned and Apple has not notarized this release. macOS may block the first launch.

- **New installations, Desktop 3.1.0 and 3.1.1** use the native image on Apple silicon with macOS 15 or later. Standalone Trellis Blood build 146 users can install this image manually.
- **Desktop 3.0.9** selects the [migration image](https://github.com/0xZKnw/trellis/releases/download/v3.1.2/MLXL3-Desktop-v3.1.2-b149-Apple-Silicon.dmg) on Apple silicon with macOS 26.2 or later. It includes the [legacy 3.0.6 runtime](https://github.com/0xZKnw/trellis/releases/tag/engine-v3.0.6) required by that updater.
- Both images run the bundled Blood engine 3.1.2 and include Pi 1.8.0. Model weights are separate. [Windows remains on 3.0.9](https://github.com/0xZKnw/trellis/releases/tag/v3.0.9). This release is for Desktop only.

## Performance

This update changes the desktop interface. Inference code and model settings are unchanged. No model speed or memory benchmarks were run for this release.

## Verification and limits

Local checks passed for 682 desktop tests, 106 server tests, 346 engine tests and 18 packaging tests. All 16 updater tests passed separately with memory guards, AddressSanitizer and UndefinedBehaviorSanitizer. Both images passed read-only mount, checksum, architecture and app signature checks. Disposable macOS installations covered app and engine updates, relaunch and rollback.

We rendered 71 views from the packaged app. Offscreen AppKit tests measured window controls at four window sizes in light and dark mode. Layout tests reserve the top-left 79 × 36 points during transitions. These checks cover selected interactions and window sizes. They do not cover every macOS configuration.

The [initial CI run](https://github.com/0xZKnw/trellis/actions/runs/52035298273) exposed an outdated test fixture that supplied one release object. The [corrected test](https://github.com/0xZKnw/trellis/commit/ed38028e71e2bd7dbd37cc714d89bb9add5bbeb1) uses the same list format as GitHub. [CI with the corrected fixture](https://github.com/0xZKnw/trellis/actions/runs/52035854838) also runs bounded checks for selected properties. Local Blood lint still reports 1,570 warnings.

## Artifacts

The app was built from [`3d5d1e01ecfbd80167ab9fe94cc4882a9e78360f`](https://github.com/0xZKnw/trellis/tree/3d5d1e01ecfbd80167ab9fe94cc4882a9e78360f) using Blood 0.0.24 and the macOS 27.2 SDK. Only tests and documentation changed between that source and the release tag. The first four files are downloads. The remaining rows identify executables in the native image. The migration app is signed separately.

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| [`Trellis-Desktop-v3.1.2-b149-arm64.dmg`](https://github.com/0xZKnw/trellis/releases/download/v3.1.2/Trellis-Desktop-v3.1.2-b149-arm64.dmg) | 60,965,951 | `c50ef8621ad49214152c7df0eee38fdb21112e0152667ebd425cf83b09f25f7f` |
| [`Trellis-Desktop-v3.1.2-b149-arm64.dmg.sha256`](https://github.com/0xZKnw/trellis/releases/download/v3.1.2/Trellis-Desktop-v3.1.2-b149-arm64.dmg.sha256) | 104 | `b6713a868ff38c53d90b5f7bf7f8be3968a96141a53f433745b8eadc0cc239be` |
| [`MLXL3-Desktop-v3.1.2-b149-Apple-Silicon.dmg`](https://github.com/0xZKnw/trellis/releases/download/v3.1.2/MLXL3-Desktop-v3.1.2-b149-Apple-Silicon.dmg) | 141,980,750 | `662413c6c73842f6d1d8b4afce8787e403f7170d01e1b087895ce296b4fd1919` |
| [`MLXL3-Desktop-v3.1.2-b149-Apple-Silicon.dmg.sha256`](https://github.com/0xZKnw/trellis/releases/download/v3.1.2/MLXL3-Desktop-v3.1.2-b149-Apple-Silicon.dmg.sha256) | 110 | `e9a350cc2ff46ad8c0bf115270f41ea8e1e1a31a2a3b72deb64ae799e937b6d2` |
| `MLXL3Studio` | 6,494,416 | `5b2ec9d7340809b2db81d81413d91ae43adf9823fd1320ed6f856c81b3826cb7` |
| `lfm3_blood` | 5,260,800 | `73965725f9e558191cd93b1fbfce931c0596c619bebf6fc3529e5166fbbd8e12` |
| `trellis-server` | 1,406,528 | `5a0393488c1185d67641e06e7b9a0985c41921e525a5f423f27af24db6ba9753` |
| `pi` | 103,038,528 | `e14723c0a78c91204762d56dc53fdbc29d2517481c1c23aec38115295ed4a0c0` |

## Acknowledgements

Thanks to [0xZKnw](https://github.com/0xZKnw) for the [workspace and download redesign](https://github.com/0xZKnw/trellis/commit/c495d6078e69923c10ea4f14d7e6e90bbbe92f54) and [interaction and motion work](https://github.com/0xZKnw/trellis/commit/9c0d7adc40f580b859cdb1187cc6a68817b8df85). Thanks to [Anomaly](https://github.com/anomalyco) for Blood and [Rune](https://github.com/anomalyco/rune), [Earendil Works](https://github.com/earendil-works/pi) for Pi and the [Apple MLX team](https://github.com/ml-explore/mlx) for the runtime used during migration.

[Full comparison with 3.1.1](https://github.com/0xZKnw/trellis/compare/v3.1.1...v3.1.2) · [Installation guide](https://github.com/0xZKnw/trellis/blob/v3.1.2/docs/MIGRATION.md) · [Licenses and notices](https://github.com/0xZKnw/trellis/blob/v3.1.2/docs/BUILD_AND_LICENSES.md#licenses-and-notices)
