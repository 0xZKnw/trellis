"""Measure LFM2.5 embedding via the isolated JSONL bridge on macOS.

Example: python3 tools/inference/bench_media.py embed --model DIR --variant a BIN1
--variant b BIN2 --pairs 3 --cancel --output results.jsonl

The first label is the numerical reference. Label "rust" selects the stock
registry arguments. Timings include JSON I/O, never scoring or file hashing.
"""

from __future__ import annotations

import argparse
import json
import math
import re
import signal
import statistics
import tempfile
import time
from collections import defaultdict
from collections.abc import Callable, Generator
from contextlib import closing
from pathlib import Path
from typing import Any

import bench_pairs as bp
import bench_trellis as bt
from models import qualify_bridge as qb

Row = dict[str, Any]
Vectors = list[list[float]]
# Interleave query and relevant passage. Every prefix of 4 or 8 is a complete task.
TASKS = (
    (
        "Où les abeilles stockent-elles le miel ?",
        "Dans la ruche, les abeilles déposent le miel dans les alvéoles de cire.",
    ),
    (
        "How do I reverse a list in Python?",
        "Python lists can be reversed in place by calling items.reverse().",
    ),
    (
        "Quelle planète est surnommée la planète rouge ?",
        "Mars paraît rouge à cause de l'oxyde de fer présent dans son sol.",
    ),
    (
        "What instrument measures air pressure?",
        "A barometer measures atmospheric pressure for weather forecasts.",
    ),
)


def corpus(pad: int) -> list[str]:
    return [
        text + (" " + " ".join(text.split() * pad) if pad else "")
        for task in TASKS
        for text in task
    ]


def token_count_ok(total: int, batch: int, context: int) -> bool:
    """Each text must contribute at least one token, with no truncation.

    pre: batch > 0 and context > 0
    post: not __return__ or batch <= total <= batch * context
    post: __return__ or total < batch or total > batch * context
    """
    return batch <= total <= batch * context


def normalized(data: Any, batch: int, dimensions: int) -> Vectors:
    if not isinstance(data, list) or len(data) != batch:
        raise qb.ProtocolError("wrong number of embeddings")
    result = []
    for vector in data:
        if (
            not isinstance(vector, list)
            or len(vector) != dimensions
            or not all(qb._is_number(x) and abs(x) <= 1.001 for x in vector)
        ):
            raise qb.ProtocolError("invalid embedding values or dimensions")
        norm = math.sqrt(math.fsum(x * x for x in vector))
        if abs(norm - 1) > 1e-4:
            raise qb.ProtocolError("embedding is not L2-normalized")
        result.append([x / norm for x in vector])
    return result


def cosine(a: list[float], b: list[float]) -> float:
    return min(1.0, math.fsum(x * y for x, y in zip(a, b)))


def retrieval(vectors: Vectors) -> list[int]:
    """One-based ranks, counting ties against the expected result."""
    if len(vectors) == 1:
        return []
    docs = vectors[1::2]
    ranks = []
    for i, query in enumerate(vectors[::2]):
        scores = [cosine(query, doc) for doc in docs]
        ranks.append(sum(score >= scores[i] for score in scores))
    return ranks


def metadata(root: Path) -> str:
    # Do not page all weights into the filesystem cache before a cold run.
    files = []
    for path in sorted(root.rglob("*")):
        if path.is_file() and path.suffix in (".json", ".safetensors"):
            st = path.stat()
            files.append((str(path.relative_to(root)), st.st_size, st.st_mtime_ns))
    if not files:
        raise ValueError(f"no checkpoint metadata in {root.name}")
    return bt.digest(json.dumps(files))


def arguments(p: argparse.ArgumentParser) -> None:
    p.add_argument("--model", required=True, type=Path)
    p.add_argument(
        "--variant",
        nargs=2,
        action="append",
        required=True,
        metavar=("LABEL", "BINARY"),
    )
    p.add_argument("--pairs", type=int, default=3)
    p.add_argument("--power-source", choices=("AC", "Battery"), default="AC")
    p.add_argument(
        "--cancel",
        action="store_true",
        help="also interrupt and verify recovery once per variant",
    )
    p.add_argument("--output", required=True, type=Path)
    p.add_argument("--timeout", type=float, default=600)
    p.add_argument("--lock", type=Path, default=qb.default_gpu_lock_path())


