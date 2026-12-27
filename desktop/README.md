# Trellis Desktop for macOS

Trellis uses Blood 0.0.24, `ui` / `ui.app` and a resident Blood/Metal engine.
The 3.1.3 update replaces Desktop 3.0.9, 3.1.0, 3.1.1 or 3.1.2 in Applications. Its workspace
is separate from the 3.0.9 conversation file. See [upgrading and importing
chats](../docs/MIGRATION.md).

## Workbench

New profiles open in Workbench. Existing profiles keep their selected style.
Choose **Settings → Appearance → Workbench** (or **Réglages → Apparence →
Atelier**) to switch. Use the sidebar button or Control–Command–S to move
between the icon rail and the project and conversation list.

![Workbench home with collapsed sidebar](../docs/desktop/workbench/home.png)

Command–K searches conversations and commands. Command–T opens the unsent
draft. Control–Tab and Shift–Control–Tab cycle through open chats. Command–W
closes a tab and keeps its conversation in history. Open tabs are local to
the current session. Each conversation retains its own draft.

The **+** beside **Projects** opens the macOS folder picker. The **+**
beside a project starts a task there. The **+** beside **Recent** starts
one in its own empty folder. The composer **+** opens the macOS file picker
directly. The eject button beside the model unloads it. The window remembers
its size and position, including a window expanded to the desktop.

Use **Agent → Configure tools** to allow edits. Shell access runs with your
user account, so enable it only for a trusted project. **Plan** applies to
one message and offers no tools.

The **Thinking** control lists the selected model's supported levels.
LFM3, Qwen4, Nano and Muse start with reasoning enabled. A model can
answer or call a tool without generating a separate reasoning segment.
The [compact view](../docs/desktop/workbench/thinking.png) shows the
last three lines, including any tool calls in that part of the turn.
Click it to [expand the whole turn](../docs/desktop/workbench/thinking-open.png).
The final reply stays below it. Reopening a saved turn never runs its tools again.
A failed operation stays on its own row. For example, a binary read is
labelled [**Binary file**](../docs/desktop/workbench/agent-recovery.png)
and the agent can read the next source file.
Pi 1.8.0 manages the agent loop, session history and context compaction.
The desktop checks the current folder and permissions before executing each
tool and returns its result to Pi. A model reply uses one tool round, even
when it requests several operations. The desktop runs up to eight calls per
reply and returns an individual error for each excess call. After the last
round, Pi asks for a final answer with tools disabled. Only requests from
the bundled extension can trigger operations. Text in a response or saved
conversation is inert.

The right sidebar shows context usage and sampling controls. **Use maximum**
stages the model's context capacity. **Apply and reload** confirms a change.
Chat replies can use all space left after the engine tokenizes the prompt.
**Apply recommended settings** restores the selected model's default sampling
preset when one exists. The sidebar docks on wide windows and floats over
the conversation in narrow ones. macOS supplies the sidebar material. Menus
and floating panels blur the underlying scene in Metal. Reduce Transparency
selects opaque surfaces. The sidebar, reading column and composer move
together on wide windows. Clicking the activity preview reveals the full
turn in place. Reduce Motion keeps these transitions instantaneous.

The [expanded sidebar](../docs/desktop/workbench/sidebar.png),
[search palette](../docs/desktop/workbench/search.png) and
[floating inspector](../docs/desktop/workbench/inspector.png) use
disposable sample conversations and metrics. Headless images show a solid
sidebar because there is no desktop behind the window.

## Build

Use macOS on Apple Silicon with the developer tools and Blood 0.0.24.
Run these commands from the repository root. The first step places the
pinned Blood libraries beside the checkout. The icon, fonts, glyphs,
license notices and WikiText-2 excerpt live in [resources](resources/).
The build verifies their [checksums](packaging/assets.sha256) before it
stages any files. The font tools require Python 3.11 or later. These steps use Python 3.13, as in CI.

```sh
bash tools/build/checkout_blood.sh .. all
(cd server && blood pkg fetch)
(cd desktop && blood pkg fetch)
cd desktop
make check
BLOOD_NO_VERDICT_CACHE=1 make test
python3.13 -m venv dist/font-tools
dist/font-tools/bin/python -m pip install fonttools==4.69.1 skia-pathops==0.9.2
make bundle PYTHON="$PWD/dist/font-tools/bin/python"
make audit
codesign --verify --deep --strict "dist/Trellis Desktop.app"
```

