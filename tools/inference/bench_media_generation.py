"""Measure the native one-shot SVG and Qwen-Image Turbo generators on macOS.

Use svg --model DIR or image --model DIR --aux DIR with --variant LABEL BINARY
for each build and --output ledger.jsonl. Pair zero measures first launches.
Every subsequent relaunch starts a fresh process, with no resident warm model
and no attempt to evict the filesystem cache. --cancel tests SIGUSR1 after
the first progress event, then starts another full generation.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import signal
import struct
import subprocess
import tempfile
import time
import xml.etree.ElementTree as ET
import zlib
from collections.abc import Generator
from pathlib import Path

import bench_media as bm
import bench_trellis as bt
from bench_media import Row
from models import qualify_bridge as qb

PROMPT = "A cobalt blue ceramic teapot with a curved handle on a pale oak table, soft morning light, studio photograph."
ICON = """<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512">
<rect x="48" y="48" width="416" height="416" rx="72" fill="#184898"/>
<circle cx="256" cy="256" r="136" fill="#ffb400"/></svg>"""
SIZE = 512
STEPS = 8
INTERVAL = 16
LIMIT = 12288


def convert(src: Path, dst: Path, env: dict[str, str]) -> None:
    # Apple's command-line ImageIO reader can rasterize SVG and export BGRA.
    subprocess.run(
        [
            "/usr/bin/sips",
            "-s",
            "format",
            dst.suffix[1:],
            "-z",
            str(SIZE),
            str(SIZE),
            str(src),
            "--out",
            str(dst),
        ],
        check=True,
        timeout=10,
        capture_output=True,
        env=env,
    )


def validate_svg(raw: bytes) -> None:
    # Only feed static shapes to the rasterizer. No DTDs, external references,
    # scripts, stylesheets or embedded data are needed for the fixture.
    if b"<!" in raw or b"<?" in raw or b"\x00" in raw:
        raise ValueError("unexpected declaration in SVG")
    tree = ET.fromstring(raw.decode("utf-8"))
    ns = "{http://www.w3.org/2000/svg}"
    if tree.tag not in ("svg", ns + "svg"):
        raise ValueError("expected an SVG root")
    allowed = {
        "svg",
        "g",
        "path",
        "rect",
        "circle",
        "ellipse",
        "polygon",
        "polyline",
        "line",
        "title",
        "desc",
    }
    for node in tree.iter():
        if node.tag.removeprefix(ns) not in allowed:
            raise ValueError("unsupported SVG element")
        for key, val in node.attrib.items():
            name = key.lower()
            if (
                name.startswith("on")
                or name.endswith("href")
                or name == "style"
                or any(x in val.lower() for x in ("url", "\\", "@", "file:", "data:"))
            ):
                raise ValueError("unsupported SVG reference or attribute")


def validate_png(raw: bytes) -> None:
    if raw[:16] != b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR" or raw[16:26] != struct.pack(
        ">IIBB", SIZE, SIZE, 8, 6
    ):
        raise ValueError("expected a 512x512 RGBA8 PNG")
    pos = 8
    has_data = False
    while pos + 12 <= len(raw):
        length = struct.unpack_from(">I", raw, pos)[0]
        end = pos + 8 + length
        if (
            end + 4 > len(raw)
            or zlib.crc32(raw[pos + 4 : end]) != struct.unpack_from(">I", raw, end)[0]
        ):
            raise ValueError("truncated PNG or CRC mismatch")
        tag = raw[pos + 4 : pos + 8]
        has_data |= tag == b"IDAT" and length > 0
        pos = end + 4
        if tag == b"IEND":
            if has_data and length == 0 and pos == len(raw):
                return
            break
    raise ValueError("incomplete PNG or trailing data")


def raster(path: Path, env: dict[str, str]) -> bytes:
    bmp = path.with_suffix(".bmp")
    convert(path, bmp, env)
    raw = bmp.read_bytes()
    if raw[:2] != b"BM" or len(raw) < 54:
        raise ValueError("invalid raster")
    start = struct.unpack_from("<I", raw, 10)[0]
    width, height, planes, bits = struct.unpack_from("<iiHH", raw, 18)
    pixels = raw[start:]
    if (width, height, planes, bits) != (SIZE, -SIZE, 1, 32) or len(
        pixels
    ) != SIZE * SIZE * 4:
        raise ValueError("unexpected ImageIO bitmap layout")
    if not any(pixels[3::4]) or pixels == pixels[:4] * (SIZE * SIZE):
        raise ValueError("empty or uniform image")
    return pixels


def svg_progress_valid(tokens: int, events: int) -> bool:
    """The CLI sends progress after each complete group of sixteen tokens.

    pre: events >= 0
    post: not __return__ or 1 <= tokens <= 12288
    post: not __return__ or 16 * events <= tokens < 16 * (events + 1)
    post: __return__ or tokens <= 0 or tokens > 12288 or tokens // 16 != events
    """
    return 0 < tokens <= LIMIT and events == tokens // INTERVAL


class GeneratorMeter(bt.Meter):
    """Reuse the bridge reader and limits for the CLI's 'event' discriminator."""

    def _parse_line(self, raw: bytes) -> Row:
        if len(raw) > qb.MAX_LINE:
            raise qb.ProtocolError("oversized generation event")
        e = json.loads(raw.decode("utf-8"))
        if not isinstance(e, dict) or not isinstance(e.get("event"), str):
            raise qb.ProtocolError("invalid generation event")
        if e["event"] == "error":
            raise qb.EngineError(e.get("message", "generator error"))
        return e

    peak_phys = 0
    disk_read = 0

    def _sample_rss(self, force: bool = False) -> int | None:
        rss = super()._sample_rss(force)
        if rss is not None:
            try:
                usage = bt.usage(self.proc.pid)
            except ProcessLookupError:
                return rss
            self.peak_phys = max(self.peak_phys, usage["peak_phys"])
            self.disk_read = usage["read"]
        return rss


