# Moving to Trellis Blood 3.1.0

Trellis Blood runs alongside Trellis Desktop 3.0.9 on Apple silicon Macs with
macOS 15 or later. The download includes the app, inference engine, server and
EXL3 converter. Local inference needs a compatible checkpoint and Metal.
Only the optional Hub features in Quantization Studio require the external
`hf` tool. See [model formats and memory limits](CLI.md#sharded-text-models).

## Verify the download

Download the [disk image](https://github.com/0xZKnw/trellis/releases/download/blood-v3.1.0/Trellis-Blood-v3.1.0-b146-Apple-Silicon.dmg) and its
[SHA-256 file](https://github.com/0xZKnw/trellis/releases/download/blood-v3.1.0/Trellis-Blood-v3.1.0-b146-Apple-Silicon.dmg.sha256) to the same folder.
With both original filenames in Downloads, run this in Terminal.

```sh
cd "$HOME/Downloads"
shasum -a 256 -c Trellis-Blood-v3.1.0-b146-Apple-Silicon.dmg.sha256
```

Check for `Trellis-Blood-v3.1.0-b146-Apple-Silicon.dmg: OK` and compare the hash
with the [release notes](https://github.com/0xZKnw/trellis/releases/tag/blood-v3.1.0).
If verification fails, discard the files. The app is ad hoc signed and
has no Apple notarization. macOS may block it. You can also
[build from source](BUILD_AND_LICENSES.md).

Open the disk image and drag **Trellis Blood** to Applications.
Leave **Trellis Desktop** installed if you still need it.

## Import conversations

Decide **before opening Trellis Blood for the first time**. For an empty
workspace, open the app normally. To import, first quit both apps. Keep a
backup of your existing chat history, then launch the new app from Terminal.

```sh
TRELLIS_IMPORT_RUST_HISTORY=1 "/Applications/Trellis Blood.app/Contents/MacOS/trellis"
```

For a source build, replace the executable path with
`desktop/dist/Trellis Blood.app/Contents/MacOS/trellis` from the checkout root.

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
directory. The two apps can see shared model and image folders, so keep
files needed by either app in place.

## Return to Trellis Desktop

Quit Trellis Blood and open Trellis Desktop. New chats live in
`~/Library/Application Support/io.trellis.blood/workspace.json` and do not
sync back to the old client. See [local data](../desktop/README.md#local-data)
for settings, recovery files and custom paths.

## Release compatibility

Install Blood separately the first time. Trellis Desktop 3.0.9 has its own
updater and executable layout. Early Blood development builds can still point
to the transition repository. The [3.0.9 release](https://github.com/0xZKnw/trellis/releases/tag/v3.0.9)
retains its own downloads for the previous platforms.

The 3.1.0 updater reads releases from `0xZKnw/trellis`. The two independent
channels use `blood-vX.Y.Z` for the desktop and `blood-engine-vX.Y.Z` for the
engine, with `-beta.N` for prereleases. The updater validates asset names,
release URLs and SHA-256 digests. Older `v*` and `engine-v*` tags are ignored.
The 3.1.0 desktop disk image includes its matching engine.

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