def run(
    cfg: argparse.Namespace,
    block: Callable[
        [argparse.Namespace, bt.Arm, Path, Row], Generator[Row, None, None]
    ],
) -> None:
    cfg.model = cfg.model.resolve(strict=True)
    arms = [
        bt.Arm(name, 0, Path(binary).resolve(strict=True), name == "rust")
        for name, binary in cfg.variant
    ]
    if (
        not 1 <= cfg.pairs <= 100
        or not 0 < cfg.timeout <= 3600
        or len(arms) != len({a.label for a in arms})
        or any(not re.fullmatch(r"[a-zA-Z0-9._-]+", a.label) for a in arms)
    ):
        raise ValueError("invalid pair count, timeout or variant labels")
    probes = qb.SystemProbes()
    timings: dict[tuple[str, str, str], list[float]] = defaultdict(list)
    identity = metadata(cfg.model)
    first_divergence: qb.DivergenceError | None = None
    binaries = {a.label: qb.sha256_file(a.binary) for a in arms}
    fd = qb.acquire_shared_lock(cfg.lock, timeout=30)
    try:
        with cfg.output.open("x", encoding="utf-8") as f:
            for pair in range(cfg.pairs):
                for pos, arm in enumerate(bt.order(arms, pair)):
                    if (
                        metadata(cfg.model) != identity
                        or qb.sha256_file(arm.binary) != binaries[arm.label]
                    ):
                        raise qb.ContaminationError("checkpoint or engine changed")
                    for _ in range(40):
                        if bt.system_memory()[0] == 1 and not probes.compilers():
                            break
                        time.sleep(0.5)
                    else:
                        raise qb.ContaminationError("busy host")
                    power = probes.power()
                    bt.check_power(power, cfg.power_source)
                    gpu = probes.gpu()
                    common = {
                        "model": cfg.model.name,
                        "power_source": power["source"],
                        "battery_start": power["battery_percent"],
                        "model_stat_sha": identity,
                        "binary": binaries[arm.label],
                        "label": arm.label,
                        "reference": arms[0].label,
                        "pair": pair,
                        "order": pos,
                        "gpu_before": gpu["utilization_percent"],
                        "metal_before_mib": gpu["in_use_mib"],
                    }
                    with (
                        tempfile.TemporaryDirectory(prefix="tb-media-") as work,
                        closing(block(cfg, arm, Path(work), common)) as samples,
                    ):
                        for row in samples:
                            after = probes.power()
                            bt.check_power(after, cfg.power_source)
                            record = {
                                **common,
                                "battery_after": after["battery_percent"],
                                **row,
                            }
                            print(
                                json.dumps(record, allow_nan=False), file=f, flush=True
                            )
                            if not row["valid"]:
                                error = qb.DivergenceError(
                                    f"{arm.label} {row['case']} failed, see {cfg.output}",
                                    record,
                                )
                                if (
                                    not getattr(cfg, "diagnose", False)
                                    or row["phase"] == "cancel"
                                ):
                                    raise error
                                first_divergence = first_divergence or error
                                continue
                            key = arm.label, row["phase"], row["case"]
                            if row["phase"] != "warmup":
                                timings[key].append(row["wall_ms"])
    finally:
        qb.release_lock(fd)
    if first_divergence is not None:
        raise first_divergence
    for key, ms in sorted(timings.items()):
        print(
            *key,
            "n",
            len(ms),
            "p50_ms",
            round(statistics.median(ms), 3),
            "p95_ms",
            bp.p95(ms),
        )


