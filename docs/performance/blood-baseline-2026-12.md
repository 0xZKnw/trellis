# Blood benchmarks, December 23–25, 2026

These results describe earlier builds on the machines and checkpoints listed
below. Treat each command as a record of the experiment. For current setup
instructions, see the [CLI and model guide](../CLI.md). The [December 26
results](../research/2026-12-26/nightshift/RESULTS.md) cover the later
migration candidate.

The original commands below reference the test machine’s local model and Python directories. See [the reproduction notes](../research/2026-12-26/nightshift/REPRODUCE.md) for the later campaign and [Muse Glimmer](../research/2026-12-26/muse-blood.md) for the Rust PR comparison.

## Local measurements, 2026-12-23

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

## Second paired run, 2026-12-23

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

## Third run: target and optional DFlash2, 2026-12-23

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

## Fourth run: lossless kernel and prefill improvements, 2026-12-23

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

## Fifth run: M5 TensorOps/MPP paths, 2026-12-23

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

## Sixth run: wide prefill chunks and shared-tile EXL3 MPP, 2026-12-23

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

## Speed parity vs Rust (`mlxl3-rs`), 2026-12-25 (`7c8d013`)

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
