# Contributing to Trellis

We welcome issues and pull requests in **English or French**. Our
[Code of Conduct](CODE_OF_CONDUCT.md) applies to all contributions.

## Before you start

- Search the [documentation](docs/README.md) and existing issues. Use the
  [issue forms](https://github.com/0xZKnw/trellis/issues/new/choose) for bugs,
  performance regressions and feature requests. Discuss large changes first.
- Ask usage questions on [Discord](https://discord.gg/9hU46NVNnY). Report
  vulnerabilities **privately** through [SECURITY.md](SECURITY.md).
- Include a short reproduction, the affected build or commit, macOS version,
  chip and memory. Remove credentials, private prompts and personal files.

## Build and test

Start with the [build guide](docs/BUILD_AND_LICENSES.md) for Blood 0.0.23,
pinned dependencies and local packaging on Apple Silicon. See
[AGENTS.md](AGENTS.md) for project conventions. After setup, run the checks
for your change from the repository root.

| Area | Local checks |
| --- | --- |
| Engine and bridge | `make test-lfm3` and `make lfm3` |
| HTTP server and API parser | `make -C server check test verify-vendor` |
| Desktop and packaging | `make -C desktop check test` |
| Documentation | Check links, examples and any edited configuration files. |

Add a regression test that fails before the fix. Exercise the affected user
journey, including boundaries and failures. Reuse small, redistributable
[fixtures](tests/fixtures/README.md) or disposable test data. Keep checkpoints,
personal profiles and generated release artifacts out of commits.

The [CI workflow](.github/workflows/ci.yml) lists the hosted checks. Run affected
Metal tests separately on a physical Mac, one at a time. Report skipped checks,
timeouts and empty test selections. For proofs, include the command, properties,
bounds and any obligations that remain open.

## Engine and performance changes

Read the [research journal](docs/research/README.md) before an optimization.
Use the [template](docs/research/modele.md) to register an experiment in
`docs/research/YYYY-MM-DD/topic.md` and link it from the monthly index.
Record results there, including failed and inconclusive attempts.

Check output quality and numerical parity before timing. Exercise the real CLI
or bridge and compare tokens, logits or cache state against an independent
reference. Keep revisions, model, quantization, workload, context, output budget,
sampling and acceleration settings explicit. Compare like runs on the same
hardware. Record power, memory pressure, cache state, repetitions and noise.

Separate prefill, decode, time to first token, total latency and memory. Report
regressions. Keep GPU runs clear of builds, proofs and other inference. A kernel
measurement alone cannot establish an application speedup.

## Submit your change

Keep the diff focused. Use the [PR template](.github/PULL_REQUEST_TEMPLATE.md)
to describe the user impact, checks and limitations. Add screenshots of affected
states and window sizes for UI changes. Preserve
[licenses and upstream notices](docs/BUILD_AND_LICENSES.md#licenses-and-notices).

Human co-authors are welcome. Omit agent and bot co-author trailers and
“Generated with” lines from commits and pull requests. To enable the repository
hook, run `git config core.hooksPath .githooks` once per clone. If you already
use custom hooks, integrate [.githooks/commit-msg](.githooks/commit-msg) into
your existing setup. The [attribution check](.github/workflows/commit-attribution.yml)
inspects commit messages.

Maintainers review changes and decide releases separately. No release or response
schedule is guaranteed.
