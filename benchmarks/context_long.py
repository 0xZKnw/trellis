"""Absolute exact-match evaluation on 128 Ki-token source documents before selection."""

from __future__ import annotations

import argparse
import hashlib
import json
import random
import re
import signal
import time
from pathlib import Path

from benchmarks.context_probe import probe
from benchmarks.context_register import registers
from benchmarks.eval_prompt_selection import connect, lookup
from benchmarks.prompt_selection import prepare, select

ARCHIVE = re.compile(
    r"MLXL3-Engine-v[\d.]+-arm64\.tar\.gz(?!\.sha256)[^\n]*?([0-9,]+) bytes[^\n]*?([a-f0-9]{64})"
)
COMMIT = re.compile(r"Source: \[.([0-9a-f]{9}).\]")
FAMILIES = (
    "single",
    "triple",
    "link",
    "correction",
    "double",
    "sha",
    "larger",
    "commit",
    "revision",
    "count",
)


def in_range(source: int, prompt: int) -> bool:
    """Reserve generation space, reject inputs outside the intended experiment.

    pre: 0 < source <= prompt
    post: not __return__ or (source >= 131072 and prompt + 24 <= 262144)
    post: source < 131072 or prompt > 262120 or __return__
    """
    return source >= 131072 and prompt + 24 <= 262144


def digest(text):
    return hashlib.sha256(text.encode()).hexdigest()


def notes():
    root = Path(__file__).resolve().parents[1] / "docs/releases/engine"
    return [p.read_text() for p in sorted(root.glob("release-engine-*.md"))]


def cases(*, fresh=False):
    for offset, size in enumerate(() if fresh else (7200, 8900)):
        for i, (kind, doc, q, a) in enumerate(registers(size=size, seed=128137 + offset)):
            if i % 2 == offset:
                proof = [
                    line
                    for line in doc.splitlines()
                    if any(" " + code in line for code in a.split("/"))
                ]
                if kind == "link":
                    proof.extend(line for line in doc.splitlines() if "Le contrat " in line)
                yield kind, doc, q, a, proof
    files = notes()
    corpus = "\n\n".join(files)
    direct = []
    linked = []
    for file in files:
        entries = ARCHIVE.findall(file)
        if len(entries) != 1:
            continue
        size, sha = entries[0]
        record = (size, sha)
        commits = COMMIT.findall(file)
        if len(commits) == 1:
            linked.append((*record, commits[0]))
        else:
            direct.append(record)
    rng = random.Random(128139)
    pool = rng.sample(direct, 30)
    commits = rng.sample(linked, 10)
    if fresh:
        remaining = [entry for entry in linked if entry not in commits]
        commits = rng.sample(remaining, 10)
        pairs = [entry[:2] for entry in remaining]
        pool = pool[:10] + [pairs[j] for i in range(10) for j in (i, (i + 3) % len(pairs))]
    for size, sha in [] if fresh else pool[:10]:
        yield (
            "sha",
            corpus,
            f"Size in bytes of the archive with SHA-256 {sha}? Digits only, no commas.",
            size.replace(",", ""),
            [sha],
        )
    for i in range(10, 30, 2):
        (a, x), (b, y) = pool[i : i + 2]
        yield (
            "larger",
            corpus,
            f"Compare archives with SHA-256 {x} and {y}. Size of the larger one in bytes? Digits only, no commas.",
            str(max(int(a.replace(",", "")), int(b.replace(",", "")))),
            [x, y],
        )
    for size, sha, key in commits:
        yield (
            "commit",
            corpus,
            f"For source commit {key}, what is the size of the arm64.tar.gz archive in bytes? Digits only, no commas.",
            size.replace(",", ""),
            [key, sha],
        )
    for i in range(0 if fresh else 10):
        tag = f"R{7031 + i}"
        ticket = f"Z{8835 + i}"
        before, after = rng.sample(range(10000, 100000), 2)
        first = f"La demande {tag} porte le code {before} et relève du ticket {ticket}."
        last = f"Rectification du ticket {ticket} : remplacer le code initial par {after}."
        doc = "\n\n".join([*files[:i], first, *files[i : 75 + i], last, *files[75 + i :]])
        yield (
            "revision",
            doc,
            f"Code définitif de la demande {tag} ? Chiffres seuls.",
            str(after),
            [first, last],
        )
    for i in range(10):
        group = f"G{(9210 if fresh else 8210) + i}"
        parts = files.copy()
        entries = []
        for j, pos in enumerate(
            sorted(rng.sample(range(len(files)), (4 if fresh else 2) + i % 5), reverse=True)
        ):
            line = f"Le dossier X{1000 + i * 10 + j} appartient au groupe {group}."
            entries.append(line)
            parts.insert(pos, line)
        yield (
            "count",
            "\n\n".join(parts),
            f"Combien de dossiers appartiennent au groupe {group} ? Chiffres seuls.",
            str(len(entries)),
            entries,
        )


