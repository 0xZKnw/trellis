"""Choose one advisory lock for local inference tools and isolated checkouts."""

from __future__ import annotations

import os
import tempfile
from pathlib import Path


def default_lock_path(mix_root: Path | None = None) -> Path:
    explicit = os.environ.get("GPU_LOCK") or os.environ.get("LFM3_GPU_LOCK")
    if explicit:
        return Path(explicit).expanduser().absolute()
    if mix_root is None:
        mix_root = Path(__file__).resolve().parents[3] / "mix-stq1_0"
    legacy = mix_root / "build/lfm3-dflash2/gpu.lock"
    if legacy.is_file():
        return legacy
    return Path(tempfile.gettempdir()) / "blood-gpu.lock"


if __name__ == "__main__":
    print(default_lock_path())