`dist/Trellis Desktop.app` contains `trellis`, `lfm3_blood` and `trellis-server`
in `Contents/MacOS`. Packaging fetches the pinned arm64 Pi archive once,
checks its SHA-256 digest and bundles Pi and the Trellis extension under
`Contents/Resources/pi`. A separate Node installation is unnecessary.
The build uses Python, the macOS SDK, the
Blood compiler and the Apple signing tools. The application uses native
Blood executables and macOS system frameworks. The audit checks linked
libraries, runtime search paths and unexpected Mach-O files. It does not
establish numerical or visual equivalence. The app uses ad hoc signing and keeps the
bundle identifier `io.mlxl3.desktop` and executable `MLXL3Studio` for updates.
The Dock displays **Trellis**. The build leaves
`/Applications` untouched.

## Source layout

`app/` is one Blood package in the `trellis` namespace. The manifest,
entry point and shared state live in `package.blood`, `main.blood` and
`state.blood`. Blood discovers the modules and their tests recursively.

| Under `app/` | Responsibilities |
| --- | --- |
| `shell/`, `macos/` | Navigation, settings, native system services and Objective-C bridges |
| `chat/`, `agent/`, `workspace/` | Conversations, tools, projects and shared workspaces |
| `engine/`, `server/` | Inference transport, command line and local API server |
| `models/`, `hub/`, `quantize/` | Model registry, downloads and conversion |
| `lab/`, `media/` | Calibration, comparisons, image and SVG generation |
| `store/`, `updater/` | Persistence, migration, recovery and app updates |

## Local data

- The application stores tasks, drafts, project folders and preferences in
  `~/Library/Application Support/io.trellis.blood/workspace.json`. The previous
  valid version is kept as `workspace.json.backup`. Home and each task keep
  their own draft text, attached images and one-shot Plan setting. Editing
  or retrying a question restores its images.
- On launch Trellis merges missing conversations from the Rust desktop and
  Rune prototype into the local history. Existing Blood tasks, selections
  and drafts take priority. Trellis remembers imported IDs so deleting a
  conversation in Blood does not bring it back on the next launch.
  A project is reattached only if already known and accessible in Blood.
  Shell grants and private Pi state stay with the original app.
  The source files are read only. Set `MLXL3_CONVERSATIONS_PATH` to select
  one source, or `TRELLIS_IMPORT_RUST_HISTORY=0` to disable automatic import.
- Select a local checkpoint on the Models page or set `TRELLIS_BLOOD_MODEL`.
  The managed target directory follows `MLXL3_MODELS_DIR` when set. An empty
  override keeps the default Rust desktop model folder. Discovery leaves
  the model files and the separate drafts folder in place.
  LFM3 1.7B EXL3 MCG, including exports from Quantization Studio, can use a LiquidAI BF16 draft
  via `TRELLIS_BLOOD_DFLASH2`. LFM3 takes priority during initial discovery.
  Muse-Glimmer 1.5 30B EXL3 Mul1 3.0 bpw supports text, image chat, `tool_calls`
  (`<atem:function_calls>`) and stdio MCP on the Agent page. Muse can
  negotiate up to **1,048,576 positions**. Global FP16 KV storage grows
  with use, while local layers keep a 2,048-position sliding window.
  The negotiated capacity does not guarantee room for a full prompt of
  that size on a given Mac. The native Metal path supports prefix reuse,
  TensorOps on compatible hardware and EXL3 vision.
  On TensorOps hardware, pick the matching Muse assistant as a separate
  draft for DFlash2.
  New Muse profiles request maximum context and greedy sampling. Saved
  custom tuning takes precedence. Muse verifies draft tokens with the selected
  sampling settings. Widths 1–15 are supported (default 15). Try 7 for sampled
  text. The optional **Greedy decoding** preset sets temperature to 0,
  repetition to 1 and presence to 0 without reloading the model.
  The draft is skipped for images, constrained JSON and logit bias.
  Mistral 5 Nano (NemoChonk turboderp or WynnD QAD), Qwen4 35B-A3B and
  Cyber-Frost 35B use sharded EXL3 Mul1 weights. The desktop does not hard-cap
  a family at 2,048 tokens: it passes the requested context to the engine,
  reads the negotiated `context_limit` and the model capacity
  `model_context_limit` from `ready`, and falls back to 2,048 tokens only for
  an older or limited bridge that does not report them. This candidate accepts
  up to 327,680 requested tokens for Nano and 262,144 for Qwen4/Cyber-Frost
  (all 40 Qwen4 expert layers stay resident on 24 GiB Macs via the 18 GiB auto
  RAM budget, configurable with `TB_QWEN_RAM_BUDGET_MIB`).
