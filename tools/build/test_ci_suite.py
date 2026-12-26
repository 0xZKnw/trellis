from __future__ import annotations

import io
import itertools
import subprocess
import tempfile
import unittest
from contextlib import redirect_stderr
from pathlib import Path
from unittest.mock import patch

import ci_suite as ci

REPORT = {
    "ok": True,
    "release": False,
    "listing": False,
    "picked": 3,
    "executed": 3,
    "passed": 3,
    "cached": 0,
    "skipped": 0,
    "refused": 0,
    "failed": 0,
    "exit_code": 0,
}


class SuiteChecks(unittest.TestCase):
    def test_only_complete_fresh_runs(self) -> None:
        for counters in itertools.product(range(-1, 5), repeat=5):
            picked, executed, passed, cached, skipped = counters
            want = (
                passed > 0
                and passed == executed
                and picked == passed
                and not (cached or skipped)
            )
            self.assertEqual(ci.complete(*counters), want, counters)

    def test_wrong_mode_bad_types_empty_and_truncated_reports(self) -> None:
        for release in (False, True):
            report = dict(REPORT, release=release)
            self.assertEqual(ci.blood_count(report, release), 3)
            with self.assertRaises(ValueError):
                ci.blood_count(report, not release)
        for key, original in REPORT.items():
            bad = REPORT.copy()
            del bad[key]
            with self.subTest(key=key), self.assertRaises(ValueError):
                ci.blood_count(bad, False)
            for value in (None, "0", not original, int(not original)):
                with self.subTest(key=key, val=value), self.assertRaises(ValueError):
                    ci.blood_count(dict(REPORT, **{key: value}), False)
        with self.assertRaises(ValueError):
            ci.blood_count(dict(REPORT, picked=0, passed=0, executed=0), False)

    def test_process_failure_cannot_be_hidden_by_a_successful_report(self) -> None:
        import json

        for code, text in [(1, json.dumps(REPORT)), (0, "{"), (0, "")]:
            answer = subprocess.CompletedProcess(["blood"], code, text)
            with (
                self.subTest(code=code, text=text),
                redirect_stderr(io.StringIO()),
                patch.object(subprocess, "run", return_value=answer) as run,
                self.assertRaises((ValueError, subprocess.CalledProcessError)),
            ):
                try:
                    ci.blood_suite("server", [], Path.cwd(), {})
                finally:
                    self.assertEqual(
                        run.call_args.kwargs["env"]["BLOOD_NO_VERDICT_CACHE"], "1"
                    )
                    self.assertGreater(run.call_args.kwargs["timeout"], 0)

    def test_empty_failed_and_skipped_discovery_never_pass(self) -> None:
        with tempfile.TemporaryDirectory() as work, redirect_stderr(io.StringIO()):
            with self.assertRaises(ValueError):
                ci.python_suite(work)
            for name, body in (
                ("failure", "self.fail()"),
                ("skip", "self.skipTest('not executed')"),
                ("pass", "pass"),
            ):
                folder = Path(work) / name
                folder.mkdir()
                (folder / f"test_ci_{name}.py").write_text(
                    "import unittest\nclass Test(unittest.TestCase):\n"
                    f"    def test_case(self): {body}\n"
                )
                if name == "pass":
                    self.assertEqual(ci.python_suite(str(folder)), 1)
                else:
                    with self.assertRaises(ValueError):
                        ci.python_suite(str(folder))
