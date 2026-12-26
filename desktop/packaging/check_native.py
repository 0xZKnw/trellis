"""Run AppKit and WebKit integration tests off screen, outside the CPU-only suite."""

from __future__ import annotations

import fcntl
import os
import subprocess
import tempfile
import time
from pathlib import Path

PACKAGING = Path(__file__).resolve().parent
FRAMEWORKS = (
    "AppKit",
    "Foundation",
    "WebKit",
    "QuartzCore",
    "UserNotifications",
    "Carbon",
    "Speech",
    "AVFoundation",
    "PDFKit",
    "Vision",
)


def gpu_lock() -> Path:
    explicit = os.environ.get("LFM3_GPU_LOCK") or os.environ.get("GPU_LOCK")
    if explicit:
        return Path(explicit)
    legacy = PACKAGING.parents[2] / "mix-stq1_0/build/lfm3-dflash2/gpu.lock"
    if legacy.is_file():
        return legacy
    return Path(os.environ.get("TMPDIR") or "/tmp") / "blood-gpu.lock"


def main() -> None:
    with tempfile.TemporaryDirectory(prefix="trellis-native-") as work:
        root = Path(work)
        home, temp = root / "home", root / "tmp"
        home.mkdir(mode=0o700)
        temp.mkdir(mode=0o700)
        test = root / "check-native"
        subprocess.run(
            [
                "/usr/bin/clang",
                "-std=c23",
                "-Wall",
                "-Wextra",
                "-Werror",
                "-Wno-unused-parameter",
                "-fobjc-arc",
                "-fsanitize=address,undefined",
                "-mmacosx-version-min=13.0",
                *(arg for framework in FRAMEWORKS for arg in ("-framework", framework)),
                str(PACKAGING / "check_native.m"),
                "-o",
                str(test),
            ],
            check=True,
        )
        env = {
            "PATH": "/usr/bin:/bin",
            "HOME": str(home),
            "CFFIXED_USER_HOME": str(home),
            "TMPDIR": str(temp) + "/",
            "UBSAN_OPTIONS": "halt_on_error=1",
        }
        lock = gpu_lock()
        with lock.open("a+b") as guard:
            deadline = time.monotonic() + 120
            while True:
                try:
                    fcntl.flock(guard, fcntl.LOCK_EX | fcntl.LOCK_NB)
                    break
                except BlockingIOError:
                    if time.monotonic() >= deadline:
                        raise TimeoutError(f"GPU lock busy at {lock}") from None
                    time.sleep(0.25)
            subprocess.run(
                [str(test), str(temp)], check=True, env=env, cwd=root, timeout=40
            )


if __name__ == "__main__":
    main()
