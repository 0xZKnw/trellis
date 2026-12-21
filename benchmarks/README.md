# Benchmarks and evaluations

Tools for measuring the bridge, decode, memory, and small batches, plus LFM and Ling evaluations. Tracked historical results are in [results/](results/README.md).

Before optimization, read the [experiment journal](../docs/research/README.md), preregister the protocol, and check correctness before speed. An isolated benchmark, historical result, or evaluation on one model does not establish a general gain. See the [repository instructions](../AGENTS.md) and [performance reports](../docs/performance/general/README.md).

## Experimental document selection for Qwen4

The Python prototypes in [prompt_selection.py](prompt_selection.py), [context_passages.py](context_passages.py), [context_probe.py](context_probe.py), and [eval_prompt_selection.py](eval_prompt_selection.py) extract passages before Qwen4 prefill. They are experimental and are not enabled by default in the application. In particular, `ask --structured` is an optional client mode; it changes the text sent to the model and can lose information or alter the answer format. Without `--full` or `--structured`, the evaluation client uses the lexical selector, not the full document.

With the local engine binary and Qwen4 model directory in `BIN` and `MODEL`:

```sh
export MLXL3_QWEN4_PREFIX_STORE=0
python -m benchmarks.eval_prompt_selection --binary "$BIN" --model "$MODEL" \
  ask "$DOCUMENT" 'Which record is referenced? Reply with the number only.' --structured
python -m benchmarks.eval_prompt_selection --binary "$BIN" --model "$MODEL" \
  quality --out quality.json
python -m benchmarks.context_long "$BIN" "$MODEL" long.json
python -m benchmarks.context_quality "$BIN" "$MODEL" quality.json
```

The archived campaign, raw reports, and limits are in the [13 December measurements](../docs/measurements/prompt-selection-20261213/README.md). The documented gains concern selected structured lookups and small synthetic sets; the reports also record losses on public long-document questions, low coverage in some series, and no established general speed or quality gain. Context shortening does not imply lossless compression or a RAM reduction proportional to the token count.

## Experimental mixed-resolution Qwen4 prefill

The files [qwen4_photon.rs](../native/src/qwen4_photon.rs) and [qwen4_moe/photon.rs](../native/src/qwen4_moe/photon.rs) are historical experimental sources for mixed-resolution Qwen4 prefill. They are not declared by the crate, are not reachable from the engine, CLI, or installed application, and must not be treated as an available option. The [prefill measurements](../docs/measurements/prompt-selection-20261213/long-quality/modes-ac/README.md) were produced from a modified local tree and archived in that directory; the complete source of the measured binaries was not recovered. The current `qwen4_moe/photon.rs` matches the AC4 and balanced manifests, but the current planner in `qwen4_photon.rs` matches the later balanced manifest rather than the historical AC4 planner. The available reports show quality losses and no general lossless prefill claim.

Other experimental PHOTON and LFM evaluation programs are archived with their measurements:

- [photon_mlx.py](photon_mlx.py): small conditional PHOTON prototype on a synthetic key-copying task, not a Qwen4 conversion.
- [import_photon_hfp.py](import_photon_hfp.py): checks and converts a third-party Qwen4 HFP5 adapter; the installed engine does not load the converted parameters.
- [lfm_photon.py](lfm_photon.py) and [lfm_hierarchical.py](lfm_hierarchical.py): LFM2.5 350M hierarchy experiments that keep the base model frozen; they are reproducible only with the archived weights and MLX dependencies, and report quality regressions against the original LFM.
- [context_matrix.py](context_matrix.py) and [context_register.py](context_register.py): context-length comparison harnesses. They compute with the local engine and the separately downloaded encoder/model checkpoints.
