"""Fault-inject the production Qwen4 MTP constructor and shutdown without Metal."""

from __future__ import annotations

import argparse
import os
import runpy
import shutil
import subprocess
import tempfile
from pathlib import Path

from fixture import write_fixture

HERE = Path(__file__).resolve().parent
BUILD = HERE.parents[1] / "build/build_lfm3.py"
SERVICE = "pub shareable extern service MetalSys {"
HOOKS = """
    pub fn reset(value: u64) = "bm_test_reset";
    pub fn status() -> u64 = "bm_test_status";
    pub fn failure() -> u64 = "bm_test_failure";
    pub fn attempts() -> u64 = "bm_test_attempts";
    pub fn phase(value: u64) = "bm_test_phase";"""

# Substitute only cache discovery and its GPU probe. Keep the actual constructor,
# compact ownership transfer, rollback, expert loads and close paths in the test.
DISCOVERY = """
    metal.MetalSys.phase(4)
    defer metal.MetalSys.phase(0)
    try {
        let w = dev.new_buffer(1024)?
        errdefer w.close()
        let s = dev.new_buffer(64)?
        errdefer s.close()
        let b = dev.new_buffer(64)?
        .Some(Q4MtpCompactHead { weight: w, scales: s, biases: b, token_ids: [0u32], rows: 1 })
    } catch { metal.Error { .. } => .None }"""


def once(text: str, old: str, new: str) -> str:
    if text.count(old) != 1:
        raise ValueError(f"Expected a single {old!r} in the staged sources")
    return text.replace(old, new)


def mock_metal(stage: Path) -> None:
    pkg = stage / "metal/package.blood"
    config = once(
        pkg.read_text(),
        '"shim/metal_shim.m", "shim/svg_image_shim.m"',
        '"shim/metal_mock.c"',
    )
    config = once(config, '"-fobjc-arc", ', "")
    config = once(config, '"Metal", "Foundation", "ImageIO", "CoreGraphics"', "")
    if (
        'c_sources: ["shim/metal_mock.c"]' not in config
        or "frameworks: []" not in config
    ):
        raise ValueError("Unrecognized Metal package, refusing non-CPU test")
    pkg.write_text(config)
    shutil.copyfile(HERE / "metal_mock.c", stage / "metal/shim/metal_mock.c")
    sys = stage / "metal/sys.blood"
    sys.write_text(once(sys.read_text(), SERVICE, SERVICE + HOOKS))
    with (stage / "metal/metal.blood").open("a") as device:
        device.write("\npub fn cpu_device() -> Device { Device { handle: 0u64 } }\n")
    mtp = stage / "lfm3/q4_mtp.blood"
    source = mtp.read_text()
    start = source.index(
        "\n", source.index("needs {", source.index("priv fn q4mtp_find_compact("))
    )
    end = source.index("\n}", start)
    mtp.write_text(source[:start] + DISCOVERY + source[end:])
    shutil.copyfile(
        HERE / "ownership_tests.blood", stage / "lfm3/ownership_tests.blood"
    )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--blood", default=os.environ.get("BLOOD", "~/.blood/bin/blood")
    )
    parser.add_argument(
        "--mode", choices=["release", "asan", "ubsan", "guard"], default="release"
    )
    args = parser.parse_args()
    build = runpy.run_path(str(BUILD))
    blood = build["_resolve_blood"](args.blood)
    with tempfile.TemporaryDirectory(prefix="qwen-ownership-") as tmp:
        stage = Path(tmp) / "stage"
        stage.mkdir()
        build["stage_workspace"](stage)
        mock_metal(stage)
        model = Path(tmp) / "model"
        write_fixture(model)
        for compact in ("1", "0"):
            env = dict(
                os.environ,
                Q4_MOCK_ROOT=str(model),
                TB_QWEN4_MTP_WARM="0",
                TB_QWEN4_MTP_COMPACT=compact,
                BLOOD_NO_VERDICT_CACHE="1",
            )
            print(f"compact={compact}", flush=True)
            test = subprocess.run(
                [
                    str(blood),
                    "test",
                    "lfm3",
                    "-k",
                    "MTP ownership",
                    "--engine",
                    "native",
                    "--show-output",
                    "--" + args.mode,
                ],
                check=False,
                env=env,
                cwd=stage,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                text=True,
                timeout=180,
            )
            verdict = "picked=3 executed=3 passed=3 failed=0 skipped=0 refused=0"
            if test.returncode or verdict not in test.stdout:
                print(test.stdout, end="")
                test.check_returncode()
                raise RuntimeError("Missing ownership test verdicts")
            for line in test.stdout.splitlines():
                if (
                    line.startswith(("bank fast=", "MTP long=", "alloc="))
                    or verdict in line
                ):
                    print(line)


if __name__ == "__main__":
    main()