- **Models & DFlash** controls speculative decoding. LFM3 supports a draft
  width of 1–15 (default 3). Qwen4/Cyber-Frost supports MTP depths 1–3.
  Nano shows an experimental MTP toggle only when the loaded bridge reports
  a compatible head. It starts disabled and supports depths 1–2. Nano can
  verify greedy or sampled text within the first 2,048 tokens. The target
  model chooses every token with your current sampling settings. MTP requires
  at least three tokens left to generate. Requests with images, tools,
  reasoning, logit bias or constrained JSON use standard decoding.
  The engine switches back to standard decoding after four
  or more verification blocks if fewer than 75% of the draft slots have
  contributed a token. Short or unpredictable replies can still be slower.
  Set `MLXL3_NEMO_MTP_COUPLED=0` to restrict Nano MTP to greedy requests.
  The desktop remembers sampling, context and acceleration settings per model.
- The native Blood **Agent** supports unsandboxed `bash`
  (inherits user `PATH`/`HOME`, timeout 60 s default / 600 s max, real-time
  nonblocking stdout/stderr streaming with immediate process-group kill on
  Stop/unload, head+tail truncation saving full logs to `/tmp/trellis-bash-*.log`),
  automatic execution of allowed project tools, a separate confirmation for local HTML previews,
  and mixed multi-call batches
  with before/after checkpoints, automatic `AGENTS.md`/`CLAUDE.md`/`.trellis/rules.md`
  discovery, `@file` mention expansion and a 3-strike RepeatGuard.
  The MoE CLI accepts an optional `--context-length N` to reserve a larger
  context for the same input. Full-length quality, peak memory and latency
  still require validation. History, drafts, attachments and tool results
  follow the negotiated limit. LFM3, Nano, Muse and Qwen4 use model-specific
  Agent prompts (see Agent below).
  The Models page opens a native folder picker. Refresh scans
  the model registries and local directories, preserving valid selections.
  Targets and drafts have separate lists. Weights are not included.
  With **Load model on startup** enabled, the bridge starts once the window
  opens. You can also load a model from the library, apply a context limit
  from the inspector, or send a message to load the selected model.
  Vision-capable engines accept PNG/JPEG/WebP attachments in the composer
  (up to 5 MiB raw each). Pi receives inline images with each new prompt.
  Imports from Rune preserve up to 8 MiB of pictures per turn or draft.
  The local vision bridge accepts up to 16 MiB per encoded request including
  the images. Text alone and other requests retain their 8,000,000-byte limit.
  The composer and Settings expose the same choices. LFM3 offers on/off.
  Qwen4 offers off, low, high and extra high. Nano offers off, low and high.
  Muse supports low through extra high without a dedicated off level.
  The bridge uses one JSON line per request or event. The UI rejects an
  incompatible handshake. Idle unloading applies to a ready desktop engine.
  Generation, tool approval and local server activity suspend the timer.
  Text requests can reuse the prompt prefix within a task on LFM3, Nano,
  Muse and Qwen4. Requests containing images allow reuse only on Qwen4.
  **Memory saving** disables prefix reuse and pauses automatic calibration.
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
- **Lab → Compare** sends a shared text prompt to two installed models
  or to one model at two different reasoning levels. Brief, Balanced and
  Extended map to `low/high/xhigh` on Qwen4, `low/high/max` on Nano and
  `low/medium/high` on Muse. LFM3 supports comparison between models only.
  Pick an output limit (128–4,096 tokens) or use
  the remaining context. Each model gets a fresh Metal process and a greedy
  request without task history, tools, draft decoding or prompt reuse.
  Starting a comparison unloads the idle Agent model. Stop or leave the page
  to cancel. The Agent draft, model selection and conversation stay intact.
  A completed run contributes measurements even if the other model fails.
  Time to first text starts at request submission and excludes model loading.
  The local vote requires two nonempty completed answers and resets on a new
  comparison.
  The optional live test requires `TB_COMPARE_ENGINE`, `TB_COMPARE_A` and
  `TB_COMPARE_B` (absolute executable and two local model paths). Run
  `blood test app --release -k "Native comparison integration real Metal"`
  under the shared GPU lock. It checks a short Paris answer and cancellation
  during generation; different checkpoints can give different answers.