def elapsed(start: float, end: float) -> float:
    return round(1000 * (end - start), 3)


def measure(
    cfg: argparse.Namespace,
    arm: bt.Arm,
    args: list[str],
    env: dict[str, str],
    cancel: bool,
) -> tuple[Row, Row]:
    svg = cfg.task == "svg"
    t0 = time.monotonic()
    deadline = t0 + cfg.timeout
    proc = GeneratorMeter([str(arm.binary), *args], env, arm.label, 0)
    try:
        loaded = proc.next_event(deadline, "loaded")
        t1 = time.monotonic()
        if loaded["event"] != "loaded":
            raise qb.ProtocolError("expected loaded")
        times = [t1]
        sent = None
        done: Row = {}
        while True:
            e = proc.next_event(deadline, "progress/done")
            now = time.monotonic()
            if e["event"] == "done":
                done = e
                break
            key = "tokens" if svg else "step"
            expected = len(times) * (INTERVAL if svg else 1)
            if (
                e["event"] != "progress"
                or type(e.get(key)) is not int
                or e[key] != expected
                or expected > (LIMIT if svg else STEPS)
                or (
                    not svg and (type(e.get("steps")) is not int or e["steps"] != STEPS)
                )
            ):
                raise qb.ProtocolError("unexpected step or token progress")
            times.append(now)
            if cancel and sent is None:
                sent = time.monotonic()
                proc.proc.send_signal(signal.SIGUSR1)
                deadline = min(deadline, sent + 15)
                if not svg:  # Qwen-Image has no signal watcher; SIGUSR1 terminates it.
                    break
        rc = proc.proc.wait(timeout=max(0, deadline - time.monotonic()))
        end = time.monotonic()
        if proc.buffer.strip() or os.read(proc.fd, 65536).strip():
            raise qb.ProtocolError("unexpected trailing generation output")
        if rc != (-signal.SIGUSR1 if cancel and not svg else 0):
            raise qb.ProtocolError(f"unexpected generator exit {rc}")
        if (cancel and sent is None) or (
            not svg and not cancel and len(times) != STEPS + 1
        ):
            raise qb.ProtocolError("missing progress")
        row: Row = {
            "wall_ms": elapsed(t0, end),
            "loaded_event_ms": elapsed(t0, t1),
            "rss_peak_mib": round(proc.peak_rss / bt.MIB, 2),
            "process_peak_mib": round(proc.peak_phys / bt.MIB, 2),
            "read_mib": round(proc.disk_read / bt.MIB, 3),
            "pressure_max": proc.max_level,
            "swap_start_mib": proc.start_swap,
            "swap_end_mib": proc.swap,
            "swap_peak_mib": proc.high_swap,
            "exit": rc,
        }
        if sent is not None:
            row.update(
                cancel_ms=elapsed(sent, end),
                cancel_mode="cooperative" if svg else "process_exit",
            )
        if svg:
            tokens = done.get("tokens")
            if type(tokens) is not int or not svg_progress_valid(
                tokens, len(times) - 1
            ):
                raise qb.ProtocolError("bad SVG token count")
            if done.get("stop_reason") != (
                "cancelled" if cancel else "eos"
            ) or done.get("finished") is not (not cancel):
                raise qb.ProtocolError("unexpected SVG stop or unfinished output")
            row.update(tokens=tokens, stop=done["stop_reason"])
            for name in ("encode", "prefill", "decode"):
                n = done.get(name + "_seconds")
                if not qb._is_number(n) or n is None or n < 0:
                    raise qb.ProtocolError("invalid SVG stage timing")
                row[name + "_ms"] = round(n * 1000, 3)
        else:
            row.update(
                text_and_step1_ms=elapsed(t1, times[1]),
                steps2_to_8_ms=[
                    elapsed(times[i - 1], times[i]) for i in range(2, len(times))
                ],
            )
            if not cancel:
                row["vae_and_png_ms"] = elapsed(times[-1], now)
        return row, done
    except qb.MemoryLimitError:
        qb.kill_process_tree(proc.proc, grace=0)
        raise
    finally:
        proc.close()


