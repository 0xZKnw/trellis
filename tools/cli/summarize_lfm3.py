#!/usr/bin/env python3
"""Summarize LFM3 decode/prefill TTFT JSONL benchmark rows.

Usage: summarize_lfm3.py RESULTS.jsonl

Warmup rows are ignored. Measured rows are grouped by prompt case (prompt
count and label), validated for consistent counts/hashes, and summarized with
median, min, max, and sample size.
"""

from __future__ import annotations

import argparse
import json
import math
import statistics
import sys
from collections import defaultdict

TIME_FIELDS = (
    "tokenize_ns",
    "load_ns",
    "prefill_ns",
    "first_ns",
    "ttft_ns",
    "decode_ns",
    "total_ns",
    "wall_ns",
)
COUNT_FIELDS = ("prompt", "decoded", "generated")
REQUIRED_FIELDS = (TIME_FIELDS + COUNT_FIELDS + ("peak_mib", "warmup", "hash", "label"))


class SummaryError(ValueError):
    pass


def is_number(value):
    return (
        isinstance(value, (int, float))
        and not isinstance(value, bool)
        and math.isfinite(value)
    )


def parse_row(obj, line_no):
    if not isinstance(obj, dict):
        raise SummaryError(f"line {line_no}: expected JSON object")
    missing = [key for key in REQUIRED_FIELDS if key not in obj]
    if missing:
        raise SummaryError(f"line {line_no}: missing keys: {', '.join(missing)}")
    if type(obj["warmup"]) is not bool:
        raise SummaryError(f"line {line_no}: warmup must be a boolean")
    if obj["warmup"]:
        return None

    label = obj["label"]
    if not isinstance(label, str) or not label:
        raise SummaryError(f"line {line_no}: label must be a non-empty string")
    digest = obj["hash"]
    if not isinstance(digest, str) or not digest:
        raise SummaryError(f"line {line_no}: hash must be a non-empty string")

    for key in COUNT_FIELDS:
        value = obj[key]
        if type(value) is not int:
            raise SummaryError(f"line {line_no}: {key} must be an integer")
    prompt, decoded, generated = obj["prompt"], obj["decoded"], obj["generated"]
    if prompt <= 0:
        raise SummaryError(f"line {line_no}: prompt must be positive")
    if decoded <= 0:
        raise SummaryError(f"line {line_no}: decoded must be positive")
    if generated != decoded + 1:
        raise SummaryError(
            f"line {line_no}: generated ({generated}) must equal decoded + 1 ({decoded + 1})"
        )

    for key in TIME_FIELDS:
        value = obj[key]
        if not is_number(value):
            raise SummaryError(f"line {line_no}: {key} must be a finite number")
        if value <= 0:
            raise SummaryError(f"line {line_no}: {key} must be nonzero/positive")

    peak_mib = obj["peak_mib"]
    if not is_number(peak_mib) or peak_mib < 0:
        raise SummaryError(f"line {line_no}: peak_mib must be a finite non-negative number")

    return {
        "line": line_no,
        "label": label,
        "hash": digest,
        "prompt": prompt,
        "decoded": decoded,
        "generated": generated,
        "peak_mib": float(peak_mib),
        **{key: obj[key] for key in TIME_FIELDS},
    }


def derive_metrics(row):
    prompt = row["prompt"]
    decoded = row["decoded"]
    return [
        ("prefill tok/s", 1e9 * prompt / row["prefill_ns"]),
        ("decode tok/s", 1e9 * decoded / row["decode_ns"]),
        ("ms/decoded token", row["decode_ns"] / 1e6 / decoded),
        ("tokenize ms", row["tokenize_ns"] / 1e6),
        ("load ms", row["load_ns"] / 1e6),
        ("prefill ms", row["prefill_ns"] / 1e6),
        ("first ms", row["first_ns"] / 1e6),
        ("ttft ms", row["ttft_ns"] / 1e6),
        ("decode ms", row["decode_ns"] / 1e6),
        ("total ms", row["total_ns"] / 1e6),
        ("wall ms", row["wall_ns"] / 1e6),
        ("peak MiB", row["peak_mib"]),
    ]


def load_rows(path):
    rows = []
    warmups = 0
    with open(path, "r", encoding="utf-8") as handle:
        for line_no, raw in enumerate(handle, 1):
            if not raw.strip():
                continue
            try:
                obj = json.loads(raw)
            except json.JSONDecodeError as exc:
                raise SummaryError(f"line {line_no}: invalid JSON: {exc}") from exc
            row = parse_row(obj, line_no)
            if row is None:
                warmups += 1
                continue
            rows.append(row)
    if not rows:
        raise SummaryError("no measured rows found (only warmup or empty input)")
    return rows, warmups


def validate_cases(rows):
    # A case (label) must keep the same prompt count, counts, and generated hash.
    case_meta = {}
    for row in rows:
        label = row["label"]
        meta = (row["prompt"], row["decoded"], row["generated"], row["hash"])
        if label not in case_meta:
            case_meta[label] = (meta, row["line"])
        elif case_meta[label][0] != meta:
            first_line = case_meta[label][1]
            raise SummaryError(
                f"line {row['line']}: case {label!r} metadata differs from line "
                f"{first_line} (prompt/decoded/generated/hash must be stable)"
            )
    groups = defaultdict(list)
    for row in rows:
        # Group by prompt count, keeping distinct labels as distinct cases.
        groups[(row["prompt"], row["label"])].append(row)
    return groups


def fmt(value):
    if abs(value) >= 1000.0:
        return f"{value:,.2f}"
    if abs(value) >= 1.0:
        return f"{value:.3f}"
    return f"{value:.5f}"


def print_group(prompt, label, rows):
    digest = rows[0]["hash"]
    decoded = rows[0]["decoded"]
    generated = rows[0]["generated"]
    n = len(rows)
    metrics = [dict(derive_metrics(row)) for row in rows]
    print(
        f"prompt={prompt} label={label} n={n} decoded={decoded} "
        f"generated={generated} hash={digest}"
    )
    print(f"  {'metric':<18} {'median':>14} {'min':>14} {'max':>14}")
    names = [name for name, _ in derive_metrics(rows[0])]
    for name in names:
        values = [entry[name] for entry in metrics]
        median = statistics.median(values)
        print(
            f"  {name:<18} {fmt(median):>14} {fmt(min(values)):>14} {fmt(max(values)):>14}"
        )


def main(argv=None):
    parser = argparse.ArgumentParser(
        description="Summarize LFM3 TTFT/decode JSONL rows grouped by prompt count."
    )
    parser.add_argument("jsonl", help="path to JSONL benchmark results")
    args = parser.parse_args(argv)
    try:
        rows, warmups = load_rows(args.jsonl)
        groups = validate_cases(rows)
    except (OSError, SummaryError) as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1

    for (prompt, label) in sorted(groups):
        print_group(prompt, label, groups[(prompt, label)])
        print()
    print(
        f"{len(groups)} case(s), {len(rows)} measured row(s), "
        f"{warmups} warmup row(s) ignored"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
