# Native engine

[CLI and model guide](../docs/CLI.md) · [Tiny CPU decoder](reference/README.md)

For Apple silicon, the [Blood Engine 3.1.3 archive](../docs/CLI.md#standalone-blood-engine)
includes the engine, CLI and server. Desktop includes its own copy.

Build from the repository root with `make lfm3`. Run the engine tests with
`make test-lfm3`. The standalone executable is `build/bin/lfm3_blood`. The
desktop bundle keeps its own executable under `Contents/MacOS`.

| Directory | Contents |
| --- | --- |
| [src](src) | Package manifest and CLI entry point |
| [src/bridge](src/bridge) | Resident JSONL protocol, session state, tools and MCP |
| [src/models](src/models) | LFM3, Nano, Qwen4, Muse, embedding, SVG and Qwen Image |
| [src/shared](src/shared) | Projection, routing, sampling and shared model storage |
| [src/conversion](src/conversion) | Native EXL3 planning, quantization and writing |
| [src/shim](src/shim) | Accelerate adapter used by the converter |
| [sampling_metal](sampling_metal) | Local sampling package and its license |
| [patches](patches) | Local overlays applied to staged dependencies |
| [reference](reference) | Tiny CPU decoder, workspace and deterministic fixture |

Keep tests next to the code they exercise. The [build driver](../tools/build/build_lfm3.py)
collects `src` into one temporary Blood package named `lfm3`. Each Blood source
needs a unique filename within that package. The driver also imports
`models_registry.blood` from Desktop. It preserves the shim directory and the
layout of dependency packages.

Use `make test` for the CPU fixture. See the [build notes](../docs/BUILD_AND_LICENSES.md)
for dependency locations and the macOS packaging checks.
