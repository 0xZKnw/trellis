"""Paired quality audit for the optional structured selector on long sources."""

from __future__ import annotations

import argparse
import hashlib
import itertools
import json
import random
import re
import signal
import time
from pathlib import Path

from benchmarks.context_long import cases, digest, in_range
from benchmarks.context_probe import probe, structured
from benchmarks.eval_prompt_selection import connect, lookup
from benchmarks.prompt_selection import prepare


def desktop_cases():
    rng = random.Random(131075)
    root = Path(__file__).resolve().parents[1] / "docs/releases/desktop"
    parts = [p.read_text() for p in sorted(root.glob("release-v*.md"))]
    corpus = "\n\n".join(parts)
    artifacts = re.findall(r"\.dmg`[^\n]*?([0-9,]+) bytes[^\n]*?([a-f0-9]{64})", corpus)
    candidates = [
        (int(size.replace(",", "")), sha) for size, sha in artifacts if corpus.count(sha) == 1
    ]
    pool = rng.sample(candidates, 20)
    for i in range(10):
        (a, x), (b, y) = pool[2 * i : 2 * i + 2]
        direction = "smaller" if i % 2 else "larger"
        q = f"Compare the DMGs with SHA-256 {x} and {y}. Size of the {direction} file in bytes? Digits only, no commas."
        yield "dmg", corpus, q, str(min(a, b) if i % 2 else max(a, b)), [x, y]
    for kind in ("many", "distinct", "chain", "change", "active"):
        for i in range(10):
            group = f"GX{4060 + i}"
            ids = [f"DR{x}" for x in rng.sample(range(10000, 99999), 20)]
            code, other = rng.sample(range(10000, 99999), 2)
            n = 3 + i % 5
            if kind == "chain":
                rows = [
                    f"Le contrat {group} relève du compte {ids[0]}.",
                    f"Le compte {ids[0]} dépend du bureau {ids[1]}.",
                    f"Le bureau {ids[1]} utilise le coffre {ids[2]}.",
                    f"Le coffre {ids[2]} a pour référence {code}.",
                ]
                q = f"Référence du coffre du contrat {group} ? Chiffres seuls."
                answer = code
            elif kind == "change":
                rows = [
                    f"Le projet {group} utilise la fiche {ids[0]} avec la valeur {other}.",
                    f"Correction de la fiche {ids[0]} : la valeur est désormais {code}.",
                ]
                q = f"Quelle est la dernière valeur du projet {group} ? Chiffres seuls."
                answer = code
            elif kind == "active":
                rows = [f"Le dossier {key} est actif dans le groupe {group}." for key in ids[:n]]
                revoked = rng.sample(ids[:n], 1 + i % 2)
                rows.extend(f"Le dossier {key} est désactivé définitivement." for key in revoked)
                q = f"Combien de dossiers sont encore actifs dans le groupe {group} ? Chiffres seuls."
                answer = n - len(revoked)
            else:
                answer = 9 + i if kind == "many" else n
                rows = [f"Dossier {key} affecté à la zone {group}." for key in ids[:answer]]
                if kind == "distinct":
                    rows.extend(rng.sample(rows, 2))
                    rng.shuffle(rows)
                q = f"Combien de dossiers {'distincts ' if kind == 'distinct' else ''}sont affectés à la zone {group} ? Chiffres seuls."
            source = parts.copy()
            positions = sorted(rng.sample(range(len(parts) + 1), len(rows)))
            for pos, row in reversed(list(zip(positions, rows, strict=True))):
                source.insert(pos, row)
            yield kind, "\n\n".join(source), q, str(answer), rows


def state_cases(*, confirm=False):
    """Ten previous state cases, then thirty new event streams."""
    for case in desktop_cases():
        if case[0] == "active":
            yield case
    root = Path(__file__).resolve().parents[1] / "docs/releases/desktop"
    parts = [p.read_text() for p in sorted(root.glob("release-v*.md"))]
    if confirm:
        yield from state_events(parts, False)
        yield from state_events(parts, True)
    else:
        yield from state_events(parts, False)


