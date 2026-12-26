# Moving to the native Trellis app

The source in this branch targets macOS on Apple Silicon. The desktop,
local HTTP server, decoder and EXL3 converter use Blood 0.0.23. The engine
runs through Metal. The build uses Python for development and packaging.
The app can run with local checkpoints without installing Rust, MLX or Python.
The optional Hub operations in Quantization Studio use the external `hf` tool.

## Try it alongside Trellis Desktop 3

1. Follow the [build guide](BUILD_AND_LICENSES.md) in a fresh checkout. The
   resulting `desktop/dist/Trellis Blood.app` has its own bundle identifier
   and an ad hoc signature. Building it leaves `/Applications` untouched.
2. **Before first launch**, decide whether to copy your previous chat history.
   For an empty profile, launch the app normally. To import, quit both
   desktops and run this command from the root of the new checkout.

   ```sh
   TRELLIS_IMPORT_RUST_HISTORY=1 "desktop/dist/Trellis Blood.app/Contents/MacOS/trellis"
   ```

   The importer reads `~/Library/Application Support/io.mlxl3.desktop/conversations.json`
   or the file selected by `MLXL3_CONVERSATIONS_PATH`. It keeps that file intact.
   A matching stream checkpoint can restore an interrupted response for manual
   resumption. An existing native workspace or its recovery files take priority.
   If an attachment cannot be restored, the first-run import stops before
   writing a partial workspace. Rune pictures can total up to 8 MiB per draft
   or turn. The composer accepts new files of up to 5 MiB each. Imported
   labels grant no folder permissions.
3. Check the conversation list and select a model in **Models**. Existing
   checkpoints can stay on disk. `MLXL3_MODELS_DIR` selects a different managed
   directory. The old and new apps can see shared model and image folders.
   Keep files needed by either app in place. To return to the previous client,
   quit Trellis Blood and open Trellis Desktop. New chats live in
   `~/Library/Application Support/io.trellis.blood/workspace.json` and do not
   sync back to the old client.

See [Workbench and data locations](../desktop/README.md) for additional
settings and [the engine guide](../engine/README.md) for supported checkpoints.
Availability of earlier models, Windows or CUDA in a published release does
not imply support in this source tree.

## Release compatibility

A source migration does not install or publish a release. The website and its
installer describe the previously published products. The former Desktop 3
updater expects its own executable layout, version scheme and engine manifest.
Plan a separate first installation for the Blood application. Earlier standalone
Blood builds query their original repository until replaced.

The new updater reads releases from `0xZKnw/trellis`. The two independent
channels use `blood-vX.Y.Z` for the desktop and `blood-engine-vX.Y.Z` for the
engine, with `-beta.N` for prereleases. The updater validates asset names,
release URLs and SHA-256 digests. Older `v*` and `engine-v*` tags are ignored.
Publishing, installer changes and migration of a release channel are separate
decisions.

## Research and source archives

The repository history joins the Trellis and Trellis Blood commit graphs
with a merge commit. To preserve both sets of commit IDs when integrating
this branch, select **Create a merge commit**. A first-parent log shows
the integration point. Use `git log --graph --oneline` to see both histories.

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
