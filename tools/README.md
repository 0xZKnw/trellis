# Development tools

Run commands from the repository root. Start with the [build instructions](../docs/BUILD_AND_LICENSES.md) to prepare the pinned dependencies.

| Directory | Purpose |
| --- | --- |
| [build/](build/) | Check out exact revisions and assemble the Blood workspace. `make lfm3` builds the engine, `make test-lfm3` runs its tests. |
| [ci/](ci/) | Install digest-pinned tools on disposable runners and verify a local DMG by mounting it read-only. See the [CI workflow](../.github/workflows/ci.yml). |
| [cli/](cli/) | Use the terminal chat client and check registry, server and converter commands. |
| [desktop_smoke/](desktop_smoke/README.md) | Exercise the desktop in a temporary profile or render scenes for review. |
| [inference/](inference/) | Measure throughput, latency, memory, media output and multi-turn context. The [measurement guide](../docs/research/2026-12-26/nightshift/REPRODUCE.md) lists the inputs, controls and commands. |
| [inference/api/](inference/api/) | Run loopback HTTP checks and the fixture for the [stress test](inference/stress_api.py). |
| [inference/bridge/](inference/bridge/) | Check the resident engine protocol, context, DFlash and MCP. |
| [inference/models/](inference/models/) | Compare model outputs, layer state and accelerator behavior. |
| [metrics/](metrics/) | Count maintained native and embedded Metal source by revision. See the [scope and commands](../docs/research/2026-12-26/nightshift/REPRODUCE.md#inventaire-des-sources). |
| [proofs/](proofs/README.md) | Verify bounds, indexing and symbolic contracts using CBMC, CrossHair and Z3. |
| [reference/](reference/README.md) | Recreate the tiny deterministic CPU fixture and compare its output with the compiled decoder. |

## CPU checks

```sh
make test
python3 -B -m unittest discover -s tools/build
python3 -B -m unittest discover -s tools/reference
python3 -B -m unittest discover -s tools/metrics
python3 -B -m unittest discover -s tools/inference
python3 -B -m unittest discover -s tools/inference/bridge
python3 -B -m unittest discover -s tools/inference/models
```

The inference unit tests use local fixtures. Real-model runs require explicit paths and a free GPU. Run one such job at a time.

Run `python3 -B tools/build/gpu_lock.py` to see which lock the tools use.
They reuse `../mix-stq1_0/build/lfm3-dflash2/gpu.lock` if it already exists.
Standalone checkouts share `blood-gpu.lock` in the system temporary directory.
When mixing these layouts or using different temporary directories, export the
same absolute `GPU_LOCK` path in every shell. Its parent directory must exist.
The older `LFM3_GPU_LOCK` setting also works when `GPU_LOCK` is unset.
