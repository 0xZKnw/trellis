#!/usr/bin/env python3
"""Opt-in macOS GPU integration smoke for the Blood desktop Agent path.

This harness is not part of `make test` and uses the GPU. It:
  1. takes the shared GPU flock (default ../mix-stq1_0/build/lfm3-dflash2/gpu.lock),
  2. copies the desktop Blood workspace (without dist, caches or stores) into a
     disposable temporary directory,
  3. adds the Blood smoke test only to that copy's app/ directory,
  4. runs that single test with verdict caching disabled, bounded timeouts and
     an isolated synthetic home whose local models folder points at the real
     local model directory, and
  5. drives the bundle's own Contents/MacOS/lfm3_blood through the real GUI
     `update` path in Agent mode.

Nothing is written to the installed Trellis app, its Application Support data
or to desktop/app. The test's workspace.json and model generations live in
temporary directories created and removed by this harness/test.
"""

from __future__ import annotations

import argparse
import fcntl
import math
import os
import re
import select
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from contextlib import suppress
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
DEFAULT_BUNDLE = REPO / "desktop" / "dist" / "Trellis Blood.app"
DEFAULT_MODEL = (
    Path.home() / "Documents" / "mix-stq1_0" / "models" / "LFM3-1.7B-EXL3-5bpw"
)
DEFAULT_GPU_LOCK = (
    Path.home() / "Documents" / "mix-stq1_0" / "build" / "lfm3-dflash2" / "gpu.lock"
)
TEST_FILENAME = "desktop_gpu_smoke_tests.blood"
TEMPLATE = HERE / TEST_FILENAME
SUMMARY_KEYS = ("listed", "picked", "executed", "passed", "failed", "skipped", "refused")


class SmokeError(Exception):
    pass


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument(
        "--bundle",
        type=Path,
        default=DEFAULT_BUNDLE,
        help=f"Trellis Blood.app bundle (default: {DEFAULT_BUNDLE})",
    )
    parser.add_argument(
        "--model",
        type=Path,
        default=DEFAULT_MODEL,
        help=f"local LFM3, Mistral 5 Nano or Qwen4 model directory (default: {DEFAULT_MODEL})",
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
        default=900.0,
        help="overall seconds allowed for the Blood test process (default: 900)",
    )
    parser.add_argument(
        "--blood",
        default=os.environ.get("BLOOD") or str(Path.home() / ".blood" / "bin" / "blood"),
        help="Blood 0.0.23 executable (default: $BLOOD or ~/.blood/bin/blood)",
    )
    parser.add_argument(
        "--keep",
        action="store_true",
        help="keep the disposable workspace directory for inspection",
    )
    return parser.parse_args(argv)


def resolve_executable(value: str, label: str) -> Path:
    path = Path(value).expanduser()
    if not path.exists():
        found = shutil.which(value)
        if found:
            path = Path(found)
    if not path.is_file() or not os.access(path, os.X_OK):
        raise SmokeError(f"{label} is not an executable file: {value}")
    return path.resolve()


def validate_inputs(args: argparse.Namespace) -> tuple[Path, Path, Path]:
    bundle = args.bundle.expanduser().resolve()
    if not bundle.is_dir() or not bundle.name.endswith(".app"):
        raise SmokeError(
            f"missing app bundle: {bundle} (build it with `make bundle` in desktop/)"
        )
    engine = bundle / "Contents" / "MacOS" / "lfm3_blood"
    if not engine.is_file() or not os.access(str(engine), os.X_OK):
        raise SmokeError(
            f"missing executable bundle bridge: {engine} (build the bundle first)"
        )
    model = args.model.expanduser().resolve()
    if not model.is_dir():
        raise SmokeError(f"missing model directory: {model}")
    if not any((model / name).is_file() for name in ("model.safetensors", "model.safetensors.index.json")):
        raise SmokeError(f"missing weights or shard index in model directory: {model}")
    for name in ("config.json", "tokenizer.json"):
        if not (model / name).is_file():
            raise SmokeError(f"missing {name} in model directory: {model}")
    lock = args.gpu_lock.expanduser()
    if not lock.parent.is_dir():
        raise SmokeError(f"GPU lock directory does not exist: {lock.parent}")
    if not all(math.isfinite(t) and t > 0 for t in (args.lock_timeout, args.timeout)):
        raise SmokeError("timeouts must be positive")
    return bundle, engine, model


