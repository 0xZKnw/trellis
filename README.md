<p align="center">
  <img src="desktop/resources/AppIcon.png" alt="" width="92">
</p>

# Trellis

Run language models on your Mac, work with files in a project or connect
an editor to the local API. The desktop, server, inference engine and
EXL3 converter use Blood 0.0.23 and Metal on Apple Silicon.

[Build for macOS](desktop/README.md#build) · [Moving from Trellis Desktop 3](docs/MIGRATION.md) · [Local API](server/README.md) · [Discord](https://discord.gg/9hU46NVNnY)

![Trellis Workbench](docs/desktop/workbench/home.png)

This branch contains the native Blood implementation. The
[previously published releases](https://github.com/0xZKnw/trellis/releases)
and their installers have their own compatibility requirements. The new
app runs alongside the previous desktop and can import its conversations
on first launch. Bring your own checkpoints. The repository includes the
[synthetic decoder fixture](engine/reference/fixtures/) and
[validation data](tests/fixtures/), plus the icons, fonts and calibration
sample needed to package the desktop.

## What runs locally

- **Native desktop** — the macOS Blood UI in [desktop](desktop/README.md) connects
  directly to the resident Blood/Metal engine.
- **Local API** — [trellis-server](server/README.md) exposes OpenAI, Anthropic
  and Ollama endpoints, streaming, tools and embeddings. The default listener
  is local. Network access requires an API key.
- **LFM3, Mistral 5 Nano, Qwen4 and Muse-Glimmer** — the Blood/Metal decoder in `engine/src/`, built as
  `./build/bin/lfm3_blood`. It is native and runs without Python at runtime.
- **Tiny CPU Trellis fixture** — the scalar CPU reference decoder in `engine/reference/runtime/`,
  built as `./build/bin/trellis_decoder`. The **Trellis** sections below apply only to
  this tiny fixture program.

## Project map

| Area | Start here |
| --- | --- |
| Native engine | [Models, bridge, conversion and CPU reference](engine/README.md) |
| macOS app | [Desktop sources and packaging](desktop/README.md) |
| Local API | [Server, protocols and configuration](server/README.md) |
| Integrations | [Retrieval and MCP examples](integrations/README.md) |
| Development | [Build, verification and benchmark tools](tools/README.md) |
| Qualification | [Build and licenses](docs/BUILD_AND_LICENSES.md), [parity status](docs/PARITY_STATUS.md) and [measurements](docs/research/2026-12-26/nightshift/) |

## Run the signed bundle from a terminal

Build [the macOS application](desktop/README.md) first. These examples use
the three sibling executables inside the same bundle. Registry commands
read the same file as the desktop. Set `MLXL3_HOME` to an absolute directory
for an isolated registry. Removing an alias leaves its weights in place.

```sh
trellis="$PWD/desktop/dist/Trellis Blood.app/Contents/MacOS/trellis"
"$trellis" register demo "$MODEL_DIR"
"$trellis" list --json
"$trellis" inspect demo --summary
"$trellis" run demo -p "What is the capital of Portugal?" --max-tokens 64
"$trellis" run demo
"$trellis" serve demo --port 8000 --api-key-stdin
"$trellis" mcp list --json
"$trellis" remove demo --expected-path "$MODEL_DIR"
```

In interactive mode, each line starts a turn. Use `/clear` to discard the
conversation or `/quit` to leave. Pass `--image FILE` with `-p` on a vision
model. For `serve`, supply a secret on stdin. The alternative `--api-key`
exposes the key in process arguments. See the [parity report](docs/PARITY_STATUS.md)
for tested configurations and limits.

## Native EXL3 conversion

In **Models → Quantization Studio**, inspect an LFM3 1.7B BF16 directory
containing regular `config.json`, `tokenizer.json` and `model.safetensors`
files. Choose a new output folder and select **Convert to EXL3**. The app
runs its own Blood engine with Metal and Apple Accelerate. It never imports
Python code from the source checkpoint. The bundled WikiText-2 excerpt
provides offline calibration. Give a separate validation file with at least
33 tokens for teacher and EXL3 perplexity and KL divergence over at most
256 predicted tokens.

Both `trellis quantize` and `lfm3_blood quantize` take a single JSON request
on stdin and emit JSON lines. This example uses `jq` to build the requests.
Set `SOURCE`, `OUTPUT` and `JOBS` to absolute paths. The parent of `OUTPUT`
must already exist. `OUTPUT` itself must be new.

```sh
engine="$PWD/desktop/dist/Trellis Blood.app/Contents/MacOS/lfm3_blood"
probe=$(jq -cn --arg source "$SOURCE" '{operation:"probe",source:$source}' |
  "$engine" quantize | jq -ce 'select(.type=="result") | .result')
jq -cn --argjson source "$probe" --arg output "$OUTPUT" --arg jobs "$JOBS" \
  --arg validation "${VALIDATION:-}" --arg calibration "${CALIBRATION:-}" \
  '{operation:"convert",source:$source,output:$output,jobs:$jobs,
    settings:{bits:5,rows:128,sequence:128,excluded:[],
              calibration:$calibration,validation:$validation}}' |
  "$engine" quantize
"$engine" inspect "$OUTPUT" --summary
```

The standalone binary looks for `calibration/wikitext2.txt` next to the executable
or under the app's Resources directory. Set `CALIBRATION` to an explicit file
when running from a source build. The worker accepts 32–8192 activation rows
and sequences of 32–4096 tokens. It repeats short calibration text as needed.
Integer rates from 2 through 8 encode one candidate per projection. Fractional
rates compare both neighboring encodings on the captured rows and allocate
bits within the requested budget. The achieved average is recorded in
`mlxl3_convert_report.json`. Exclusions match whole module prefixes such as
`model.layers.0`. These weights and the tied embedding stay in F16.
The CLI leaves registration to the caller. Studio registers only completed
exports. The optional Hub workflow is described in the [desktop guide](desktop/README.md).

## Sharded text models

The same `lfm3_blood` executable selects its decoder from `config.json`.
For Mistral 5 Nano, the supported exports are NemoChonk EXL3 Mul1 2.12 bpw
(turboderp and WynnD QAD) with `tekken.json`. For Qwen4 35B-A3B and
Cyber-Frost 35B, the decoder expects `qwen4_moe`, EXL3 Mul1,
`tokenizer.json` and the separate `ngram_embedding.safetensors` table.
For **Muse-Glimmer 1.5 30B**, use the 3.0 bpw EXL3 Mul1 export
[`Honkware/Muse-Glimmer-1.5-30B-exl3-3.0bpw`](https://huggingface.co/Honkware/Muse-Glimmer-1.5-30B-exl3-3.0bpw/tree/43024710a25b9aafbe4f226686bf0855ae89421f),
including `config.json`, `generation_config.json` and `tokenizer.json`.
Supports direct text replies, chat history, `reasoning_effort`, FP16 KV cache,
2,048-token sliding attention, cross-turn prefix reuse, `Mul1Mpp` prefill
up to **1,048,576 positions**, and native Metal EXL3 vision (`engine/src/models/muse/muse_vision.blood`,
50 layers streamed), `tool_calls` (`<atem:function_calls>`) and stdio MCP (`set_mcp`).
The 13 global layers grow their FP16 cache on demand from at most 4,096
positions. At the full positional limit those layers alone require 13 GiB
in addition to the model. The bridge checks the Metal working set before
processing a prompt and before each extension. A smaller device can load
at the full limit and will reject inputs that exceed its actual budget.

Keep the index and all its shards together. The engine validates headers,
keeps the active expert weights in reusable Metal buffers and reads the
required n-gram rows on demand. Leave `TRELLIS_BLOOD_DFLASH2` unset for these
models.

The bridge reports the effective context in `ready.context_limit`. The prompt
and answer share this budget. Request a smaller allocation with
`--context-length N` when memory is limited.

| Model | Maximum requested context | Attention above 2,048 tokens | Multimodal / Tools / JSON |
| --- | ---: | --- | --- |
| LFM3 1.7B (5/8 bpw) | 262,144 | hybrid | DFlash2 (1–15 proposals), `tool_calls`, `json_schema`, stdio MCP (`set_mcp`) |
| Mistral 5 Nano (`turboderp` / `WynnD QAD`) | 327,680 | DSA + prefix cache | Experimental MTP (SC heads, depth 1–2, sampling by opt-in), `reasoning_effort`, `tool_calls`, `json_schema`, stdio MCP (`set_mcp`), native Metal EXL3 Pixtral vision (`engine/src/models/nano/nano_vision.blood`, 30 layers streamed, 0 audio tensors in local exports) |
| Qwen4 and Cyber-Frost 35B | 262,144 | QSA (40/40 resident on 24 GiB Macs via 18 GiB auto budget) | opt-in MTP (`--mtp`, `set_mtp`), `reasoning_effort`, `tool_calls`, `json_schema`, stdio MCP (`set_mcp`), native BF16 Metal vision + interleaved M-RoPE (`engine/src/models/qwen4/q4_vision.blood`) |
| Muse-Glimmer 1.5 30B | 1,048,576 | 2,048-token sliding window, incremental global FP16 KV every 4th layer | `reasoning_effort`, prefix reuse, `Mul1Mpp`, `tool_calls`, stdio MCP (`set_mcp`), native Metal EXL3 vision (`engine/src/models/muse/muse_vision.blood`, 50 layers streamed) |
| LFM2.5-Embedding-350M | — | BF16 checkpoint, FP16 CLS projections, BF16 mean pooling, Metal 4 MPP `matmul2d` `32×64` | Native embeddings (`/v1/embeddings` float & base64, `/api/embed`, `/api/embeddings`) |
| Unlimited-SVG 8 bpw | — | DeepEncoder SAM + CLIP-L + DeepSeek-V2 MoE | Image-to-SVG byte-for-byte identical to Rust (`test_rgba.png`: 8.87 s cold M5) |
| Qwen-Image-2.1 Turbo EXL3 4-bit | — | Qwen3-VL Q4 text encoder + 32-block EXL3 DiT (Metal 4 MPP) + RGBA VAE | Native text-to-image (`512×512`, 8 steps: **39.68 s** M5; zero Python/MLX) |

These limits describe allocation and admission. Full-window `262k`/`327k` quality
and latency sweeps are not run by default; targeted checks (`512`–`8,192` tokens,
65k Qwen4 superchunk prefill, 2,251-token Muse ring wrap) are logged in `opti.md`.
To cap Qwen's RAM budget explicitly, set `TB_QWEN_RAM_BUDGET_MIB` (e.g. `12g` or MiB ≥ 4096);
to cap its context independently, set `TB_QWEN_LONG_CONTEXT` to 0, 1, 2, 3 or 4 for
2,048, 8,192, 32,768, 131,072 or 262,144 tokens respectively.

`lfm3_blood bridge` also includes a native stdio JSON-RPC 2.0 MCP client
(`engine/src/bridge/mcp_client.blood`, protocol `2025-11-25`) supporting `set_mcp` (`servers[]`
or `config_path`), `mcp_tool_catalog`, direct `mcp_call`, and `mcp_enabled` +
`tool_rounds` loops on Qwen4/Cyber-Frost and NemoChonk.

For a long CLI run, use `--prefill --prefill-progress` to print the number
of completed prompt tokens, the total and elapsed nanoseconds on stderr.
The first and last chunks are reported, with intermediate updates at least
1,024 tokens apart. The generated text and token IDs stay on stdout.

Set `prefill_progress: true` in a bridge request to receive generation status
events. Use SIGUSR1 to cancel the active request.

To reuse a prompt prefix on LFM3, Nano, Muse or Qwen4, keep the same bridge
process, pass a stable nonempty `conversation_id` and set `reuse_prompt_cache`
to `true`. Send the full history on each turn. Set `reuse_prompt_cache` to
`false` for independent requests. Legacy LFM3 clients that omit both fields
share a single process-local cache. Check `stats.cached_prompt_tokens` and
`stats.evaluated_prompt_tokens` to see which rows ran.

Qwen4 reuses the full committed prefix when the new prompt extends it.
Previously embedded images must keep their exact data URLs, positions
and geometry. Replacing an image invalidates that prefix. Nano and Muse
disable cross-turn reuse on image requests.

`lfm3_blood image-info MODEL_DIR` inspects a local `Qwen-Image-2.1-Turbo-EXL3-4bit`
checkpoint and checks auxiliary weight availability (`text_encoder`, `vae`,
`processor` inside the local HF cache). `lfm3_blood image --variant turbo
--model DIR --prompt TEXT --size 512 --steps 8 --seed N --output PATH` runs
100% native Blood + Metal text-to-image generation (zero Python/MLX/Rust):
`Qwen3-VL` MLX 4-bit affine text encoder (36 streamed layers), `QwenImage21`
32-block EXL3 4-bit DiT with Metal 4 MPP `matmul2d`, FWHT-128 Hadamard
rotations, cached `t=0` text-prefix K/V, barrier-free `simd_sum` FlashAttention,
8-step `Qwen21TurboScheduler`, and `QwenImage21VAE` RGBA encoder/decoder with atomic
ImageIO PNG output (`512×512` cold M5: **39.68 s** EN, **39.85 s** FR;
Turbo-only; supports `--reference-image PATH --strength F` Img2Img editing).

`lfm3_blood svg-info MODEL_DIR` inspects Unlimited-SVG checkpoint metadata.
`lfm3_blood svg MODEL_DIR --image PATH` runs native image-to-SVG generation on
Apple Silicon Metal (macOS ImageIO/CoreGraphics image decoding with EXIF
orientation and white alpha compositing, or pure PPM; PIL-exact 2048×2048
bicubic pad and BF16 rounding; DeepEncoder SAM ViT-B 12 blocks + neck + CLIP-L
24 layers + projector; DeepSeek-V2 12-layer EXL3 8 bpw MCG MoE LM with NeoX
RoPE, dynamic FP16 KV cache, repetition guard and ByteLevel BPE decoding).
It streams the `loaded`, `progress`, `done` and `error` JSONL events expected
by the desktop UI and supports `--max-tokens`, `--temperature`, `--top-p`,
`--seed`, `--progress-every`, `--no-repetition-stop`, `--output PATH` and
`SIGUSR1`/`SIGTERM` cancellation. Verified byte-for-byte identical to the
Trellis 3.0.9 Rust/MLX runtime on square RGB (361 B) and non-square RGBA PNGs
(115 tokens, transparency composited on white); current cold M5 timing with raw
BF16 GEMM and register FlashAttention accumulators is **8.87 s** on
`test_rgba.png` (335 B) and **8.93 s** on `test_square.png` (361 B). Set
`TB_SVG_PROFILE=1` to print per-stage encoder timings on stderr.

Qwen4-35B and Cyber-Frost-35B checkpoints carrying `mtp.*` also support
opt-in native MTP speculative decoding via `--mtp` / `--no-mtp` / `--mtp-depth 1..3`,
live `set_mtp` RPC, or `TB_QWEN4_MTP=1` (with `Q4M-EVICT` confidence truncation,
`Q4M-LOOKUP` prompt lookup and eager expert warmup; opt-outs
`TB_QWEN4_MTP_EVICT=0`, `TB_QWEN4_MTP_LOOKUP=0`, `TB_QWEN4_MTP_WARM=0`).
On first use Blood builds an affine Q4 shortlist for draft proposals. The
cache lives in `Drafts/qwen4-mtp-q4-v1/` beside `MLXL3_MODELS_DIR` (by default
under `~/Library/Application Support/io.mlxl3.desktop/`). A matching Trellis
entry is reused after digest and cosine checks. Preparation failures fall
back to the full head. Set `TB_QWEN4_MTP_COMPACT=0` to skip this cache.
The legacy `MLXL3_QWEN4_MTP_COMPACT` is read when the native setting is
absent. Both accept only `0` or `1`. The target always verifies with the full
vocabulary. With sampling enabled, the target draws each token
from the distribution for its committed prefix. A mismatching proposal ends
the block and the target's draw supplies the correction. Image requests,
constrained JSON and logit bias use ordinary decoding. Inspect
`stats.mtp_mode_reason`, `stats.mtp_proposed` and `stats.mtp_accepted` per turn.

Nano SC checkpoints with a bundled head expose experimental MTP in the
bridge. It is off by default. Start with `--mtp --mtp-depth 1` or send
`{"type":"set_mtp","enabled":true,"depth":2}`. Use `temperature: 0`,
`repetition_penalty: 1`, zero presence and frequency penalties and at
least three output tokens. The draft uses dense attention up to 2,048
positions. The target can keep generating past that boundary using ordinary
decoding. Nano MTP rebuilds its prompt state each turn and skips speculation
for images, logit bias, constrained JSON, tools or active reasoning. Set
`"mtp":false` on a request to disable it for that turn.

To try sampled Nano MTP, start the bridge with both
`MLXL3_NEMO_MTP_COUPLED=1` and `--mtp`, then use a positive temperature.
The draft proposes greedy candidates. The target samples once per output
token and keeps only matching proposals. Check `stats.mtp_sampling` and
`stats.mtp_proposed` to confirm that the path ran. The environment flag
alone does not enable MTP. This mode is experimental and can be slower
than ordinary sampling.

For a CPU reference check with the original Unlimited-SVG EXL3 8 bpw
weights, set `TB_SVG_CHECKPOINT` to the checkpoint directory when running
`python3 tools/build/build_lfm3.py --test`. The test reads all 12 SAM blocks and
executes the first two on a single 14×14 patch window. A separate 8×8
fixture exercises the SAM neck, all 24 CLIP layers on five positions, and
the projector. The tests compare numerical summaries with independent
NumPy references. Neither probe produces an SVG.

For the full CLIP sequence, set `TB_SVG_FULL_CLIP_CHECKPOINT` to the same
directory with `--test`. This CPU check runs all 24 layers on 1,025 positions
and verifies the 1,057 × 1,280 output, including row delimiters. Its SAM
features are synthetic. Allow several minutes for this test.

```sh
python3 tools/build/build_lfm3.py --output ./build/bin/lfm3_blood
./build/bin/lfm3_blood "$MODEL_DIR" --prompt "Quelle est la capitale de la France ?" --generate 32
```

With the desktop bundle built, run `python3 tools/inference/models/check_moe.py --full "$MODEL_DIR"`
for a functional check under the shared GPU lock. For a standalone build, add
`--engine ./build/bin/lfm3_blood`. Muse runs the text-only checks. It checks the selected
architecture, two short French answers, interruption and recovery.

To check how many tokens the CLI actually processes, use the synthetic
prefill diagnostic on macOS. Choose an unused output directory and set
`--tokens` explicitly. Large inputs can occupy the GPU for hours.

```sh
python3 tools/inference/models/check_moe_window.py ./build/bin/lfm3_blood "$MODEL_DIR" .bench/window-01 \
    --tokens 2048 --timeout 600 --authorize-gpu
```

The diagnostic acquires the shared GPU lock and stops if it is busy. It
requests a context equal to the input length and generates zero tokens.
Inspect `stderr` for live progress. `summary.json` records the last reported
chunk even on timeout, a sampled process RSS peak when available, and the
SHA-256 of the engine. A pass requires the correct token echo, increasing
progress through the final chunk, consistent timings and a full finite logit
vector. The default timeout is 6,900 seconds; the sampled RSS guard is
12 GiB. RSS excludes some Metal allocations. This check covers prefill,
leaving retrieval quality and performance qualification to separate tests.
Run `python3 tools/inference/models/test_check_moe_window.py` for CPU-only tests.

To compare Qwen4 logits (`forward`) or Nano greedy IDs (`nemo`) using a
compatible external reference executable, run
`python3 tools/inference/models/compare_moe.py --rust "$RUST_ORACLE" "$MODEL_DIR"` in an
environment with NumPy. Both processes run sequentially under the GPU lock.
This diagnostic does not launch the installed desktop application.

## Native LFM3 use

Requires local LFM3 1.7B EXL3 MCG weights in `MODEL_DIR` on a Metal-capable
macOS host. You can use the [native converter](#native-exl3-conversion)
to produce an indexed checkpoint with a shared F16 embedding and output
head. The original 5 bpw v2 and 8 bpw layouts are also supported.

Build:

```sh
make lfm3
export MODEL_DIR="$HOME/Models/LFM3-1.7B-EXL3-5bpw"  # or your local export
./build/bin/lfm3_blood "$MODEL_DIR" --prompt 'Quelle est la capitale du Portugal ?' --generate 32
```

`make lfm3` runs `tools/build/build_lfm3.py` with `$(BLOOD)`.
The workspaces pin Blood 0.0.23. Install it with `blood toolchain install 0.0.23`.
The Makefile falls back to `~/.blood/bin/blood` off `PATH`. It creates a fresh
temporary workspace and removes it automatically on success, failure, or
interruption. It stages `engine/src/`, the local `engine/sampling_metal/` package with
independently addressable ranking rows, and the sibling `blood-*` checkouts listed
below. The libraries are published under [0xZKnw on GitHub](https://github.com/0xZKnw?tab=repositories&q=blood-).
To fetch the native dependencies in a fresh checkout, run the following from the repository root.

```sh
bash tools/build/checkout_blood.sh .. all
```

This checks out the revisions in [blood-deps.lock](tools/build/blood-deps.lock)
and verifies the bundled [desktop resources](desktop/resources/). The script stops if a sibling
checkout differs. Use `engine` instead of `all` for the eleven engine libraries
alone. The Metal sampling code ships in this source tree.

`make verify-libs` also tests `tensor`, `tensor-metal`, `nn`, `moe`, `quant`,
`speculative`, `hub` and `llm-api` using the same sibling naming convention.
It runs uncached release tests in temporary copies with separate Blood stores.
For the pinned `blood-llm-api` example that still targets Blood 0.0.19,
the temporary copy uses the server's 0.0.23 lockfile.

The build stages `.blood` sources, `package.blood` manifests, the Metal FFI
in `metal/shim/` and the Accelerate adapter in `engine/src/shim/`. It leaves out
model weights, fixtures, caches and lockfiles. In the temporary workspace
only, each library's `.Git` Metal
dependency becomes `Dep { name: "metal", allow_ffi: true }`; FFI declarations
are preserved. The build writes the absolute path to `build/bin/lfm3_blood`
using `$(BLOOD) build lfm3.main --release -o <absolute path>`. `lfm3_blood` is
git-ignored and removed by `make clean`. The build works offline.

For literal text without chat formatting, use `--raw`. For a known token
sequence, `--tokens` bypasses the tokenizer:

```sh
./build/bin/lfm3_blood "$MODEL_DIR" --raw 'La capitale du Portugal est' --generate 8
./build/bin/lfm3_blood "$MODEL_DIR" --tokens 124894,123 --generate 1 --logits FILE
```

`--logits FILE` requires a path that does not already exist and writes the
first 128000 logits as little-endian f32 values. Add `--timings` for phase
durations on stderr. The CLI and bridge share a limit of 262144 tokens including
the answer. The binary handles the fixed shape/layout of
`0xzknw/LFM3-1.7B-EXL3-v2-5bpw`. The loader also accepts the 8 bpw MCG
layout and selects generic projections for K=8, outside the TensorOps kernel
range. See the [numerical comparisons](docs/PARITY_STATUS.md) for the tested
exports and tolerances. The loader checks tensor names, shapes, types and
codebooks, plus the layer order, dimensions and RoPE parameters in `config.json`
when present. `safetensors.Reader` validates the layout and reads each tensor
from the same open file in chunks of at most 1 MiB. The reader avoids retaining
a second copy of the checkpoint alongside the Metal buffers. Keep the file
unchanged during loading.

### Resident chat and Trellis Desktop

The bridge serves text chat over newline-delimited JSON on stdin/stdout.
It keeps one tokenizer, model, Metal queue and cache in the process. Run:

```sh
export TRELLIS_BLOOD_MODEL="$(cd "$MODEL_DIR" && pwd)"
./build/bin/lfm3_blood runtime-info
./build/bin/lfm3_blood list --json
./build/bin/lfm3_blood bridge "$TRELLIS_BLOOD_MODEL" --context-length 2048
```

Send a line like:

```json
{"type":"generate","request_id":"r1","messages":[{"role":"user","content":"Quelle est la capitale du Portugal ?"}],"temperature":0,"max_tokens":32}
```

Wait for `ready` (bridge protocol 1) before sending requests. Each turn sends
`context_usage`, `delta` events with `phase: "answer"`, then `complete` with
the answer and timing/cache statistics. Send `SIGUSR1` to cancel generation;
the process accepts another request after `cancelled`. EOF closes the session.
Use a unique `request_id` and include the previous turns in `messages`.
The optional first system message and subsequent user and assistant messages
must contain strings; the final role must be user. Use `max_tokens: -1` for the
remaining capacity. Context length 0 selects 262144; larger values clamp to 262144.
An explicit smaller context reduces the allocation for the FP32 KV cache.
Six full-attention layers reserve 6 GiB in total at maximum capacity. The
five sliding layers use 256-row rings (5 MiB total). Position indices and
RoPE remain absolute across wraparound. Long conversations can be passed
through bridge stdin (maximum 8,000,000 bytes per JSON line) to avoid the
operating system's argument length limit.
If `max_position_embeddings` is present in `config.json`, the engine rejects
a requested capacity above that limit.
The bridge accepts up to 16 stop strings of 256 bytes each.

To try the chat bridge in an existing Rune build, launch its executable from
the same shell with `TRELLIS_BLOOD_MODEL` set above:

```sh
MLXL3_EXECUTABLE="$PWD/lfm3_blood" "$RUNE_EXECUTABLE"
```

This override affects only that launch. The managed engine installer and
the bundled engine are unchanged. The LFM3 checkpoint accepts text input.

### Hugging Face Hub

The desktop Hub searches repositories and accepts a direct `owner/model`
or `owner/model@revision` query. Open a result to inspect branches, tags,
the pinned commit, available variants and download sizes. The model card
is available for repositories with a root `README.md` up to 256,000 bytes.
If the default branch has no installable variant, the Hub tries the first
branch or tag containing `bpw`. Selecting a revision explicitly disables
that fallback. File detection alone cannot establish engine compatibility.

The CLI uses the same Hub implementation through the desktop executable.

```sh
./build/bin/lfm3_blood hub search exl3 --limit 10
./build/bin/lfm3_blood hub details "$REPO" --revision main
./build/bin/lfm3_blood hub download "$REPO" --revision "$COMMIT" --folder "$VARIANT_ID"
./build/bin/lfm3_blood hub pending
./build/bin/lfm3_blood hub resume "$JOB_ID"
./build/bin/lfm3_blood hub discard "$JOB_ID"
```

Take the commit and variant ID from `details`. Omit `--folder` for the
root variant. The Hub keeps partial downloads in `.downloads` under the
managed models directory. After a restart, use the pending list to resume
or discard a job. Completed files are checked against available sizes
and LFS SHA-256 digests before registration.

For private or gated repositories, set `HF_TOKEN` or supply a token on
standard input with `./build/bin/lfm3_blood hub auth login`. The token file uses
`HF_TOKEN_PATH`, then `$HF_HOME/token`, then `~/.cache/huggingface/token`.
`hub auth logout` removes the local token file. An environment token
remains active until unset.

### DFlash2 (optional)

`trellis dflash-draft --target MODEL` looks for an existing LFM3 draft.
Use `--inspect DIR` for a particular folder. Adding `--install NEW_DIR`
explicitly downloads a pinned draft into a new directory. Its two files
are verified before installation. Select that directory on the Models
page or set `TRELLIS_BLOOD_DFLASH2`. For Qwen4 and Nano use
`trellis mtp-head --target MODEL` to check the built-in head.

The opt-in test below takes the shared GPU lock and checks responses with
speculation off and on. It also checks prefix reuse and invalidation on LFM3
and Qwen4. Omit model paths you do not have and omit `--draft` without LFM3.

```sh
python3 -B tools/inference/check_acceleration.py --draft "$DRAFT_DIR" "$LFM3_DIR" "$QWEN4_DIR" "$NANO_DIR"
```

Use the local BF16 [LiquidAI/LFM3-1.7B-DFlash2](https://huggingface.co/LiquidAI/LFM3-1.7B-DFlash2)
directory containing `config.json` and `model.safetensors`:

```sh
./build/bin/lfm3_blood "$MODEL_DIR" --dflash2 "$DRAFT_DIR" --prompt "Explain how a solar cell works." --generate 128 --timings
./build/bin/lfm3_blood bridge "$MODEL_DIR" --dflash2 "$DRAFT_DIR" --context-length 0
make verify-dflash DRAFT_DIR="$DRAFT_DIR"
```

The loader checks the draft configuration and all 81 BF16 tensors. It
packs each linear projection and a separate copy of the output head into
affine Q4 in memory, in groups of 64 values. Each temporary matrix is
released before loading the next. Norms, convolution bases and selector
codebooks stay BF16. The checkpoints on disk are unchanged. Q4 can change
the proposals, including how many the target accepts.

The packed projection kernel specializes on the exact row count up to eight
and computes two output columns per SIMD group from shared activation loads.
For prefill context commits (`Draft.append`), the loader also packs a second
copy of the `fc` projection in the affine Q4 TensorOps layout when available;
context commits process 16-row slices through that MPP projection (padding to
16 rows) while the other draft projections stay compact Q4. If TensorOps is
unavailable or `TRELLIS_BLOOD_NO_MPP=1`, no second copy is packed and every
slice uses the compact path. The greedy selector weights codebook edges at
0.75 relative to unary scores. These changes only affect proposals; every
target decision remains exact.

With a draft loaded on Apple M5 (Metal 4), batched verification uses TensorOps
(`MetalPerformancePrimitives` `matmul2d`) for an affine Q4 copy of the output
head. Each verification row shortlists its top 16 candidates through that MPP
head, then exactly rescores those 16 from the original FP16 table in FP32;
the single-row greedy path keeps the exact INT4 screen and rescore. The MPP
batch head is compiled and prepacked only when a draft is requested; setting
`TRELLIS_BLOOD_NO_MPP=1` disables all MPP paths, including this head and the
draft context projection, and keeps the exact fallback.

For the bridge, `TRELLIS_BLOOD_DFLASH2` also sets the startup directory.
The draft starts enabled when loaded. Change the session default with
`{"type":"set_dflash","enabled":true,"width":6}`. The per-request flag
`dflash2` overrides that setting for one turn. An explicit
`lfm3_dflash_width` enables speculation for that turn and conflicts with
`dflash2: false`. The bridge can also verify sampled proposals with
per-row penalties and target draws. The ranked and full-logit paths use the
target output head. `dflash_sampling_supported` and `rendered_prompt_supported`
are available on the protocol 1 handshake. The
draft declares 128000 positions and a training context of 32768. Speculation
stops at the training boundary; the target keeps its full context.

`--draft-width` requests 1–15 proposals per block (default 3). The target
verifies a single proposal block in groups of up to seven input rows to
preserve the convolution ring. It commits only through the first mismatch.
It restores
overwritten convolution and sliding KV slots after a rejection, and appends
only committed hidden states from layers 2, 6, 10, 18 and 22 to the draft.
The first mismatch emits the target's correction. A fully accepted block
adds the target's next token. `--timings` reports block, proposal and
accepted nonterminal proposal counts. Bridge `complete`
events expose `dflash_blocks`, `dflash_proposed` and `dflash_accepted`
in `stats`. The benchmark accepts `--dflash2 "$DRAFT_DIR"` on the candidate
side of a paired comparison. Add `--include-target` to run the same binary
with speculation disabled as a separate control.

### Library boundaries

The native engine imports the following sibling libraries directly. Directory
names use hyphens; Blood package names replace hyphens with underscores.

| Siblings | Use in LFM3 |
|---|---|
| `blood-metal`, `blood-safetensors`, `blood-exl3` | Metal FFI, checked checkpoint loading, packed matrix projections |
| `blood-nn-metal`, `blood-attention` | Embeddings, RMSNorm, convolution, SwiGLU, output projection and gated GQA with partial/full RoPE |
| `blood-compute-graph`, `blood-kv-cache` | Contiguous prefill scheduling, checked KV sizing and exact prefix reuse |
| `blood-tokenizers`, `blood-jinja` | Byte-level BPE, incremental UTF-8 output and a text-only chat template |
| `blood-generation`, `blood-sampling-metal`, `blood-sampling` | Length/EOS, streaming stops, GPU ranking and seeded host sampling |

Prefill schedules chunks of up to 128 rows. Embeddings are gathered per batch,
short convolutions advance their ring state for the whole chunk in one
dispatch, and each post-operator residual update is fused with the following
RMSNorm (the last layer keeps a plain residual). The EXL3 projections use
`qmm` for multiple rows and `qmv` for one row, including coalesced full-tile
kernels and a specialized K7 MCG decoder. On Apple M5 with Metal 4, prefill
batches of at least 8 rows optionally run EXL3 projections through
MetalPerformancePrimitives TensorOps (`half × half → float`). For batches
17–128 a wide kernel decodes one 16×32 weight tile per threadgroup and shares
it across 32-row TensorOps blocks (64 or 128 rows), with optional split-K;
the batched Hadamard prologue/epilogue runs a warp-level FWHT with identical
rounding. Full-attention batches and sliding-ring batches are processed in
ascending 16-row slices; full 16-row slices can use the MPP attention kernel.
Set `TRELLIS_BLOOD_NO_MPP=1` to force the exact non-MPP paths (verified
bit-identical to the previous build on tested lengths and for prefill
fallbacks). The MPP paths change floating-point accumulation order and can
differ slightly (observed logits max_abs around 0.02–0.06); top-1 and generated
tokens matched in the checked prompts, but they are not bit-exact for all
inputs. On prefill slices overwritten sliding-ring rows are saved before the
pass. Only the last prompt row needs the vocabulary projection. The session
reuses a prefix only if the incoming tokens extend every resident token. Any
other prompt starts from empty convolution state and overwrites KV rows before
reading them. The live cache is contiguous Metal storage; the CPU paged cache
and the general compute graph memory planner are independent library APIs.

Single-row greedy decoding screens vocabulary entries with a symmetric INT4
copy of the output weights in groups of 64, plus conservative quantization and
accumulation bounds. It exactly rescores a provisional winner to set the
threshold, then recomputes contenders from the original FP16 table in FP32
before reading a 16-byte result. Nonfinite inputs or bounds trigger a full
exact rescore. DFlash2 verification uses an MPP Q4 shortlist (top 16 per row)
and rescores those candidates exactly per row in the original FP32
accumulation order; with `TRELLIS_BLOOD_NO_MPP=1` it falls back to the exact
`head_batch` path. Exported logits, sampling and ranked outputs use the full
FP16 head.
For unpenalized LFM3 bridge requests with `top_k` from 1 through 128, the GPU
ranks candidates. Unbounded sampling, larger `top_k` and active penalties
use full logits. LFM3, Muse and Qwen4 apply repetition penalties to the last
20 generated positions, including repeated occurrences. Presence and
frequency penalties count all generated tokens in the current turn.
Sampling supports temperature, top-p, min-p and a seed (default 0).
With `--logits`, the first choice also uses the exported scores.

Five other packages have standalone tests: `blood-moe` (routing and dispatch),
`blood-quant` (grouped low-bit codec), `blood-speculative` (draft lookup and
verification), `blood-hub` (metadata and byte ranges with injected transport),
and `blood-llm-api` (OpenAI text request/response and SSE schemas, with an echo
server example). See [integrations](integrations/README.md) for the two
independent examples using upstream MCP and HNSW packages.

Reference/chat validation tools (not runtime dependencies of `lfm3_blood`):

```sh
make test-lfm3       # chat formatting, sampling options, stop strings and scheduling
make verify-libs     # all 20 sibling packages, release mode
make verify-bridge   # real checkpoint, streaming, reuse, cancellation and seeded draws
../mix-stq1_0/.venv/bin/python tools/inference/models/check_lfm3.py --blood ./build/bin/lfm3_blood
../mix-stq1_0/.venv/bin/python tools/cli/chat_lfm3.py ./build/bin/lfm3_blood "$MODEL_DIR" ../mix-stq1_0/build/lfm3-dflash2/gpu.lock
python3 tools/inference/models/check_prefill.py "$SCALAR_BINARY" ./build/bin/lfm3_blood "$MODEL_DIR" "$GPU_LOCK"
python3 tools/cli/check_rune.py "$RUNE_TEST_BINARY" ./build/bin/lfm3_blood "$MODEL_DIR" "$GPU_LOCK"
python3 tools/inference/bridge/check_context.py ./build/bin/lfm3_blood "$MODEL_DIR" "$GPU_LOCK" --context 8192 --seed 2033876888317970917
python3 tools/inference/bridge/check_capacity.py ./build/bin/lfm3_blood "$MODEL_DIR" "$GPU_LOCK"
python3 tools/inference/models/check_position.py "$MODEL_DIR" "$GPU_LOCK"
python3 tools/inference/bridge/check_draft_boundary.py ./build/bin/lfm3_blood "$MODEL_DIR" "$GPU_LOCK" "$DRAFT_DIR"
```

`MODEL_DIR` and `GPU_LOCK` can override the Makefile defaults. For the last six
commands, set `GPU_LOCK` to the same shared lock used by other GPU tests.
`SCALAR_BINARY` is a previous scalar Blood build. `RUNE_TEST_BINARY` is
the macOS Rust test executable built by `cargo test --no-run` in MLXL3Rune;
the script runs its existing `packaged_model_generates_through_rune_bridge`
test against a temporary symlink. No application bundle is changed.
`check_context.py` tests retrieval in synthetic documents at 50% and 95% of the
requested context, cancellation and recovery, and over-limit rejection. Set
`TRELLIS_TOKENIZER_PYTHON` to an interpreter with `tokenizers` installed if
the sibling virtual environment is unavailable.
`check_capacity.py` checks the default 262144-token bridge window, including
prompt admission at 262143, rejection when no response fits, cancellation and
cold recovery. It cancels the long prefill before completion.
`check_position.py` stages an additional GPU test with the real target
weights and zero-filled KV history, then evaluates position 262144 and
rejects another input. Allow at least 9 GiB for this test. It also checks
the greedy winning score and ID against the full output head.
`check_draft_boundary.py` uses a 32766-token synthetic French document
to exercise the switch from speculative to ordinary decoding.

`check_lfm3.py` requires the existing Rust binary and NumPy. `chat_lfm3.py`
requires the Python `tokenizers` package for its tests. On an Apple M5, the four
default Rust comparison cases had identical top-five token rankings and a
maximum KL divergence of 0.00005243 across the next-token distributions.
Both French chat checks passed. These checks cover short prompts; they do not
establish equivalence for all inputs or the full context limit.

For a paired performance comparison, use a fresh output directory and set
`SCALAR_BINARY` to the earlier executable. This runs the same prompts through
both builds, alternates their order, and checks that every generated token
sequence matches. The default power source is AC; `--power Battery` requires
battery operation throughout. Low-power mode must be off in either case.

```sh
../mix-stq1_0/.venv/bin/python tools/cli/measure_lfm3.py ./build/bin/lfm3_blood \
  "$MODEL_DIR" "$GPU_LOCK" .bench/comparison --compare "$SCALAR_BINARY" \
  --desktop --runs 3
python3 tools/cli/summarize_lfm3.py .bench/comparison/ledger.jsonl
```

## Historical performance reports

The original commands below reference the test machine’s local model and Python directories. See [the reproduction notes](docs/research/2026-12-26/nightshift/REPRODUCE.md) for the later campaign and [Muse Glimmer](docs/research/2026-12-26/muse-blood.md) for the Rust PR comparison.

### Local measurements, 2026-12-23

Apple M5, 24 GB, battery, low-power mode off, interactive desktop workload.
The benchmark used `--desktop --power Battery --runs 3` with alternating
builds, one excluded warm-up per build and prompt length, and 65 greedy
tokens per process. Median values below include model startup in time to
first token (TTFT). Decode covers the following 64 tokens.

| Prompt tokens | Prefill, scalar → batched (tok/s) | TTFT, scalar → batched (s) | Decode, scalar → batched (tok/s) |
|---:|---:|---:|---:|
| 32 | 66.46 → 154.75 | 0.958 → 0.692 | 54.11 → 54.27 |
| 128 | 71.11 → 183.39 | 2.284 → 1.217 | 54.29 → 54.05 |
| 512 | 71.61 → 188.85 | 7.645 → 3.182 | 53.66 → 53.70 |

Generated IDs matched for every pair and the earlier baseline. Median peak
RSS was about 3.75 GiB for both builds. These are measurements from one
machine. The first batching change alone had little effect on decode.

### Second paired run, 2026-12-23

The second run compares the four-row build above against the earlier
16-row build with specialized EXL3 MCG matvec, wider matrix tiles and
streaming Safetensors reads. Same M5, battery, interactive desktop, token
budget and warm-up protocol. Each cell shows the medians of three timed
processes per build, with the four-row reference measured again.

| Prompt tokens | Prefill (tok/s) | TTFT (s) | Decode (tok/s) |
|---:|---:|---:|---:|
| 32 | 157.79 → 234.79 | 0.689 → 0.527 | 54.63 → 69.46 |
| 128 | 184.54 → 294.45 | 1.182 → 0.819 | 54.46 → 68.82 |
| 512 | 186.90 → 308.49 | 3.242 → 2.045 | 53.12 → 68.55 |

Median sampled peak RSS dropped from 3.75 to 1.94 GiB. Generated token IDs
matched the baseline for all runs. The first-step logits and four generated
IDs also matched bit for bit at 1, 4, 5, 8, 9, 15, 16, 17, 31, 32, 128, 256,
263 and 499 input tokens. These results cover one device and checkpoint.

### Third run: target and optional DFlash2, 2026-12-23

The three columns within each cell are **previous build / new target alone /
new target with DFlash2** (width 3). The previous build is the second
run's 16-row decoder. These are medians of six independent launches per
configuration and length after one excluded warm-up. The same Apple M5
ran on battery with the desktop active and low-power mode off. All 54
measured generations matched the earlier 65-token sequences. Decode
excludes the first token; TTFT includes loading the models.

| Prompt tokens | Prefill (tok/s) | Decode (tok/s) | TTFT (s) | Accepted / proposed per run |
|---:|---:|---:|---:|---:|
| 32 | 249.4 / 440.3 / 440.7 | 69.0 / 80.3 / 100.9 | 0.556 / 0.511 / 0.569 | 33 / 90 |
| 128 | 307.1 / 515.3 / 505.0 | 69.6 / 80.2 / 122.1 | 0.850 / 0.691 / 0.737 | 38 / 76 |
| 512 | 315.8 / 541.4 / 503.3 | 68.9 / 80.3 / 116.1 | 2.060 / 1.387 / 1.556 | 38 / 77 |

Median sampled peak RSS across lengths was 1984 / 1985 / 2119 MiB. RSS
alone misses some GPU allocations: at 512 tokens the median increase in
system-wide Metal driver memory was about 1936 / 2189 / 2705 MiB. These
measurements use short contexts. The full KV cache alone needs about 6 GiB
at maximum length. The target alone gave the shortest median TTFT at all
three lengths. Speculation helps most when the target accepts several
proposals, and can slow down less predictable workloads.

In a separate long-context check on the earlier build, the model recovered
`boussole` from the middle of a 32766-token document. Prefill took 355.9
seconds. The target rejected the one proposal that fit and completed the
four-token answer (including EOS) beyond 32768. The last-position test used
synthetic KV history; a 262144-token document has not been evaluated end to
end. The batched attention path improved paired prefill measurements from
536 to 596 tok/s at 512 tokens and from 463 to 574 tok/s at 2048 tokens in
separate same-protocol runs. On the sixth-run build the same 32766-token
boundary check pre-filled in 88.0 seconds (about 4× faster) and recovered the
same `boussole` token, rejected the one proposal and continued with the same
`74,568,10759,124900` sequence beyond 32768.

To reproduce with the earlier executable as `PREVIOUS_BINARY`:

```sh
../mix-stq1_0/.venv/bin/python tools/cli/measure_lfm3.py ./build/bin/lfm3_blood \
  "$MODEL_DIR" "$GPU_LOCK" .bench/three-way --compare "$PREVIOUS_BINARY" \
  --dflash2 "$DRAFT_DIR" --include-target --runs 6 --desktop --power Battery
```

### Fourth run: lossless kernel and prefill improvements, 2026-12-23

Three columns per cell: **previous build / new target alone / new target with
DFlash2** (width 3). Six measured launches after one excluded warm-up per
cell, alternating builds, the same prompt set and tokenizer, all 54 measured
generations matching the earlier 65-token sequences. Apple M5 on AC power,
low-power mode off, desktop active. Decode excludes the first token; TTFT
includes loading both resident models.

| Prompt tokens | Prefill (tok/s) | Decode (tok/s) | TTFT (s) |
|---:|---:|---:|---:|
| 32 | 420.2 / 528.4 / 489.1 | 82.0 / 93.6 / **123.6** | 0.566 / 0.506 / 0.536 |
| 128 | 529.3 / 598.7 / 570.7 | 80.7 / 92.2 / **159.8** | 0.750 / 0.655 / 0.675 |
| 512 | 538.5 / 611.4 / 588.2 | 80.4 / 90.8 / **156.6** | 1.449 / 1.290 / 1.354 |

Target alone gains 12.9–14.3% decode over the previous build; with DFlash2
the gain is 50.7–98.0%. The draft candidates accepted 34/87, 40/70 and 40/71
proposals in 30, 24 and 24 blocks. Median sampled peak RSS was 1985 / 1987 /
2113 MiB for the three builds. These are shared-desktop observations, not
isolated hardware ceilings; the full KV cache at 262144 positions still
requires about 6 GiB, excluded at these short lengths.

The changes combined here are: K7 decoding and coalesced `qmv`/`qmm` kernels;
INT4 single-row and INT8 batched vocabulary screening with exact rescoring;
batched full and sliding prefill attention; and draft row/column kernel
specialization plus the selector edge factor. Generated tokens, DFlash2
acceptance counters and first-step logits matched the reference checks.

To reproduce from the repository root with the previous executable saved as
`PREVIOUS_BINARY`:

```sh
../mix-stq1_0/.venv/bin/python tools/cli/measure_lfm3.py ./build/bin/lfm3_blood \
  "$MODEL_DIR" "$GPU_LOCK" .bench/lfm3-round4 \
  --baseline .bench/lfm3-round3-20261223/ledger.jsonl \
  --compare "$PREVIOUS_BINARY" \
  --dflash2 "$DRAFT_DIR" --include-target --runs 6 --desktop --power AC
```

### Fifth run: M5 TensorOps/MPP paths, 2026-12-23

Three columns per cell: **pre-MPP reference / new target alone / new target
with DFlash2** (width 3). Six measured launches after one excluded warm-up,
alternating builds, AC power, desktop active, low-power mode off. All 54
measured generations matched the previous baseline token hashes. MPP logits are
not bit-identical to the exact fallback (observed max absolute logit
difference about 0.03–0.06); top-1 and generated tokens matched on the tested
prompts.

| Prompt tokens | Prefill (tok/s) | Decode (tok/s) | TTFT (s) |
|---:|---:|---:|---:|
| 32 | 464.8 / 892.9 / 843.0 | 84.0 / 96.8 / **139.3** | 0.413 / 0.374 / 0.463 |
| 128 | 540.1 / 1209.6 / 1106.8 | 83.3 / 95.7 / **171.1** | 0.579 / 0.439 / 0.544 |
| 512 | 540.2 / 1305.0 / 1176.7 | 82.1 / 94.2 / **166.9** | 1.291 / 0.729 / 0.865 |

Against the immediate predecessor (Round 4 medians), target decode rises
3.4–3.8% and DFlash decode 6.6–12.7%; prefill improves about 1.8–2.4× over the
pre-MPP reference depending on setup and length. Candidate DFlash accepted 34/87, 40/70 and 40/71 proposals
in 30, 24 and 24 blocks. Median sampled peak RSS was 1985 / 1987 /
2136 MiB for the three builds. These are shared-desktop observations.

MPP paths in this build: affine-Q4 TensorOps projection API in
`blood-nn-metal`; optional EXL3 TensorOps projections at prefill batches 8–16
and an MPP full-attention prefill kernel (16 rows) in `blood-attention`;
batched DFlash verification uses an MPP Q4 shortlist plus exact FP16 candidate
rescoring (the single-row greedy path remains exact INT4). Draft proposals
stay on the tuned compact Q4 kernel because MPP M=16 padding is slower at
4 rows. Set `TRELLIS_BLOOD_NO_MPP=1` to force the exact fallback (verified
bit-identical logits to the Round 4 build on 1–512 token prompts).

Reproduction (previous executable saved as `PREVIOUS_BINARY`):

```sh
../mix-stq1_0/.venv/bin/python tools/cli/measure_lfm3.py ./build/bin/lfm3_blood \
  "$MODEL_DIR" "$GPU_LOCK" .bench/lfm3-round5-mpp \
  --baseline .bench/lfm3-round4-20261223/ledger.jsonl \
  --compare "$PREVIOUS_BINARY" \
  --dflash2 "$DRAFT_DIR" --include-target --runs 6 --desktop --power AC
```

The Rune packaged-engine test checks that generation completes. In that test,
the prompt "Answer with the number only. What is two plus two?" produced the
incorrect answer "2". The scalar Blood build emitted the same answer and Rust
forward ranked the same token first for the same input IDs. Treat transport
compatibility, numerical parity and answer quality as separate checks.

### Sixth run: wide prefill chunks and shared-tile EXL3 MPP, 2026-12-23

Three columns per cell: **Round-5 build / new target alone / new target with
DFlash2** (width 3). Six measured launches per cell after one excluded warm-up,
alternating builds, same prompts and tokenizer. All 54 measured generations
matched the Round-5 token hashes and the DFlash counters matched Round 5.
Apple M5 on AC power, desktop active, low-power mode off. Decode excludes the
first token; TTFT includes loading both resident models.

| Prompt tokens | Prefill (tok/s) | Decode (tok/s) | TTFT (s) | Accepted / proposed per run |
|---:|---:|---:|---:|---:|
| 32 | 923.6 / 1293.4 / 1256.6 | 99.5 / 101.8 / **144.4** | 0.590 / 0.525 / 0.456 | 34 / 87 |
| 128 | 1275.8 / 1889.9 / 1804.7 | 100.3 / 100.8 / **179.0** | 0.655 / 0.502 / 0.594 | 40 / 70 |
| 512 | 1350.8 / 2086.6 / 1938.5 | 97.1 / 98.5 / **173.5** | 0.936 / 0.742 / 0.703 | 40 / 71 |

Target prefill improves 40–55% in throughput (29–35% less time), while target
decode is unchanged within noise. With DFlash2, decode rises to 144–179 tok/s
(42–78% over the target alone). Candidate DFlash used 30, 24 and 24 blocks.
Median sampled peak RSS was 1987 / 1988 / 2134 MiB for the three builds.

This run changes prefill scheduling from 16-row to 128-row chunks, gathers
embeddings and advances ring convolutions per chunk, fuses each residual
update with the following RMSNorm, and slices full/sliding attention into
ascending 16-row batches. EXL3 projections on Apple M5 use wide TensorOps
kernels that decode one 16×32 MCG weight tile per threadgroup and share it
across 64 or 128 rows (32-row blocks with adaptive split-K), plus a warp-level
block-128 FWHT Hadamard with unchanged rounding. DFlash context commits process
16-row slices with an optional MPP affine-Q4 `fc` projection; if TensorOps is
unavailable or `TRELLIS_BLOOD_NO_MPP=1` is set, the draft uses the compact
fallback and packs no second copy. MPP logits still differ slightly from the
exact path (max absolute difference up to about 0.05); top-1 matched on these
lengths and benchmark tokens matched Round 5. On one synthetic 128-token test
the wide build emitted the exact-fallback sequence while Round-5 MPP diverged
after the first token. With `TRELLIS_BLOOD_NO_MPP=1`, logits and tokens were
bit-identical to the Round-5 exact fallback on 1–512 tokens.

Libraries updated in this round: `blood-attention` (wide batch wrappers and
tests), `blood-nn-metal` (batch embedding, fused residual-norm, batched ring
convolution and tests), and `blood-exl3` (shared-tile wide MPP kernels, warp
Hadamard and tests). All 366 tests on the 20 sibling packages pass.

To reproduce with the Round-5 executable saved as `PREVIOUS_BINARY`:

```sh
../mix-stq1_0/.venv/bin/python tools/cli/measure_lfm3.py ./build/bin/lfm3_blood \
  "$MODEL_DIR" "$GPU_LOCK" .bench/lfm3-round6-prefill \
  --baseline .bench/lfm3-round5-mpp-20261223/ledger.jsonl \
  --compare "$PREVIOUS_BINARY" \
  --dflash2 "$DRAFT_DIR" --include-target --runs 6 --desktop --power AC
```

### Speed parity vs Rust (`mlxl3-rs`), 2026-12-25 (`7c8d013`)

Apple M5, 24 GiB, AC power, `lowpowermode=0`, `--context-length 4096`. Paired run via
`bench_rust_vs_blood.py` (`exit 0`). Blood uses Metal 4 MPP `bfloat` `matmul2d`
(`32×64`) for `LFM2.5-Embedding-350M`, fused `Q4Ple.prepare_step`/`encode` and
`q4_accumulate_8`, GPU checked argmax (`engine/src/shared/gpu_argmax.blood`) for greedy
Qwen4/Nemo decode, and cached 1-phase 3-span loading (`pool_load_nano_3span_fast`)
for WynnD QAD.

| Model | Decode Blood / Rust (tok/s) | Prefill Blood / Rust (tok/s) | Load Blood / Rust (s) | Verdict |
| --- | ---: | ---: | ---: | :---: |
| LFM3-1.7B-5bpw | 99.80 / 83.43 (119.6%) | 2070.0 / 1379.8 (150.0%) | 0.50 / 0.36 | VALIDÉ |
| LFM3-1.7B-8bpw | 65.62 / 63.75 (102.9%) | 2028.6 / 1065.2 (190.4%) | 0.54 / 0.43 | VALIDÉ |
| Qwen4-35B-v3 | 36.00 / 35.98 (100.1%) | 281.3 / 144.4 (194.8%) | 2.30 / 2.87 | VALIDÉ |
| Cyber-Frost-35B-v2 | 36.31 / 35.90 (101.1%) | 281.9 / 229.3 (123.0%) | 2.36 / 2.98 | VALIDÉ |
| Nemo-turboderp | 23.14 / 21.70 (106.6%) | 88.1 / 26.2 (336.2%) | 0.71 / 2.83 | VALIDÉ |
| Nemo-WynnD-QAD | 22.43 / 21.66 (103.5%) | 86.7 / 25.7 (337.3%) | 0.72 / 0.98 | VALIDÉ |
| LFM2.5-Embed-350M (8×3) | 36.0 ms / 63.1 ms | 4671.2 / 2662.8 (175.4%) | 0.21 / 0.19 | VALIDÉ |
| Muse-Glimmer-1.5 | 3.97 / — | 31.7 / — | 1.82 / — | *Blood only* |

`mlxl3-rs` reports `native chat does not support model type "muse_glimmer"`.
On Cyber-Frost prefill, `mlxl3-rs` reused a prefix cache hit (`pre_ptok: 83`)
while Blood evaluated all 596 tokens cold. Post-optimization parity checks:
`lfm3` 206/206 PASS, Qwen4 `top1=8482, kl=8.19e-6`, Cyber-Frost `top1=8482,
top5=5/5, kl=2.55e-5, rms=0.035`, Nemo turboderp & WynnD QAD exact 10/10
greedy IDs, and `LFM2.5-Embedding-350M` cosine similarity vs Rust
`0.9999925`–`0.9999936`.

## Trellis tiny CPU fixture

The rest of this file describes only the tiny CPU `./build/bin/trellis_decoder`
fixture. It loads `engine/reference/fixtures/tiny.safetensors` (F32 safetensors), validates every
weight shape, runs one pre-norm Llama-like block with a KV cache, prints the
5x32 teacher-forced prompt logits, and greedily generates 8 new token IDs.

### Tiny CPU build and test

The fixture's `safetensors`, `tensor`, `nn`, and `sampling` packages live in
sibling repositories (`../blood-safetensors/safetensors`,
`../blood-tensor/tensor`, `../blood-nn/nn`,
`../blood-sampling/sampling`). Blood requires members below the workspace
root, so the Makefile stages a dedicated ignored `.stage/` workspace marked
with `.stage/.owner`. Only this owned scratch directory is replaced.

```sh
make         # stage upstreams and build ./build/bin/trellis_decoder
make test    # stage upstreams, build, run fixture regressions and tools/reference/crosscheck.py
make verify  # make test plus local sibling packages' release test suites
make clean   # remove owned .stage scratch and built binaries
```

`make verify` runs `make test`, then `$(BLOOD) test <member> --release` in the
local sibling repositories: `blood-metal` (`metal`), `blood-exl3` (`exl3`),
`blood-tensor` (`tensor`), `blood-tensor-metal` (`tensor_metal`),
`blood-safetensors` (`safetensors`), `blood-tokenizers` (`tokenizers`),
`blood-sampling` (`sampling`), and `blood-nn` (`nn`).

Useful variables: `BLOOD`, `PYTHON`, `DECODER`, `LFM3_BIN`, `MODEL`,
`UPSTREAM_SAFETENSORS`, `UPSTREAM_TENSOR`, `UPSTREAM_NN`, `UPSTREAM_SAMPLING`.

`make test` fails unless `trellis_decoder`:

- exits successfully for prompt `1,5,9,2,7` and 8 generated IDs;
- returns all 160 prompt logits with shape `5x32`, finite values, and maximum
  absolute difference at most `1e-4` from `engine/reference/fixtures/reference.json`;
- returns exactly the reference greedy token IDs;
- rejects `--generate 18446744073709551615` cleanly (exit 1, error on stderr,
  no abort or trap) without allocating;
- rejects a temporary copy of the model with an infinity weight cleanly (exit 1,
  error on stderr, no abort or trap);
- produces identical output across repeated `--seed 1` runs, different generated
  tokens for `--seed 2`, and only in-vocabulary generated IDs; and
- passes `tools/reference/crosscheck.py`.

### Tiny CPU CLI

```sh
./build/bin/trellis_decoder engine/reference/fixtures/tiny.safetensors
./build/bin/trellis_decoder engine/reference/fixtures/tiny.safetensors --prompt 1,5,9,2,7 --generate 8
./build/bin/trellis_decoder engine/reference/fixtures/tiny.safetensors --prompt 1,5,9,2,7 --generate 8 --seed 1
```

Defaults are prompt `1,5,9,2,7` and 8 generated tokens. Without `--seed`,
generation is deterministic greedy selection via `sampling.greedy` (highest
logit, lowest token index on ties), preserving `Model.decode` behavior. With
`--seed N`, one `sampling.Rng.seeded(N)` shared across generated tokens is
passed to `sampling.sample_with_rng(logits, sampling.Options.default(), mut rng)`
once per token. That default is full-vocabulary softmax at temperature `1.0`
(`top_k = 0`, `top_p = 1.0`, `min_p = 0.0`, `repetition_penalty = 1.0`), drawn
by inverse CDF with SplitMix64. Prompt logits remain teacher-forced. Output
lines are the same in both modes:

```text
PROMPT 5 1 5 9 2 7
LOGITS 0 32 <32 space-separated f32 values>
...
LOGITS 4 32 <32 space-separated f32 values>
GENERATED 8 16 23 8 14 21 27 14 22
```

Model loading or shape-validation errors go to stderr and exit nonzero.

### Tiny CPU library API (`namespace trellis`)

```blood
pub struct Error { pub message: str }
pub struct DecodeResult { pub prompt_logits: Vec<f32>, pub generated: Vec<u64> }
pub struct Model { ... } // private weights

pub fn Model.load_bytes(data: [u8]) -> Model fails { Error }
pub fn Model.decode(m: Model, prompt: [u64], max_new: u64) -> DecodeResult fails { Error }
pub fn Model.decode_seeded(m: Model, prompt: [u64], max_new: u64, seed: u64) -> DecodeResult fails { Error }
```

`Model.load_bytes` parses safetensors through `safetensors.parse`, requires
exact F32 shapes for `embedding [32,16]`, `attn_norm [16]`, `wq [16,16]`,
`wk [16,8]`, `wv [16,8]`, `wo [16,16]`, `ffn_norm [16]`, `gate [16,24]`,
`up [16,24]`, `down [24,16]`, `final_norm [16]`, and `lm_head [16,32]`, rejects
non-finite weights, and builds tensors through `tensor.from_f32`.

`Model.decode` checks `prompt.len() + max_new <= 4096` using subtraction before
adding or allocating cache/result storage, rejects non-finite linear outputs
and logits, and returns errors instead of overflowing. Greedy selection uses
`sampling.greedy`; `Model.decode_seeded` uses one shared
`sampling.Rng.seeded(seed)` and `sampling.sample_with_rng` with
`sampling.Options.default()` per generated token. The runtime uses
`nn.rms_norm`, `nn.rope` (interleaved adjacent pairs, zero-based positions,
theta 10000), `nn.swiglu`, and `nn.KvCache` (GQA query heads 0,1 -> KV 0 and
2,3 -> KV 1, causal scaled dot product with scale `1/sqrt(4)`). `prompt_logits`
is flattened row-major `[T][32]`.

### Tiny CPU model contract

- One pre-norm Llama-like block, no biases, untied `lm_head`.
- `vocab = 32`, `dim = 16`, `head_dim = 4`, 4 query heads, 2 KV heads, FFN dim 24.
- RMSNorm epsilon `1e-5`; RoPE interleaved per head, theta `10000`, zero-based position.
- GQA groups `[0,1] -> 0`, `[2,3] -> 1`; causal attention scale `1/sqrt(4)`.
- Linear is `x @ W` with row-major weights.
- Residual after attention, residual after SwiGLU FFN, then final RMSNorm and `lm_head`.

### Tiny CPU limitations

- CPU only, scalar f32 path; no GPU/Metal kernel, quantization, batching, or fused ops.
- Fixed to the tiny fixture architecture and exact tensor names/shapes above.
- Greedy decoding by default; `--seed` enables repeatable stochastic decoding
  only with the fixed full-vocabulary softmax distribution. No temperature,
  top-k/top-p/min-p, repetition penalty, exclusions, tokenizer, chat template,
  or checkpoint conversion; inputs are token IDs.
- One prompt at a time with a simple contiguous `KvCache`. Total
  `prompt.len() + max_new` is capped at 4096 before allocation; prompts must be
  non-empty and IDs in `[0, 32)`.
- Weights and logits must be finite; non-finite values fail explicitly.
- Logits print through Blood's f32 formatting (about 9 significant digits).
  The fixture reference uses Python double arithmetic over f32 weights, so exact
  bit equality is not expected; the test allows `1e-4` absolute error.
- `make test` requires sibling upstream packages; this repository does not
  vendor or download them.
- Not hardened for untrusted/malformed model files beyond propagating upstream
  `safetensors`/`tensor` validation errors; not production software.
