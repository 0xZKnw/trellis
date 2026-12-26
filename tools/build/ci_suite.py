"""Run one model-free suite and refuse an empty, cached or partial success."""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import unittest
from pathlib import Path

import build_lfm3 as build


def complete(
    picked: int, executed: int, passed: int, cached: int, skipped: int
) -> bool:
    """Check all counters, including when a runner exits successfully.

    post: not __return__ or passed > 0
    post: not __return__ or executed + cached + skipped == picked == passed
    post: not __return__ or (cached == 0 and skipped == 0)
    post: (picked != executed or executed != passed or passed <= 0 or cached != 0 or skipped != 0) or __return__
    """
    return picked == executed == passed > 0 and cached == skipped == 0


def blood_count(report: object, release: bool) -> int:
    if (
        not isinstance(report, dict)
        or report.get("ok") is not True
        or report.get("listing") is not False
        or report.get("release") is not release
    ):
        raise ValueError("unexpected Blood test mode or verdict")
    keys = ("picked", "executed", "passed", "cached", "skipped")
    for key in (*keys, "exit_code", "failed", "refused"):
        if type(report.get(key)) is not int:
            raise ValueError(f"invalid Blood counter {key}")
    if (
        report["exit_code"]
        or report["failed"]
        or report["refused"]
        or not complete(*(report[key] for key in keys))
    ):
        raise ValueError("empty, failed, cached or incomplete Blood test run")
    return int(report["passed"])


def blood_suite(area: str, flags: list[str], cwd: Path, env: dict[str, str]) -> int:
    cmd = [env.get("BLOOD", "blood"), "--json", "test", *flags, "--timeout", "180"]
    result = subprocess.run(
        cmd,
        check=False,
        cwd=cwd,
        env={**env, "BLOOD_NO_VERDICT_CACHE": "1"},
        text=True,
        stdout=subprocess.PIPE,
        timeout=900,
    )
    try:
        result.check_returncode()
        return blood_count(json.loads(result.stdout), "--release" in flags)
    except (ValueError, subprocess.CalledProcessError):
        print(f"{area} test report:\n{result.stdout}", file=sys.stderr)
        raise


def python_suite(directory: str) -> int:
    tests = unittest.TestLoader().discover(directory)
    total = tests.countTestCases()
    result = unittest.TextTestRunner().run(tests)
    if (
        not result.wasSuccessful()
        or result.expectedFailures
        or result.skipped
        or total == 0
        or total != result.testsRun
    ):
        raise ValueError(f"{directory} has empty, failed or skipped tests")
    return total


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("suite", choices=["python", "desktop", "server", "engine"])
    parser.add_argument("args", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    area = args.suite
    if area == "python":
        if len(args.args) != 1:
            parser.error("python requires a test directory")
        area = args.args[0]
        count = python_suite(area)
    elif area == "engine":
        with build.temporary_workspace() as (stage, env):
            count = blood_suite(area, ["lfm3", "--release", *args.args], stage, env)
    else:
        count = blood_suite(
            area, ["--frozen", *args.args], build.ROOT / area, dict(os.environ)
        )
    label = " ".join([area, *args.args]) if args.suite != "python" else area
    line = f"- `{label}` — {count} passed"
    print(line)
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with Path(summary).open("a", encoding="utf-8") as out:
            print(line, file=out)


if __name__ == "__main__":
    main()
