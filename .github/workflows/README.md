# GitHub Actions

- [CI](ci.yml) runs on pull requests targeting `main`, every push to `main`
  and manual dispatch. The macOS jobs pin Blood 0.0.23, check the desktop and
  HTTP server, test the engine on CPU, run native and bounded checks, package
  and audit the three executables and exercise their CLI and update contracts.
  The build verifies icons, calibration data and fonts from this checkout.
  Physical Metal inference and benchmarks are separate local checks.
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
