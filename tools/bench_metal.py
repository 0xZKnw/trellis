"""Profile Metal command buffers for an isolated diagnostic bridge.

Use "build OUTPUT" to instrument a temporary copy. Stage timestamps require
separate encoders and can change execution time. Use bench_trellis for speed.
"""

from __future__ import annotations

import argparse
import json
import math
import os
import subprocess
import sys
import tempfile
from collections import Counter
from pathlib import Path
from typing import Any

import bench_trellis as bt


def patch(path: Path) -> None:
    src = path.read_text()

    def one(pattern: str, replacement: str, times: int = 1) -> None:
        nonlocal src
        if src.count(pattern) != times:
            raise ValueError(f"Metal shim changed at {pattern}")
        src = src.replace(pattern, replacement)

    one(
        '#include "metal_shim.h"',
        '#include "metal_shim.h"\n'
        + Path(__file__).with_name("bench_stages.h").read_text(),
    )
    one(
        "*out_pipeline = bm_keep(pipe);",
        "objc_setAssociatedObject(pipe, &tb_name, fn.name, OBJC_ASSOCIATION_COPY_NONATOMIC);\n        *out_pipeline = bm_keep(pipe);",
    )
    one(
        "*out_pipeline = bm_keep(state);",
        "objc_setAssociatedObject(state, &tb_name, key, OBJC_ASSOCIATION_COPY_NONATOMIC);\n            *out_pipeline = bm_keep(state);",
    )
    one("*out_cb = bm_keep(cb);", "tb_attach(cb);\n        *out_cb = bm_keep(cb);", 3)
    one("[cmd commit];", "tb_commit(cmd);\n        [cmd commit];")
    one(
        "[cmd waitUntilCompleted];",
        r"""uint64_t tb_wait = tb_ns();
        [cmd waitUntilCompleted];
        fprintf(stderr, "TBW %llu %llu\n", tb_attach(cmd)->number, tb_ns() - tb_wait);""",
    )
    one(
        "id<MTLComputeCommandEncoder> enc = [cmd computeCommandEncoder];",
        """TBEncoder *wrap = [TBEncoder new];
        wrap->command = cmd;
        wrap->timer = tb_attach(cmd);
        [wrap start];
        id<MTLComputeCommandEncoder> enc = wrap->live;""",
    )
    one("*out_encoder = bm_keep(enc);", "*out_encoder = bm_keep(wrap);")
    one(
        """        [enc endEncoding];
    }
    return BM_OK;
}

int32_t bm_cb_commit""",
        """        [enc endEncoding];
        tb_enc(encoder)->live = nil;
    }
    return BM_OK;
}

int32_t bm_cb_commit""",
    )
    for protocol in ["MTLCommandEncoder", "MTLComputeCommandEncoder"]:
        old = f"(__bridge id<{protocol}>)(void *)(uintptr_t)encoder"
        if old not in src:
            raise ValueError(f"missing {protocol}")
        src = src.replace(old, "tb_live(encoder)")
    one("[enc setComputePipelineState:pipe];", "[tb_enc(encoder) select:pipe];")
    for entry in ["[enc dispatchThreadgroups:", "[enc dispatchThreads:"]:
        one(entry, "[tb_enc(encoder) record];\n        " + entry)

    # Argument encoders also have setBuffer:offset:atIndex:. Only instrument
    # compute encoders, where we have a TBEncoder context.
    def compute_binding(line: str, code: str, expected: int) -> None:
        nonlocal src
        blocks = src.split("int32_t bm_encoder_")
        changes = 0
        for idx in range(1, len(blocks)):
            region, end, tail = blocks[idx].partition("\n}")
            if line in region:
                changes += 1
                insert = (
                    "TBEncoder *w = tb_enc(encoder);\n        if (w->timer->descriptor) { "
                    + code
                    + " }\n        "
                )
                blocks[idx] = region.replace(line, insert + line) + end + tail
        if changes != expected:
            raise ValueError(f"Metal bindings changed at {line}")
        src = "int32_t bm_encoder_".join(blocks)

    bindings = {
        "[enc setBuffer:buf offset:(NSUInteger)offset atIndex:(NSUInteger)index];": (
            "w->bytes[index] = nil; w->slots[index] = buf; w->offsets[index] = offset;",
            2,
        ),
        "[enc setBuffers:buffers offsets:offsets withRange:NSMakeRange(first, count / 2)];": (
            "for (NSUInteger i = 0; i < count/2; ++i) { w->bytes[first+i] = nil; w->slots[first+i] = buffers[i]; w->offsets[first+i] = offsets[i]; }",
            1,
        ),
        "[enc setBytes:src length:len atIndex:(NSUInteger)index];": (
            "w->slots[index] = nil; w->bytes[index] = [NSData dataWithBytes:src length:len];",
            1,
        ),
        "[enc setThreadgroupMemoryLength:(NSUInteger)length atIndex:(NSUInteger)index];": (
            "w->shared[index] = length;",
            1,
        ),
        "[enc setTexture:tex atIndex:(NSUInteger)index];": (
            "w->textures[index] = tex;",
            1,
        ),
        "[enc setSamplerState:s atIndex:(NSUInteger)index];": (
            "w->samplers[index] = s;",
            1,
        ),
    }
    for old, (code, n) in bindings.items():
        compute_binding(old, code, n)
    for kind in ("buf", "tex"):
        old = f"[enc useResource:{kind} usage:bm_resource_usage(usage)];"
        one(
            old, f"[tb_enc(encoder) bind:{kind} usage:bm_resource_usage(usage)]; " + old
        )
    one("[enc useHeap:h];", "[tb_enc(encoder) bindHeap:h]; [enc useHeap:h];")
    path.write_text(src)


