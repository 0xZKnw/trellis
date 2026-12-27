# Upgrading to Trellis Desktop 3.1.3

Trellis Desktop keeps its name and location in Applications. The new app uses
Blood for its workspace, inference engine, server and EXL3 converter.

| Starting point | What to do |
| --- | --- |
| Trellis Desktop 3.1.0, 3.1.1 or 3.1.2 | Open **Settings → Updates**. The updater chooses the native image and keeps your workspace. |
| Trellis Desktop 3.0.9 on Apple silicon, macOS 26.2 or later | Use **Settings → Updates**. The updater chooses the [upgrade image](https://github.com/0xZKnw/trellis/releases/download/v3.1.3/MLXL3-Desktop-v3.1.3-b150-Apple-Silicon.dmg) and replaces the app. [History import](#import-conversations) runs automatically. |
| New Mac installation or manual import on Apple silicon, macOS 15 or later | Download the [native image](https://github.com/0xZKnw/trellis/releases/download/v3.1.3/Trellis-Desktop-v3.1.3-b150-arm64.dmg) and verify it before installing. |
| Standalone Trellis Blood build 146 | Quit the standalone app and install the native image manually. Your existing Blood workspace takes priority. Open one app at a time. |
| Windows x64 | Use the [3.0.9 release](https://github.com/0xZKnw/trellis/releases/tag/v3.0.9). Version 3.1.3 is for Mac. |

Both images install **Trellis Desktop.app**. Choose one. Only the larger image
includes the legacy 3.0.6 runtime that the 3.0.9 updater validates before
launch. Both run the native Blood engine. Weights are a separate download.
Local inference needs a compatible checkpoint and Metal. Only the optional Hub
features in Quantization Studio require the external `hf` tool. See
[model formats and memory limits](CLI.md#sharded-text-models).

## Verify the download

For manual installation, save the [native DMG](https://github.com/0xZKnw/trellis/releases/download/v3.1.3/Trellis-Desktop-v3.1.3-b150-arm64.dmg)
and [its checksum](https://github.com/0xZKnw/trellis/releases/download/v3.1.3/Trellis-Desktop-v3.1.3-b150-arm64.dmg.sha256)
to Downloads with their original filenames. In Terminal, run

```sh
cd "$HOME/Downloads"
shasum -a 256 -c Trellis-Desktop-v3.1.3-b150-arm64.dmg.sha256
```

Look for `Trellis-Desktop-v3.1.3-b150-arm64.dmg: OK`. The
[release notes](releases/desktop/release-v3.1.3.md#artifacts) list both hashes.
If verification fails, discard the files. Both builds use ad hoc signing
without Apple notarization. macOS may block them. You can also
[build from source](BUILD_AND_LICENSES.md).

Back up your chats and quit Trellis. Open the disk image, drag **Trellis Desktop**
to Applications and replace the old copy if prompted. Read the next section
before launching the new app.

## Import conversations

### Trellis Desktop 3.1.1 and later

Trellis automatically copies missing conversations from the 3.0.9 and Rune prototype profiles into the local workspace at launch. You can already have conversations in the new workspace. Trellis keeps your existing drafts, ignores duplicate IDs and remembers deletions. The original conversation files stay intact. Only folders you have already authorized in the new workspace can be reattached. Shell permissions and tool sessions are excluded.

Set `TRELLIS_IMPORT_RUST_HISTORY=0` to disable this automatic step or `MLXL3_CONVERSATIONS_PATH` to select a single source. The Dock shows **Trellis**. The bundle path and identifier stay compatible with in-place updates.

### Older 3.1.0 installers

An in-place update preserves the old conversation file. Importing it into a
new workspace is optional. For a fresh workspace or an existing Blood profile,
open Trellis Desktop normally. To copy 3.0.9 conversations into an **empty
profile**, install manually and use this command for the **first launch**.

```sh
TRELLIS_IMPORT_RUST_HISTORY=1 "/Applications/Trellis Desktop.app/Contents/MacOS/trellis"
```

The importer reads `~/Library/Application Support/io.mlxl3.desktop/conversations.json`
or the file selected by `MLXL3_CONVERSATIONS_PATH`. It keeps that file intact.
A matching stream checkpoint can restore an interrupted response for manual
resumption. An existing Blood workspace or its recovery files take priority.
If an attachment cannot be restored, the first-run import stops before
writing a partial workspace. Rune pictures can total up to 8 MiB per draft
or turn. The composer accepts new files of up to 5 MiB each. Imported
labels grant no folder permissions.

Check the conversation list and select a model in **Models**. Existing
checkpoints can stay on disk. `MLXL3_MODELS_DIR` selects a different managed
directory. Both versions can use the same model and image folders, so keep
files needed by either version in place.

## Return to 3.0.9

Quit Trellis Desktop. Restore the previous app from your backup or reinstall
[3.0.9](https://github.com/0xZKnw/trellis/releases/tag/v3.0.9) on a compatible
Mac. The old app reads its original conversation file. New chats live in
`~/Library/Application Support/io.trellis.blood/workspace.json` and do not
sync back. See [local data](../desktop/README.md#local-data) for settings,
recovery files and custom paths.

## Release compatibility

Trellis Desktop 3.1.x reads `vX.Y.Z` releases from `0xZKnw/trellis` and selects
`Trellis-Desktop-vX.Y.Z-bN-arm64.dmg`. Desktop 3.0.9 selects the matching
`MLXL3-Desktop-vX.Y.Z-bN-Apple-Silicon.dmg` instead. The updater checks asset
names, download URLs and SHA-256 digests.

The native engine has a separate `blood-engine-vX.Y.Z` channel.
[Blood Engine 3.1.3](releases/engine/release-blood-engine-v3.1.3.md) can be
installed on its own. Use the Desktop update for changes to the interface,
Pi integration and the bundled server. The old
`engine-vX.Y.Z` runtime and standalone `blood-v3.1.0` app are separate
releases. The desktop image already includes its matching Blood engine.

## Research and source archives

[Pull request #331](https://github.com/0xZKnw/trellis/pull/331) joined the
Trellis and Trellis Blood commit histories with their original commit IDs.
Use `git log --graph --oneline` to explore both histories.

The [previous source tree](https://github.com/0xZKnw/trellis/tree/bc0dff5bab2745eb86b1b15cdc264600f15041ba)
includes the retired Rust, Swift, Rune and MLX builds. Older reports and raw
measurements keep their original dates and assumptions. For source snapshots,
workspace manifests, patches, scripts and checkpoint samples referenced by
historical reports, use the pinned [measurements](https://github.com/0xZKnw/trellis/tree/bc0dff5bab2745eb86b1b15cdc264600f15041ba/docs/measurements)
and [coverage](https://github.com/0xZKnw/trellis/tree/bc0dff5bab2745eb86b1b15cdc264600f15041ba/docs/native-coverage)
trees or read a file directly with `git show bc0dff5b:path/to/file`.

The [fixture inventory](../tests/fixtures/README.md) identifies 91 historical
oracles and their provenance. The [research journal](research/README.md)
separates measured results from candidates, failures and limitations.
See [Mac qualification](PARITY_STATUS.md) and [the Muse comparison](research/2026-12-26/muse-blood.md)
for workloads and limits. A successful CI run exercises model-free checks.
Physical Metal tests require local weights and an Apple Silicon Mac.
