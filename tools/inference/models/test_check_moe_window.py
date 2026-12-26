"""CPU-only checks of the MoE prefill diagnostic."""

import fcntl
import json
import struct
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import check_moe_window as window


class WindowTests(unittest.TestCase):
    arch = "muse_glimmer"
    ids = b"PROMPT 10,47\nGENERATED \n"
    status = ("PREFILL completed=1 total=2 elapsed_ns=9\n"
              "PREFILL completed=2 total=2 elapsed_ns=11\n"
              "TIMING prompt=2 generated=0 prefill_ns=12 total_ns=15\n")
    logits = struct.pack("<ff", -0.5, 0.8) + bytes(4 * (202048 - 2))

    def test_boundaries(self):
        for arch, (limit, _) in window.SPECS.items():
            self.assertEqual(window.prompt(arch, limit).count(",") + 1, limit)
            for n in (0, -1, limit + 1):
                with self.assertRaises(ValueError):
                    window.prompt(arch, n)
        with self.assertRaises(ValueError):
            window.prompt("unknown", 1)

    def test_complete(self):
        record = window.validate(self.arch, 2, self.ids, self.status, self.logits)
        self.assertEqual((record["steps"], record["logits"], record["top"]), (2, 202048, 1))

    def test_incomplete_or_inconsistent(self):
        for bad in ("", self.status.splitlines()[0], self.status.replace("completed=2", "completed=1"),
                    self.status.replace("total=2", "total=3"), self.status.replace("=11", "=8"),
                    self.status.replace("generated=0", "generated=1"), self.status * 2,
                    self.status.replace("prompt=2", "prompt=1"), self.status.replace("=12", "=5")):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                window.validate(self.arch, 2, self.ids, bad, self.logits)

    def test_wrong_payload(self):
        for ids, logits in ((self.ids.replace(b"47", b"48"), self.logits),
                            (self.ids, self.logits[:-4]), (self.ids, self.logits + bytes(4)),
                            (self.ids, struct.pack("<f", float("nan")) + self.logits[4:])):
            with self.assertRaises(ValueError):
                window.validate(self.arch, 2, ids, self.status, logits)

    def setUp(self):
        td = tempfile.TemporaryDirectory()
        self.addCleanup(td.cleanup)
        self.root = Path(td.name)
        self.lock = self.root / "lock"
        self.lock.touch()
        (self.root / "config.json").write_text(json.dumps({"model_type": self.arch}))
        self.engine = self.root / "peer"
        self.dest = self.root / "results"
        self.engine.write_text("#!/bin/sh\necho 'PREFILL completed=1 total=2 elapsed_ns=5' >&2\nexit 3\n")
        self.engine.chmod(0o700)

    def check(self, timeout=10):
        with patch("builtins.print"):
            window.run(self.engine, self.root, self.dest, 2, timeout, self.lock)

    def test_failed_child_retains_last_report_and_refuses_overwrite(self):
        with self.assertRaises(RuntimeError):
            self.check()
        report = json.loads((self.dest / "summary.json").read_text())
        self.assertFalse(report["passed"])
        self.assertEqual(report["exit_code"], 3)
        self.assertIn("completed=1", report["last_reported_progress"])
        with self.assertRaises(FileExistsError):
            self.check()

    def test_child_receives_expected_arguments_and_records_success(self):
        self.engine.write_text("""#!/bin/sh
set -eu
test "$2" = "--tokens"
test "$3" = "10,47"
test "$4" = "--context-length"
test "$5" = "2"
test "$6" = "--generate"
test "$7" = "0"
test "$8" = "--logits"
test "${10}" = "--timings"
test "${11}" = "--prefill"
test "${12}" = "--prefill-progress"
dd if=/dev/zero of="$9" bs=808192 count=1 2>/dev/null
echo 'PREFILL completed=2 total=2 elapsed_ns=9' >&2
echo 'TIMING prompt=2 generated=0 prefill_ns=10 total_ns=15' >&2
echo "PROMPT $3"
echo 'GENERATED '
""")
        self.check()
        report = json.loads((self.dest / "summary.json").read_text())
        self.assertTrue(report["passed"])
        self.assertEqual((report["steps"], report["logits"], report["top"]), (1, 202048, 0))

    def test_busy_lock_refuses_launch(self):
        with self.lock.open("rb") as f:
            fcntl.flock(f, fcntl.LOCK_EX)
            with self.assertRaises(BlockingIOError):
                self.check()
        self.assertFalse(self.dest.exists())

    def test_rss_guard_stops_child(self):
        self.engine.write_text("#!/bin/sh\nexec /bin/sleep 10\n")
        with patch.object(window.qb, "tree_rss_bytes", return_value=window.RSS_LIMIT + 1):
            with self.assertRaises(MemoryError):
                self.check()
        report = json.loads((self.dest / "summary.json").read_text())
        self.assertFalse(report["passed"])
        self.assertLess(report["exit_code"], 0)
        self.assertEqual(report["sampled_peak_rss_bytes"], window.RSS_LIMIT + 1)

    def test_timeout_reaps_child(self):
        self.engine.write_text("#!/bin/sh\nexec /bin/sleep 10\n")
        with self.assertRaises(TimeoutError):
            self.check(0.1)
        result = json.loads((self.dest / "summary.json").read_text())
        self.assertFalse(result["passed"])
        self.assertLess(result["exit_code"], 0)


if __name__ == "__main__":
    unittest.main()
