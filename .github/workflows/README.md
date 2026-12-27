# GitHub Actions

[CI](ci.yml) runs for pull requests, merge queue entries, pushes to
`main` and manual dispatches. A newer revision cancels an older run of
the same pull request. Pushes to `main` keep separate results.

| Job | What it checks |
| --- | --- |
| Workflows and scripts | actionlint, ShellCheck and Python syntax |
| Desktop and server | Pinned API sources, frozen workspaces, guarded Blood suites, ASan and UBSan for imports, updates, transport and tool recovery, Python fixtures and native macOS integrations |
| Engine | Release tests, Metal encoder lifetimes on the host, diagnostic build and Qwen4 allocation failures |
| Bounded checks | CBMC 6.11.0 checks every registered harness, including resuming batches of up to eight tool calls, image byte limits and Muse DFlash2 token budgets. Each coverage goal must be reachable. |
| Python contracts | CrossHair checks 30 contracts, including the Muse draft counters. Z3 checks the ranking function and binary64 comparison laws. See [formal checks and limits](../../tools/proofs/README.md). |
| Signed application | Bundle and resource audit, read-only DMG mount, executable comparison, both CLIs, local HTTP, update, relaunch and rollback |

**Trellis CI** is the aggregate check for branch rules. It requires all six
jobs to succeed. The [suite runner](../../tools/build/ci_suite.py) rejects
empty or skipped suites, stale Blood verdicts, malformed results and nonzero
exits. It records counts in the job summary. The hosted jobs have read-only
repository access. They use no model weights, publishing keys or production
accounts. Model-dependent test bodies may return early on a hosted runner.
Run the [physical checks](../../docs/BUILD_AND_LICENSES.md) separately before
claiming numerical parity or a performance improvement.

- [Commit attribution](commit-attribution.yml) tests the local commit hook
  and checks the incoming commit messages.
- [Website checks](website.yml) run for changes to the site or its workflow.
  The published installer has a separate [compatibility policy](../../docs/MIGRATION.md#release-compatibility).

[Discord](discord-release.yml), [Telegram](telegram-release.yml) and
[Homebrew](homebrew-tap.yml) handle published releases or explicit manual
dispatches. None of the PR checks publishes an artifact or sends a release
announcement. Check installer and tap compatibility before publishing a new
release. The [former build workflows](https://github.com/0xZKnw/trellis/tree/bc0dff5bab2745eb86b1b15cdc264600f15041ba/.github/workflows)
remain available with the corresponding source.
