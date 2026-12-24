#!/usr/bin/env python3
"""Use Rune's packaged-engine test with a temporary runtime path."""
import argparse
import fcntl
import os
from pathlib import Path
import subprocess
import tempfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("test_binary", "binary", "model", "lock"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    name = "engine::tests::packaged_model_generates_through_rune_bridge"
    with tempfile.TemporaryDirectory() as work, args.lock.open("a") as lock:
        target = Path(work) / "Contents/Resources/runtime/mlxl3"
        target.parent.mkdir(parents=True)
        target.symlink_to(args.binary.resolve(strict=True))
        checkpoint = str(args.model.resolve(strict=True))
        env = dict(os.environ, MLXL3_TEST_DESKTOP_APP=work,
                   MLXL3_TEST_CHECKPOINT=checkpoint, TRELLIS_BLOOD_MODEL=checkpoint)
        fcntl.flock(lock, fcntl.LOCK_EX)
        run = subprocess.run(
            [args.test_binary.resolve(), "--ignored", "--exact", name, "--nocapture"],
            env=env, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
            timeout=150,
        )
        print(run.stdout, end="")
        if run.returncode or "1 passed; 0 failed" not in run.stdout:
            raise SystemExit("Rune bridge test failed or was not found")


if __name__ == "__main__":
    main()
