"""Disposable CPU-only processes speaking the production embed protocol."""

from __future__ import annotations

import io
import json
import math
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest.mock import patch

import bench_media as bm
import bench_trellis as bt
from models import qualify_bridge as qb

FIXTURE = """
import json, os, signal, sys, time
from pathlib import Path
assert Path(os.environ["HOME"]).name=="home"
assert "bridge" in sys.argv and "--context-length" in sys.argv
assert ("--registry" in sys.argv)==(mode=="rust")
def emit(**event):
    print(json.dumps(event), flush=True)
cancelled=False
def cancel(sig,frame):
    global cancelled
    cancelled=True
signal.signal(signal.SIGUSR1,cancel)
emit(type="loading")
emit(type="ready",context_limit=512,backend="metal",mlx_enabled=False,
     chat_supported=False,embeddings_supported=True,embedding_dimensions=4)
for line in sys.stdin:
    obj=json.loads(line)
    if obj["type"]=="shutdown":
        break
    assert obj["type"]=="embed" and obj["truncate"] is False
    texts=obj["input"]
    rid=obj["request_id"]
    if len(texts)==32:
        deadline=time.monotonic()+2
        while not cancelled and time.monotonic()<deadline:
            time.sleep(.002)
        assert cancelled
        emit(type="cancelled", request_id=rid)
        continue
    data=[[int(k==j//2) for k in range(4)] for j,_ in enumerate(texts)]
    if mode=="drift":
        data[0].reverse()
    total=sum(len(t.split()) for t in texts)
    emit(type="embeddings",request_id=rid if mode!="wrong" else "0!",
         data=data,prompt_tokens=total if mode!="badcount" else 0)
"""