def build_main(argv: list[str]) -> None:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("output", type=Path)
    p.add_argument("--blood", type=Path, default=Path.home() / ".blood/bin/blood")
    args = p.parse_args(argv)
    if args.output.exists():
        p.error("output already exists")
    import build_lfm3 as build

    with tempfile.TemporaryDirectory(prefix="tb-profile-") as work:
        root = Path(work)
        build.stage_workspace(root)
        patch(root / "metal/shim/metal_shim.m")
        subprocess.run(
            [
                args.blood.resolve(),
                "build",
                "lfm3.main",
                "--release",
                "-o",
                args.output.resolve(),
            ],
            cwd=root,
            check=True,
        )


class Probe(bt.Meter):
    mark: int | None = None

    def offset(self) -> int:
        return os.fstat(self.stderr_file.fileno()).st_size

    def next_event(self, deadline: float, label: str) -> dict[str, Any]:
        e = super().next_event(deadline, label)
        if e.get("type") == "delta" and e.get("text") and self.mark is None:
            self.mark = self.offset()
        return e

    def probe(
        self, body: dict[str, Any], timeout: float
    ) -> tuple[dict[str, Any], str, str]:
        self.mark = None
        off = self.offset()
        summary = self.turn(body, timeout)
        end = self.offset()
        if end - off > 64 * 1024**2:
            raise ValueError("profile too large")
        mark = self.mark if self.mark is not None else end
        raw = os.pread(self.stderr_file.fileno(), end - off, off)
        if len(raw) != end - off:
            raise ValueError("incomplete stderr capture")
        return (
            summary,
            raw[: mark - off].decode("utf-8", "replace"),
            raw[mark - off :].decode("utf-8", "replace"),
        )


def natural(value: str) -> int:
    """Parse nonnegative decimal counters.

    post: _ >= 0
    raises: ValueError
    """
    if not value.isascii() or not value.isdecimal():
        raise ValueError(f"invalid counter {value!r}")
    return int(value)


def summarize(raw: str) -> dict[str, Any]:
    commands = {}
    waits: dict[str, int] = {}
    samples: Counter[str] = Counter()
    counts: Counter[str] = Counter()
    for line in raw.splitlines():
        if line.startswith("TBERR"):
            raise ValueError(line)
        if line.startswith("TBC "):
            _, number, t_encode, t_elapsed, t_gpu, dispatches, first, last = line.split()
            if number in commands:
                raise ValueError("duplicate command")
            commands[number] = (
                natural(t_encode),
                natural(t_elapsed),
                natural(t_gpu),
                natural(dispatches),
                first,
                last,
            )
        elif line.startswith("TBW "):
            _, number, duration = line.split()
            waits[number] = waits.get(number, 0) + natural(duration)
        elif line.startswith("TBP "):
            _, number, name, duration = line.split()
            if number not in commands:
                raise ValueError("orphaned Metal pass")
            samples[name] += natural(duration)
            counts[name] += 1
    if waits.keys() - commands.keys():
        raise ValueError("wait without completed command")
    groups: dict[str, Counter[str]] = {}
    for number, (enc, elapsed, gpu, nd, first, last) in commands.items():
        name = first + ".." + last
        group = groups.setdefault(name, Counter())
        group.update(
            n=1,
            dispatches=nd,
            encode_ns=enc,
            submit_ns=elapsed,
            gpu_ns=gpu,
            wait_ns=waits.get(number, 0),
        )
    return {
        "commands": len(commands),
        "waited": len(waits),
        "groups": groups,
        "dispatches": sum(c[3] for c in commands.values()),
        "gpu_ns": sum(c[2] for c in commands.values()),
        "wait_ns": sum(waits.values()),
        "encode_ns": sum(c[0] for c in commands.values()),
        "stages_ns": samples,
        "stages_count": counts,
    }