class Embeddings:
    def __init__(self) -> None:
        self.reference: dict[str, tuple[int, Vectors, list[int]]] = {}

    def block(
        self, cfg: argparse.Namespace, arm: bt.Arm, root: Path, common: Row
    ) -> Generator[Row, None, None]:
        argv, env = bt.launch(cfg, arm, root)
        start = time.monotonic()
        proc = bt.Meter(argv, env, arm.label, cfg.context_length)
        try:
            ready = proc.ready(cfg.timeout)
            dimensions = ready.get("embedding_dimensions")
            if (
                ready.get("embeddings_supported") is not True
                or ready.get("chat_supported") is not False
                or dimensions != cfg.dimensions
                or type(dimensions) is not int
                or dimensions < 1
                or (
                    not arm.rust
                    and (
                        ready.get("backend") != "metal"
                        or ready.get("mlx_enabled") is not False
                    )
                )
            ):
                raise qb.ProtocolError(
                    "expected embedding bridge with matching dimensions and backend"
                )
            mem = bt.usage(proc.proc.pid)
            common.update(
                context=cfg.context_length,
                dimensions=dimensions,
                backend=ready.get("backend"),
                load_ms=round((time.monotonic() - start) * 1000, 3),
                load_phys_mib=round(mem["phys"] / bt.MIB, 2),
                load_read_mib=round(mem["read"] / bt.MIB, 3),
            )
            cases = [
                (length, str(batch), corpus(pad)[:batch])
                for length, pad in (("short", 0), ("long", cfg.pad))
                for batch in (1, 4, 8)
            ]
            trials = [("cold", cases[0])] + [("warmup", case) for case in cases]
            trials.extend(("warm", case) for _ in range(cfg.repeat) for case in cases)
            if cfg.cancel and common["pair"] == 0:
                trials.extend(
                    [
                        ("cancel", ("long", "32", cases[-1][2] * 4)),
                        ("recovery", cases[0]),
                    ]
                )
            for i, (phase, (length, size, texts)) in enumerate(trials):
                case = length + "-" + size
                body = {
                    "type": "embed",
                    "request_id": str(i),
                    "input": texts,
                    "truncate": False,
                }
                proc.request_peak_rss = 0
                before = bt.usage(proc.proc.pid)
                t0 = time.monotonic()
                deadline = t0 + cfg.timeout
                proc.send_json(body, deadline)
                sent = None
                if phase == "cancel":
                    # The engine drains stale SIGUSR1 on receipt, then polls between 2048-token chunks.
                    time.sleep(0.01)
                    sent = time.monotonic()
                    proc.proc.send_signal(signal.SIGUSR1)
                event = proc.next_event(deadline, "embed")
                ended = time.monotonic()
                if event.get("request_id") != str(i) or event.get("type") == "error":
                    raise qb.ProtocolError(
                        f"invalid embed response: {event.get('message')}"
                    )
                proc._sample_rss(True)
                after = bt.usage(proc.proc.pid)
                row = {
                    "index": i,
                    "phase": phase,
                    "case": case,
                    "batch": len(texts),
                    "pad": cfg.pad if length == "long" else 0,
                    "prompt_sha": bt.digest(json.dumps(texts)),
                    "wall_ms": round((ended - t0) * 1000, 3),
                    "phys_mib": round(after["phys"] / bt.MIB, 2),
                    "rss_peak_mib": round(proc.request_peak_rss / bt.MIB, 2),
                    "process_peak_mib": round(after["peak_phys"] / bt.MIB, 2),
                    "read_mib": round((after["read"] - before["read"]) / bt.MIB, 3),
                    "pressure_max": proc.max_level,
                    "swap_start_mib": proc.start_swap,
                    "swap_end_mib": proc.swap,
                    "swap_peak_mib": proc.high_swap,
                }
                if sent is not None:
                    yield {
                        **row,
                        "cancel_ms": round((ended - sent) * 1000, 3),
                        "valid": event.get("type") == "cancelled",
                    }
                    continue
                total = event.get("prompt_tokens")
                if (
                    event.get("type") != "embeddings"
                    or type(total) is not int
                    or not token_count_ok(total, len(texts), cfg.context_length)
                ):
                    raise qb.ProtocolError("missing embeddings or invalid token count")
                vectors = normalized(event.get("data"), len(texts), dimensions)
                ranks = retrieval(vectors)
                count, ref, expected = self.reference.setdefault(
                    case, (total, vectors, ranks)
                )
                minimum = min(cosine(a, b) for a, b in zip(ref, vectors))
                valid = (
                    total == count
                    and minimum >= 0.99999
                    and ranks == expected
                    and (not ranks or max(ranks) == 1)
                )
                yield dict(
                    **row,
                    prompt_tokens=total,
                    tokens_per_s=round(total / (ended - t0), 2),
                    vectors_sha=bt.digest(json.dumps(vectors)),
                    min_cosine=round(minimum, 9),
                    ranks=ranks,
                    top1=ranks.count(1) if ranks else None,
                    valid=valid,
                )
            proc.send_json(
                {"type": "shutdown", "request_id": "end"},
                time.monotonic() + cfg.timeout,
            )
            if proc.proc.wait(timeout=cfg.timeout) != 0:
                raise qb.ProtocolError("embedding bridge failed to exit cleanly")
        except qb.MemoryLimitError:
            qb.kill_process_tree(proc.proc, grace=0)
            raise
        finally:
            proc.close()


def main(argv: list[str] | None = None) -> None:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("task", choices=["embed"])
    arguments(p)
    p.add_argument("--context-length", type=int, default=512)
    p.add_argument(
        "--pad",
        type=int,
        default=20,
        help="extra copies of each long task (truncation is disabled)",
    )
    p.add_argument("--repeat", type=int, default=1)
    p.add_argument(
        "--diagnose",
        action="store_true",
        help="record all embedding quality mismatches, then fail without timing claims",
    )
    cfg = p.parse_args(argv)
    if (
        not 1 <= cfg.repeat <= 100
        or not 1 <= cfg.pad <= 100
        or not 1 <= cfg.context_length <= 32768
    ):
        p.error("invalid repeat, padding or context")
    cfg.family, cfg.draft = "embed", None
    cfg.dimensions = json.loads((cfg.model / "config.json").read_text())["hidden_size"]
    run(cfg, Embeddings().block)


if __name__ == "__main__":
    main()
