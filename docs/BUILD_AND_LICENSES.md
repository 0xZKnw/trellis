# Building Trellis on macOS

Use an Apple Silicon Mac with the macOS SDK, command-line developer tools,
Git, Python 3 and Blood 0.0.23. The [bundle metadata](../desktop/packaging/Info.plist)
declares macOS 13.0 as the minimum. Model memory and Metal feature requirements
vary by workload. See the [parity report](PARITY_STATUS.md) for tested paths.

The desktop app, engine and server use Blood and macOS system frameworks.
The local converter uses Metal and Accelerate. Python generates fonts at build
time. Remote operations in Quantization Studio use a separately installed `hf` CLI.

## Prepare a checkout

Run these commands from the repository root in the same shell. Start with a
parent directory that has room for sibling checkouts. With the Blood launcher
installed, select the pinned compiler. The [CI workflow](../.github/workflows/ci.yml)
also shows how to verify the macOS arm64 archive by SHA-256.

```sh
blood toolchain install 0.0.23
export BLOOD_TOOLCHAIN=0.0.23
export BLOOD="$HOME/.blood/toolchains/v0.0.23/blood"
"$BLOOD" --version
bash tools/build/checkout_blood.sh .. all
(cd desktop && "$BLOOD" pkg fetch)
(cd server && "$BLOOD" pkg fetch)
git diff --exit-code -- desktop/package.lock server/package.lock
```

The [dependency lock](../tools/build/blood-deps.lock) pins eleven engine
libraries and `blood-llm-api`. The checkout script preserves existing siblings
and stops on a revision or tracked-file mismatch. It checks the icons, fonts
and calibration files in [desktop/resources](../desktop/resources/).
The two package fetches populate the Blood package cache. Investigate any
lockfile diff before continuing.

## Run model-free checks

```sh
make test-lfm3
BLOOD_NO_VERDICT_CACHE=1 make -C server check test verify-vendor
make -C desktop check
(cd desktop && BLOOD_NO_VERDICT_CACHE=1 "$BLOOD" test app/)
(cd desktop && python3 -B -m unittest discover -s packaging)
```

`verify-vendor` checks the upstream parser against the recorded SHA-256 hashes,
applies the [local patch](../server/vendor/llm_api-local.patch) in a temporary
directory and compares it with [the vendored copy](../server/vendor/llm_api/).
To build the engine alone, run `make lfm3` for `build/bin/lfm3_blood`.
The separate reference decoder (`make test`) also needs sibling checkouts of
`blood-tensor` and `blood-nn`.

## Build and check the local app

```sh
python3 -m venv desktop/dist/font-tools
py="$PWD/desktop/dist/font-tools/bin/python"
"$py" -m pip install fonttools==4.69.1 skia-pathops==0.9.2
make -C desktop bundle PYTHON="$py"
make -C desktop audit
app="$PWD/desktop/dist/Trellis Blood.app"
codesign --verify --deep --strict "$app"
bin="$app/Contents/MacOS"
python3 -B tools/cli/test_quantize_cli.py "$bin/lfm3_blood" "$bin/trellis"
python3 -B tools/cli/test_serve.py "$bin/lfm3_blood" "$bin/trellis-server" "$bin/trellis"
python3 -B desktop/packaging/check_updater_launch.py "$bin/lfm3_blood"
```

The bundle contains three executables and uses ad hoc signing for local tests.
The audit checks linked libraries. Run physical Metal checks separately on an
idle Mac, for example `TB_QC_METAL=1 BLOOD_NO_VERDICT_CACHE=1 make test-lfm3`.

To stage a local disk image and SHA-256 checksum under `desktop/dist/`, use
the version and build from the bundle just verified.

```sh
version=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Contents/Info.plist")
build=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' "$app/Contents/Info.plist")
SIGN_IDENTITY="-" bash desktop/packaging/build_dmg.sh "$app" "$version" "$build" "$PWD/desktop/dist"
```

These steps leave `/Applications/Trellis Desktop.app` untouched and publish
nothing. Before public distribution, verify a clean checkout, passing CI,
Developer ID signing and notarization. Test a fresh install and Finder launch,
then migration and rollback with a disposable copy of user data.

## Licenses and notices

Trellis is licensed under the [GNU GPL v3 or later](../LICENSE). Releases before
December 1, 2026 and code contributed under the [original MIT license](../LICENSES/MLXL3-MIT.txt)
retain that license. [Third-party notices](../THIRD_PARTY_NOTICES.md) and
[license texts](../LICENSES/) cover separate components. Model weights have
their own terms. See the [fixture index](../tests/fixtures/README.md) for test data.

Keep these files with their respective resources in `Contents/Resources/`.

- [`calibration/NOTICE`](../desktop/resources/calibration/NOTICE) accompanies the
  unmodified WikiText-2 raw excerpt prepared by PonyExl3 from Salesforce's
  Wikipedia-derived dataset. CC BY-SA 3.0 applies to this corpus.
- [`Fonts/`](../desktop/resources/Fonts/) contains the Schibsted Grotesk and
  OpenMono SIL Open Font Licenses and the `OpenMonoNerd-licenses/` notices.
- `EXL3-NOTICE.md` comes from `../blood-exl3/exl3/NOTICE.md`.
- `Sampling-Metal-LICENSE` and `LLM-API-LICENSE` come from the
  [sampling module](../engine/sampling_metal/LICENSE) and
  [vendored API](../server/vendor/llm_api/LICENSE).

For earlier packaging tools, consult the
[pinned source archive](https://github.com/0xZKnw/trellis/tree/bc0dff5bab2745eb86b1b15cdc264600f15041ba/scripts).
