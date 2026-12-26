"""Generate disposable SVG and RGBA8 fixtures with real CLI framing and signals."""

from __future__ import annotations

import io
import json
import signal
import struct
import sys
import unittest
import zlib
from contextlib import redirect_stdout

import bench_media_generation as gen
from models import qualify_bridge as qb
from test_bench_media import MediaFixture

ENGINE = """
import sys,json,time,signal
from pathlib import Path
def emit(event,**values):
    print(json.dumps(dict(event=event,**values)),flush=True)
def arg(name):
    return sys.argv[sys.argv.index(name)+1]
assert arg("--seed")=="1234"
out=Path(arg("--output"))
cancelled=False
def cancel(*args):
    global cancelled
    cancelled=True
if "svg" in sys.argv:
    assert arg("--temperature")=="0" and arg("--top-p")=="1"
    assert arg("--max-tokens")=="12288" and arg("--progress-every")=="16"
    assert Path(arg("--image")).read_bytes()[1:4]==b"PNG"
    assert ("--registry" in sys.argv)==(mode=="rust")
    signal.signal(signal.SIGUSR1,cancel)
    emit("loaded",seconds=.1)
    emit("progress",tokens=16,text="<svg>")
    time.sleep(.1)
    doc='<svg viewBox="0 0 64 64"><path d="M0 0h32v64H0z" fill="#ff0000"/></svg>'
    if not cancelled:
        out.write_text(doc if mode!="badfile" else "wrong")
    emit("done",stop_reason="cancelled" if cancelled else "eos",finished=not cancelled,
         tokens=16 if cancelled else 31,svg=None if cancelled else doc,text=doc,
         output=None if cancelled else str(out),encode_seconds=.25,prefill_seconds=.1,decode_seconds=.1)
else:
    assert "image" in sys.argv and arg("--variant")=="turbo" and arg("--size")=="512"
    assert arg("--steps")=="8" and arg("--prompt") and Path(arg("--model")).is_dir()
    emit("loaded")
    for step in range(1,9):
        emit("progress",step=step if mode!="skipped" else step+1,steps=8)
        if step==1:
            time.sleep(.1)
    out.write_bytes((Path(arg("--aux"))/("diff.png" if mode=="diff" else "ok.png")).read_bytes())
    emit("done",path=str(out),seed=0 if mode=="badseed" else 1234)
"""


def png(red: int = 200) -> bytes:
    def chunk(tag: bytes, data: bytes) -> bytes:
        return (
            struct.pack(">I", len(data))
            + tag
            + data
            + struct.pack(">I", zlib.crc32(tag + data))
        )

    scanline = b"\0" + bytes((red, 50, 5, 255)) * 256 + b"\0\0\0\0" * 256
    ihdr = struct.pack(">IIBBBBB", 512, 512, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(scanline * 512))
        + chunk(b"IEND", b"")
    )


class Validators(unittest.TestCase):
    def test_png_structure(self) -> None:
        good = png()
        gen.validate_png(good)
        for bad in (
            b"",
            good[:34],
            good[:-1],
            good + b"x",
            good[:42] + b"x" + good[43:],
            good[:16] + bytes(4) + good[20:],
        ):
            with self.assertRaises(ValueError):
                gen.validate_png(bad)

    def test_svg_shape_subset(self) -> None:
        gen.validate_svg(gen.ICON.encode())
        for unsafe in (
            b"<path/>",
            b"<svg><script/></svg>",
            b'<svg onclick="run()"/>',
            b'<svg><rect fill="url(x)"/></svg>',
            b'<svg><image href="x"/></svg>',
            b"<!DOCTYPE svg><svg/>",
        ):
            with self.assertRaises(ValueError):
                gen.validate_svg(unsafe)

    def test_progress(self) -> None:
        for i in range(12291):
            events = i // 16
            self.assertEqual(gen.svg_progress_valid(i, events), 1 <= i <= 12288)
            self.assertFalse(gen.svg_progress_valid(i, events + 1))


@unittest.skipUnless(
    sys.platform == "darwin", "requires macOS proc_pid_rusage and sips"
)
class GenerationTests(MediaFixture):
    def setUp(self) -> None:
        super().setUp()
        self.artifacts = self.root / "artifacts"
        self.args.extend(["--seed", "1234", "--pairs", "2"])
        (self.model / "ok.png").write_bytes(png())
        (self.model / "diff.png").write_bytes(png(0))

    def invoke(self, task: str, mode: str, save: bool = False) -> list:
        extras = ["--artifacts", str(self.artifacts), "--cancel"] if save else []
        if task == "image":
            extras += ["--aux", str(self.model)]
        with redirect_stdout(io.StringIO()):
            gen.main(
                [
                    task,
                    *self.args,
                    *extras,
                    *self.engine("rust" if task == "svg" else "first", ENGINE),
                    *self.engine(mode, ENGINE),
                ]
            )
        return list(map(json.loads, self.output.read_text().splitlines()))

    def test_svg(self) -> None:
        rows = self.invoke("svg", "second", True)
        self.assertEqual(
            [r["phase"] for r in rows],
            ["cold", "cancel", "recovery"] * 2 + ["relaunch"] * 2,
        )
        self.assertEqual([r["label"] for r in rows[-2:]], ["second", "rust"])
        self.assertTrue(all(r["valid"] and r["encode_ms"] == 250 for r in rows))
        self.assertEqual(rows[1]["stop"], "cancelled")
        self.assertEqual(len(list(self.artifacts.glob("*.svg"))), 6)
        self.assertTrue((self.artifacts / "input.png").is_file())
        self.assertEqual(
            len({r["bgra_sha"] for r in rows if r["phase"] != "cancel"}), 1
        )
        self.assertNotIn("<svg", self.output.read_text())

    def test_image(self) -> None:
        rows = self.invoke("image", "second", True)
        self.assertEqual(sum(r["phase"] == "recovery" for r in rows), 2)
        self.assertEqual(len(list(self.artifacts.glob("*.png"))), 6)
        self.assertTrue(all(r["valid"] for r in rows))
        self.assertEqual(rows[1]["exit"], -signal.SIGUSR1)
        self.assertEqual(len(rows[0]["steps2_to_8_ms"]), 7)
        self.assertGreater(rows[0]["text_and_step1_ms"], 0)
        self.assertEqual(rows[0]["max_abs_bgra"], 0)
        self.assertNotIn(gen.PROMPT, self.output.read_text())

    def test_errors(self) -> None:
        for task, mode in [
            ("svg", "badfile"),
            ("image", "badseed"),
            ("image", "skipped"),
            ("image", "diff"),
        ]:
            exc = qb.DivergenceError if mode == "diff" else qb.ProtocolError
            with self.subTest(mode=mode), self.assertRaises(exc):
                self.invoke(task, mode)
            if mode == "diff":
                row = json.loads(self.output.read_text().splitlines()[-1])
                self.assertGreater(row["max_abs_bgra"], 0)
                self.assertFalse(row["valid"])
            self.output.unlink()
            qb.release_lock(qb.acquire_shared_lock(self.lock, 0))
