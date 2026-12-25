# Trellis Blood for macOS

This port uses Blood 0.0.22, `ui` / `ui.app` and a resident Blood/Metal
engine. It is developed separately from Trellis Desktop 3.0.9. The local
workspace and the application bundle are independent of the installed app.
The port is under development. Visual parity, model coverage and inference
speed have separate validation requirements.

## Build

Keep the sibling libraries listed in [the engine README](../README.md)
and the original `mix-stq1_0` checkout beside `trellis-blood`. The latter
supplies the icon, fonts and navigation glyph definitions. To build with a
separate Trellis Desktop 3.0.9 source checkout, set `TRELLIS_RESOURCES` to
its `apps/MLXL3Studio/Resources` directory. Packaging derives the UI fonts
in the temporary bundle. The font tools are build dependencies only.
From `trellis-blood/desktop`:

```sh
make check
BLOOD_NO_VERDICT_CACHE=1 make test
python3 -m venv dist/font-tools
dist/font-tools/bin/python -m pip install fonttools==4.69.1 skia-pathops==0.9.2
make bundle PYTHON="$PWD/dist/font-tools/bin/python"
make audit
codesign --verify --deep --strict "dist/Trellis Blood.app"
```

`dist/Trellis Blood.app` contains `trellis` (5.3 MiB, 19 system deps),
`lfm3_blood` (4.9 MiB, 7 system deps) and `trellis-server` (1.2 MiB, 1 system
dep) in `Contents/MacOS` (27 system-only dependencies total, zero Python, MLX,
Rune or Pi runtime). The build uses Python, the macOS SDK, the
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
  Muse-Glimmer 1.5 30B EXL3 Mul1 3.0 bpw supports text, image chat, `tool_calls`
  (`<atem:function_calls>`) and stdio MCP on the Agent page up to **32,768**
  tokens with FP16 KV, 2,048-slot sliding ring buffers, cross-turn prefix reuse,
  `reasoning_effort`, `Mul1Mpp` and native Metal EXL3 vision (50 layers streamed).
  DFlash remains LFM3-only.
  Mistral 5 Nano (NemoChonk turboderp or WynnD QAD), Qwen4 35B-A3B and
  Cyber-Frost 35B use sharded EXL3 Mul1 weights. The desktop does not hard-cap
  a family at 2,048 tokens: it passes the requested context to the engine,
  reads the negotiated `context_limit` and the model capacity
  `model_context_limit` from `ready`, and falls back to 2,048 tokens only for
  an older or limited bridge that does not report them. This candidate accepts
  up to 327,680 requested tokens for Nano and 262,144 for Qwen4/Cyber-Frost
  (all 40 Qwen4 expert layers stay resident on 24 GiB Macs via the 18 GiB auto
  RAM budget; override with `TB_QWEN_RAM_BUDGET_MIB`). Qwen4/Cyber-Frost also
  exposes an opt-in MTP toggle in **Réglages › Modèles & DFlash** (live
  `set_mtp` RPC).
  The native Blood **Agent** (zero Pi runtime) supports zero-sandbox `bash`
  (inherits user `PATH`/`HOME`, timeout 60 s default / 600 s max, real-time
  nonblocking stdout/stderr streaming with immediate process-group kill on
  Stop/unload, head+tail truncation saving full logs to `/tmp/trellis-bash-*.log`),
  session approval modes (`ask`, `auto_edit`, `yolo`), mixed multi-call batches
  with before/after checkpoints, automatic `AGENTS.md`/`CLAUDE.md`/`.trellis/rules.md`
  discovery, `@file` mention expansion and a 3-strike RepeatGuard.
  The MoE CLI accepts an optional `--context-length N` to reserve a larger
  context for the same input. Full-length quality, peak memory and latency
  still require validation. History,
  drafts, attachments and tool results follow the negotiated limit. Drafts
  are LFM3-only; LFM3, Nano and Qwen4 use model-specific Agent prompts
  (see Agent below).
  The Models page also accepts an absolute local folder path. Refresh scans
  the model registries and local directories, preserving valid selections.
  Targets and drafts have separate lists. Weights are not included.
  With **Load model on startup** enabled, the bridge starts once the window
  opens. You can also load a model from the library, apply a context limit
  from the inspector, or send a message to load the selected model.
  Vision-capable engines accept PNG/JPEG/WebP attachments in the composer
  (up to 5 MiB raw each, max 8 per message) via `images[]`, and
  `reasoning_effort` (`off`/`low`/`medium`/`high`/`xhigh`) is configurable
  in Settings. The
  bridge uses one JSON line per request or event. The UI rejects an
  incompatible handshake. Idle unloading applies to a ready desktop engine.
  Generation, tool approval and local server activity suspend the timer.
  **Memory saving** suppresses Nano prefix reuse on subsequent requests.