def state_events(parts, confirmation):
    rng = random.Random(34129 if confirmation else 34128)
    for i in range(30):
        group = f"TZ{(8124 if confirmation else 7124) + i}"
        english = i % 2 == 1
        ids = [f"PT{x}" for x in rng.sample(range(10000, 99999), 3 + i % 7)]
        cancelled = rng.sample(ids, len(ids) if i % 10 == 0 else rng.randint(2, len(ids)))
        restored = (
            set(rng.sample(cancelled, rng.randint(1, len(cancelled)))) if i % 3 == 2 else set()
        )
        events = []
        for key in ids:
            history = [
                f"Case {key} is active in group {group}."
                if english
                else f"Le dossier {key} est actif dans le groupe {group}."
            ]
            if key in cancelled:
                history.append(
                    f"Case {key} is inactive." if english else f"Le dossier {key} est désactivé."
                )
            if key in restored:
                history.append(
                    f"Case {key} is active again." if english else f"Le dossier {key} est réactivé."
                )
            events.append(history)
        rows = []
        while events:
            history = rng.choice(events)
            rows.append(history.pop(0))
            if not history:
                events.remove(history)
        source = parts.copy()
        for pos, row in zip(
            sorted(rng.sample(range(len(parts) + 1), len(rows)), reverse=True),
            reversed(rows),
            strict=True,
        ):
            source.insert(pos, row)
        question = (
            f"How many cases are still active in group {group}? Digits only."
            if english
            else f"Combien de dossiers sont encore actifs dans le groupe {group} ? Chiffres seuls."
        )
        answer = len(ids) - len(cancelled) + len(restored)
        if confirmation and i % 4 in {1, 2}:
            question = (
                f"How many cases are now inactive in group {group}? Digits only."
                if english
                else f"Combien de dossiers sont maintenant inactifs dans le groupe {group} ? Chiffres seuls."
            )
            answer = len(ids) - answer
        yield (
            "state_en" if english else "state_fr",
            "\n\n".join(source),
            question,
            str(answer),
            rows,
        )


def state_control(doc, q):
    return structured(doc, q, group_states=False)


def control(doc, q):
    evidence = probe(doc, q)
    return prepare(evidence, q, full=True, matched_header=True)[0], evidence == doc


def old_results(path, report):
    if path is None:
        return []
    raw = json.loads(path.read_text())
    if (
        raw.get("status") != "complete"
        or not raw.get("variant")
        or len(raw["rows"]) != 130
        or any(raw[k] != report[k] for k in ("binary_sha256", "model", "tokenizer_sha256"))
    ):
        raise ValueError("Invalid U2 baseline")
    return raw["rows"]


