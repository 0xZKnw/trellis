"""Paired retrieval experiment with separate, sequential embedding and Qwen processes."""

from __future__ import annotations

import argparse
import hashlib
import json
import random
import re
import signal
import tempfile
import time
from pathlib import Path
from threading import Timer

import numpy as np

from benchmarks.eval_prompt_selection import connect, lookup
from benchmarks.prompt_selection import select

MODES = ("full", "lexical", "semantic", "adaptive")
GLOBAL = re.compile(r"\b(tous|toutes|total|ensemble|all|every|combien|résume)\b", re.IGNORECASE)


def cases(*, holdout=False):
    rng = random.Random(251299 if holdout else 98125)
    ids = rng.sample(range(1000, 9900), 64)
    values = rng.sample(range(10000, 99999), 64)
    rows = [f"Dossier {key} : référence {v}." for key, v in zip(ids, values, strict=True)]

    def render(records):
        if not holdout:
            return "\n".join(records)
        return "\n".join(random.Random(251300).sample(records, len(records)))

    doc = render(rows)
    for i in range(1, 64, 6):
        yield "id", doc, f"Référence du dossier {ids[i]} ? Chiffres seuls.", str(values[i])
    for i in range(8):
        ix = (56 + i, 23 - i, i)
        names = ", ".join(str(ids[j]) for j in ix)
        yield (
            "multi",
            doc,
            f"Références des dossiers {names} dans cet ordre ? Format 12345/67890/12345.",
            "/".join(str(values[j]) for j in ix),
        )
    linked = rows.copy()
    for i in range(6):
        linked[7 + i] = f"Le contrat A{400 + i} appartient à la division Z{201 + i}."
        linked[48 - i] = f"La division Z{201 + i} a pour dossier {ids[30 + i]}."
    for i in range(6):
        yield (
            "link",
            render(linked),
            f"Référence du dossier du contrat A{400 + i} ? Chiffres seuls.",
            str(values[30 + i]),
        )
    for i in range(5):
        new = values[60 - i] + 1
        yield (
            "recent",
            doc + f"\nRectification du dossier {ids[3 + i]} : la référence devient {new}.",
            f"Référence finale du dossier {ids[3 + i]} ? Chiffres seuls.",
            str(new),
        )
    pairs = [
        ("Emergency room for injured patients", "Où soigner une fracture"),
        ("Bicycle repair workshop", "Où faire réparer mon vélo"),
        ("Passport renewal office", "Où refaire mon passeport"),
        ("Childcare for infants", "Où faire garder mon bébé"),
        ("Lost and found", "Où rapporter un portefeuille trouvé"),
        ("Public library and book loans", "Où emprunter un roman"),
        ("Train ticket counter", "Où acheter un billet de train"),
        ("Pet vaccination clinic", "Où vacciner mon chien"),
        ("Car charging stations", "Où recharger une voiture électrique"),
        ("Fresh bread bakery", "Où trouver une baguette de pain"),
    ]
    if holdout:
        pairs = [
            ("Swimming pool", "Où faire quelques longueurs dans l'eau"),
            ("Dental surgery", "Où me faire soigner une carie"),
            ("Taxi pickup", "Où prendre un taxi"),
            ("Flower shop", "Où acheter un bouquet de roses"),
            ("Cinema", "Où voir un film"),
            ("Pharmacy", "Où acheter des médicaments"),
            ("Music school", "Où apprendre le piano"),
            ("Photo booth", "Où faire des photos d’identité"),
            ("Dry cleaning", "Où faire nettoyer un costume"),
            ("Post office", "Où envoyer un colis"),
        ]
    places = rows.copy()
    for i, (name, _) in enumerate(pairs):
        places[6 * i] = f"{name} — building {ids[i]}."
    for i, (_, query) in enumerate(pairs):
        yield "translation", render(places), query + " ? Numéro de bâtiment seul.", str(ids[i])
    for n in range(2, 6):
        active = rng.sample(range(64), n)
        marked = [row + (" Urgent." if i in active else "") for i, row in enumerate(rows)]
        yield (
            "global",
            render(marked),
            "Combien de dossiers portent la mention Urgent au total ? Chiffres seuls.",
            str(n),
        )
    notes = [
        (
            61,
            [
                ("What precision is used by the unquantized vision tower? Acronym only.", "BF16"),
                ("Which number appeared in the synthetic pictures? Digits only.", "42"),
                ("Which Desktop version bundles the runtime? Version only.", "2.5.17"),
            ],
        ),
        (
            63,
            [
                (
                    "Which tokenizer file was missing after download? Filename only.",
                    "tokenizer.json",
                ),
                ("How many hub tests passed? Digits only.", "47"),
                ("What is the pull request number? Digits only.", "275"),
            ],
        ),
    ]
    if holdout:
        notes = [
            (
                62,
                [
                    ("Which Desktop release pairs with this engine? Version only.", "2.5.18"),
                    ("Which chip powered the server test? Chip code only.", "M5"),
                    (
                        "Which engine version is functionally identical to 2.0.62? Version only.",
                        "2.0.61",
                    ),
                ],
            ),
            (
                64,
                [
                    ("How many prompt tokens were in the bridge smoke test? Digits only.", "33"),
                    ("How many tokens did it generate? Digits only.", "64"),
                    ("Which bridge protocol number does runtime-info report? Digits only.", "1"),
                ],
            ),
        ]
    for version, questions in notes:
        note = (
            Path(__file__).resolve().parents[1]
            / f"docs/releases/engine/release-engine-v2.0.{version}.md"
        )
        for q, a in questions:
            yield "notes", note.read_text(), q, a