- **Agent Studio** opens from the clock button in a project conversation.
  Choose two revisions, pick a file and switch between the diff and the saved
  content. Edit or restore a file after reviewing the change. Studio takes a
  backup and refuses the write if the file changed on disk. **Private branch**
  copies the revision to its own directory. Applying a file back to the source
  takes another confirmation. **ZIP** exports the selected revision to Downloads.
- An ordinary conversation branch keeps the selected message prefix and the project folder. It
  starts with independent tool history and no inherited grants. A shared
  project folder still reflects its current files. Editing starts before the
  question and puts it in the composer. To remember a question, enable memories,
  select the bookmark beside the question, edit the text and confirm.
  A task records the IDs of available memories on its first turn. Later
  additions apply to new tasks. Disabling memories stops their inclusion
  in the prompt.
- **Projects** imports individual text files, PDFs and folders. A folder scan
  skips hidden entries, symbolic links, `node_modules` and `target`. The desktop
  processes one file per tick and stops if you switch projects. PDFKit extracts
  text with OCR fallback. A question can retrieve up to five excerpts from the
  current project. Expand a source under the answer to read the saved excerpt,
  filename and PDF page when available.
- Near the context limit, the composer offers **Prepare summary** after a
  completed reply. This prepares a Plan request for review. Send it, then use
  **Continue in new task** to place the reply in the home composer with Plan
  enabled. An existing home draft blocks the transfer. Neither action sends
  a message automatically.
- Code blocks show language icons, copy and full-screen controls. Escape
  returns the keyboard to Blood and exits an enlarged preview. Long fixed-height
  blocks use a scrolling window of numbered lines. Blocks over 256 KiB or
  4,096 lines, or over 512 lines with wrapping or tabs, use plain text.
  The **Preview** tab is opt-in. It accepts HTML
  up to 2 MiB and Markdown, CSV, TSV or JSON up to 64 KiB. Markdown supports
  basic headings and list items. Quoted and irregular tables fall back to
  plain text. The macOS host embeds one non-persistent WebKit view via
  `app/macos/preview_mac.m`. An isolated frame permits inline JavaScript and CSS.
  The content policy blocks remote resources (including CDNs) and forms.
  Embedded pages have no native message bridge. Code copy uses the parsed
  source even when the preview is open.
- The desktop launches Pi in offline RPC mode with a separate agent directory
  and session for each task under `agent-workspaces/<id>/pi`. The workspace
  is the chosen project or a private `files` directory beside `pi`.
  The first prompt after an import or branch includes a bounded excerpt
  of prior dialogue. Pi can resume its own session on subsequent turns.
  The private Blood server listens on a system-assigned loopback port and
  requires an ephemeral credential. Its lifetime follows the loaded model.
  The public server settings do not affect that listener.
  Pi's built-in tools and automatic extension discovery are disabled.
  The desktop offers `read`, `list`, `search`, `grep`, `find` and `ls`
  by default. Write and edit require explicit permission. Bash also requires
  a selected project and its own grant. Each operation is checked again
  against the active task, including traversal and symlink checks.
- The Agent sees the names and descriptions of enabled skills. It can call
  `list_skills` and use `read_skill` to fetch a selected `SKILL.md` or a text
  resource under its directory. Skills that disable model invocation stay
  out of the model's catalog.
- With a vision-capable model and a selected project, the Agent can request
  a `screenshot` of a local HTML page. Each request requires explicit approval,
  even when other tools run automatically. A temporary WebKit view renders the page at
  960 × 640 and can simulate clicks, typing, key presses and waits. A request
  can include up to 64 steps and four snapshots. This tool captures just the
  rendered page and has no access to the Mac desktop.
