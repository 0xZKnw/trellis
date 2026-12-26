#!/usr/bin/env python3
"""Run the optional real-weight greedy and synthetic last-position test."""
import argparse
import fcntl
import os
import shutil
import subprocess
import tempfile
from pathlib import Path
from runpy import run_path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("model", type=Path)
    parser.add_argument("lock", type=Path)
    args = parser.parse_args()
    build = run_path(str(Path(__file__).resolve().parents[2] / "build/build_lfm3.py"))
    blood = build["_resolve_blood"](os.getenv("BLOOD") or "~/.blood/bin/blood")
    env = dict(os.environ, TRELLIS_TEST_MODEL_DIR=str(args.model.resolve(strict=True)))
    with tempfile.TemporaryDirectory(prefix="lfm3-position-") as directory:
        root = Path(directory)
        build["stage_workspace"](root)
        shutil.copy2(Path(__file__).with_name("position_tests.blood"), root / "lfm3")
        manifest = root / "lfm3/package.blood"
        manifest.write_text(manifest.read_text().replace(
            "    caps:", "    test_caps: [.Fs, .Env]\n    caps:", 1))
        with args.lock.open("a") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            subprocess.run([blood, "test", "lfm3", "--release"], cwd=root,
                           env=env, check=True)


if __name__ == "__main__":
    main()