class MediaFixture(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.model = self.root / "model"
        self.model.mkdir()
        (self.model / "config.json").write_text('{"hidden_size":4}')
        self.output = self.root / "report.jsonl"
        self.lock = self.root / "gpu.lock"
        self.args = [
            "--model",
            str(self.model),
            "--output",
            str(self.output),
            "--timeout",
            "4",
            "--lock",
            str(self.lock),
        ]
        for obj, name, result in [
            (bt, "system_memory", (1, 0.0)),
            (qb.SystemProbes, "compilers", []),
            (qb.SystemProbes, "gpu", {"utilization_percent": 0, "in_use_mib": 7}),
            (
                qb.SystemProbes,
                "power",
                {"source": "AC", "lowpowermode": 0, "battery_percent": 94},
            ),
        ]:
            target = patch.object(obj, name, return_value=result)
            target.start()
            self.addCleanup(target.stop)

    def engine(self, mode: str, body: str = FIXTURE) -> list[str]:
        path = self.root / mode
        path.write_text(f"#!{sys.executable}\nmode={mode!r}\n" + body)
        path.chmod(0o700)
        return ["--variant", mode, str(path)]


class EmbedTests(MediaFixture):
    def test_quality(self) -> None:
        for bad in (
            None,
            [],
            [[1]],
            [[1, True]],
            [[0, 0]],
            [[1, 1]],
            [[math.nan, 0]],
            [[math.inf, 0]],
        ):
            with self.assertRaises(qb.ProtocolError):
                bm.normalized(bad, 1, 2)
        a, b = [1.0, 0.0], [0.0, 1.0]
        self.assertEqual(bm.retrieval([a, b, b, a]), [2, 2])
        self.assertEqual(bm.retrieval([a, a, a, a]), [2, 2])
        self.assertEqual(bm.retrieval([a, a, b, b]), [1, 1])
        self.assertAlmostEqual(bm.cosine(a, [-1.0, 0.0]), -1)
        for n in (1, 4, 8):
            for tokens in (0, n - 1, n, n + 1, n * 512, n * 512 + 1):
                self.assertEqual(
                    bm.token_count_ok(tokens, n, 512), n <= tokens <= n * 512
                )

    @unittest.skipUnless(sys.platform == "darwin", "requires macOS proc_pid_rusage")
    def test_power_source_must_be_stable(self) -> None:
        battery = {"source": "Battery", "lowpowermode": 0, "battery_percent": 81}
        args = ["embed", *self.args, *self.engine("first"), "--pairs", "1"]
        with (
            patch.object(qb.SystemProbes, "power", return_value=battery),
            self.assertRaises(qb.ContaminationError),
        ):
            bm.main(args)
        self.output.unlink()
        with (
            patch.object(
                qb.SystemProbes,
                "power",
                side_effect=[
                    battery,
                    {**battery, "battery_percent": 80},
                    {**battery, "source": "AC"},
                ],
            ),
            self.assertRaises(qb.ContaminationError),
        ):
            bm.main([*args, "--power-source", "Battery"])
        row = json.loads(self.output.read_text())
        self.assertEqual(
            (row["power_source"], row["battery_start"], row["battery_after"]),
            ("Battery", 81, 80),
        )

    @unittest.skipUnless(sys.platform == "darwin", "requires macOS proc_pid_rusage")
    def test_paired_protocol(self) -> None:
        with redirect_stdout(io.StringIO()) as summary:
            bm.main(
                [
                    "embed",
                    *self.args,
                    *self.engine("rust"),
                    *self.engine("second"),
                    "--pairs",
                    "2",
                    "--cancel",
                ]
            )
        raw = self.output.read_text()
        rows = list(map(json.loads, raw.splitlines()))
        self.assertEqual(
            [r["label"] for r in rows if r["phase"] == "cold"],
            ["rust", "second", "second", "rust"],
        )
        self.assertEqual([r["phase"] for r in rows].count("cancel"), 2)
        self.assertEqual([r["phase"] for r in rows].count("recovery"), 2)
        self.assertEqual(sum(r["phase"] == "warm" for r in rows), 24)
        self.assertEqual({r["batch"] for r in rows if r["phase"] == "warm"}, {1, 4, 8})
        self.assertTrue(all(r["valid"] and r["process_peak_mib"] > 0 for r in rows))
        self.assertTrue(all(r["top1"] == 4 for r in rows if r["batch"] == 8))
        self.assertIn("second warm long-8 n 2", summary.getvalue())
        self.assertNotIn("Python lists", raw)
        self.assertNotIn(str(self.root), raw)
        self.assertNotIn('"data"', raw)
        with self.assertRaises(FileExistsError):
            bm.main(["embed", *self.args, *self.engine("rust")])
        self.assertEqual(raw, self.output.read_text())

    @unittest.skipUnless(sys.platform == "darwin", "requires macOS proc_pid_rusage")
    def test_diagnostics_record_every_case_and_still_fail(self) -> None:
        with (
            redirect_stdout(io.StringIO()) as summary,
            self.assertRaises(qb.DivergenceError),
        ):
            bm.main(
                [
                    "embed",
                    *self.args,
                    *self.engine("first"),
                    *self.engine("drift"),
                    "--pairs",
                    "1",
                    "--diagnose",
                ]
            )
        self.assertEqual(summary.getvalue(), "")
        rows = [json.loads(line) for line in self.output.read_text().splitlines()]
        self.assertEqual(len(rows), 26)
        self.assertEqual(sum(not row["valid"] for row in rows), 13)
        self.assertEqual(rows[-1]["case"], "long-8")

    @unittest.skipUnless(sys.platform == "darwin", "requires macOS proc_pid_rusage")
    def test_failures_preserve_evidence_and_release_lock(self) -> None:
        for mode, exc in (
            ("badcount", qb.ProtocolError),
            ("wrong", qb.ProtocolError),
            ("drift", qb.DivergenceError),
        ):
            with self.subTest(mode=mode), self.assertRaises(exc):
                bm.main(
                    [
                        "embed",
                        *self.args,
                        *self.engine("first"),
                        *self.engine(mode),
                        "--pairs",
                        "1",
                    ]
                )
            if mode == "drift":
                row = json.loads(self.output.read_text().splitlines()[-1])
                self.assertFalse(row["valid"])
                self.assertEqual(row["min_cosine"], 0)
            self.output.unlink()
            qb.release_lock(qb.acquire_shared_lock(self.lock, 0))
