"""Summarize warm matched pairs from bench_trellis without dropping divergent outputs."""

from __future__ import annotations

import argparse
import json
import math
import statistics
from collections import defaultdict
from pathlib import Path
from typing import Any

Row = dict[str, Any]
METRICS = (
    "wall_ms",
    "load_ms",
    "first_ms",
    "ttft_ms",
    "prefill_tps",
    "decode_tps",
    "process_peak_mib",
    "rss_peak_mib",
    "read_mib",
    "swap_peak_mib",
)


def percentile_index(n: int) -> int:
    """Zero-based nearest rank without a floating-point boundary.

    pre: n > 0
    post: 0 <= __return__ < n
    post: 100 * __return__ < 95 * n <= 100 * (__return__ + 1)
    """
    return (95 * n - 1) // 100


def p95(values: list[float]) -> float:
    if not values:
        raise ValueError("empty sample")
    return sorted(values)[percentile_index(len(values))]


def terminal(stop: str | None) -> str | None:
    return "length" if stop == "max_tokens" else stop


def paired(a: Row, b: Row) -> tuple[bool, bool]:
    """Separate workload equivalence from strict output equivalence."""
    comparable = all(
        a[k] == b[k]
        for k in (
            "model",
            "context",
            "phase",
            "case",
            "prompt_sha",
            "seed",
            "temperature",
            "limit",
            "in",
            "out",
            "cached",
            "evaluated",
        )
    )
    comparable &= a["cached"] == 0 and a["evaluated"] == a["in"]
    comparable &= a.get("power_source") == b.get("power_source")
    comparable &= a.get("compact_head") == b.get("compact_head")
    exact = all(
        bool(a[k]) and a[k] == b[k] for k in ("token_hash", "answer_sha", "stream_sha")
    )
    exact &= terminal(a["stop"]) is not None and terminal(a["stop"]) == terminal(
        b["stop"]
    )
    return comparable, exact


def summarize(rows: list[Row], a: str, b: str, phase: str = "warm") -> list[Row]:
    sources = {
        r.get("power_source")
        for r in rows
        if r["phase"] == phase and r["label"] in (a, b)
    }
    if len(sources) > 1:
        raise ValueError("cannot pool power sources or mix unknown and labelled runs")
    groups: dict[tuple[Any, ...], dict[str, dict[tuple[int, int], Row]]] = defaultdict(
        lambda: {a: {}, b: {}}
    )
    for row in rows:
        if row["phase"] != phase or row["label"] not in (a, b):
            continue
        key = tuple(
            row[k]
            for k in ("model", "context", "case", "pad", "limit", "temperature", "seed")
        )
        values = groups[key][row["label"]]
        index = row["pair"], row["index"]
        if index in values:
            raise ValueError(f"duplicate {key} {index}")
        values[index] = row
    if not groups or a == b:
        raise ValueError("need two distinct variants with samples")
    output = []
    for key, arms in groups.items():
        if arms[a].keys() != arms[b].keys():
            raise ValueError(f"missing paired observation for {key}")
        for sample in arms.values():
            if len({(x["binary"], x["width"]) for x in sample.values()}) != 1:
                raise ValueError("mixed binary or width within an arm")
            first = next(iter(sample.values())).get("compact_head")
            if any(row.get("compact_head") != first for row in sample.values()):
                raise ValueError("mixed compact heads within an arm")
        pairs = [(arms[a][i], arms[b][i]) for i in sorted(arms[a])]
        matches = [paired(x, y) for x, y in pairs]
        n = len(matches)
        group: Row = {
            "workload": key,
            "pairs": n,
            "comparable": sum(int(c) for c, _ in matches),
            "identical": sum(int(c and e) for c, e in matches),
            "a": a,
            "b": b,
        }
        if any("compact_head" in row for row in pairs[0]):
            group["compact_heads"] = [row.get("compact_head") for row in pairs[0]]
        for k in METRICS:
            if any(row.get(k) is None for pair in pairs for row in pair):
                continue
            xs = [x[k] for x, _ in pairs]
            ys = [y[k] for _, y in pairs]
            if not all(math.isfinite(z) and z >= 0 for z in xs + ys):
                raise ValueError(f"invalid {k}")
            entry = {
                "median": [statistics.median(xs), statistics.median(ys)],
                "p95": [p95(xs), p95(ys)],
            }
            # Require all rows, including slow ones and EOS cases, to qualify.
            if group["identical"] == n and min(xs) > 0:
                ratios = [(y / x - 1) * 100 for x, y in zip(xs, ys)]
                entry.update(
                    delta_pct=round(statistics.median(ratios), 3),
                    range_pct=[round(min(ratios), 3), round(max(ratios), 3)],
                )
            group[k] = entry
        output.append(group)
    return output


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("file", type=Path)
    parser.add_argument("first")
    parser.add_argument("second")
    parser.add_argument(
        "--model", help="restrict a mixed ledger to one exact checkpoint name"
    )
    parser.add_argument("--phase", default="warm", choices=("warm", "cold"))
    parser.add_argument(
        "--strict", action="store_true", help="fail on output or workload mismatch"
    )
    args = parser.parse_args()
    rows = [json.loads(line) for line in args.file.read_text().splitlines()]
    if args.model is not None:
        rows = [r for r in rows if r["model"] == args.model]
    result = summarize(rows, args.first, args.second, args.phase)
    print(json.dumps(result, indent=2, allow_nan=False))
    if args.strict and any(x["identical"] != x["pairs"] for x in result):
        raise SystemExit("output or workload mismatch")


if __name__ == "__main__":
    main()