def validate(data, count: int):
    x = np.asarray(data, dtype=np.float32)
    if (
        count <= 0
        or x.shape != (count, 1024)
        or not np.isfinite(x).all()
        or not np.allclose(np.linalg.norm(x, axis=1), 1, rtol=0, atol=1e-3)
    ):
        raise ValueError("Invalid embedding batch")
    return x


def embed(client, texts):
    client.count += 1
    request = str(client.count)
    guard = Timer(60, client.process.kill)
    guard.start()
    try:
        client.process.stdin.write(
            json.dumps({"type": "embed", "input": texts, "request_id": request, "truncate": False})
            + "\n"
        )
        client.process.stdin.flush()
        event = client.event(time.monotonic() + 60)
    finally:
        guard.cancel()
        guard.join()
    if (
        event.get("type") != "embeddings"
        or event.get("request_id") != request
        or type(event.get("prompt_tokens")) is not int
        or event["prompt_tokens"] <= 0
    ):
        raise ValueError(f"Embedding error: {event.get('message')}")
    return validate(event["data"], len(texts))


def rank(path, doc, vector):
    lines = doc.splitlines(keepends=True)
    offsets = [i for i, line in enumerate(lines) if line.strip()]
    with np.load(path, allow_pickle=False) as archive:
        if archive["text"].item() != doc:
            raise ValueError("Stale index")
        scores = validate(archive["vectors"], len(offsets)) @ validate(vector, 1)[0]
    return [offsets[i] for i in np.argsort(-scores, kind="stable")[:3]]


def excerpt(doc, hits):
    lines = doc.splitlines(keepends=True)
    out = []
    prev = -1
    for i in sorted(set(hits)):
        if not 0 <= i < len(lines):
            raise ValueError("Invalid line")
        if i > prev + 1:
            out.append("[…]\n")
        out.append(lines[i])
        prev = i
    if prev < len(lines) - 1:
        out.append("[…]\n")
    return "".join(out) if out else doc


def route(mode, doc, q, fetch):
    if mode == "guarded":
        if GLOBAL.search(q) or doc.lstrip().startswith("#"):
            return doc
        lexical = select(doc, q)
        if lexical == doc:
            return excerpt(doc, fetch())
        # Ignore the example answer format when counting identifiers.
        request = q.partition("?")[0]
        if len(set(re.findall(r"\b[0-9]{3,}\b", request))) < 2:
            return lexical
        mode = "adaptive"
    if mode == "full" or (mode == "adaptive" and GLOBAL.search(q)):
        return doc
    if mode == "lexical":
        return select(doc, q)
    if mode == "semantic":
        return excerpt(doc, fetch())
    if mode != "adaptive":
        raise ValueError("Unknown selector")
    lines = doc.splitlines(keepends=True)
    if len(lines) < 16:
        return doc
    lex = select(doc, q)
    recent = "".join(lines[-2:])
    if lex != doc:
        # Regenerate offsets by exact line identity, retaining duplicate evidence.
        selected = set(lex.splitlines(keepends=True))
        hits = [i for i, line in enumerate(lines) if line in selected]
    else:
        hits = fetch()
    candidate = excerpt(doc, [*hits, len(lines) - 2, len(lines) - 1])
    return candidate if candidate.endswith(recent) and len(candidate) * 2 <= len(doc) else doc


