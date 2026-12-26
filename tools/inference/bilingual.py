"""LFM2.5 embedding quality check. Run from the repository with PYTHONPATH=tools/inference.
Use the same lock, model, isolated setup, RSS limits and JSONL bridge as bench_media.
A single pass is strictly for quality. Do not compare its aggregate wall times.
"""

from __future__ import annotations

import argparse
import json
import math
import statistics
import time
from pathlib import Path

import bench_media as bm
import bench_trellis as bt
from models import qualify_bridge as qb

LIMIT = 0.99999
LANGS = ("fr", "en")


def document(lang: str, question: str, answer: str) -> str:
    if lang == "fr":
        return f"""Carnet de lecture — atelier du mercredi

{answer}

À la fin de la séance, un visiteur a posé la question suivante.
« {question} »

Dans leur première version, les participants avaient mélangé la réponse avec une anecdote. Ils ont relu le passage et se sont mis d’accord pour conserver l’idée principale en tête de page. Voici ce que la personne chargée du compte rendu a inscrit dans son carnet.

{answer}

En petit groupe, reformulez l’information avec vos propres mots. Si vous avez des doutes, revenez à la question de départ. Relevez les termes qui permettent de distinguer ce cas d’un exemple voisin, puis échangez vos notes avec une autre table. Il reste dix minutes avant la mise en commun des résultats.

Texte retenu pour la fiche finale
{answer}"""
    return f"""Reading journal — Wednesday workshop

{answer}

At the end of the session a visitor raised a question.
“{question}”

In their first version, the participants had mixed the answer with an anecdote. After rereading the passage, they agreed to keep the main point at the top of the page. Here is what the person taking notes wrote down.

{answer}

In small groups, explain the information in your own words. When in doubt, look back at the original question. Pick out the terms that distinguish this example from a similar one and exchange notes with the next table. You have ten minutes left before the class comes together to discuss the results.

Text chosen for the final card
{answer}"""


def corpus():
    names, texts = [], {}
    for line in (
        Path(__file__)
        .with_name("fixtures")
        .joinpath("embedding_topics.tsv")
        .read_text(encoding="utf-8")
        .splitlines()
    ):
        name, fq, fd, eq, ed = line.split("\t")
        names.append(name)
        for lang, q, d in (("fr", fq, fd), ("en", eq, ed)):
            texts[f"{lang}/q/{name}"] = q
            texts[f"{lang}/short/{name}"] = d
            texts[f"{lang}/long/{name}"] = document(lang, q, d)
    if len(set(names)) != 16 or len(set(texts.values())) != 96:
        raise ValueError("invalid or duplicate topic")
    return names, texts


def plan(names, texts):
    for lang in LANGS:
        for role in ("q", "short", "long"):
            yield "grouped", [f"{lang}/{role}/{n}" for n in names]
    mixed = sorted(texts, key=bt.digest)
    for size in (1, 4, 8, 15, 17, 19, 32):
        yield "mixed", mixed[:size]
        mixed = mixed[size:]
    if mixed:
        raise ValueError("batch plan fails to cover corpus")


def distribution(values):
    seq = sorted(values)
    return {
        "n": len(seq),
        "minimum": seq[0],
        "p05": seq[math.ceil(0.05 * len(seq)) - 1],
        "median": statistics.median(seq),
        "p95": seq[math.ceil(0.95 * len(seq)) - 1],
        "maximum": seq[-1],
    }


def rank(scores: list[float], index: int) -> int:
    """One-based rank counting every tie against the expected result.
    pre: 0 <= index < len(scores) <= 16
    pre: all(-1 <= v <= 1 for v in scores)
    post: 1 <= __return__ <= len(scores)
    post: (__return__ == 1) == all(scores[index] > v for i, v in enumerate(scores) if i != index)
    """
    return sum(s >= scores[index] for s in scores)


def passed(
    tokens_equal: bool, minimum: float, changed_tops: int, changed_ranks: int
) -> bool:
    """
    pre: -1.001 <= minimum <= 1.001
    pre: 0 <= changed_tops <= 256 and 0 <= changed_ranks <= 256
    post: not __return__ or (tokens_equal and minimum >= 0.99999)
    post: not __return__ or changed_tops + changed_ranks == 0
    post: __return__ or not tokens_equal or minimum < 0.99999 or changed_tops + changed_ranks > 0
    """
    return (
        tokens_equal and minimum >= LIMIT and changed_tops == 0 and changed_ranks == 0
    )