- **Lab** reads reply metrics from tasks in the selected project. New metrics
  include the local calendar day, model folder name, token counts and, when
  available, the time from the current request to the first answer delta.
  A tool follow-up starts a new measurement. Edited questions and regenerated
  answers create separate branches. Inherited answers keep their metrics for
  display and are excluded from Lab totals. Older undated metrics appear under
  **All time**. The conversation footer shows the decode rate for complete
  measurements. Select it to see timings, memory, speculation and prompt cache
  counters when reported. Imported JSON in `stats` and native `metrics` are
  read without changing the saved turn. A one-token reply has no decode rate.
  The daily chart displays up to 90 days. The screenshot fixtures stay
  separate from the user's workspace.
- **Lab → Compare** sends a shared text prompt to two different installed
  models, one at a time. Pick an output limit (128–4,096 tokens) or use
  the remaining context. Each model gets a fresh Metal process and a greedy
  request without task history, tools, draft decoding or prompt reuse.
  Starting a comparison unloads the idle Agent model. Stop or leave the page
  to cancel; the Agent draft, model selection and conversation stay intact.
  A completed run contributes measurements even if the other model fails.
  Time to first text starts at request submission and excludes model loading.
  The local vote requires two nonempty completed answers and resets on a new
  comparison, plus same-model reasoning-effort comparison (`brief`/`balanced`/`extended`).
  The optional live test requires `TB_COMPARE_ENGINE`, `TB_COMPARE_A` and
  `TB_COMPARE_B` (absolute executable and two local model paths). Run
  `blood test app --release -k "Native comparison integration real Metal"`
  under the shared GPU lock. It checks a short Paris answer and cancellation
  during generation; different checkpoints can give different answers.
- A branch keeps the selected message prefix and the project folder. It
  starts with independent tool history and no inherited grants. A shared
  project folder still reflects its current files. Editing starts before the
  question and puts it in the composer. To remember a question, enable memories,
  select the bookmark beside the question, edit the text and confirm.
- Code blocks show language icons, copy and full-screen controls. Escape
  returns the keyboard to Blood and exits an enlarged preview. Long fixed-height
  blocks use a scrolling window of numbered lines. Blocks over 256 KiB or
  4,096 lines, or over 512 lines with wrapping or tabs, use plain text.
  The **Preview** tab is opt-in. It accepts HTML
  up to 2 MiB and Markdown, CSV, TSV or JSON up to 64 KiB. Markdown supports
  basic headings and list items. Quoted and irregular tables fall back to
  plain text. The macOS host embeds one non-persistent WebKit view via
  `preview_mac.m`. An isolated frame permits inline JavaScript and CSS.
  The content policy blocks remote resources (including CDNs) and forms.
  Embedded pages have no native message bridge. Code copy uses the parsed
  source even when the preview is open.
- Agent is the only conversation mode. It uses a bounded local tool loop when
  a project has been selected, with a family-specific rendered prompt and
  tool-call dialect (LFM3/Qwen4 XML, Nano [TOOL_CALLS]). The rendered prompt is
  budgeted against the engine-negotiated context: the requested answer length
  is reserved, oldest conversation history is dropped first, and tool results
  are shortened dynamically (head and tail kept) instead of a fixed 1,400-byte
  cut. A request that still exceeds the budget after fitting is refused before
  sending with a readable context error. Composer and attachment limits start
  at 64 KiB and grow with the negotiated context up to 1 MiB. The default tools
  (`read`, `list`, `search`) require approval. The Agent menu offers **Agent**
  and the one-shot **Plan · next message without tools** (stored on that user
  turn as `Turn.plan`, re-read from Rune `trellisPlan`, kept when editing or
  retrying, and offering no tools for that turn only; an interrupted Plan can
  be resumed from the draft). **Allow project edits** lives in the Tools menu
  as an option, no longer as a conversation mode.
  Preview a proposal to inspect its path and changes. Applying it requires a
  separate confirmation for that request. The agent can create one new file
  or replace one unambiguous text fragment in an existing file. The editor
  rejects hidden path components, symbolic links below the project, stale
  contents and files over 8 KiB. Changing tasks resets the option. Use a
  trusted project: filesystem checks and publication are separate operations.
  The external Pi runtime is not bundled.
