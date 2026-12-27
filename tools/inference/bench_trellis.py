"""Measure the production JSONL bridge in isolated, alternating processes on macOS.

Uses qualify_bridge for bounded I/O, process isolation and locking, and the same
synthetic messages as qualify_stock. The ledger contains no input or output text.
"""

from __future__ import annotations

import argparse
import ctypes as ct
import hashlib
import json
import math
import re
import sys
import tempfile
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import compact_head
import qualify_stock as qs
from models import qualify_bridge as qb

MIB = 1024**2
PROMPTS = {
    **qb.PROMPTS,
    "count": "Count from 1 to 200 in English. Only give the numbers, comma separated.",
    "story": "Écris une nouvelle de 800 mots sur le voyage en train de deux botanistes dans les Alpes.",
    "python": "Write an extensive Python implementation of a database with a B-tree, including tests.",
    "short": "Quelle est la capitale du Portugal ? Réponds en une phrase.",
    "warmup": qb.WARMUP_PROMPT,
}
WORDS = [
    "river",
    "map",
    "tree",
    "road",
    "moon",
    "lake",
    "light",
    "red",
    "green",
    "blue",
    "wind",
    "sun",
    "sky",
    "path",
    "line",
    "field",
]


@dataclass(frozen=True)
class Case:
    name: str
    pad: int
    tokens: int
    temp: float

    @classmethod
    def parse(cls, raw: str) -> Case:
        name, n, k, t = raw.split(":")
        case = cls(name, int(n), int(k), float(t))
        if (
            name not in PROMPTS
            or not 0 <= case.pad <= 327680
            or not 1 <= case.tokens <= 4096
            or not 0 <= case.temp <= 2
        ):
            raise ValueError(f"invalid case {raw}")
        return case

    def prompt(self) -> str:
        # Deterministic common words. Pad counts words, never pretend it counts tokens.
        if not self.pad:
            return PROMPTS[self.name]
        return (
            "Reference notes:\n"
            + " ".join(
                WORDS[((i * 13 + 19) ^ (i // 77)) % len(WORDS)] for i in range(self.pad)
            )
            + "\n\n"
            + PROMPTS[self.name]
        )


@dataclass(frozen=True)
class Arm:
    label: str
    width: int
    binary: Path
    rust: bool = False


def order(arms: list[Arm], pair: int) -> list[Arm]:
    """Reverse launch order between consecutive rounds."""
    return arms[::-1] if pair % 2 else arms[:]


def digest(s: str) -> str:
    return hashlib.sha256(s.encode()).hexdigest()


def system_memory() -> tuple[int, float]:
    # xsw_usage from sys/sysctl.h. Total, available and used are uint64_t.
    libc = ct.CDLL(None, use_errno=True)
    swap = (ct.c_uint64 * 4)()
    pressure = ct.c_int()
    for name, dst in (
        (b"vm.swapusage", swap),
        (b"kern.memorystatus_vm_pressure_level", pressure),
    ):
        size = ct.c_size_t(ct.sizeof(dst))
        if libc.sysctlbyname(
            name, ct.byref(dst), ct.byref(size), None, 0
        ) or size.value != ct.sizeof(dst):
            raise OSError(ct.get_errno(), name.decode())
    return pressure.value, round(swap[2] / MIB, 2)


def usage(pid: int) -> dict[str, int]:
    # Darwin rusage_info_v4 (sys/resource.h). Its prefix includes a 16-byte UUID.
    data = (ct.c_uint64 * 37)()
    if ct.CDLL(None, use_errno=True).proc_pid_rusage(pid, 4, ct.byref(data)):
        raise ProcessLookupError(pid)
    return {
        "pageins": data[6],
        "rss": data[8],
        "phys": data[9],
        "read": data[18],
        "peak_phys": data[30],
    }


class Meter(qb.BridgeClient):
    """Sample the owned engine directly without spawning ps during a turn."""

    def __init__(self, argv: list[str], env: dict[str, str], label: str, capacity: int):
        self.level, self.swap = system_memory()
        self.start_swap = self.high_swap = self.swap
        self.max_level = self.level
        self.next_pressure = 0.0
        if self.level != 1:
            raise qb.MemoryLimitError(f"initial pressure {self.level}")
        super().__init__(argv, env, label, 22 * 1024, capacity)

    def _sample_rss(self, force: bool = False) -> int | None:
        now = time.monotonic()
        if not force and now < self.next_rss_check:
            return None
        self.next_rss_check = now + 0.05
        try:
            u = usage(self.proc.pid)
        except ProcessLookupError:
            if self.proc.poll() is not None:
                return None
            raise
        self.request_peak_rss = max(self.request_peak_rss, u["rss"])
        self.peak_rss = max(self.peak_rss, u["rss"])
        if u["phys"] > self.rss_limit_bytes:
            raise qb.MemoryLimitError("engine physical footprint exceeded 22 GiB")
        if force or now >= self.next_pressure:
            self.next_pressure = now + 0.5
            self.level, self.swap = system_memory()
            self.high_swap = max(self.high_swap, self.swap)
            self.max_level = max(self.max_level, self.level)
            if self.level >= 4 or self.swap - self.start_swap >= 3072:
                raise qb.MemoryLimitError(
                    f"pressure {self.level}, swap {self.swap} MiB"
                )
        return u["rss"]

    def ready(self, timeout: float) -> dict[str, Any]:
        deadline = time.monotonic() + timeout
        while True:
            e = self.next_event(deadline, "ready")
            if e.get("type") == "ready":
                if e["context_limit"] != self.context_length:
                    raise qb.ProtocolError(
                        "negotiated context differs from requested context"
                    )
                return e
            if e.get("type") not in (
                "loading",
                "progress",
                "flash_memory",
                "flash_memory_plan",
            ):
                raise qb.ProtocolError(
                    f"expected ready, got {e.get('type')}: {e.get('message')}"
                )

    def turn(self, body: dict[str, Any], timeout: float) -> dict[str, Any]:
        self.request_peak_rss = 0
        before = usage(self.proc.pid)
        first = None
        chunks = []
        start = time.monotonic()
        deadline = start + timeout
        self.send_json(body, deadline)
        while True:
            e = self.next_event(deadline, "complete")
            if e.get("request_id") not in (body["request_id"], None):
                raise qb.ProtocolError("wrong request id")
            if e.get("type") == "complete":
                break
            if e.get("type") in ("error", "cancelled"):
                raise qb.EngineError(e.get("message", "unexpected cancellation"))
            if e.get("type") == "delta" and e.get("text"):
                if first is None:
                    first = time.monotonic() - start
                chunks.append(e["text"])
        elapsed = time.monotonic() - start
        after = usage(self.proc.pid)
        self._sample_rss(True)
        stats = e["stats"]
        summary = metrics(stats, body["max_tokens"])
        if "draft_width" in body:
            check_muse_draft(stats, body["draft_width"])
        answer = e.get("assistant_context") or "".join(chunks)
        return {
            **summary,
            "wall_ms": round(elapsed * 1000, 3),
            "first_ms": None if first is None else round(first * 1000, 3),
            "stop": e.get("stop_reason"),
            "token_hash": e.get("token_hash"),
            "answer_sha": digest(answer),
            "stream_sha": digest("".join(chunks)),
            "deltas": len(chunks),
            "rss_peak_mib": round(self.request_peak_rss / MIB, 2),
            "phys_mib": round(after["phys"] / MIB, 2),
            "process_peak_mib": round(after["peak_phys"] / MIB, 2),
            "read_mib": round((after["read"] - before["read"]) / MIB, 3),
            "pageins": after["pageins"] - before["pageins"],
            "pressure_max": self.max_level,
            "swap_start_mib": self.start_swap,
            "swap_end_mib": self.swap,
            "swap_peak_mib": self.high_swap,
        }


def metrics(s: dict[str, Any], limit: int) -> dict[str, Any]:
    generated = s["generated_tokens"]
    prompt = s["prompt_tokens"]
    cached = s.get("cached_prompt_tokens", s.get("nano_reused_tokens"))
    evaluated = s.get("evaluated_prompt_tokens")
    if any(type(n) is not int for n in (generated, prompt)) or any(
        n is not None and type(n) is not int for n in (cached, evaluated)
    ):
        raise ValueError("non-integer token count")
    if evaluated is None and cached is not None:
        evaluated = prompt - cached
    if (
        not 1 <= generated <= limit
        or prompt < 1
        or (cached is not None and not 0 <= cached <= prompt)
    ):
        raise ValueError("unusable generation lengths")
    if evaluated is not None and (
        not 0 <= evaluated <= prompt
        or (cached is not None and cached + evaluated != prompt)
    ):
        raise ValueError("incoherent cache counters")
    result = {"in": prompt, "out": generated, "cached": cached, "evaluated": evaluated}
    for metric in ("prefill_tps", "decode_tps", "ttft_seconds"):
        value = float(s[metric])
        if not math.isfinite(value) or value < 0:
            raise ValueError(f"bad {metric}")
        if metric == "ttft_seconds":
            result["ttft_ms"] = round(value * 1000, 3)
        else:
            result[metric] = round(value, 3)
    for name in ("prefill", "decode"):
        ns = s.get(name + "_ns")
        if ns is not None:
            result[name + "_ms"] = round(ns / 1e6, 3)
        elif s.get(name + "_seconds") is not None:
            result[name + "_ms"] = round(s[name + "_seconds"] * 1000, 3)
    for name in ("dflash", "mtp"):
        blocks = s.get(name + "_blocks")
        proposed, _ = qb._counter(
            s, (name + "_proposed", name + "_proposed_tokens"), name, "proposed"
        )
        accepted, _ = qb._counter(
            s, (name + "_accepted", name + "_accepted_tokens"), name, "accepted"
        )
        if proposed or accepted:
            if (
                not isinstance(proposed, int)
                or not isinstance(accepted, int)
                or not 0 <= accepted <= proposed
                or (
                    blocks is not None
                    and (type(blocks) is not int or not 1 <= blocks <= proposed)
                )
                or "mode" in result
            ):
                raise ValueError("incoherent speculation counters")
            result.update(
                mode=name, blocks=blocks, proposed=proposed, accepted=accepted
            )
    for name in ("pool_hits_total", "pool_misses_total"):
        if name in s:
            result[name] = s[name]
    return result


def muse_counts(
    width: int, tokens: int, blocks: int, proposed: int, accepted: int
) -> bool:
    """Muse can stop at the first token, before any draft verification.

    post: not __return__ or 1 <= width <= 15 and 0 <= blocks <= tokens
    post: not __return__ or blocks <= proposed <= blocks * width and 0 <= accepted <= proposed
    post: not __return__ or tokens == 1 or 1 <= blocks and tokens <= 1 + blocks + accepted
    """
    return (
        1 <= width <= 15
        and tokens > 0
        and 0 <= blocks <= tokens
        and blocks <= proposed <= blocks * width
        and 0 <= accepted <= proposed
        and tokens <= 1 + blocks + accepted
    )


def check_muse_draft(stats: dict[str, Any], width: int) -> None:
    fields = ("generated_tokens", "dflash_blocks", "dflash_proposed", "dflash_accepted")
    if (
        stats.get("dflash_active") is not True
        or stats.get("mtp_active", False) is not False
        or type(stats.get("dflash_mode")) is not int
        or stats["dflash_mode"] != width
        or any(type(stats.get(key)) is not int for key in fields)
        or not muse_counts(width, *(stats[key] for key in fields))
    ):
        raise ValueError("unexpected Muse DFlash2 mode or counters")


def launch(
    cfg: argparse.Namespace, arm: Arm, root: Path
) -> tuple[list[str], dict[str, str]]:
    if (
        cfg.family == "muse_glimmer"
        and arm.width
        and (arm.rust or not 1 <= arm.width <= 15)
    ):
        raise ValueError("Muse DFlash2 requires Blood and width 1..15")
    draft = cfg.family in ("lfm3", "muse_glimmer") and arm.width > 0
    if draft and not cfg.draft:
        raise ValueError("supply --draft for DFlash2")
    if arm.rust:
        # Force the Rust path, even if the stock package contains its own Blood helper.
        cfg.control = arm.binary
        cfg.candidate_draft = cfg.draft
        argv, env = qs.process_setup(cfg, "stock", root, draft)
        env["MLXL3_LFM3_BACKEND"] = "rust"
    else:
        env = qb.isolated_environment(root)
        argv = [
            str(arm.binary),
            "bridge",
            str(cfg.model),
            "--context-length",
            str(cfg.context_length),
        ]
        if draft:
            argv += ["--dflash2", str(cfg.draft), "--draft-width", str(arm.width)]
        elif arm.width:
            argv += ["--mtp", "--mtp-depth", str(arm.width)]
    # The Rust LFM3 setup already points Models and Drafts into this run
    # and makes only the user's explicit DFlash weights discoverable.
    if not (arm.rust and draft):
        drafts = compact_head.isolate(env)
        head = getattr(cfg, "compact_head", None)
        if head is not None:
            head.stage(drafts)
    return argv, env


def request(case: Case, arm: Arm, family: str, seed: int, rid: str) -> dict[str, Any]:
    draft = family in ("lfm3", "muse_glimmer") and arm.width > 0
    b = qs.request(
        case.prompt(),
        draft,
        max_tokens=case.tokens,
        temperature=case.temp,
        top_k=40,
        repetition_penalty=1.0,
        seed=seed,
        request_id=rid,
    )
    if draft and family == "muse_glimmer":
        b.update(dflash_mode=arm.width, draft_width=arm.width)
    elif draft and not arm.rust:
        b["lfm3_dflash_width"] = arm.width
    if arm.width and not draft:
        b.update(mtp=True, mtp_depth=arm.width)
    return b


def check_power(state: dict[str, Any], expected: str) -> None:
    if state["source"] != expected or state["lowpowermode"] != 0:
        raise qb.ContaminationError(f"requires {expected} and normal power")


def block(cfg: argparse.Namespace, arm: Arm, pair: int, pos: int, f: Any) -> None:
    with tempfile.TemporaryDirectory(prefix="tb-bench-") as work:
        argv, env = launch(cfg, arm, Path(work))
        probes = qb.SystemProbes()
        binary_sha = qb.sha256_file(arm.binary)
        for _ in range(40):
            if system_memory()[0] == 1 and not probes.compilers():
                break
            time.sleep(0.5)
        else:
            raise qb.ContaminationError("busy host")
        power = probes.power()
        check_power(power, cfg.power_source)
        gpu = probes.gpu()
        start = time.monotonic()
        proc = Meter(argv, env, arm.label, cfg.context_length)
        try:
            ready = proc.ready(cfg.timeout)
            load = time.monotonic() - start
            mem = usage(proc.proc.pid)
            common = {
                "model": cfg.model.name,
                "binary": binary_sha,
                "label": arm.label,
                "width": arm.width,
                "pair": pair,
                "order": pos,
                "context": cfg.context_length,
                "seed": cfg.seed,
                "power_source": power["source"],
                "battery_start": power["battery_percent"],
                "gpu_before": gpu["utilization_percent"],
                "metal_before_mib": gpu["in_use_mib"],
                "load_ms": round(1000 * load, 3),
                "load_phys_mib": round(mem["phys"] / MIB, 2),
                "load_read_mib": round(mem["read"] / MIB, 2),
                "backend": ready.get("backend"),
            }
            if cfg.family == "qwen4_moe":
                # Record the staged input, not a claim that the engine accepted it.
                head = getattr(cfg, "compact_head", None)
                common["compact_head"] = head.identity() if head else "cold"
            trials = [("warmup", Case("warmup", 0, 8, 0))]
            if cfg.cold:
                trials.insert(0, ("cold", cfg.case[0]))
            if cfg.warm_shapes:
                trials.extend(
                    ("warmup", Case(c.name, c.pad, min(c.tokens, 8), c.temp))
                    for c in cfg.case
                )
            for _ in range(cfg.repeat):
                trials.extend(("warm", c) for c in cfg.case)
            for i, (phase, case) in enumerate(trials):
                rid = f"b-{i}"
                b = request(case, arm, cfg.family, cfg.seed, rid)
                row = proc.turn(b, cfg.timeout)
                # Sample outside the timed interval, before publishing a row.
                after = probes.power()
                check_power(after, cfg.power_source)
                out = {
                    **common,
                    "battery_after": after["battery_percent"],
                    "phase": phase,
                    "case": case.name,
                    "pad": case.pad,
                    "limit": case.tokens,
                    "temperature": case.temp,
                    "index": i,
                    "prompt_sha": digest(case.prompt()),
                    **row,
                }
                print(
                    json.dumps(out, separators=(",", ":"), allow_nan=False),
                    file=f,
                    flush=True,
                )
                print(
                    arm.label,
                    pair,
                    phase,
                    case.name,
                    row["in"],
                    row["out"],
                    "pf",
                    row["prefill_tps"],
                    "dec",
                    row["decode_tps"],
                    "wall",
                    row["wall_ms"],
                    "hit",
                    row["cached"],
                    row.get("mode", "ar"),
                    row["answer_sha"][:8],
                    flush=True,
                )
                if phase != "warmup" and not arm.rust and row["cached"] != 0:
                    raise ValueError("unexpected cache reuse")
        except qb.MemoryLimitError:
            qb.kill_process_tree(proc.proc, grace=0.0)
            raise
        except Exception:
            print(proc.stderr_tail(800), file=sys.stderr)
            raise
        finally:
            proc.close()


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--model", required=True, type=Path)
    p.add_argument(
        "--variant",
        nargs=3,
        metavar=("LABEL", "WIDTH", "BINARY"),
        action="append",
        required=True,
    )
    p.add_argument("--draft", type=Path)
    p.add_argument(
        "--compact-head",
        type=Path,
        metavar="KEY_DIRECTORY",
        help="stage one Qwen4 SHA-256 directory in each fresh profile (default: empty)",
    )
    p.add_argument(
        "--case", type=Case.parse, action="append", required=True, help="text:450:128:0"
    )
    p.add_argument("--context-length", type=int, default=2048)
    p.add_argument("--seed", type=int, default=42)
    p.add_argument("--power-source", choices=("AC", "Battery"), default="AC")
    p.add_argument("--pairs", type=int, default=1)
    p.add_argument("--repeat", type=int, default=1)
    p.add_argument("--cold", action="store_true")
    p.add_argument(
        "--warm-shapes",
        action="store_true",
        help="warm the exact prefill lengths separately",
    )
    p.add_argument("--output", type=Path, required=True)
    p.add_argument("--timeout", type=float, default=600)
    p.add_argument("--lock", type=Path, default=qb.default_gpu_lock_path())
    cfg = p.parse_args()
    cfg.model = cfg.model.resolve(strict=True)
    if cfg.draft:
        cfg.draft = cfg.draft.resolve(strict=True)
    cfg.family = qs.model_type(cfg.model)
    arms = [
        Arm(name, int(width), Path(path).resolve(strict=True), name == "rust")
        for name, width, path in cfg.variant
    ]
    if (
        min(cfg.repeat, cfg.pairs, cfg.context_length) < 1
        or not 0 < cfg.timeout <= 3600
    ):
        p.error("invalid run dimensions")
    if len({a.label for a in arms}) != len(arms):
        p.error("variant labels must be unique")
    for a in arms:
        max_width = {
            "lfm3": 15,
            "muse_glimmer": 15,
            "nemochonk": 2,
            "qwen4_moe": 3,
        }.get(cfg.family, 0)
        if (
            not re.fullmatch(r"[a-zA-Z0-9._-]+", a.label)
            or not 0 <= a.width <= max_width
        ):
            p.error("invalid label or width")
        if a.rust and cfg.family == "lfm3" and a.width not in (0, 3):
            p.error("stock DFlash2 uses the configured default mode only")
        if cfg.family == "muse_glimmer" and a.width and (a.rust or not cfg.draft):
            p.error("Muse DFlash2 requires Blood and --draft")
    if cfg.compact_head is not None:
        if cfg.family != "qwen4_moe" or not any(a.width for a in arms):
            p.error("--compact-head requires a Qwen4 MTP variant")
        try:
            cfg.compact_head = compact_head.CompactHead.parse(cfg.compact_head)
        except (OSError, ValueError) as exc:
            p.error(f"invalid --compact-head: {exc}")
    fd = qb.acquire_shared_lock(cfg.lock, timeout=30)
    try:
        with cfg.output.open("x", encoding="utf-8") as f:
            for pair in range(cfg.pairs):
                for pos, arm in enumerate(order(arms, pair)):
                    block(cfg, arm, pair, pos, f)
    finally:
        qb.release_lock(fd)


if __name__ == "__main__":
    main()