def score(names, texts, reference, current):
    reference_counts, ref = reference
    counts, cand = current
    errors, changes, relative, tasks = [], [], {}, {}
    strata: dict[str, list[float]] = {}
    same_packing = []
    top_changes = rank_changes = 0
    for layout in ("grouped", "mixed"):
        for key in texts:
            a = ref[layout][key]
            b = cand[layout][key]
            value = bm.cosine(a, b)
            relative[layout + "/" + key] = value
            group = layout + "/" + key.rsplit("/", 1)[0]
            strata.setdefault(group, []).append(value)
            if value < LIMIT:
                errors.append({"layout": layout, "key": key, "cosine": value})
            if layout == "mixed":
                same_packing.append(bm.cosine(cand["grouped"][key], b))
        for qlang in LANGS:
            for dlang in LANGS:
                for size in ("short", "long"):
                    task = f"{layout}/{qlang}-{dlang}/{size}"
                    reference_ranks, ranks, overlap = [], [], []
                    deltas: list[float] = []
                    for i, name in enumerate(names):
                        a, b = (
                            [
                                bm.cosine(
                                    vecs[qlang + "/q/" + name],
                                    vecs[f"{dlang}/{size}/{n}"],
                                )
                                for n in names
                            ]
                            for vecs in (ref[layout], cand[layout])
                        )
                        ra, rb = rank(a, i), rank(b, i)
                        reference_ranks.append(ra)
                        ranks.append(rb)
                        first = [names[j] for j, v in enumerate(a) if v == max(a)]
                        second = [names[j] for j, v in enumerate(b) if v == max(b)]
                        top_changes += first != second
                        rank_changes += ra != rb
                        if first != second or ra != rb:
                            changes.append(
                                {
                                    "task": task,
                                    "query": name,
                                    "rust_top1": first,
                                    "top1": second,
                                    "rust_rank": ra,
                                    "rank": rb,
                                    "rust_margin": max(a) - sorted(a)[-2],
                                }
                            )
                        order_a, order_b = (
                            sorted(range(len(names)), key=xs.__getitem__, reverse=True)
                            for xs in (a, b)
                        )
                        overlap.append(
                            len(set(order_a[:5]).intersection(order_b[:5])) / 5
                        )
                        deltas.extend(abs(x - y) for x, y in zip(a, b))
                    tasks[task] = {
                        "rust_ranks": reference_ranks,
                        "ranks": ranks,
                        "top1": ranks.count(1),
                        "rust_top1": reference_ranks.count(1),
                        "mrr": statistics.mean(1 / r for r in ranks),
                        "top5_overlap": statistics.mean(overlap),
                        "abs_score_error": distribution(deltas),
                    }
    all_cos = distribution(relative.values())
    top1 = sum(t["top1"] for t in tasks.values())
    return {
        "cosine": all_cos,
        "min_key": min(relative, key=relative.__getitem__),
        "below_limit": errors,
        "cosine_by_group": {key: distribution(vals) for key, vals in strata.items()},
        "within_arm_layout_cosine": distribution(same_packing),
        "tasks": tasks,
        "top1": top1,
        "decisions": len(names) * len(tasks),
        "changed_tops": top_changes,
        "changed_ranks": rank_changes,
        "changes": changes,
        "tokens_equal": reference_counts == counts,
        "prompt_tokens": counts,
        "per_vector": relative,
        "valid": passed(
            reference_counts == counts, all_cos["minimum"], top_changes, rank_changes
        ),
    }


class Study:
    def __init__(self):
        self.reference = None

    def block(self, cfg, arm, root, common):
        names, texts = corpus()
        argv, env = bt.launch(cfg, arm, root)
        meter = bt.Meter(argv, env, arm.label, cfg.context_length)
        current: dict[str, dict[str, list[float]]] = {"grouped": {}, "mixed": {}}
        counts = []
        try:
            ready = meter.ready(cfg.timeout)
            if (
                ready.get("embeddings_supported") is not True
                or ready.get("chat_supported") is not False
                or ready.get("embedding_dimensions") != cfg.dimensions
                or (
                    not arm.rust
                    and (
                        ready.get("backend") != "metal"
                        or ready.get("mlx_enabled") is not False
                    )
                )
            ):
                raise qb.ProtocolError("unexpected embedding backend or dimensions")
            start = time.monotonic()
            for i, (layout, keys) in enumerate(plan(names, texts)):
                deadline = time.monotonic() + cfg.timeout
                meter.send_json(
                    {
                        "type": "embed",
                        "request_id": str(i),
                        "input": [texts[k] for k in keys],
                        "truncate": False,
                    },
                    deadline,
                )
                event = meter.next_event(deadline, "embed")
                count = event.get("prompt_tokens")
                if (
                    event.get("type") != "embeddings"
                    or event.get("request_id") != str(i)
                    or type(count) is not int
                    or not bm.token_count_ok(count, len(keys), cfg.context_length)
                ):
                    raise qb.ProtocolError(f"invalid embeddings for request {i}")
                counts.append(count)
                values = bm.normalized(event.get("data"), len(keys), cfg.dimensions)
                # normalized() already checks the batch length on Python 3.9 too.
                current[layout].update(zip(keys, values))
            wall_ms = round((time.monotonic() - start) * 1000, 3)
            meter.send_json(
                {"type": "shutdown", "request_id": "end"},
                time.monotonic() + cfg.timeout,
            )
            if meter.proc.wait(timeout=cfg.timeout) != 0:
                raise qb.ProtocolError("bridge shutdown failed")
        except qb.MemoryLimitError:
            qb.kill_process_tree(meter.proc, grace=0)
            raise
        finally:
            meter.close()
        if arm.rust:
            self.reference = counts, current
        if self.reference is None:
            raise ValueError("Rust reference must run first")
        result = score(names, texts, self.reference, (counts, current))
        print(
            arm.label,
            result["cosine"],
            "top1",
            result["top1"],
            "/",
            result["decisions"],
            "changed tops/ranks",
            result["changed_tops"],
            result["changed_ranks"],
            "valid",
            result["valid"],
            flush=True,
        )
        yield dict(
            phase="quality",
            case="bilingual",
            wall_ms=wall_ms,
            context=cfg.context_length,
            dimensions=cfg.dimensions,
            prompt_sha=bt.digest(json.dumps(texts)),
            vectors_sha=bt.digest(json.dumps(current)),
            **result,
        )


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__)
    bm.arguments(p)
    p.set_defaults(
        pairs=1, diagnose=True, family="embed", draft=None, context_length=512
    )
    cfg = p.parse_args(argv)
    if (
        cfg.cancel
        or cfg.pairs != 1
        or len(cfg.variant) < 2
        or cfg.variant[0][0] != "rust"
    ):
        p.error("use one pair, rust first, at least one candidate, no cancellation")
    cfg.dimensions = json.loads((cfg.model / "config.json").read_text())["hidden_size"]
    bm.run(cfg, Study().block)


if __name__ == "__main__":
    main()
