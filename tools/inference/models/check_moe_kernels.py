"""Run only the synthetic MoE and Muse Metal tests in a disposable Blood workspace."""

import argparse
import shutil
import subprocess
import tempfile
from pathlib import Path
from runpy import run_path

import qualify_bridge as qb


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--allow-battery", action="store_true")
    args = parser.parse_args()
    here = Path(__file__).resolve().parent
    build = run_path(str(here.parents[1] / "build/build_lfm3.py"))
    with tempfile.TemporaryDirectory(prefix="trellis-metal-") as work:
        dest = Path(work)
        build["stage_workspace"](dest)
        suite = Path("lfm3/moe_gpu_tests.blood")
        shutil.copyfile(here / suite.name, dest / suite)
        with (dest / suite).open("a") as out:
            for name in ("moe_projection_tests.blood", "muse_gpu_tests.blood"):
                source = (here / name).read_text()
                out.write("\n" + source.split("namespace lfm3", 1)[1])
        lock = qb.acquire_shared_lock(
            qb.default_gpu_lock_path(), 0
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