def measure(tokenizer, kind, doc, q, a, proof, *, variant=False):
    def count(s):
        return len(tokenizer.encode(s, add_special_tokens=False).ids)

    total = count(doc)
    prompt = count(prepare(doc, q, full=True, matched_header=True)[0])
    if not 0 < total <= prompt or not in_range(total, prompt):
        raise ValueError(f"Unexpected length {total}/{prompt}")
    if not a or not proof or any(not item or item not in doc for item in proof):
        raise ValueError("Invalid reference")
    evidence = (probe if variant else select)(doc, q)
    text, _ = prepare(evidence, q, full=True, matched_header=True)
    fallback = evidence == doc
    used = count(text)
    retained = [item in evidence for item in proof]
    reason = "fallback" if fallback else ("over_budget" if used > 4096 else None)
    return {
        "kind": kind,
        "source_tokens": total,
        "original_prompt_tokens": prompt,
        "document_sha256": digest(doc),
        "question": q,
        "expected": a,
        "evidence_total": len(proof),
        "evidence_found": sum(retained),
        "selected_tokens": used,
        "selected_sha256": digest(text),
        "skip": reason,
    }


def baseline_results(path, report):
    if path is None:
        return {}
    raw = json.loads(path.read_text())
    if (
        raw.get("status") != "complete"
        or len(raw["rows"]) != 100
        or any(raw[k] != report[k] for k in ("binary_sha256", "model", "tokenizer_sha256"))
    ):
        raise ValueError("Invalid baseline")
    results = {}
    for row in raw["rows"]:
        if row["skip"] is not None:
            continue
        result = row["result"]
        if not result["answer"] or result["prompt_sha256"] != row["selected_sha256"]:
            raise ValueError("Invalid baseline response")
        results[(row["document_sha256"], row["question"], row["selected_sha256"])] = result
    return results


def evaluate(args, report, save):
    from tokenizers import Tokenizer

    tok_path = args.model / "tokenizer.json"
    tok = Tokenizer.from_file(str(tok_path))
    tok.no_truncation()
    tok.no_padding()
    report.update(
        binary_sha256=hashlib.sha256(args.binary.read_bytes()).hexdigest(),
        tokenizer_sha256=hashlib.sha256(tok_path.read_bytes()).hexdigest(),
    )
    rows = report["rows"]
    variant = args.baseline is not None
    report["variant"] = variant
    reuse = baseline_results(args.baseline, report)
    for case in cases():
        rows.append(measure(tok, *case, variant=variant))
        if len(rows) % 10 == 0:
            save()
            print("validated", len(rows), flush=True)
    if (
        len(rows) != 100
        or any(sum(row["kind"] == k for row in rows) != 10 for k in FAMILIES)
        or len({(row["document_sha256"], row["question"]) for row in rows}) != 100
    ):
        raise ValueError("Incomplete corpus")
    if variant:
        extra = [measure(tok, *case, variant=True) for case in cases(fresh=True)]
        if (
            len(extra) != 30
            or len({(r["document_sha256"], r["question"]) for r in rows + extra}) != 130
        ):
            raise ValueError("Incomplete new cases")
        rows.extend(extra)
        save()

    def all_cases():
        yield from cases()
        if variant:
            yield from cases(fresh=True)

    with connect(args) as client:
        warm = lookup(12, 6)
        if client.ask(*warm[:2], True, 24, 120)["answer"] != warm[2]:
            raise ValueError("Warmup failed")
        for i, (row, case) in enumerate(zip(rows, all_cases(), strict=True)):
            kind, doc, q, a, _ = case
            if (kind, digest(doc), q, a) != (
                row["kind"],
                row["document_sha256"],
                row["question"],
                row["expected"],
            ):
                raise ValueError("Fixture changed")
            if row["skip"] is None:
                key = (row["document_sha256"], q, row["selected_sha256"])
                if i < 100 and key in reuse:
                    result = reuse[key]
                    row["reused"] = True
                elif variant:
                    started = time.perf_counter()
                    selected = probe(doc, q)
                    prep = time.perf_counter() - started
                    result = client.ask(selected, q, True, 24, 120, matched_header=True)
                    result.update(full=False, route_s=prep)
                    for field in ("first_text_s", "prepare_client_s", "total_client_s"):
                        result[field] += prep
                else:
                    result = client.ask(doc, q, False, 24, 120, matched_header=True)
                row["result"] = result
                if result["fallback"] or result["prompt_sha256"] != row["selected_sha256"]:
                    raise ValueError("Selector changed")
                row["correct"] = result["answer"] == a
            save()
            print(i, kind, row["skip"] or row["correct"], flush=True)
    if not any("result" in r for r in rows):
        raise ValueError("No generation")


def run(args):
    with args.output.open("x"):
        pass
    report = {"status": "running", "model": args.model.name, "rows": []}

    def save():
        tmp = args.output.with_suffix(".partial")
        tmp.write_text(json.dumps(report, indent=2, ensure_ascii=False, allow_nan=False))
        tmp.replace(args.output)

    try:
        save()
        args.timeout = 120
        evaluate(args, report, save)
        report["status"] = "complete"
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
    parser.add_argument(
        "--baseline",
        type=Path,
        help="Probe the alternative selector with a complete original run and 30 new controls",
    )
    run(parser.parse_args())
