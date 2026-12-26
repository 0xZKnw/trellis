"""Profile the first Qwen-Image Turbo step with a bench_metal.py build.

Stop after the first progress event. Use bench_media_generation.py with a
production binary to measure full runs and verify the resulting image.
"""

from __future__ import annotations

import argparse
import os
import signal
import time
from collections import Counter, defaultdict
from pathlib import Path

import bench_media as bm
import bench_media_generation as gen
import bench_metal as metal
from models import qualify_bridge as qb


def parse(raw: str):
    """Only the 32 image-layer commands. Text setup has multi-dispatch passes."""
    all_steps = metal.summarize(raw)
    lines: dict[str, list[str]] = defaultdict(list)
    counters: dict[str, Counter[str]] = defaultdict(Counter)
    expected = Counter(
        qd_exl3_qmm_w4=7,
        qd_had_in=7,
        qd_had_out=7,
        qd_layernorm_mod=2,
        qd_gated_res=2,
        qd_qknorm_rope=2,
        qd_img_attn=1,
        qd_silu_mul=1,
    )
    for line in raw.splitlines():
        if line.startswith(("TBC ", "TBP ", "TBW ")):
            parts = line.split()
            lines[parts[1]].append(line)
            if parts[0] == "TBP":
                counters[parts[1]][parts[2]] += 1
    selected = []
    for number, counts in counters.items():
        if counts["qd_img_attn"] or counts["qd_exl3_qmm_w4"]:
            if (
                counts != expected
                or metal.summarize("\n".join(lines[number]))["dispatches"] != 29
            ):
                raise ValueError(f"incomplete image command {number}: {counts}")
            selected.extend(lines[number])
    summary = metal.summarize("\n".join(selected))
    if (
        summary["commands"] != 32
        or summary["dispatches"] != 928
        or summary["waited"] != 32
    ):
        raise ValueError("expected 32 complete image commands")
    summary["excluded_dispatches"] = all_steps["dispatches"] - summary["dispatches"]
    return summary


def block(cfg, arm, root, common):
    del common
    work = root / "isolated"
    env = qb.isolated_environment(work)
    env["TB_PROFILE_STAGES"] = "1"
    output = work / "result.png"
    args = [
        str(arm.binary),
        "image",
        "--model",
        str(cfg.model),
        "--aux",
        str(cfg.aux),
        "--prompt",
        gen.PROMPT,
        "--variant",
        "turbo",
        "--steps",
        str(gen.STEPS),
        "--size",
        str(gen.SIZE),
        "--seed",
        "42",
        "--output",
        str(output),
    ]
    start = time.monotonic()
    deadline = start + cfg.timeout
    proc = gen.GeneratorMeter(args, env, arm.label, 0)
    try:
        if proc.next_event(deadline, "loaded")["event"] != "loaded":
            raise qb.ProtocolError("missing loaded")
        event = proc.next_event(deadline, "progress")
        if (
            event.get("event") != "progress"
            or event.get("step") != 1
            or event.get("steps") != 8
        ):
            raise qb.ProtocolError("missing first progress event")
        stop = time.monotonic()
        fd = proc.stderr_file.fileno()
        size = os.fstat(fd).st_size
        proc.proc.send_signal(signal.SIGUSR1)
        if proc.proc.wait(timeout=15) != -signal.SIGUSR1 or output.exists():
            raise qb.ProtocolError("unexpected image exit")
        raw = os.pread(fd, size, 0).decode()
        summary = parse(raw)
        print("Image block passes only, milliseconds")
        for key, duration in summary["stages_ns"].most_common(10):
            print(key, summary["stages_count"][key], round(duration / 1e6, 3))
        yield dict(
            case="image",
            phase="first-step",
            seed=42,
            size=gen.SIZE,
            aux_stat_sha=bm.metadata(cfg.aux),
            pressure_max=proc.max_level,
            peak_phys_mib=round(proc.peak_phys / 2**20, 2),
            wall_ms=round((stop - start) * 1000, 3),
            valid=True,
            **summary,
        )
    except qb.MemoryLimitError:
        qb.kill_process_tree(proc.proc, grace=0)
        raise
    finally:
        proc.close()


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__)
    bm.arguments(p)
    p.add_argument("--aux", type=Path, required=True)
    p.set_defaults(pairs=1, timeout=120)
    cfg = p.parse_args(argv)
    if (
        cfg.cancel
        or len(cfg.variant) != 1
        or cfg.pairs != 1
        or cfg.variant[0][0] == "rust"
    ):
        p.error("expected one diagnostic Blood build and a single step")
    cfg.aux = cfg.aux.resolve(strict=True)
    bm.run(cfg, block)


if __name__ == "__main__":
    main()