def profile(
    cfg: argparse.Namespace, stages: bool, reference: bool = False
) -> dict[str, Any]:
    with tempfile.TemporaryDirectory(prefix="tb-probe-") as root:
        arm = bt.Arm("profile", cfg.width, cfg.reference if reference else cfg.binary)
        argv, env = bt.launch(cfg, arm, Path(root))
        env.pop("TB_PROFILE_STAGES", None)
        if stages:
            env["TB_PROFILE_STAGES"] = "1"
        if cfg.detail_mtp and not reference:
            env["TB_QWEN4_MTP_PROF"] = "1"
        p = Probe(argv, env, "profile", cfg.context_length)
        try:
            p.ready(cfg.timeout)
            case = cfg.case
            p.turn(
                bt.request(bt.Case("warmup", 0, 3, 0), arm, cfg.family, 42, "wu"),
                cfg.timeout,
            )
            summary, head, tail = p.probe(
                bt.request(case, arm, cfg.family, 42, "probe"), cfg.timeout
            )
            if reference:
                return {"summary": summary}
            row = {
                "model": cfg.model.name,
                "context_length": cfg.context_length,
                "case": vars(case),
                "width": cfg.width,
                "stages": stages,
                "summary": summary,
                "first": summarize(head),
                "rest": summarize(tail),
            }
            if not row["first"]["commands"] or stages and not row["first"]["stages_ns"]:
                raise ValueError("no measurements, expected a diagnostic binary")
            if cfg.raw:
                path = Path(f"{cfg.raw}-{'stages' if stages else 'light'}.log")
                with path.open("x") as raw:
                    for part in (head, tail):
                        print("---", file=raw)
                        for line in part.splitlines():
                            if line.startswith(
                                ("TBC ", "TBP ", "TBW ", "MTP_PROF ", "VERIFY_PROF ")
                            ):
                                print(line, file=raw)
            return row
        except Exception:
            print(p.stderr_tail(750))
            raise
        finally:
            p.close()


def signature(s: dict[str, Any]) -> tuple[Any, ...]:
    if not s.get("token_hash") or s["cached"]:
        raise ValueError("expected token IDs and an empty prefix cache")
    return tuple(
        s[k] for k in ("in", "out", "stop", "token_hash", "answer_sha", "stream_sha")
    )


def main() -> None:
    if sys.argv[1:2] == ["build"]:
        build_main(sys.argv[2:])
        return
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("model", type=Path)
    parser.add_argument(
        "--reference", type=Path, help="check the same turn on an uninstrumented engine"
    )
    parser.add_argument("--width", type=int, default=0)
    parser.add_argument("--draft", type=Path)
    parser.add_argument("--context-length", type=int, default=2048)
    parser.add_argument("--timeout", type=int, default=240)
    parser.add_argument("--raw", type=Path)
    parser.add_argument("--no-stages", action="store_true")
    parser.add_argument("--detail-mtp", action="store_true")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--case", type=bt.Case.parse, required=True)
    cfg = parser.parse_args()
    if (
        not math.isfinite(cfg.timeout)
        or cfg.timeout <= 0
        or cfg.context_length <= 0
        or cfg.width < 0
    ):
        parser.error("invalid deadline, context or width")
    cfg.family = bt.qs.model_type(cfg.model)
    fd = bt.qb.acquire_shared_lock(bt.qb.default_gpu_lock_path(), timeout=30)
    try:
        with cfg.output.open("x") as out:
            prev = (
                signature(profile(cfg, False, True)["summary"])
                if cfg.reference
                else None
            )
            for stages in [False] if cfg.no_stages else [False, True]:
                row = profile(cfg, stages)
                s = row["summary"]
                sig = signature(s)
                if prev is not None and sig != prev:
                    raise ValueError("profile output mismatch")
                prev = sig
                row["reference_checked"] = bool(cfg.reference)
                print(
                    json.dumps(row, separators=(",", ":"), allow_nan=False),
                    file=out,
                    flush=True,
                )
                for key in ["first", "rest"]:
                    g = row[key]
                    print(
                        key,
                        stages,
                        s["out"],
                        s["token_hash"],
                        g["commands"],
                        g["dispatches"],
                        round(g["gpu_ns"] / 1e6, 2),
                        round(g["wait_ns"] / 1e6, 2),
                        round(g["encode_ns"] / 1e6, 2),
                        round(sum(g["stages_ns"].values()) / 1e6, 2),
                        Counter(g["stages_ns"]).most_common(5),
                        flush=True,
                    )
    finally:
        bt.qb.release_lock(fd)


if __name__ == "__main__":
    main()
