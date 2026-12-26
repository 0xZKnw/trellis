import json
import math
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import bench_pairs as bp
import bench_trellis as bt


def measured(which, i, ms):
    return dict(
        model="fixture",
        binary=which,
        label=which,
        pair=i,
        index=2,
        phase="warm",
        context=2048,
        width=0,
        case="text",
        pad=10,
        limit=128,
        temperature=0,
        seed=42,
        prompt_sha="abc",
        out=128,
        cached=0,
        evaluated=100,
        token_hash="a6",
        answer_sha="f1",
        stream_sha="11",
        stop="length",
        wall_ms=ms,
        **{"in": 100},
    )


class Benchmark(unittest.TestCase):
    def test_require_stable_power_across_arms_and_pairs(self):
        state = {"source": "Battery", "lowpowermode": 0}
        bt.check_power(state, "Battery")
        with self.assertRaises(bt.qb.ContaminationError):
            bt.check_power(state, "AC")
        with self.assertRaises(bt.qb.ContaminationError):
            bt.check_power({**state, "lowpowermode": 1}, "Battery")
        rows = [measured(arm, i, 8) for i in [0, 1] for arm in ["a", "b"]]
        for row in rows:
            row["power_source"] = "Battery"
        self.assertEqual(bp.summarize(rows, "a", "b")[0]["identical"], 2)
        del rows[-1]["power_source"]
        self.assertFalse(bp.paired(rows[2], rows[3])[0])
        with self.assertRaises(ValueError):
            bp.summarize(rows, "a", "b")
        for row in rows[2:]:
            row["power_source"] = "AC"
        with self.assertRaises(ValueError):
            bp.summarize(rows, "a", "b")

    def test_orders_balance_and_keep_inputs_separate(self):
        arms = [bt.Arm("ar", 0, Path("engine")), bt.Arm("df", 3, Path("engine"))]
        self.assertEqual(
            [[a.label for a in bt.order(arms, i)] for i in range(4)],
            [["ar", "df"], ["df", "ar"], ["ar", "df"], ["df", "ar"]],
        )
        for bad in [
            "text:0:0:0",
            "evil:0:8:0",
            "code:-1:8:1",
            "text:0:8:nan",
            "code:1:8:5",
        ]:
            with self.assertRaises(ValueError):
                bt.Case.parse(bad)
        c = bt.Case.parse("code:453:128:0")
        a, b = [bt.request(c, arm, "lfm3", 42, "same") for arm in arms]
        self.assertFalse(a["reuse_prompt_cache"])
        self.assertEqual(a["messages"], b["messages"])
        self.assertFalse(a["dflash2"])
        self.assertEqual(b["lfm3_dflash_width"], 3)
        self.assertEqual(a["temperature"], 0)

    def test_accounting(self):
        s = {
            "prompt_tokens": 64,
            "cached_prompt_tokens": 10,
            "generated_tokens": 8,
            "prefill_tps": 20,
            "decode_tps": 40,
            "ttft_seconds": 0.25,
            "mtp_blocks": 3,
            "mtp_proposed_tokens": 6,
            "mtp_accepted_tokens": 4,
        }
        vals = bt.metrics(s, 8)
        self.assertEqual(
            (vals["evaluated"], vals["ttft_ms"], vals["accepted"]), (54, 250, 4)
        )
        for bad in [
            {"generated_tokens": 1.5},
            {"prompt_tokens": True},
            {"mtp_blocks": 10},
            {"evaluated_prompt_tokens": 60},
            {"cached_prompt_tokens": -1},
            {"generated_tokens": 9},
            {"decode_tps": math.inf},
            {"mtp_proposed_tokens": 0},
            {"mtp_accepted_tokens": 7},
        ]:
            with self.assertRaises(ValueError):
                bt.metrics({**s, **bad}, 8)

    def test_gate_requires_tokens_and_complete_pairs(self):
        rows = [
            measured(arm, i, ms) for i in range(5) for arm, ms in [("a", 10), ("b", 8)]
        ]
        (report,) = bp.summarize(rows, "a", "b")
        self.assertEqual(report["wall_ms"]["delta_pct"], -20)
        self.assertEqual(report["identical"], 5)
        for key, bad in [
            ("prompt_sha", "b"),
            ("cached", 1),
            ("evaluated", 99),
            ("stop", "eos"),
            ("token_hash", "a7"),
            ("token_hash", None),
            ("stream_sha", "a7"),
            ("out", 127),
            ("answer_sha", "a7"),
        ]:
            diff = rows[:-1] + [{**rows[-1], key: bad}]
            (r,) = bp.summarize(diff, "a", "b")
            self.assertEqual(r["identical"], 4)
            self.assertNotIn("delta_pct", r["wall_ms"])
        for bad_rows in (
            rows[:-1],
            rows + rows[:1],
            [],
            rows[:-1] + [{**rows[-1], "binary": "other"}],
        ):
            with self.assertRaises(ValueError):
                bp.summarize(bad_rows, "a", "b")
        self.assertEqual(bp.p95(list(range(20))), 18)
        self.assertEqual(bp.p95([5]), 5)
        with self.assertRaises(ValueError):
            bp.summarize(rows[:-1] + [{**rows[-1], "wall_ms": math.nan}], "a", "b")
        for n in range(1, 10001):
            k = bp.percentile_index(n)
            self.assertTrue(k * 100 < 95 * n <= (k + 1) * 100)

    @unittest.skipUnless(sys.platform == "darwin", "requires macOS proc_pid_rusage")
    @patch.object(bt, "system_memory", return_value=(1, 0.0))
    def test_isolated_bridge(self, _pressure):
        with tempfile.TemporaryDirectory() as root:
            script = Path(root) / "fixture.py"
            script.write_text("""
import sys,json
print('{"type":"ready","context_limit":256}',flush=True)
for line in sys.stdin:
    r=json.loads(line)
    print(json.dumps(dict(type="delta",text="météo",request_id=r["request_id"])))
    print(json.dumps(dict(type="complete",request_id=r["request_id"],assistant_context="météo",
        token_hash="123",stop_reason="eos",stats=dict(prompt_tokens=7,cached_prompt_tokens=0,
        generated_tokens=2,prefill_tps=32,decode_tps=2,ttft_seconds=.001))),flush=True)
""")
            m = bt.Meter(
                [sys.executable, str(script)],
                bt.qb.isolated_environment(Path(root)),
                "fake",
                256,
            )
            try:
                m.ready(10)
                row = m.turn({"request_id": "r", "max_tokens": 3}, 10)
                self.assertEqual(row["answer_sha"], bt.digest("météo"))
                self.assertNotIn("météo", json.dumps(row))
                self.assertGreater(row["process_peak_mib"], 0)
            finally:
                m.close()
            self.assertIsNotNone(m.proc.poll())
