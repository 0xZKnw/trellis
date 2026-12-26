# Tiny CPU decoder

Run these commands from the repository root. The `./build/bin/trellis_decoder`
fixture loads `engine/reference/fixtures/tiny.safetensors` (F32 safetensors), validates every
weight shape, runs one pre-norm Llama-like block with a KV cache, prints the
5x32 teacher-forced prompt logits, and greedily generates 8 new token IDs.

## Tiny CPU build and test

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

## Tiny CPU CLI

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

## Tiny CPU library API (`namespace trellis`)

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

## Tiny CPU model contract

- One pre-norm Llama-like block, no biases, untied `lm_head`.
- `vocab = 32`, `dim = 16`, `head_dim = 4`, 4 query heads, 2 KV heads, FFN dim 24.
- RMSNorm epsilon `1e-5`; RoPE interleaved per head, theta `10000`, zero-based position.
- GQA groups `[0,1] -> 0`, `[2,3] -> 1`; causal attention scale `1/sqrt(4)`.
- Linear is `x @ W` with row-major weights.
- Residual after attention, residual after SwiGLU FFN, then final RMSNorm and `lm_head`.

## Tiny CPU limitations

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
