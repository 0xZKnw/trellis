#!/usr/bin/env python3
"""Render the 16 Trellis Blood desktop headless scenes and overview.jpg.

The batch uses the bundled `Trellis Desktop.app/Contents/MacOS/trellis` and the
snapshot options defined by desktop/app/shell/scenes.blood and desktop/app/main.blood:

    trellis --headless-render FILE.png --frames 3 --scene NAME
            [--english] [--compact|--reference-size|--wide] [--expanded]

All scenes and the contact sheet run under one shared, non-blocking exclusive
fcntl flock selected by tools/build/gpu_lock.py. Each scene has its
own timeout and runs with an isolated temporary HOME/TMPDIR, so neither the
installed application in /Applications nor user workspace data is touched.

Pillow is provided by ../mix-stq1_0/.venv; the script re-executes itself with
that interpreter if the current Python cannot import PIL:

    ../mix-stq1_0/.venv/bin/python tools/desktop_smoke/render_desktop.py
"""

from __future__ import annotations

import argparse
import contextlib
import fcntl
import math
import os
import signal
import subprocess
import sys
import tempfile
import time
from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path
from runpy import run_path

try:
    from PIL import Image, ImageDraw, ImageFont, ImageOps
except ModuleNotFoundError:
    _SCRIPT = Path(__file__).resolve()
    _VENV_PYTHON = (
        _SCRIPT.parents[3] / "mix-stq1_0" / ".venv" / "bin" / "python"
    )
    if (
        _VENV_PYTHON.is_file()
        and Path(sys.executable).resolve() != _VENV_PYTHON.resolve()
    ):
        os.execv(
            str(_VENV_PYTHON),
            [str(_VENV_PYTHON), str(_SCRIPT), *sys.argv[1:]],
        )
    raise SystemExit(
        "Pillow is required; run with ../mix-stq1_0/.venv/bin/python"
    ) from None

ROOT = Path(__file__).resolve().parents[2]
DEFAULT_BUNDLE = ROOT / "desktop" / "dist" / "Trellis Desktop.app"
DEFAULT_OUT_DIR = ROOT / "desktop" / "dist" / "scenes"
DEFAULT_GPU_LOCK = run_path(str(ROOT / "tools/build/gpu_lock.py"))["default_lock_path"]()
OVERVIEW_NAME = "overview.jpg"
OVERVIEW_COLUMNS = 4
OVERVIEW_CELL_WIDTH = 420
OVERVIEW_THUMB_WIDTH = 414
OVERVIEW_THUMB_HEIGHT = 280
OVERVIEW_ROW_HEIGHT = 310
OVERVIEW_CAPTION_OFFSET = 282
OVERVIEW_BACKGROUND = (102, 102, 102)
OVERVIEW_CAPTION_COLOR = (240, 240, 240)


@dataclass(frozen=True)
class SceneShot:
    filename: str
    scene: str
    flags: tuple[str, ...] = ()


# The historical output names are kept so reruns replace the same 16 files.
SCENES: tuple[SceneShot, ...] = (
    # English, 980x600 points (1960x1200 pixels at 2x).
    SceneShot(
        "estampe-english-reference-size.png",
        "estampe",
        ("--english", "--reference-size"),
    ),
    SceneShot("estampe-light-compact.png", "estampe-light", ("--compact",)),
    SceneShot("chat-expanded.png", "chat", ("--expanded",)),
    SceneShot("inspector-wide.png", "inspector", ("--wide",)),
    SceneShot("settings-compact.png", "settings", ("--compact",)),
    SceneShot("models-expanded.png", "models", ("--expanded",)),
    SceneShot("search.png", "search"),
    SceneShot("server.png", "server"),
    SceneShot("projects.png", "projects"),
    SceneShot("data.png", "data"),
    SceneShot("activity.png", "activity"),
    SceneShot("lab.png", "lab"),
    SceneShot("aurora.png", "aurora"),
    SceneShot("graphite.png", "graphite"),
    SceneShot("minimal.png", "minimal"),
    # Last tile: wide window and expanded sidebar, in French by default.
    SceneShot(
        "estampe-wide-expanded.png",
        "estampe",
        ("--wide", "--expanded"),
    ),
)


