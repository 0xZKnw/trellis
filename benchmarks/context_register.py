"""Measure long-context lookup on 50 independent registers and ten matched pairs."""

from __future__ import annotations

import argparse
import hashlib
import json
import random
import signal
from pathlib import Path

from benchmarks.eval_prompt_selection import connect, lookup
from benchmarks.prompt_selection import select
from benchmarks.qwen4_ar_sweep import swap_used


def paired(index: int) -> bool:
    """Fixed sampling before observing any answers.

    pre: 0 <= index < 50
    post: __return__ == (index % 10 == 0 or index % 10 == 5)
    """
    return index % 5 == 0


def registers(*, size=900, seed=251298):
    if not 3 <= size <= 9000:
        raise ValueError("Invalid register size")
    rng = random.Random(seed)
    for i in range(50):
        kind = ("single", "triple", "link", "correction", "double")[i // 10]
        ids = rng.sample(range(1000, 10000), size)
        codes = rng.sample(range(10000, 100000), size + 1)
        rows = [f"Lot {key} : code {codes[j]}, centre Sud." for j, key in enumerate(ids)]
        indices = [rng.randrange(j * size // 3, (j + 1) * size // 3) for j in range(3)]
        rng.shuffle(indices)
        ix = indices[0]
        if kind == "link":
            rows[indices[1]] = f"Le contrat Y{210 + i} correspond au lot {ids[ix]}."
            q = f"Code du lot associé au contrat Y{210 + i} ? Chiffres seuls."
            answer = str(codes[ix])
        elif kind == "correction":
            rows.append(f"Rectification du lot {ids[ix]} : son nouveau code est {codes[-1]}.")
            q = f"Code final du lot {ids[ix]} ? Chiffres seuls."
            answer = str(codes[-1])
        elif kind == "single":
            q = f"Code du lot {ids[ix]} ? Chiffres seuls."
            answer = str(codes[ix])
        else:
            if kind == "double":
                indices.pop()
            names = ", ".join(str(ids[j]) for j in indices)
            pattern = "/".join(["12345"] * len(indices))
            q = f"Codes des lots {names} dans cet ordre ? Format {pattern} uniquement."
            answer = "/".join(str(codes[j]) for j in indices)
        yield kind, "\n".join(rows), q, answer


def run(args):
    with args.output.open("x"):
        pass
    report = {"status": "running", "model": args.model.name, "rows": []}

    def save():
        tmp = args.output.with_suffix(".partial")
        tmp.write_text(json.dumps(report, indent=2, allow_nan=False))
        tmp.replace(args.output)

    try:
        save()
        report.update(
            binary=hashlib.sha256(args.binary.read_bytes()).hexdigest(), swap_before=swap_used()
        )
        samples = list(registers())
        if len(samples) != 50 or len({doc for _, doc, _, _ in samples}) != 50:
            raise ValueError("Invalid registers")
        for _, doc, q, answer in samples:
            evidence = select(doc, q)
            if not all(code in evidence and code in doc for code in answer.split("/")):
                raise ValueError("Missing evidence")
        args.timeout = 180
        with connect(args) as client:
            warm = lookup(12, 6)
            if client.ask(*warm[:2], True, 24, 120)["answer"] != warm[2]:
                raise ValueError("Warmup failed")
            for i, (kind, doc, q, answer) in enumerate(samples):
                row = {
                    "kind": kind,
                    "question": q,
                    "expected": answer,
                    "sha256": hashlib.sha256(doc.encode()).hexdigest(),
                }
                report["rows"].append(row)
                order = [i % 2 == 0, i % 2 != 0] if paired(i) else [False]
                for full in order:
                    result = client.ask(doc, q, full, 24, args.timeout, matched_header=True)
                    row["full" if full else "lexical"] = dict(
                        result, correct=result["answer"] == answer
                    )
                    save()
                print(i, kind, row["lexical"]["correct"], flush=True)
        report.update(status="complete", swap_after=swap_used())
    except BaseException as e:
        report.update(status="failed", error=repr(e))
        raise
    finally:
        save()


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, signal.default_int_handler)
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("binary", "model", "output"):
        parser.add_argument(name, type=Path)
    run(parser.parse_args())
