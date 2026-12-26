"""Strict comparison of complete Nano K2 Blood --show-output snapshots."""

from __future__ import annotations

import argparse
import hashlib
import re
from pathlib import Path
from typing import NamedTuple

DIGEST = re.compile(r"[0-9a-f]{64}")
ROWS = [(0, step) for step in range(1, 129)] + [
    (count, step) for count in (1, 16, 17, 64, 128) for step in range(4)
]


class Snapshot(NamedTuple):
    prefix: int
    step: int
    position: int
    token: int
    chosen: int
    size: int
    logits: str
    cache: str


def prompt(index: int) -> int:
    return 1 if index == 0 else index * 317 + 123


def state_bytes(position: int) -> int:
    # 32 GDP histories and states, plus live keys and values in 8 MQA layers.
    return 32 * (3 * 16896 + 24 * 128 * 64) * 4 + 8 * 2 * position * 256 * 4


def parse(text: str) -> tuple[str, str, list[Snapshot]]:
    lines = [
        line.strip().split()
        for line in text.splitlines()
        if line.strip().startswith("nano-k2-")
    ]
    if len(lines) != len(ROWS) + 2:
        raise ValueError(f"expected 150 markers, got {len(lines)}")
    header, *body, end = lines
    if (
        len(header) != 3
        or header[0] != "nano-k2-start-v1"
        or not all(DIGEST.fullmatch(v) for v in header[1:])
    ):
        raise ValueError("invalid version or source hashes")
    if end != ["nano-k2-end-v1", "148"]:
        raise ValueError("missing complete sentinel")
    rows: list[Snapshot] = []
    for raw, (prefix, step) in zip(body, ROWS):
        location = f"prefix={prefix} step={step}"
        if (
            len(raw) != 9
            or raw[0] != "nano-k2-v1"
            or not all(DIGEST.fullmatch(v) for v in raw[7:])
        ):
            raise ValueError(f"{location}: malformed hashes")
        if not all(re.fullmatch(r"[0-9]+", v) for v in raw[1:7]):
            raise ValueError(f"{location}: malformed metadata")
        start, offset, position, fed, chosen, size = map(int, raw[1:7])
        row = Snapshot(start, offset, position, fed, chosen, size, raw[7], raw[8])
        pos = prefix + step
        token = rows[-1].chosen if prefix and step else prompt(pos - 1)
        if row[:4] != (prefix, step, pos, token) or row.chosen >= 262144:
            raise ValueError(
                f"{location}: invalid order, position, input or continuation"
            )
        expected = state_bytes(pos)
        if row.size != expected:
            raise ValueError(f"{location}: cache size {row.size} != {expected}")
        rows.append(row)
    if len({r.logits for r in rows}) == 1 or len({r.cache for r in rows}) == 1:
        raise ValueError("constant output across the whole run")
    return header[1], header[2], rows


def compare(before: str, after: str) -> str:
    old, source, ref = parse(before)
    new, target, result = parse(after)
    if source != target:
        raise ValueError("different checkpoint paths")
    if old == new:
        raise ValueError("same GROUPED_MSL source, refusing self comparison")
    for a, b in zip(ref, result):
        if a != b:
            keys = [key for key, x, y in zip(Snapshot._fields, a, b) if x != y]
            raise ValueError(
                f"first mismatch prefix={a.prefix} step={a.step} pos={a.position}: {keys}"
            )
    body = "\n".join(" ".join(map(str, row)) for row in ref).encode()
    return (
        f"PASS old={old[:12]} new={new[:12]} rows={len(ref)} "
        f"fp32={len(ref) * 262144} state_bytes={sum(r.size for r in ref)} "
        f"rows_sha256={hashlib.sha256(body).hexdigest()}"
    )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    args = parser.parse_args()
    try:
        print(compare(args.baseline.read_text(), args.candidate.read_text()))
    except (OSError, ValueError) as exc:
        parser.exit(1, f"FAIL {exc}\n")


if __name__ == "__main__":
    main()