def evaluate(args, report, save):
    from tokenizers import Tokenizer

    tok_path = args.model / "tokenizer.json"
    tok = Tokenizer.from_file(str(tok_path))
    tok.no_truncation()
    tok.no_padding()

    def count(s):
        return len(tok.encode(s, add_special_tokens=False).ids)

    report.update(
        binary_sha256=hashlib.sha256(args.binary.read_bytes()).hexdigest(),
        tokenizer_sha256=hashlib.sha256(tok_path.read_bytes()).hexdigest(),
    )
    old = old_results(args.replay, report)
    state_reference = []
    confirm = False
    if args.states:
        baseline = json.loads(args.states.read_text())
        if (
            baseline.get("status") != "complete"
            or baseline.get("replay")
            or len(baseline["rows"]) not in (40, 60)
            or any(baseline[k] != report[k] for k in ("binary_sha256", "model", "tokenizer_sha256"))
        ):
            raise ValueError("Invalid state control")
        confirm = len(baseline["rows"]) == 40
        if confirm:
            state_reference = baseline["rows"]
        else:
            state_reference = [r for r in baseline["rows"] if r["kind"] == "active"]
        if len(state_reference) != (40 if confirm else 10):
            raise ValueError("Incomplete state control")
    previous = []
    if args.previous:
        data = json.loads(args.previous.read_text())
        if (
            not old
            or data.get("status") != "complete"
            or not data.get("replay")
            or len(data["rows"]) != len(old)
            or any(data[k] != report[k] for k in ("binary_sha256", "model", "tokenizer_sha256"))
        ):
            raise ValueError("Invalid previous replay")
        previous = data["rows"]

    def tasks():
        if args.states:
            return state_cases(confirm=confirm)
        return itertools.chain(cases(), cases(fresh=True)) if old else desktop_cases()

    rows = report["rows"]
    for i, (kind, doc, q, a, proof) in enumerate(tasks()):
        key = digest(doc)
        size = old[i]["source_tokens"] if old else count(doc)
        if (
            not in_range(size, size + count(q) + 64)
            or not proof
            or not a
            or not all(item in doc for item in proof)
        ):
            raise ValueError("Invalid source or oracle")
        row = {
            "kind": kind,
            "question": q,
            "expected": a,
            "document_sha256": key,
            "source_tokens": size,
        }
        for name, render in [
            ("control", state_control if args.states else control),
            ("candidate", structured),
        ]:
            text, fallback = render(doc, q)
            tokens = count(text) if not fallback else None
            reason = (
                "fallback"
                if fallback
                else ("budget" if tokens is not None and tokens > 4096 else None)
            )
            entry = {
                "hash": digest(text),
                "skip": reason,
                "tokens": tokens,
                "support": all(item in text.split("\n\nQuestion : ")[0] for item in proof),
            }
            row[name] = entry
        if i < len(state_reference):
            earlier = state_reference[i]
            result = earlier["control" if confirm else "candidate"]["result"]
            if (
                not result["answer"]
                or earlier["document_sha256"] != key
                or earlier["question"] != q
                or earlier["expected"] != a
                or row["control"]["hash"] != result["prompt_sha256"]
            ):
                raise ValueError("State prompt changed")
            row["control"].update(result=result, reused=True)
        if old:
            prev = old[i]
            if (
                any(prev[k] != row[k] for k in ("kind", "document_sha256", "question", "expected"))
                or prev["result"]["prompt_sha256"] != row["control"]["hash"]
                or not prev["result"]["answer"]
                or row["control"]["skip"]
            ):
                raise ValueError("Changed U2 input")
            row["control"]["result"] = prev["result"]
            if previous and row["control"]["hash"] != row["candidate"]["hash"]:
                prior = previous[i]
                candidate = prior["candidate"]
                if (
                    prior["document_sha256"] == key
                    and prior["question"] == q
                    and not candidate["skip"]
                    and candidate["hash"] == row["candidate"]["hash"]
                    and candidate["result"]["answer"]
                ):
                    row["candidate"].update(
                        result=candidate["result"], reused=True, from_previous=True
                    )
        rows.append(row)
        if len(rows) % 10 == 0:
            save()
    expected = 130 if old else (70 if confirm else (40 if args.states else 60))
    if (
        len(rows) != expected
        or len({(r["document_sha256"], r["question"]) for r in rows}) != expected
    ):
        raise ValueError("Incomplete cases")
    with connect(args) as client:
        warm = lookup(12, 6)
        if client.ask(*warm[:2], True, 24, 120)["answer"] != warm[2]:
            raise ValueError("Warmup failed")
        for i, (row, (_, doc, q, a, _)) in enumerate(zip(rows, tasks(), strict=True)):
            if (digest(doc), q, a) != (row["document_sha256"], row["question"], row["expected"]):
                raise ValueError("Changed input")
            order = ("control", "candidate") if old or not i % 2 else ("candidate", "control")
            cache: dict[str, dict] = {}
            for name in order:
                item = row[name]
                if item["skip"]:
                    continue
                if "result" in item:
                    result = item["result"]
                elif item["hash"] in cache:
                    result = cache[item["hash"]]
                    item["reused"] = True
                elif name == "candidate" or args.states:
                    result = client.ask(
                        doc,
                        q,
                        False,
                        24,
                        120,
                        structured_mode=True,
                        group_states=name == "candidate",
                    )
                else:
                    start = time.perf_counter()
                    selected = probe(doc, q)
                    prep = time.perf_counter() - start
                    result = client.ask(selected, q, True, 24, 120, matched_header=True)
                    result["full"] = False
                    for field in ("first_text_s", "prepare_client_s", "total_client_s"):
                        result[field] += prep
                if result["prompt_sha256"] != item["hash"] or result["fallback"]:
                    raise ValueError("Prompt mismatch")
                item["result"] = result
                item["correct"] = result["answer"] == a
                cache[item["hash"]] = result
            save()
            print(
                i,
                row["kind"],
                row["control"].get("correct"),
                row["candidate"].get("correct"),
                flush=True,
            )
    if not any("result" in r["candidate"] and not r["candidate"].get("reused") for r in rows):
        raise ValueError("No candidate generations")


def run(args):
    with args.output.open("x"):
        pass
    report = {
        "status": "running",
        "model": args.model.name,
        "rows": [],
        "replay": bool(args.replay),
    }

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
    options = parser.add_mutually_exclusive_group()
    options.add_argument(
        "--states", type=Path, help="Compare status histories against an earlier Desktop evaluation"
    )
    options.add_argument(
        "--replay", type=Path, help="Use a complete U2 probe report instead of new paired cases"
    )
    parser.add_argument(
        "--previous", type=Path, help="Reuse unchanged candidate prompts from a prior replay"
    )
    run(parser.parse_args())