def prepare_workspace(args: argparse.Namespace, model: Path) -> tuple[Path, Path, Path]:
    desktop_src = REPO / "desktop"
    if not (desktop_src / "workspace.blood").is_file() or not (desktop_src / "app").is_dir():
        raise SmokeError(f"missing desktop Blood workspace: {desktop_src}")
    if not TEMPLATE.is_file():
        raise SmokeError(f"missing Blood test template: {TEMPLATE}")

    work = Path(tempfile.mkdtemp(prefix="trellis-desktop-gpu-smoke-"))
    try:
        copy = work / "desktop"
        ignore = shutil.ignore_patterns(
            "dist", ".blood", ".ruff_cache", "__pycache__", "*.pyc", ".DS_Store"
        )
        shutil.copytree(desktop_src, copy, ignore=ignore)
        injected = copy / "app" / TEST_FILENAME
        if injected.exists():
            raise SmokeError(f"unexpected pre-existing test in desktop copy: {injected}")
        shutil.copy2(TEMPLATE, injected)

        fake_home = work / "home"
        models_dir = fake_home / "Documents" / "mix-stq1_0" / "models"
        models_dir.mkdir(parents=True)
        os.symlink(model, models_dir / model.name, target_is_directory=True)
        (work / "tmp").mkdir()
        return work, copy, fake_home
    except BaseException:
        shutil.rmtree(work, ignore_errors=True)
        raise


def acquire_lock(path: Path, timeout: float) -> int:
    fd = os.open(path, os.O_CREAT | os.O_RDWR, 0o644)
    deadline = time.monotonic() + timeout
    announced = False
    try:
        while True:
            try:
                fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
                return fd
            except BlockingIOError:
                if not announced:
                    print(f"waiting for GPU lock {path} ...", file=sys.stderr, flush=True)
                    announced = True
                if time.monotonic() >= deadline:
                    raise SmokeError(f"timed out after {timeout:.0f}s waiting for GPU lock {path}")
                time.sleep(0.1)
    except BaseException:
        with suppress(OSError):
            os.close(fd)
        raise


def release_lock(fd: int) -> None:
    with suppress(OSError):
        fcntl.flock(fd, fcntl.LOCK_UN)
    with suppress(OSError):
        os.close(fd)


def descendants(pid: int) -> list[int]:
    try:
        output = subprocess.check_output(
            ["ps", "-axo", "pid=,ppid="], text=True, timeout=5
        )
    except (OSError, subprocess.SubprocessError):
        return []
    children: dict[int, list[int]] = {}
    for line in output.splitlines():
        parts = line.split()
        if len(parts) != 2 or not parts[0].isdigit() or not parts[1].isdigit():
            continue
        child, parent = int(parts[0]), int(parts[1])
        children.setdefault(parent, []).append(child)
    found: list[int] = []
    pending = [pid]
    seen = {pid}
    while pending:
        parent = pending.pop()
        for child in children.get(parent, []):
            if child not in seen:
                seen.add(child)
                found.append(child)
                pending.append(child)
    return found


def stop_process_tree(proc: subprocess.Popen[str]) -> None:
    pids = descendants(proc.pid)
    for sig in (signal.SIGTERM, signal.SIGKILL):
        for pid in reversed(pids):
            with suppress(OSError):
                os.kill(pid, sig)
        if proc.poll() is None:
            with suppress(OSError):
                os.kill(proc.pid, sig)
        if sig == signal.SIGTERM:
            with suppress(OSError, subprocess.TimeoutExpired):
                proc.wait(timeout=2)
            time.sleep(0.2)
    with suppress(OSError, subprocess.TimeoutExpired):
        proc.wait(timeout=5)


