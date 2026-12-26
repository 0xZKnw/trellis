# Optional Blood 0.0.19 integrations

Two independent, optional examples live here; nothing outside `integrations/` depends on them. Both use pinned Git dependencies from their `package.blood` manifests and lock the resolved commits and hashes in `package.lock`. Upstream source is not vendored or modified.

## Dependency review

| Example | Upstream | Pin | License | Reviewed scope |
| --- | --- | --- | --- | --- |
| `mcp-discovery` | `ericfode/blood-mcp`, `pkg/mcp` | `d9367d79d4b4f3048d5d42e82c5edcbee45495bc` | MIT, Copyright 2026 Eric Fode | Core MCP package only. Manifest caps are `[]`; no FFI, OS capability, shell, or network code. Its only dependency is Blood's built-in `jsonrpc`, locked from Blood `v0.0.19` at `2d107f137191b2c89b36998034017627a48fbf34` (MIT, Copyright 2026 Anomaly). |
| `hnsw-retrieval` | `superintelligenceco/hnsw` | `f2a74aef3144a1eb3d7b6c4bf45218febd3d2633` (tag `v0.1.0`) | MIT, Copyright 2026 SuperintelligenceCo | Whole dependency package: pure Blood SIMD, no dependencies, no FFI, no network, no shell. Capability-bearing APIs are only `Index.save`/`Index.load` (`std.sys.Fs`) and `Index.search_batch` (`std.tasks.Tasks`). This example calls none of them. |

The selected `pkg/mcp` tree has no `std.net`, `std.http`, `std.process`, `std.sys`, `extern`, or `unsafe` usage. Other parts of the `blood-mcp` repository (HTTP/client/page packages, conformance scripts, and Node helpers) are not dependencies and were not run. The `hnsw` pin is its only commit and release. No external scripts, credentials, model data, package installation, or FFI dependencies are used. Initial `make fetch` accesses the network to obtain the pinned commits; after that, `--frozen` commands run offline.

Blood 0.0.19 checks every public function of an external dependency. Because `hnsw` exposes `save`/`load` and `search_batch`, `hnsw-retrieval/package.blood` passes `.Fs` and `.Scheduler` through to that dependency. The example's own code never calls those APIs and receives no filesystem or task provider.

## Commands

Run the online setup once, and again after editing sources or on a fresh checkout:

```sh
make fetch
```

Then test, build, and run offline:

```sh
make test
make build
make run
```

`make test` runs each package with `--frozen` using its `package.lock` and the cache created by `make fetch`. `make clean` removes only the two built binaries. Dependency caches under `.blood/` are ignored.

## Examples

- **`mcp-discovery`** sends `server/discover` and `tools/list` JSON-RPC requests in memory through `mcp.Server.receive`; no HTTP server or transport is involved. It derives a tool input schema from `FindRecordsInput` with `mcp.Schema`, lists `find_records` with read-only hints, checks the response id, schema, and annotations, and verifies a canary `call` reply never appears. `tools/call` is never sent, so no tool executes. Running the binary prints the raw `tools/list` response.
- **`hnsw-retrieval`** builds an in-memory 4-dimensional L2 index with five vectors and queries it through `Index.workspace` and `Index.search_with`. For query `[0.9, 0.2, 0.0, 0.0]` it expects ids `20, 50, 10` at squared-L2 distances about `0.05, 0.65, 0.85`, compares against `Index.exact_search`, and checks that a wrong query dimension is rejected. Running the binary prints the ranked neighbors.

## Locked pins

- `mcp-discovery`: `mcp` `d9367d79d4b4f3048d5d42e82c5edcbee45495bc` (`blake3:a3fe23edcecc080278845634573b83e9e2eac210320f287a8df481e9168685a5`), plus `jsonrpc` `2d107f137191b2c89b36998034017627a48fbf34` (`blake3:aee685879c59fb5dc6b6f66f3d184bf3b96fafec1856088dccdcf53c430c87f7`).
- `hnsw-retrieval`: `hnsw` `f2a74aef3144a1eb3d7b6c4bf45218febd3d2633` (`blake3:5d4ae8e4dac61994d2900a49ab3983769a427042bd54ebeb02fec995580feb2a`).