class Generation:
    reference: tuple[str, bytes, int | None] | None = None

    def block(
        self, cfg: argparse.Namespace, arm: bt.Arm, root: Path, common: Row
    ) -> Generator[Row, None, None]:
        svg = cfg.task == "svg"
        common.update(size=SIZE, seed=cfg.seed)
        if svg:
            args = [
                "svg",
                str(cfg.model),
                "--image",
                str(cfg.icon),
                "--max-tokens",
                str(LIMIT),
                "--temperature",
                "0",
                "--top-p",
                "1",
                "--progress-every",
                str(INTERVAL),
            ]
            common.update(
                input_sha=qb.sha256_file(cfg.icon), temperature=0, top_p=1, limit=LIMIT
            )
        else:
            if bm.metadata(cfg.aux) != cfg.aux_sha:
                raise qb.ContaminationError("auxiliary checkpoint changed")
            args = [
                "image",
                "--model",
                str(cfg.model),
                "--aux",
                str(cfg.aux),
                "--prompt",
                PROMPT,
                "--variant",
                "turbo",
                "--steps",
                str(STEPS),
                "--size",
                str(SIZE),
            ]
            common.update(
                prompt_sha=bt.digest(PROMPT),
                steps=STEPS,
                variant="turbo",
                aux_stat_sha=cfg.aux_sha,
            )
        phases = ["relaunch" if common["pair"] else "cold"]
        if cfg.cancel and not common["pair"]:
            phases.extend(["cancel", "recovery"])
        for phase in phases:
            work = root / phase
            env = qb.isolated_environment(work, stock=arm.rust)
            path = work / ("result.svg" if svg else "result.png")
            argv = [*args, "--seed", str(cfg.seed), "--output", str(path)]
            if arm.rust:
                registry = work / "registry.json"
                registry.write_text('{"version":1,"models":{}}')
                argv = ["--registry", str(registry), *argv]
            row, done = measure(cfg, arm, argv, env, phase == "cancel")
            row.update(case=cfg.task, phase=phase)
            if phase == "cancel":
                row["valid"] = (
                    not any(work.glob("result.*"))
                    and done.get("output") is None
                    and done.get("svg") is None
                )
                yield row
                continue
            if (
                done.get("output" if svg else "path") != str(path)
                or not path.is_file()
                or path.is_symlink()
                or not 0 < path.stat().st_size <= 4 * bt.MIB
                or list(work.glob(path.name + ".*"))
            ):
                raise qb.ProtocolError("missing, partial or unexpected output file")
            raw = path.read_bytes()
            if svg:
                if raw.decode("utf-8") != done.get("svg") or done[
                    "svg"
                ] not in done.get("text", ""):
                    raise qb.ProtocolError(
                        "saved SVG does not match the generated document"
                    )
                validate_svg(raw)
            else:
                if type(done.get("seed")) is not int or done["seed"] != cfg.seed:
                    raise qb.ProtocolError("unexpected image seed")
                validate_png(raw)
            pixels = raster(path, env)
            digest = hashlib.sha256(raw).hexdigest()
            if self.reference is None:
                self.reference = digest, pixels, row.get("tokens")
            ref, expected, tokens = self.reference
            maximum = (
                0
                if pixels == expected
                else max(abs(a - b) for a, b in zip(expected, pixels))
            )
            row.update(
                file_sha=digest,
                file_bytes=len(raw),
                file_equal=digest == ref,
                bgra_sha=hashlib.sha256(pixels).hexdigest(),
                max_abs_bgra=maximum,
                valid=maximum == 0
                and (not svg or (digest == ref and tokens == row["tokens"])),
            )
            if cfg.artifacts:
                target = (
                    cfg.artifacts
                    / f"{common['pair']:02d}-{arm.label}-{phase}{path.suffix}"
                )
                with target.open("xb") as file:
                    file.write(raw)
            yield row


def main(argv: list[str] | None = None) -> None:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("task", choices=["svg", "image"])
    bm.arguments(p)
    p.add_argument("--seed", type=int, default=42)
    p.add_argument("--aux", type=Path, help="local Qwen text encoder and VAE directory")
    p.add_argument(
        "--artifacts", type=Path, help="save validated outputs in a fresh directory"
    )
    cfg = p.parse_args(argv)
    if not 0 <= cfg.seed < 2**64 or (cfg.task == "image") != (cfg.aux is not None):
        p.error("expected a u64 seed and --aux only for image")
    if cfg.task == "image" and any(name == "rust" for name, _ in cfg.variant):
        p.error("the stock image generator does not expose the native Blood CLI")
    with tempfile.TemporaryDirectory(prefix="tb-icon-") as work:
        root = Path(work)
        if cfg.task == "svg":
            src = root / "icon.svg"
            src.write_text(ICON)
            cfg.icon = root / "icon.png"
            convert(src, cfg.icon, qb.isolated_environment(root))
        else:
            cfg.aux = cfg.aux.resolve(strict=True)
            cfg.aux_sha = bm.metadata(cfg.aux)
        if cfg.artifacts:
            cfg.artifacts.mkdir()
            if cfg.task == "svg":
                (cfg.artifacts / "input.png").write_bytes(cfg.icon.read_bytes())
        bm.run(cfg, Generation().block)


if __name__ == "__main__":
    main()