class RenderError(RuntimeError):
    pass


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description=__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument(
        "--bundle",
        type=Path,
        default=DEFAULT_BUNDLE,
        help=f"Trellis Desktop.app bundle (default: {DEFAULT_BUNDLE})",
    )
    parser.add_argument(
        "--out-dir",
        type=Path,
        default=DEFAULT_OUT_DIR,
        help=f"scene PNG and overview.jpg destination (default: {DEFAULT_OUT_DIR})",
    )
    parser.add_argument(
        "--gpu-lock",
        type=Path,
        default=DEFAULT_GPU_LOCK,
        help=f"shared GPU flock file (default: {DEFAULT_GPU_LOCK})",
    )
    parser.add_argument(
        "--lock-timeout",
        type=float,
        default=300.0,
        help="seconds to wait for the GPU lock (default: 300)",
    )
    parser.add_argument(
        "--timeout",
        type=float,
        default=120.0,
        help="per-scene timeout in seconds (default: 120)",
    )
    parser.add_argument(
        "--frames",
        type=int,
        default=3,
        help="headless frames rendered per scene, 1..120 (default: 3)",
    )
    return parser.parse_args(argv)


def positive_seconds(value: float, name: str) -> float:
    if not math.isfinite(value) or value <= 0:
        raise RenderError(f"{name} must be a positive finite number of seconds")
    return value


def resolve_paths(args: argparse.Namespace) -> tuple[Path, Path, Path]:
    bundle = args.bundle.expanduser().resolve()
    if not bundle.is_dir() or not bundle.name.endswith(".app"):
        raise RenderError(f"missing app bundle: {bundle}")
    executable = bundle / "Contents" / "MacOS" / "trellis"
    if not executable.is_file() or not os.access(executable, os.X_OK):
        raise RenderError(f"missing executable bundle app: {executable}")

    out_dir = args.out_dir.expanduser().resolve()
    protected = (
        Path("/Applications").resolve(),
        (Path.home() / "Library" / "Application Support").resolve(),
    )
    for root in protected:
        if out_dir == root or root in out_dir.parents:
            raise RenderError(f"refusing to write output under {root}: {out_dir}")
    if out_dir.exists() and not out_dir.is_dir():
        raise RenderError(f"output directory is not a directory: {out_dir}")

    lock_path = args.gpu_lock.expanduser().resolve()
    if not lock_path.parent.is_dir():
        raise RenderError(f"GPU lock directory does not exist: {lock_path.parent}")
    return executable, out_dir, lock_path


@contextlib.contextmanager
def gpu_lock(path: Path, timeout: float):
    """Wait for an exclusive, non-blocking flock; hold it for the whole batch."""
    fd = os.open(path, os.O_RDWR | os.O_CREAT, 0o644)
    deadline = time.monotonic() + timeout
    announced = False
    try:
        while True:
            try:
                fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
                break
            except BlockingIOError:
                if not announced:
                    print(
                        f"waiting for GPU lock {path} ...", file=sys.stderr, flush=True
                    )
                    announced = True
                if time.monotonic() >= deadline:
                    raise RenderError(
                        f"timed out after {timeout:g}s waiting for GPU lock {path}"
                    ) from None
                time.sleep(0.1)
        yield
    finally:
        with contextlib.suppress(OSError):
            fcntl.flock(fd, fcntl.LOCK_UN)
        os.close(fd)


def isolated_environment(work: Path) -> dict[str, str]:
    home = work / "home"
    tmp = work / "tmp"
    home.mkdir()
    tmp.mkdir()
    env = {
        key: value
        for key, value in os.environ.items()
        if not key.startswith("TRELLIS_BLOOD_")
    }
    env["HOME"] = str(home)
    env["TMPDIR"] = str(tmp)
    return env


def tail(text: str, max_lines: int = 20, max_chars: int = 2000) -> str:
    lines = text.rstrip().splitlines()
    if not lines:
        return ""
    selected = "\n".join(lines[-max_lines:])
    if len(selected) > max_chars:
        selected = "..." + selected[-max_chars:]
    return selected


def run_scene(
    executable: Path,
    shot: SceneShot,
    dest: Path,
    *,
    frames: int,
    timeout: float,
    env: dict[str, str],
    cwd: Path,
) -> None:
    command = [
        str(executable),
        "--headless-render",
        str(dest),
        "--frames",
        str(frames),
        "--scene",
        shot.scene,
        *shot.flags,
    ]
    try:
        process = subprocess.Popen(
            command,
            cwd=str(cwd),
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            errors="replace",
            start_new_session=True,
        )
    except OSError as exc:
        raise RenderError(f"could not start {executable}: {exc}") from exc
    try:
        stdout, stderr = process.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        with contextlib.suppress(ProcessLookupError, PermissionError):
            os.killpg(process.pid, signal.SIGKILL)
        process.communicate()
        raise RenderError(
            f"scene {shot.scene!r} timed out after {timeout:g}s ({shot.filename})"
        ) from None
    if process.returncode != 0:
        detail = tail(stderr or stdout)
        suffix = f"\n{detail}" if detail else ""
        raise RenderError(
            f"scene {shot.scene!r} failed with exit {process.returncode}{suffix}"
        )
    if not dest.is_file() or dest.stat().st_size == 0:
        raise RenderError(f"scene {shot.scene!r} exited 0 without writing {dest.name}")