def run_blood(
    blood: Path,
    copy: Path,
    fake_home: Path,
    engine: Path,
    timeout: float,
) -> tuple[int, str, bool]:
    env = os.environ.copy()
    for key in ("TRELLIS_BLOOD_MODEL", "TRELLIS_BLOOD_DFLASH2"):
        env.pop(key, None)
    env["TRELLIS_SMOKE_HOME"] = str(fake_home)
    env["TRELLIS_SMOKE_ENGINE"] = str(engine)
    env["TMPDIR"] = str(fake_home.parent / "tmp")
    env["BLOOD_DB"] = str(fake_home.parent / "db")
    env["BLOOD_NO_VERDICT_CACHE"] = "1"
    env["BLOOD_TEST_TIMEOUT_MS"] = str(max(1_000, int(timeout * 1000)))
    command = [
        str(blood),
        "test",
        f"app/{TEST_FILENAME}",
        "--release",
        "--no-color",
        "--timeout",
        str(max(1, int(timeout))),
    ]
    print("+ " + " ".join(command), flush=True)
    proc = subprocess.Popen(
        command,
        cwd=str(copy),
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        bufsize=1,
        start_new_session=True,
    )
    lines: list[str] = []
    timed_out = False
    deadline = time.monotonic() + timeout
    try:
        assert proc.stdout is not None
        fd = proc.stdout.fileno()
        pending = ""
        while True:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                timed_out = True
                break
            ready, _, _ = select.select([fd], [], [], min(remaining, 0.25))
            if ready:
                chunk = os.read(fd, 4096)
                if not chunk:
                    break
                text = chunk.decode("utf-8", "replace")
                sys.stdout.write(text)
                sys.stdout.flush()
                pending += text
                while "\n" in pending:
                    line, pending = pending.split("\n", 1)
                    lines.append(line + "\n")
                continue
            if proc.poll() is not None:
                # Drain anything already buffered, then finish.
                while True:
                    ready, _, _ = select.select([fd], [], [], 0)
                    if not ready:
                        break
                    chunk = os.read(fd, 4096)
                    if not chunk:
                        break
                    text = chunk.decode("utf-8", "replace")
                    sys.stdout.write(text)
                    sys.stdout.flush()
                    pending += text
                break
        if pending:
            lines.append(pending)
        if timed_out:
            print(
                f"\nFAIL: Blood test exceeded bounded timeout of {timeout:.0f}s; stopping engine tree",
                file=sys.stderr,
                flush=True,
            )
            stop_process_tree(proc)
            return 124, "".join(lines), True
        try:
            rc = proc.wait(timeout=max(0.1, deadline - time.monotonic()))
        except subprocess.TimeoutExpired:
            print(
                f"\nFAIL: Blood test exceeded bounded timeout of {timeout:.0f}s; stopping engine tree",
                file=sys.stderr,
                flush=True,
            )
            stop_process_tree(proc)
            return 124, "".join(lines), True
        return rc, "".join(lines), False
    except BaseException:
        stop_process_tree(proc)
        raise


def parse_summary(output: str) -> dict[str, int] | None:
    found: dict[str, int] = {}
    for key in SUMMARY_KEYS:
        matches = re.findall(rf"\b{key}=(\d+)\b", output)
        if matches:
            found[key] = int(matches[-1])
    return found if found else None


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    work: Path | None = None
    lock_fd: int | None = None
    try:
        blood = resolve_executable(args.blood, "Blood executable")
        bundle, engine, model = validate_inputs(args)
        work, copy, fake_home = prepare_workspace(args, model)
        print(f"bundle: {bundle}", flush=True)
        print(f"model:  {model}", flush=True)
        print(f"engine: {engine}", flush=True)
        print(f"scratch: {work}", flush=True)
        lock_fd = acquire_lock(args.gpu_lock.expanduser(), args.lock_timeout)
        print(f"acquired GPU lock {args.gpu_lock.expanduser()}", flush=True)
        rc, output, timed_out = run_blood(blood, copy, fake_home, engine, args.timeout)
        summary = parse_summary(output)
        print(f"blood summary: {summary}", flush=True)
        if timed_out:
            return 124
        if rc != 0:
            print(f"FAIL: Blood test exited with status {rc}", file=sys.stderr)
            return 1
        if summary is None:
            print("FAIL: no Blood test summary found; test did not report execution", file=sys.stderr)
            return 1
        if summary.get("executed") != 1 or summary.get("passed") != 1:
            print(
                "FAIL: expected exactly one executed and passed test (cache/skip guard)",
                file=sys.stderr,
            )
            return 1
        if summary.get("failed", 0) != 0 or summary.get("refused", 0) != 0:
            print(f"FAIL: Blood test summary reports failures: {summary}", file=sys.stderr)
            return 1
        print(f"PASS: desktop GPU Agent smoke via {engine}", flush=True)
        return 0
    except SmokeError as exc:
        print(f"desktop smoke: {exc}", file=sys.stderr)
        return 2
    except KeyboardInterrupt:
        print("desktop smoke: interrupted", file=sys.stderr)
        return 130
    finally:
        if lock_fd is not None:
            release_lock(lock_fd)
            print(f"released GPU lock {args.gpu_lock.expanduser()}", flush=True)
        if work is not None:
            if args.keep:
                print(f"kept scratch directory: {work}", flush=True)
            else:
                shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
