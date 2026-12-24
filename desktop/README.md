# Trellis Blood for macOS

This port uses Blood 0.0.22, `ui` / `ui.app` and a resident Blood/Metal
engine. It is developed separately from Trellis Desktop 3.0.8. The local
workspace and the application bundle are independent of the installed app.
The port is under development. Visual parity, model coverage and inference
speed have separate validation requirements.

## Build

Keep the sibling libraries listed in [the engine README](../README.md)
and the original `mix-stq1_0` checkout beside `trellis-blood`. The latter
supplies the Trellis icon and fonts. From `trellis-blood/desktop`:

```sh
make check
BLOOD_NO_VERDICT_CACHE=1 make test
make bundle
make audit
codesign --verify --deep --strict "dist/Trellis Blood.app"
```

`dist/Trellis Blood.app` contains `trellis`, `lfm3_blood` and
`trellis-server` in `Contents/MacOS`. The build uses Python, the macOS SDK, the
Blood compiler and the Apple signing tools. The application uses native
Blood executables and macOS system frameworks. The audit checks linked
libraries, runtime search paths and unexpected Mach-O files. It does not
establish numerical or visual equivalence. The ad hoc signature and bundle
identifier `com.0xzknw.trellis-blood` are for local use. The build leaves
`/Applications` untouched.

## Local data

- The application stores tasks, drafts, project folders and preferences in
  `~/Library/Application Support/io.trellis.blood/workspace.json`. The previous
  valid version is kept as `workspace.json.backup`.
- Select a local checkpoint on the Models page or set `TRELLIS_BLOOD_MODEL`.
  LFM3 1.7B EXL3 MCG (5 bpw v2 or 8 bpw) can use a LiquidAI BF16 draft
  via `TRELLIS_BLOOD_DFLASH2`. LFM3 takes priority during initial discovery.
  Mistral 5 Nano (NemoChonk turboderp or WynnD QAD), Qwen4 35B-A3B and
  Cyber-Frost 35B use sharded EXL3 Mul1 weights. The desktop does not hard-cap
  a family at 2,048 tokens: it passes the requested context to the engine,
  reads the negotiated `context_limit` and the model capacity
  `model_context_limit` from `ready`, and falls back to 2,048 tokens only for
  an older or limited bridge that does not report them. The current Blood
  decoder and local API still clamp Nano and Qwen4/Cyber-Frost to 2,048 tokens
  per turn; when a later engine reports a larger capacity, history, long
  drafts, attachments and tool results follow that negotiated limit. Drafts
  are LFM3-only; Agent runs on every family through its own rendered prompt
  (see Agent below).
  The Models page also accepts an absolute local folder path. Refresh scans
  the model registries and local directories, preserving valid selections.
  Targets and drafts have separate lists. Weights are not included.
  The bridge starts on demand and uses one JSON
  line per request or event. The UI rejects an incompatible handshake.
- Agent is the only conversation mode. It uses a bounded local tool loop when
  a project has been selected, with a family-specific rendered prompt and
  tool-call dialect (LFM3/Qwen4 XML, Nano [TOOL_CALLS]). The rendered prompt is
  budgeted against the engine-negotiated context: the requested answer length
  is reserved, oldest conversation history is dropped first, and tool results
  are shortened dynamically (head and tail kept) instead of a fixed 1,400-byte
  cut. A request that still exceeds the budget after fitting is refused before
  sending with a readable context error. Composer and attachment limits start
  at 64 KiB and grow with the negotiated context up to 1 MiB. The default tools
  (`read`, `list`, `search`) require approval. With a known project selected,
  the Agent menu offers **Agent with edits**.
  Preview a proposal to inspect its path and changes. Applying it requires a
  separate confirmation for that request. The agent can create one new file
  or replace one unambiguous text fragment in an existing file. The editor
  rejects hidden path components, symbolic links below the project, stale
  contents and files over 8 KiB. Changing tasks resets the option. Use a
  trusted project: filesystem checks and publication are separate operations.
  The external Pi runtime is not bundled.
- Settings → Conversations imports missing tasks from native or Rune v1/v2
  snapshots. Imported tasks have no filesystem permissions. Export requires
  a new file and includes conversation text and preferences.

## Local API

Open the local server from Search (⌘K). Starting it releases the desktop
engine. The server runs its own engine and listens only on 127.0.0.1.
After startup, copy the base URL and bearer token from this page. The token
is regenerated on each start and excluded from workspace files. Stop the
server before sending another Agent message or changing models. The child
receives only `HOME`, `PATH`, `USER`, `TMPDIR`, `LANG`, `LC_ALL` and
`TRELLIS_BLOOD_DFLASH2` when set. The server token stays out of that list.
See [server](../server/README.md) for routes and limits.

## Validation

`make test` uses CPU fixtures. `ui.FakeShell` and `ui.OutlineText` exercise
the view tree without native drawing. The JSONL integration fixture launches
a disposable text process, verifies two consecutive messages on the same
connection, then returns an invalid event. A separate fixture checks that a
tool call pauses until the user approves it. No model is needed.

Real snapshots **use the GPU**, even without a visible window. The fixture
path bypasses model discovery, history and preferences. For example, with
the GPU available:

```sh
"dist/Trellis Blood.app/Contents/MacOS/trellis" \
  --headless-render "$PWD/dist/estampe.png" --frames 3 \
  --scene estampe --english --reference-size
```

Scenes: `estampe`, `estampe-light`, `chat` (legacy fixture name, Agent page), `settings`, `models`, `inspector`,
`search`, `server`, `projects`, `data`, `activity`, `lab`, `graphite`,
`minimal`, `aurora`. `--reference-size` uses 980 × 600 points, `--compact`
820 × 600 and `--wide` 1440 × 780. `--expanded` opens the sidebar.
The model name in the visual fixture comes from the original Rune demo;
the fixture is independent of supported inference architectures.

From `trellis-blood/` after building the bundle:

```sh
python3 tools/check_local_api.py                  # disposable CPU child
python3 -B tools/test_qualify_bridge.py           # benchmark harness fixtures
../mix-stq1_0/.venv/bin/python tools/render_desktop.py  # Metal, 16 scenes
python3 tools/desktop_smoke/run_desktop_smoke.py --model "$MODEL_DIR"
python3 tools/check_local_api.py --metal "$MODEL_DIR" "$DRAFT_DIR"
```

The last two commands require the GPU and local weights. Run them one at a
time, with no other loaded model. The desktop smoke test compiles a temporary
copy with a test that drives `update` and the signed bridge, saves the first
answer and restores the conversation for a second turn. It does not open a
window. The HTTP test uses the signed server and bridge to compare a greedy
JSON answer with the concatenated SSE answer. Neither test measures speed.

For a sharded model, omit `"$DRAFT_DIR"` in the HTTP test. The additional
`python3 tools/check_moe.py --full "$MODEL_DIR"` check exercises the signed
engine directly, including cancellation and restart. Add `--allow-battery`
to that check for functional testing off AC power. Voice input, other
model families and the external Pi runtime are outside this build. Headless
images do not validate native window focus, input methods or pixel parity.

The [engine README](../README.md) includes historical measurements from earlier binaries.
