"""Negative regressions for the formal verification workflow."""

from __future__ import annotations

import io
import subprocess
import sys
import unittest
from contextlib import redirect_stderr
from unittest.mock import patch

import check_results as check


def cbmc_result(checks: int, reached: int, goals: int) -> str:
    return (
        f"** 0 of {checks} failed (1 iterations)\nVERIFICATION SUCCESSFUL\n"
        f"** {reached} of {goals} covered (100.0%)\n"
    )


class VerificationReports(unittest.TestCase):
    def test_all_harnesses_registered_and_optional_solvers_enabled(self) -> None:
        files = sorted(check.HERE.glob("verify_*.sh"))
        self.assertTrue(files)
        self.assertEqual({f.stem[7:] for f in files}, set(check.BOUNDS))
        for script in files:
            self.assertEqual(
                "--cbmc" in script.read_text(), script.stem[7:] in check.OPTIONAL_CBMC
            )

    def test_cbmc_rejects_empty_partial_and_truncated_passes(self) -> None:
        ok = cbmc_result(13, 6, 6)
        self.assertEqual(check.bounded_counts("vision", ok), (13, 6))
        for text in (
            "",
            ok + ok,
            ok.replace("0 of", "1 of"),
            ok.replace("VERIFICATION SUCCESSFUL", "VERIFICATION FAILED"),
            ok.replace("VERIFICATION SUCCESSFUL", ""),
            cbmc_result(13, 5, 6),
            cbmc_result(13, 5, 5),
            cbmc_result(12, 6, 6),
            cbmc_result(13, 0, 0),
        ):
            with self.subTest(log=text), self.assertRaises(ValueError):
                check.bounded_counts("vision", text)
        # One successful invocation cannot stand in for all 24 rates and widths.
        with self.assertRaises(ValueError):
            check.bounded_counts("mul1", cbmc_result(2544, 3, 3))

    def test_agent_batch_needs_its_counterexample_and_every_witness(self) -> None:
        proof = cbmc_result(25, 32, 32)
        rejected = "resume mutation rejected\n"
        self.assertEqual(
            check.bounded_counts("agent_batch", proof + rejected), (25, 32)
        )
        for log in (
            proof,
            proof + rejected * 2,
            cbmc_result(24, 32, 32) + rejected,
            cbmc_result(25, 31, 32) + rejected,
            cbmc_result(25, 31, 31) + rejected,
        ):
            with self.subTest(log=log), self.assertRaises(ValueError):
                check.bounded_counts("agent_batch", log)

    def test_crosshair_zero_exit_can_still_be_inconclusive(self) -> None:
        line = "/tmp/project/bench_pairs.py:32: info: Confirmed over all paths.\n"
        ok = line + line.replace(":32:", ":33:")
        self.assertEqual(check.confirmed("bench_pairs.percentile_index", ok), 2)
        for text in (
            "",
            line,
            line * 2,
            line + line.replace("/tmp/project", "/different/tree"),
            line + line.replace(":32:", ":0:"),
            line + line.replace(":32:", ":032:"),
            ok + line,
            ok.replace("Confirmed over all paths", "Not confirmed", 1),
            ok.replace("bench_pairs", "other"),
            ok + "unexpected diagnostic\n",
        ):
            with self.subTest(log=text), self.assertRaises(ValueError):
                check.confirmed("bench_pairs.percentile_index", text)

    def test_missing_rank_cannot_hide_behind_contracts(self) -> None:
        verdict = "Verified binary64 comparisons and rank over real scores across 136 size/index pairs"
        for log in (
            "",
            "unknown on 136 size/index pairs",
            verdict.replace("136", "135"),
            "counterexample\n" + verdict,
            verdict + "\n" + verdict,
        ):
            with (
                self.subTest(log=log),
                patch.object(check, "CONTRACTS", {}),
                patch.object(check, "checked", return_value=log),
                patch.object(check, "report"),
                self.assertRaises(ValueError),
            ):
                check.symbolic()

    def test_failing_and_silent_tools_are_not_accepted(self) -> None:
        command = [sys.executable, "-c"]
        with (
            redirect_stderr(io.StringIO()),
            self.assertRaises(subprocess.CalledProcessError),
        ):
            check.checked(
                [*command, "print('VERIFICATION SUCCESSFUL');raise SystemExit(1)"], 5
            )
        with self.assertRaises(subprocess.TimeoutExpired):
            check.checked([*command, "import time;time.sleep(30)"], 1)