- Settings has seven tabs: General, Appearance, Models & memory,
  Conversations, Connections, Privacy and Updates. Appearance covers the six
  styles, system/light/dark theme, neutral/rose/amber/custom accent with a hex
  field, reading width, text size 12–24 pt, density, font, bubbles and sidebar
  width. Models & memory adds Battery, Balanced and Performance presets
  (target contexts of 4,096/8,192/32,768 and idle unload after 1/5/15 minutes).
  The presets account for model capacity, current usage, RAM and memory
  pressure. Battery also enables memory saving.
  General holds language, resume-last-task, native macOS background
  notifications (`UNUserNotificationCenter`), the native `NSStatusItem`
  menu bar item and the global `⌥⇧Space` show/hide hotkey (`Carbon`
  HIToolbox, no Accessibility permission prompt). The composer includes native
  macOS microphone dictation (`Speech.framework` + `AVAudioEngine`).
  Connections holds Hugging Face and MCP preferences. The **Hugging Face**
  page searches repositories, shows model cards, branches, tags and variants,
  and allows resuming a partial download after restart. Privacy shows local
  processing and image autosave. **Updates** selects the stable or beta
  channel. The installed app checks GitHub Releases in `0xZKnw/trellis`
  once at launch for `v` desktop tags and `blood-engine-v` engine tags.
  Turn off **Check at launch** under **Settings → Updates** for manual checks only.
  This background request only fetches release metadata. A dot on Settings
  opens Updates, where you can check again or choose a download. Previews
  and unbundled runs skip the launch check. Installation verifies the download,
  stages the application or engine and keeps a rollback copy until the
  replacement reports a successful launch.
