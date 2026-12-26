# Model-free verification

The [CI workflow](../../.github/workflows/ci.yml) runs two independent jobs.
Both use read-only repository access. Neither needs model downloads or an Apple
GPU. A failed command, missing case, timeout or inconclusive result fails the
corresponding check.

## Bounded checks on macOS arm64

Use **CBMC 6.11.0** and Clang on Apple Silicon. The runner fetches digest-pinned
CBMC and MiniSat bottles with [install_cbmc.sh](../ci/install_cbmc.sh). From a
local checkout with CBMC already installed, run

```sh
CBMC="$(command -v cbmc)" python3 -B tools/proofs/check_results.py bounded
```

[check_results.py](check_results.py) lists the minimum number of properties
for each invocation and required witnesses for each coverage pass. It checks
the inventory against every `verify_*.sh` and enables optional CBMC modes.
Each run must reach **all** its cover goals. A witness shows that an input is
reachable. It does not replace an assertion. Deliberately faulty variants in
the Muse and desktop batch harnesses must fail as expected.

| Harnesses | What is checked |
| --- | --- |
| [Desktop tool batch](verify_agent_batch.sh) | One ordered visit per call with valid approval, including registered projects and private task folders. Checks matching result counts across Bash suspensions and rejects stale or inconsistent resumes. Filesystem operations are abstract predicates. |
| [Chat and vision](verify_vision.sh) | Extracted Blood guards for the queued line, newline, 8,000,000-byte text and 16 MiB vision limits, plus one step of the 8-picture, 8 MiB cumulative check under its induction invariant. |
| [Native conversion](verify_qconvert_codec.sh) | C slice adapter with BLAS/LAPACK contracts and address expressions for the seven codec variants. |
| [LFM3](verify_dflash_projection.sh), [embeddings](verify_embed_gemm.sh), [attention](verify_embed_attention.sh), [image](verify_qimg_attention.sh) | Projection, tile, head and vector offsets under the shapes in each harness. |
| [Muse ring](verify_muse_ring.sh), [TensorOps](verify_muse_qmm.sh), [draft](verify_muse_draft.sh), [rounding](verify_muse_down.sh) | Cache slot reuse, tensor addresses, candidate insertion and overflow cases. |
| [Muse DFlash2 votes](verify_muse_votes.sh) | Extract the proposal count, matching loop and truncation rule from Blood. Check row bounds, the first mismatching vote and the exact output budget. |
| [Mul1](verify_mul1.sh) | Four rates and six column counts in separate CBMC passes. |
| Qwen4 | [Argmax](verify_qwen_argmax.sh), [MTP verification](verify_qwen_bt4.sh), [tail](verify_qwen_tail.sh), [ID bounds](verify_qwen_bounds.sh), [Hadamard](verify_qwen_hc.sh) and [projection](verify_qwen_projection.sh). |

The desktop batch check extracts the preflight, approval, iteration and
shell resume decisions from Blood. For 1–8 parsed calls it checks the entry
and poll guards with arbitrary 64-bit cursors and result counts. It then
unrolls the batch with bound 9, including synchronous errors, spawn failures,
timeouts and completed commands. Every visited index must be next in order
and contribute exactly one result. A mutation that saves the current index
must fail the resume assertion. Witnesses include a suspension at every index
and an error at every synchronous call for each batch length.

Progress assumes stable approval, supported calls and eventual shell
completion. A pending poll leaves the saved prefix intact. The model treats
parsing, history capacity, policy, identity checks and I/O as predicates.
It excludes tool internals, external effects, other dispatch paths, storage,
and retries across different model responses.

The Muse vote check allows arbitrary 32-bit token IDs, 64-bit widths and
remaining budgets, and any position up to a context limit of 1,048,576.
It models one successful cycle with one target vote per input row, up to 15
proposals plus the anchor. The loop bound is 17 with unwinding assertions.
Coverage requires a full match at every exact budget from 1 to 15, as well
as rejected shapes, constrained context, a mismatch and a full bonus.
Source checks tie the computed length to the two histories. The contents of
the GPU buffers and the generated machine code are outside this model.

Keep the assumptions in each harness explicit. If a source layout or verifier
changes, inspect its extracted program and update the reviewed inventory with
the code change. A count alone cannot guarantee that a property has retained
its meaning. The C models do not verify the Blood compiler, floating-point
quality, GPU scheduling, device drivers or the entire application.

## Python contracts and Z3

Use CPython **3.12.16** on Linux x86-64 or macOS arm64. From the repository root

```sh
python3 -m venv .bench/proofs
. .bench/proofs/bin/activate
python -m pip install --only-binary=:all: --require-hashes -r tools/ci/proof-python.txt
python -B tools/build/ci_suite.py python tools/proofs
export PYTHONPATH="$PWD/tools/build:$PWD/tools/proofs:$PWD/tools/inference"
python -B tools/proofs/check_results.py symbolic
```

CrossHair runs the actual postconditions for suite accounting, p95 selection,
HTTP windows and scheduling, context budgets, media progress and embedding
acceptance, plus the [Muse assertions](muse_bench_laws.py). Every selected
condition must report a distinct confirmation. A successful process exit by
itself is insufficient.

[verify_rank.py](verify_rank.py) checks the non-NaN binary64 comparison laws
separately. It calls the production rank function with ordered symbolic real
scores in [−1, 1] for all lengths 1 through 16 and each valid index. The rank
is bounded, and only a unique maximum can rank first. This order model does
not verify the arithmetic that produced the scores.

In the initial probes CrossHair did not confirm the variable-length ranking
contracts or the decimal counter parser in `bench_metal.natural`. Directly
solving all binary64 comparisons in one ranking formula also timed out at
length four. The ranking check above avoids that combined formula. Decimal
parsing remains covered by examples, outside the symbolic gate.
