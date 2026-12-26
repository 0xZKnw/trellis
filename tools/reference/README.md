# Tiny dense decoder reference fixtures

Deterministic, stdlib-only reference for a single pre-norm Llama-like block.
No network, no external packages, no model downloads.

## Regenerate

```sh
python3 tools/reference/reference.py
```

Outputs (all deterministic, byte-for-byte reproducible):

- `engine/reference/fixtures/tiny.safetensors` — 12,856-byte real safetensors file, raw
  little-endian `F32`, no biases.
- `engine/reference/fixtures/reference.json` — keys `prompt`, `generated`, `logits`
  (`logits` is `5 x 32` prompt logits, row-major `[position][vocab]`).
- `engine/reference/fixtures/reference.blood.txt` — plain Blood constants for integration:
  - `const EXPECTED: [f32; 160]` — flattened prompt logits
    (`EXPECTED[t * 32 + token]` = logit for position `t`, vocab id `token`).
  - `const GENERATED: [u32; 8]` — 8 greedily generated token IDs.
  - `const PROMPT: [u32; 5]` — `[1, 5, 9, 2, 7]`.

To use the Blood constants, copy their contents into a `.blood` file (or
include them as appropriate for the project).

## Contract

- Vocab `32`, model dim `16`, `head_dim = 4`, `Q_HEADS = 4`, `KV_HEADS = 2`,
  FFN hidden `24`.
- RMSNorm `eps = 1e-5` (mean of squares over all 16 dims; multiply by weight).
- RoPE: interleaved adjacent pairs `(0,1), (2,3)` within each head, absolute
  zero-based positions, `theta = 10000`,
  `freq_j = 1 / theta^(2j/head_dim)` for pair `j = 0..1`.
- GQA: query heads `0,1` attend KV head `0`; query heads `2,3` attend KV
  head `1`.
- Attention: causal scaled dot-product with scale `1 / sqrt(4) = 0.5`,
  softmax over keys `s <= t`.
- Block order:
  1. `h = embedding[token]`
  2. `x = RMSNorm(h, attn_norm)`; `q/k/v = x @ wq/wk/wv`; RoPE; GQA
     causal attention; `h = h + (attn_out @ wo)`
  3. `f = RMSNorm(h, ffn_norm)`;
     `h = h + ((silu(f @ gate) * (f @ up)) @ down)`
  4. `y = RMSNorm(h, final_norm)`; `logits = y @ lm_head`
- Linear convention: `y = x @ W`, weights row-major `[in_dim, out_dim]`.
  No biases.
- Untied `lm_head` (`[16, 32]`, separate from `[32, 16]` embedding).
- SwiGLU activation: `silu(g) = g * sigmoid(g) = g / (1 + exp(-g))`.

## Weights (`tiny.safetensors`)

Tensor order in the data buffer and shapes:

| name | shape |
| --- | --- |
| `embedding` | `[32, 16]` |
| `attn_norm` | `[16]` |
| `wq` | `[16, 16]` |
| `wk` | `[16, 8]` |
| `wv` | `[16, 8]` |
| `wo` | `[16, 16]` |
| `ffn_norm` | `[16]` |
| `gate` | `[16, 24]` |
| `up` | `[16, 24]` |
| `down` | `[24, 16]` |
| `final_norm` | `[16]` |
| `lm_head` | `[16, 32]` |

Format: 8-byte little-endian `u64` header length, UTF-8 JSON header (padded
with spaces to an 8-byte boundary), then contiguous little-endian `F32`
tensor data. Each tensor has `dtype`, `shape`, and byte `data_offsets`
relative to the start of the data buffer. `__metadata__` carries the seed
and format tag.

Weights come from a version-independent SplitMix64 generator with seed
`0xB100D_5EF3`, rounded to `float32`: matrix/embedding entries uniform in
`[-0.25, 0.25)`, norm weights `1 + uniform[-0.05, 0.05]`. The reference
forward pass uses Python double arithmetic on those exact `float32` values;
a compliant `f32` implementation should agree within roughly `1e-4`
(suggest testing with `atol = 1e-3`).

## Cross-checking a compiled decoder

```sh
python3 tools/reference/crosscheck.py ./build/bin/trellis_decoder
```

`tools/reference/crosscheck.py` accepts the compiled decoder path as its only argument,
uses only the Python standard library, reuses `reference.py`, and never
modifies fixtures. It invokes the decoder as
`<binary> <model> --prompt ID,ID,... --generate N` and strictly parses the
`PROMPT count ids...`, `LOGITS pos count floats...`, and
`GENERATED count ids...` lines (exact counts, 32 logits per prompt position,
all positions present once, finite numeric values, no extra/blank lines).
Any nonzero decoder exit is a failure.

It checks both the base fixture and a deterministically perturbed synthetic
model written to a temporary directory (scaled `wq`, `wk`, `wv`, `wo`,
`gate`, `up`, `down`, `lm_head`, perturbed embedding rows and norm weights).
The perturbation is verified to change expected logits and greedy output.

Prompt/generate cases cover `[1,5,9,2,7]` (0, 5, 8 generated), single token
`[0]` (0 generated), single token `[31]` (5 generated), repeated ID
`[7,7,7,7,7]` (5 generated), alternating `[0,31,0,31,0,31]` (7 generated),
and an 11-token prompt `[3,1,4,1,5,9,2,6,5,3,5]` (7 generated). For every
case it requires the prompt echo to match, all prompt logits finite and
within absolute tolerance `1e-4` of the local reference, and the complete
generated ID sequence to match exactly. It also verifies that a missing
model path exits nonzero.

## Reference outputs

RMSNorm and softmax accumulate in input order with binary64 rounding after
each addition. This keeps the original logits stable across the change to
Python’s floating-point `sum` in 3.12. Run
`python3 -B tools/reference/test_reference.py` to check the reduction order,
all prompt logits and generated IDs without rewriting any fixtures.

- Prompt: `[1, 5, 9, 2, 7]`
- Generated (8 new IDs): `[16, 23, 8, 14, 21, 27, 14, 22]`
- Prompt logits max abs ≈ `1.575`, std ≈ `0.569`.
- Minimum greedy top1-top2 margin over generation steps ≈ `0.062` (no ties).

`tools/reference/reference.py` asserts all outputs and weights are finite, logits are
nontrivial and non-collapsed, greedy margins are safely above tolerance, and
the generated sequence is non-degenerate. It also re-parses the written
safetensors file and JSON to validate them.

Reproducibility hashes (SHA-256):

```
3684a8a3f3f5c580355ce1a07fd770808a6f68802e3dfa00ca0b39e8ed1d8984  engine/reference/fixtures/reference.blood.txt
dcae888efc7dfa8d0ca94aa4f2dbd0cc2b51a9ac655183c99fc236fe3b6e4936  engine/reference/fixtures/reference.json
8e4e7b03253aad38cb80bbd1a4cd310836b18af1e203cc39264eed705aa05597  engine/reference/fixtures/tiny.safetensors
```
