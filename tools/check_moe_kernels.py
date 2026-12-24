"""Run only the synthetic MoE and Muse Metal tests in a disposable Blood workspace."""

import argparse
import shutil
import subprocess
import tempfile
from pathlib import Path

import build_lfm3
import qualify_bridge as qb


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--allow-battery", action="store_true")
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    with tempfile.TemporaryDirectory(prefix="trellis-metal-") as work:
        dest = Path(work)
        build_lfm3.stage_workspace(dest)
        suite = Path("lfm3/moe_gpu_tests.blood")
        shutil.copyfile(root / "tools" / suite.name, dest / suite)
        with (dest / suite).open("a") as out:
            for name in ("moe_projection_tests.blood", "muse_gpu_tests.blood"):
                source = (root / "tools" / name).read_text()
                out.write("\n" + source.split("namespace lfm3", 1)[1])
        lock = qb.acquire_shared_lock(
            root.parent / "mix-stq1_0/build/lfm3-dflash2/gpu.lock", 0
        )
        try:
            state = qb.capture_isolation(qb.SystemProbes())
            print("Functional test only:", state, flush=True)
            if (
                (
                    state["power"]["source"] != "AC"
                    and not (
                        args.allow_battery and state["power"]["source"] == "Battery"
                    )
                )
                or state["power"]["lowpowermode"]
                or state["compilers"]
            ):
                raise RuntimeError(
                    "another calculation is active or power requirements not met"
                )
            subprocess.run(
                [
                    str(Path.home() / ".blood/bin/blood"),
                    "test",
                    str(suite),
                    "--release",
                ],
                cwd=dest,
                timeout=120,
                check=True,
            )
        finally:
            qb.release_lock(lock)


if __name__ == "__main__":
    main()