- Settings has seven tabs: General, Appearance, Models & memory,
  Conversations, Connections, Privacy and Updates. Appearance covers the five
  styles, system/light/dark theme, neutral/rose/amber/custom accent with a hex
  field, reading width, text size 12–24 pt, density, font, bubbles and sidebar
  width. Models & memory adds Battery, Balanced and Performance presets
  (context 4096/8192/32768 clamped to the model capacity, 1m/5m/15m idle unload
  and memory saving for Battery), startup model, idle unload and memory saving.
  General holds language, resume-last-task, native macOS background
  notifications (`UNUserNotificationCenter`), the native `NSStatusItem`
  menu bar item and the global `⌥⇧Space` show/hide hotkey (`Carbon`
  HIToolbox, no Accessibility permission prompt). Activity exposes live MTP
  auto-calibration across depths `0..3` on Qwen4/Cyber-Frost, and the composer
  includes native macOS microphone dictation (`Speech.framework` + `AVAudioEngine`).
  Connections holds the session Hugging Face token field, the direct
  asynchronous HTTPS Hugging Face repo downloader (`NSURLSession`, strict
  HTTPS-only, live file/byte progress and Cancel) and MCP preference;
  Privacy shows local processing and image autosave; Updates chooses the
  stable/beta channel and runs a strict HTTPS asynchronous GitHub Releases check.
  Quantization Studio remains outside this zero-Python runtime.
- Settings → Conversations imports missing tasks from native or Rune v1/v2
  snapshots and manages memories (stored atomically in
  `workspace.json.memories.json`, 64 entries / 4000 characters max). History
  recovery inspects `workspace.json.backup`, `.initial-v3` and
  `.before-restore` copies, preserves a damaged current file as `.damaged-*`
  and restores explicitly. Imported tasks have no filesystem permissions.
  Export requires a new file and includes conversation text and preferences.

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

Scenes: `estampe`, `estampe-light`, `chat` (legacy fixture name, Agent page), `settings`
and each settings tab (`settings-general`, `settings-appearance`, `settings-models`,
`settings-conversations`, `settings-connections`, `settings-privacy`, `settings-updates`),
`models`, `inspector`, `search`, `server`, `projects`, `data`, `activity`, `lab`,
`graphite`, `minimal`, `aurora`. `--reference-size` uses 980 × 600 points, `--compact`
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

### Images (candidate)

Open **Images** from the More menu or with Command-Shift-G. The app looks
for local packages in the existing Trellis ImageModels directory. The History
tab reads PNG records from Generated Images and exports to new PNG files.
Opening the library does not migrate, delete or rewrite the original files.
Reference and SVG source checks validate file type and size. On **Generate an image** (Turbo-only), selecting an installed
`Qwen-Image-2.1-Turbo-EXL3-4bit` checkpoint (with local `text_encoder`, `vae`
and `processor` weights in the Hugging Face cache) launches `lfm3_blood image`
through the shared local transport with live step progress (`step/steps`),
`SIGUSR1` cancellation, native AppKit PNG preview (also in **History** and
**Image to SVG** source) and automatic History saving (when **Save generated
images** is enabled). Missing Turbo or Unlimited-SVG packages download
asynchronously via strict HTTPS-only `NSURLSession` with live progress,
SHA-256 verification and Cancel. Turbo also supports `--reference-image PATH`
Img2Img editing via the native Metal VAE encoder. The engine command `image-info MODEL_DIR` checks checkpoint
metadata without running inference. On the **Image to SVG** tab, selecting an installed `Unlimited-SVG-EXL3-8bpw` checkpoint and
a validated source image launches `lfm3_blood svg` through the shared local
transport with live token progress, `SIGUSR1` cancellation, code toggle and
atomic SVG export. The engine command `svg-info MODEL_DIR` checks
checkpoint headers without running inference.