def caption_font(size: int = 11) -> ImageFont.ImageFont | ImageFont.FreeTypeFont:
    candidates = (
        Path("/System/Library/Fonts/Helvetica.ttc"),
        Path("/System/Library/Fonts/Supplemental/Arial.ttf"),
    )
    for path in candidates:
        if path.is_file():
            try:
                return ImageFont.truetype(str(path), size)
            except OSError:
                continue
    try:
        return ImageFont.load_default(size=size)
    except TypeError:
        return ImageFont.load_default()


def to_rgb(source: Image.Image) -> Image.Image:
    has_alpha = source.mode in ("RGBA", "LA") or (
        source.mode == "P" and "transparency" in source.info
    )
    if not has_alpha:
        return source.convert("RGB")
    rgba = source.convert("RGBA")
    flat = Image.new("RGB", rgba.size, OVERVIEW_BACKGROUND)
    flat.paste(rgba, mask=rgba.getchannel("A"))
    return flat


def make_overview(shots: Sequence[SceneShot], image_dir: Path, dest: Path) -> None:
    rows = (len(shots) + OVERVIEW_COLUMNS - 1) // OVERVIEW_COLUMNS
    sheet = Image.new(
        "RGB",
        (OVERVIEW_COLUMNS * OVERVIEW_CELL_WIDTH, rows * OVERVIEW_ROW_HEIGHT),
        OVERVIEW_BACKGROUND,
    )
    draw = ImageDraw.Draw(sheet)
    font = caption_font()
    thumb_box = (OVERVIEW_THUMB_WIDTH, OVERVIEW_THUMB_HEIGHT)
    resample = Image.Resampling.LANCZOS
    for index, shot in enumerate(shots):
        path = image_dir / shot.filename
        try:
            with Image.open(path) as source:
                source.load()
                thumb = ImageOps.contain(to_rgb(source), thumb_box, resample)
        except OSError as exc:
            raise RenderError(f"invalid rendered image {path}: {exc}") from exc
        x = (index % OVERVIEW_COLUMNS) * OVERVIEW_CELL_WIDTH
        y = (index // OVERVIEW_COLUMNS) * OVERVIEW_ROW_HEIGHT
        sheet.paste(thumb, (x, y))
        draw.text(
            (x, y + OVERVIEW_CAPTION_OFFSET),
            Path(shot.filename).stem,
            font=font,
            fill=OVERVIEW_CAPTION_COLOR,
        )
    try:
        sheet.save(dest, format="JPEG", quality=90, optimize=True)
    except OSError as exc:
        raise RenderError(f"could not write overview {dest}: {exc}") from exc


def execute(args: argparse.Namespace) -> None:
    timeout = positive_seconds(args.timeout, "--timeout")
    lock_timeout = positive_seconds(args.lock_timeout, "--lock-timeout")
    if not 1 <= args.frames <= 120:
        raise RenderError("--frames must be between 1 and 120")
    executable, out_dir, lock_path = resolve_paths(args)

    print(
        f"render-desktop: {len(SCENES)} scenes -> {out_dir} (lock: {lock_path})",
        flush=True,
    )
    with gpu_lock(lock_path, lock_timeout):
        out_dir.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(prefix=".render-desktop-", dir=out_dir) as raw:
            stage = Path(raw)
            env = isolated_environment(stage)
            for index, shot in enumerate(SCENES, 1):
                suffix = " " + " ".join(shot.flags) if shot.flags else ""
                print(
                    f"[{index:2d}/{len(SCENES)}] {shot.scene} -> {shot.filename}{suffix}",
                    flush=True,
                )
                run_scene(
                    executable,
                    shot,
                    stage / shot.filename,
                    frames=args.frames,
                    timeout=timeout,
                    env=env,
                    cwd=stage,
                )
            make_overview(SCENES, stage, stage / OVERVIEW_NAME)
            for name in (*(shot.filename for shot in SCENES), OVERVIEW_NAME):
                os.replace(stage / name, out_dir / name)
    print(
        f"render-desktop: wrote {len(SCENES)} scenes and {OVERVIEW_NAME} to {out_dir}",
        flush=True,
    )


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    try:
        execute(args)
    except (RenderError, OSError) as exc:
        print(f"render-desktop: error: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
