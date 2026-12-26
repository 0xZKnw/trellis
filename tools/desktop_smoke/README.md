# Desktop GPU Agent smoke (opt-in, not in `make test`)

Runs the real Blood GUI `update` path on page `agent` (the only conversation
mode) against the `lfm3_blood` bridge inside
`desktop/dist/Trellis Desktop.app`. Requires macOS Metal and a supported local
model; it takes the shared GPU lock, uses only a disposable copy of `desktop/`
(without `dist`, `.blood` or caches), and keeps all generations and
`workspace.json` in temporary directories.

```sh
python3 tools/desktop_smoke/run_desktop_smoke.py --model "$MODEL_DIR"
```

What it checks:

- `discover` over an isolated synthetic home whose
  `Documents/mix-stq1_0/models/` symlinks the real local
  LFM3, Mistral 5 Nano or Qwen4 folder (no installed Trellis data is touched).
- First Agent turn (Portugal → `Lisbonne`) streaming through separate
  `update(.Tick)` calls, then atomic save to the temporary `workspace.json`.
- Restored session from `load_store`, rediscovery, and a second Agent turn
  (France → `Paris`) through a fresh engine process.
- Final reload confirming both turns and preferences were persisted.

Bounds: GPU lock wait 300 s, turn budget 300 s, overall Blood process timeout
900 s. The harness sets `BLOOD_NO_VERDICT_CACHE=1`, runs in a fresh store with
no copied `.blood`, and requires the Blood summary to report
`executed=1 passed=1 failed=0`.

Options: `--bundle`, `--model`, `--gpu-lock`, `--lock-timeout`, `--timeout`,
`--blood`, `--keep`.