def session(args, model):
    return connect(argparse.Namespace(binary=args.binary, model=model, timeout=120))


def matrix(args, data, folder, save):
    tasks = list(cases(holdout=args.holdout))
    modes = data["modes"]
    if (
        len(tasks) != 50
        or len(set(tasks)) != 50
        or any(
            not a or kind != "global" and not all(part in doc for part in a.split("/"))
            for kind, doc, q, a in tasks
        )
    ):
        raise ValueError("Check fixtures")
    indexes = {}
    vectors = []
    with session(args, args.encoder) as client:
        sample = embed(
            client,
            [
                "query: Où trouver un médecin ?",
                "document: Medical clinic and doctors",
                "document: Buses and trains",
                "document: Medical clinic and doctors",
            ],
        )
        if (
            not np.allclose(sample[1], sample[3], rtol=0, atol=1e-5)
            or sample[0] @ sample[1] <= sample[0] @ sample[2]
        ):
            raise ValueError("Embedding contrast failed")
        for kind, doc, q, a in tasks:
            key = hashlib.sha256(doc.encode()).hexdigest()
            if key not in indexes:
                started = time.perf_counter()
                lines = ["document: " + line for line in doc.splitlines() if line.strip()]
                emb = embed(client, lines)
                path = folder / (key + ".npz")
                np.savez(path, text=doc, vectors=emb)
                indexes[key] = time.perf_counter() - started
            started = time.perf_counter()
            vector = embed(client, ["query: " + q])
            vectors.append((key, vector, time.perf_counter() - started))
    data["index_s"] = indexes
    save()
    with session(args, args.model) as client:
        warm = lookup(12, 6)
        if client.ask(*warm[:2], True, 24, 120)["answer"] != warm[2]:
            raise ValueError("Warmup failed")
        for i, ((kind, doc, q, a), (key, vec, query_time)) in enumerate(
            zip(tasks, vectors, strict=True)
        ):
            record = {"kind": kind, "document": key, "question": q, "expected": a, "modes": {}}
            data["rows"].append(record)
            cache = {}
            for mode in modes[i % len(modes) :] + modes[: i % len(modes)]:
                calls: list[bool] = []

                def fetch(calls=calls, key=key, doc=doc, vec=vec):
                    calls.append(True)
                    return rank(folder / (key + ".npz"), doc, vec)

                started = time.perf_counter()
                evidence = route(mode, doc, q, fetch)
                prep = time.perf_counter() - started
                if evidence not in cache:
                    cache[evidence] = (
                        mode,
                        client.ask(evidence, q, True, 24, 120, matched_header=True),
                    )
                origin, row = cache[evidence]
                duration = prep + row["first_text_s"] + (query_time if calls else 0)
                record["modes"][mode] = dict(
                    row,
                    full=evidence == doc,
                    fallback=mode != "full" and evidence == doc,
                    source=origin,
                    route_s=prep,
                    query_s=query_time if calls else 0,
                    estimated_s=duration,
                    correct=row["answer"] == a,
                )
            save()
            print(i + 1, kind, [int(record["modes"][k]["correct"]) for k in modes], flush=True)


def run(args):
    with args.output.open("x"):
        pass
    data = {
        "status": "running",
        "model": args.model.name,
        "encoder": args.encoder.name,
        "modes": ("full", "guarded") if args.holdout else MODES,
        "rows": [],
    }

    def save():
        tmp = args.output.with_suffix(".partial")
        tmp.write_text(json.dumps(data, allow_nan=False, indent=2, ensure_ascii=False))
        tmp.replace(args.output)

    try:
        save()
        data["binary"] = hashlib.sha256(args.binary.read_bytes()).hexdigest()
        with tempfile.TemporaryDirectory() as name:
            matrix(args, data, Path(name), save)
        if len(data["rows"]) != 50 or any(
            set(row["modes"]) != set(data["modes"]) for row in data["rows"]
        ):
            raise ValueError("Incomplete matrix")
        data["status"] = "complete"
    except BaseException as exc:
        data.update(status="failed", error=repr(exc))
        raise
    finally:
        save()


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, signal.default_int_handler)
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("binary", "encoder", "model", "output"):
        parser.add_argument(name, type=Path)
    parser.add_argument(
        "--holdout",
        action="store_true",
        help="Compare the guarded policy with full on the second corpus",
    )
    run(parser.parse_args())