- **Quantization Studio** loads a single dense LFM3 1.7B BF16 checkpoint,
  captures activation rows, encodes EXL3 MCG and validates the export using
  the bundled Blood engine. The local path runs offline with Metal and
  Accelerate. You can select a folder with regular files or a Hugging Face
  `owner/repo`. The latter requires the `hf` CLI and uses the inspected
  revision. The worker verifies the weight file size, SHA-256 and local
  layout before conversion. Choose a new output directory, the target bit
  rate (2–8) and optional prefixes to retain as F16. The output head shares
  the embedding table. Calibration uses WikiText-2 or your text. Supply
  a separate text to measure perplexity and KL divergence. Completed
  models are added to the registry. Publishing via `hf` defaults to private
  and requires a separate confirmation and a new or empty destination.
  See [native conversion](../docs/CLI.md#native-exl3-conversion) for the CLI.
- **Activity** shows memory pressure and offers manual calibration. The
  desktop runs two prompts per setting, including a baseline with acceleration
  off. It tests DFlash widths 1–15 on LFM3 with a loaded draft or MTP depths
  1–3 on Qwen4/Cyber-Frost. Automatic calibration waits for 30 seconds of idle
  time and reuses a saved result when available. High memory pressure blocks
  calibration and interrupts a run in progress.
- **Settings → Conversations** previews missing tasks from native or Rune v1/v2
  snapshots. Choose whether to import projects and memories alongside tasks.
  Import preserves existing drafts and backs up the active workspace before
  writing. Memories use `workspace.json.memories.json` with a limit of 64
  entries, 500 characters per entry and 4,000 characters in total. History
  recovery inspects `workspace.json.backup`, `.initial-v3` and
  `.before-restore` copies, preserves a damaged current file as `.damaged-*`
  and restores explicitly. Imported tasks have no filesystem permissions.
  Export requires a new file. The portable snapshot can contain private text,
  embedded images, project documents, memories and preferences.

## Local API

Open **Server** from Search (⌘K). Select a model, enter a port from 1024
to 65535 (default 8080) and optionally override the context length. Leave
the field blank to use the model setting. Starting the server unloads the
desktop engine. Stop it before sending an Agent message or changing models.

**This Mac** listens on `127.0.0.1` by default. **Network** binds all IPv4
interfaces (`0.0.0.0`). Use this option only on a trusted network because
HTTP carries the bearer token and requests in clear text. On another device,
replace `127.0.0.1` in the base URL with the Mac's network address.

Once the server is ready, copy its base URL, model ID, token or test command.
The copied curl command contains the live key. The desktop generates a fresh
key at every start and passes it via `TRELLIS_BLOOD_SERVER_TOKEN` to the server
process. The key stays out of process arguments, workspace files and the
desktop lifecycle log. The server does not forward the key to its engine.
See [server](../server/README.md) for routes and limits.

## Validation

`make test` uses CPU fixtures. `ui.FakeShell` and `ui.OutlineText` exercise
the view tree without native drawing. The JSONL integration fixture launches
a disposable text process, verifies two consecutive messages on the same
connection, then returns an invalid event. Separate tests check execution of
allowed tools, refusal of disallowed calls and confirmation of local HTML
previews. No model is needed for those fixtures.

For a real desktop round trip, run `blood test app/engine/agent_live_tests.blood
--release --timeout 780 --show-output` under the GPU lock with
`TB_REASONING_MODEL` and `TB_REASONING_ENGINE` set to absolute local
paths. Set `TB_REASONING_DRAFT` to test a matching assistant. The test
asks a question in French and reads a file from a disposable project.
Set `TB_AGENT_RECOVERY=1` to ask the same model for three ordered reads.
The middle one targets a synthetic binary. The test checks the diagnosis,
both references and the delivery day, and rejects leaking the binary marker.
It skips model execution when the model path is unset.

Real snapshots **use the GPU**, even without a visible window. The fixture
path bypasses model discovery, history and preferences. For example, with
the GPU available:

```sh
"dist/Trellis Desktop.app/Contents/MacOS/trellis" \
  --headless-render "$PWD/dist/estampe.png" --frames 3 \
  --scene estampe --english --reference-size
```

Scenes include `workbench-new`, `workbench-thinking`, `workbench-thinking-open`,
`workbench-answer`, `estampe`, `estampe-light`, `chat` (legacy fixture name, Agent page), `settings`
and each settings tab (`settings-general`, `settings-appearance`, `settings-models`,
`settings-conversations`, `settings-connections`, `settings-privacy`, `settings-updates`),
`models`, `inspector`, `search`, `server`, `projects`, `data`, `activity`, `lab`,
`graphite`, `minimal`, `aurora`. `--reference-size` uses 980 × 600 points, `--compact`
820 × 600 and `--wide` 1440 × 780. `--expanded` opens the sidebar.
The model name in the visual fixture comes from the original Rune demo;
the fixture is independent of supported inference architectures.

After building the bundle, run these checks from the repository root.

```sh
python3 tools/inference/api/check_local_api.py                  # disposable CPU child
python3 -B tools/inference/models/test_qualify_bridge.py           # benchmark harness fixtures
python3 tools/desktop_smoke/render_desktop.py                   # Metal, 16 scenes
python3 tools/desktop_smoke/run_desktop_smoke.py --model "$MODEL_DIR"
python3 tools/inference/api/check_local_api.py --metal "$MODEL_DIR" "$DRAFT_DIR"
```

The last two commands require the GPU and local weights. Run them one at a
time, with no other loaded model. The desktop smoke test compiles a temporary
copy with a test that drives `update` and the signed bridge, saves the first
answer and restores the conversation for a second turn. It does not open a
window. The HTTP test uses the signed server and bridge to compare a greedy
JSON answer with the concatenated SSE answer. Neither test measures speed.

For a sharded model, omit `"$DRAFT_DIR"` in the HTTP test. The additional
`python3 tools/inference/models/check_moe.py --full "$MODEL_DIR"` check exercises the signed
engine directly, including cancellation and restart. Add `--allow-battery`
to that check for functional testing off AC power. Voice input and native
permission dialogs require separate checks. Headless
images do not validate native window focus, input methods or pixel parity.

The [engine README](../README.md) includes historical measurements from earlier binaries.

### Native conversion checks

After building the bundle, run the CPU checks from the repository root.
`verify_qconvert_codec.sh` requires CBMC. It checks bounds and indexing
with stubbed BLAS and LAPACK calls.

```sh
bin="$PWD/desktop/dist/Trellis Desktop.app/Contents/MacOS"
python3 -B tools/cli/test_quantize_cli.py "$bin/lfm3_blood" "$bin/trellis"
bash tools/proofs/verify_qconvert_codec.sh
```

For the full GPU test, set `SOURCE` to an absolute path to the dense
LFM3 1.7B BF16 folder and `VALIDATION` to a separate text file with
at least 33 tokens. Run this alone on the GPU. It uses the signed worker,
an isolated registry, the default WikiText-2 calibration text, 128 rows
and sequences of 128 tokens. Allow space for both the temporary candidates
and the export. The result remains in `$work/converted`.

```sh
bin="$PWD/desktop/dist/Trellis Desktop.app/Contents/MacOS"
work=$(mktemp -d)
(
  cd desktop || exit 1
  MLXL3_HOME="$work/registry" TB_QC_WORK="$work" TB_QC_BIN="$bin" \
  TB_QC_SOURCE="$SOURCE" TB_QC_VALIDATION="$VALIDATION" TB_QC_BITS=5 \
  BLOOD_NO_VERDICT_CACHE=1 "$HOME/.blood/bin/blood" test app/quantize/quantize_tests.blood --release \
    --timeout="trellis.Studio converts BF16 with the bundled worker and registers the export=3100"
)
"$bin/lfm3_blood" inspect "$work/converted" --summary
python3 -B tools/desktop_smoke/run_desktop_smoke.py --model "$work/converted"
```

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
