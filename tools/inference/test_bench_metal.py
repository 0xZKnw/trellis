"""Host-only checks for the diagnostic build and its bounded trace format."""

import tempfile
import unittest
from pathlib import Path

import bench_metal as bm


class MetalTraceTest(unittest.TestCase):
    def test_patch_only_disposable_shim(self):
        src = Path(__file__).resolve().parents[2] / "engine/patches/metal/shim/metal_shim.m"
        with tempfile.TemporaryDirectory() as work:
            shim = Path(work) / "instrumented.m"
            shim.write_bytes(src.read_bytes())
            bm.patch(shim)
            result = shim.read_text()
            self.assertEqual(result.count("tb_commit(cmd);"), 1)
            self.assertEqual(result.count("[tb_enc(encoder) record];"), 2)
            self.assertEqual(result.count("w->slots[index] = buf;"), 2)
            # MTLArgumentEncoder has a different lifetime and handle type.
            arg = result.split("int32_t bm_argument_encoder_set_buffer(")[1].split(
                "\n}"
            )[0]
            self.assertNotIn("tb_enc(", arg)
            self.assertNotIn("tb_commit(cmd);", src.read_text())
            with self.assertRaises(ValueError):
                bm.patch(shim)
            self.assertEqual(result, shim.read_text())

    def test_async_completion_and_repeated_wait(self):
        phase = bm.summarize("""untracked
TBC 17 12 23 10 2 start stop
TBP 17 start 5
TBP 17 stop 3
TBC 18 2 6 3 2 start stop
TBP 18 start 2
TBW 18 3
TBW 17 6
TBW 17 1
TBC 19 2 5 1 0 - -
""")
        self.assertEqual(phase["waited"], 2)
        self.assertEqual(phase["commands"], 3)
        self.assertEqual(phase["dispatches"], 4)
        self.assertEqual(phase["gpu_ns"], 14)
        self.assertEqual(phase["wait_ns"], 10)
        self.assertEqual(phase["stages_ns"], {"start": 7, "stop": 3})
        self.assertEqual(phase["stages_count"], {"start": 2, "stop": 1})
        self.assertEqual(phase["groups"]["start..stop"]["encode_ns"], 14)
        self.assertEqual(phase["groups"]["start..stop"]["n"], 2)

    def test_incomplete_or_corrupt_counters_fail(self):
        row = "TBC 5 1 2 3 4 a b\n"
        for raw in [
            row + row,
            "TBERR missing counter buffer",
            "TBW 1 2",
            "TBP 1 x 5",
            row + "TBP 5 x -1",
            "TBC 8 4 3",
            "TBC 1 2 3 nan 0 a b",
            "TBC 1 9 -3 2 1 x y",
        ]:
            with self.subTest(raw=raw), self.assertRaises(ValueError):
                bm.summarize(raw)
        self.assertEqual(bm.summarize("")["commands"], 0)

    def test_control_checks_ids_eos_and_cache(self):
        sample = {
            "in": 10,
            "out": 2,
            "cached": 0,
            "stop": "eos",
            "token_hash": "abc",
            "answer_sha": "x",
            "stream_sha": "y",
        }
        sig = bm.signature(sample)
        for key in ["token_hash", "stop", "in", "out", "answer_sha", "stream_sha"]:
            self.assertNotEqual(sig, bm.signature({**sample, key: "different"}))
        for bad in [{"token_hash": ""}, {"cached": 4}]:
            with self.assertRaises(ValueError):
                bm.signature({**sample, **bad})
