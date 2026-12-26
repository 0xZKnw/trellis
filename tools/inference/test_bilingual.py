"""No GPU, temporary mock engines only."""

import io
import json
import math
from contextlib import redirect_stdout
from itertools import product
from unittest import TestCase

import bilingual as b
from test_bench_media import MediaFixture


class Scoring(TestCase):
    def test_orders(self):
        names, texts = b.corpus()
        for layout in ("mixed", "grouped"):
            self.assertCountEqual(
                [
                    k
                    for group, keys in b.plan(names, texts)
                    if group == layout
                    for k in keys
                ],
                texts.keys(),
            )
        self.assertEqual(len(texts), 96)

    def test_ranks_and_ties(self):
        for size in range(1, 7):
            for values in product((-1.0, 0.0, 1.0), repeat=size):
                for i, x in enumerate(values):
                    self.assertEqual(
                        b.rank(list(values), i), size - sorted(values).index(x)
                    )

    def test_all_rank_counts_and_positions(self):
        # Exhaust the counts of greater, equal and lower scores at every
        # target position through the full number of documents in one task.
        for n in range(1, 17):
            for high in range(n):
                for tied in range(n - high):
                    scores = (
                        [1.0] * high + [-1.0] * (n - high - tied - 1) + [0.0] * tied
                    )
                    for i in range(n):
                        sample = scores[:i] + [0.0] + scores[i:]
                        self.assertEqual(b.rank(sample, i), high + tied + 1)

    def test_threshold(self):
        self.assertTrue(b.passed(True, 0.99999, 0, 0))
        self.assertFalse(b.passed(True, math.nextafter(0.99999, 0), 0, 0))
        self.assertFalse(b.passed(True, 1.0, 1, 0))
        self.assertFalse(b.passed(True, 1.0, 0, 1))
        self.assertFalse(b.passed(False, 1.0, 0, 0))

    def test_close_reversal(self):
        names, texts = b.corpus()
        vecs = {k: [0.0, 0.0, 1.0] for k in texts}
        vecs["fr/q/orchard"] = [1.0, 0.0, 0.0]
        vecs["fr/short/orchard"] = [1.0, 0.0, 0.0]
        vecs["fr/short/pruning"] = [math.cos(0.001), math.sin(0.001), 0.0]
        counts: list[int] = []
        ref = (counts, {"grouped": vecs, "mixed": vecs})
        other = vecs.copy()
        other["fr/short/orchard"] = [math.cos(0.002), math.sin(0.002), 0.0]
        row = b.score(names, texts, ref, ([], {"grouped": vecs, "mixed": other}))
        self.assertEqual(row["changed_tops"], 1)
        self.assertEqual(row["changed_ranks"], 1)
        self.assertGreater(row["cosine"]["minimum"], b.LIMIT)
        self.assertFalse(row["valid"])


class Integration(MediaFixture):
    def exercise(self, mode):
        names, texts = b.corpus()
        (self.model / "config.json").write_text('{"hidden_size":16}')
        lookup = {v: names.index(k.split("/")[-1]) for k, v in texts.items()}
        code = (
            "idx="
            + ascii(lookup)
            + "\n"
            + """
import os,json,sys
assert os.path.basename(os.environ['HOME'])=='home'
assert ('--registry' in sys.argv)==(mode=='rust')
def emit(**event): print(json.dumps(event),flush=True)
emit(type="ready",context_limit=512,backend="metal",mlx_enabled=False,
     chat_supported=False,embeddings_supported=True,embedding_dimensions=16)
for line in sys.stdin:
    obj=json.loads(line)
    if obj["type"]=="shutdown": break
    assert obj["type"]=="embed" and obj["truncate"] is False
    texts=obj["input"]
    data=[[int(k==idx[text]) for k in range(16)] for text in texts]
    if mode=='bad' and len(texts)==1: data[0].reverse()
    total=sum(len(t.split()) for t in texts)+int(mode=='count')
    emit(type="embeddings",request_id=obj["request_id"]+"!"*(mode=="id"),
         data=data,prompt_tokens=total)
"""
        )
        args = self.args + self.engine("rust", code) + self.engine(mode, code)
        with redirect_stdout(io.StringIO()):
            b.main(args)

    def test_good(self):
        self.exercise("good")
        rows = [json.loads(line) for line in self.output.read_text().splitlines()]
        self.assertEqual(len(rows), 2)
        for row in rows:
            self.assertTrue(row["valid"])
            self.assertEqual(row["top1"], 256)
            self.assertEqual(row["cosine"]["n"], 192)
            self.assertEqual(len(row["prompt_tokens"]), 13)

    def test_drift(self):
        with self.assertRaises(b.qb.DivergenceError):
            self.exercise("bad")

    def test_count(self):
        with self.assertRaises(b.qb.DivergenceError):
            self.exercise("count")

    def test_wrong_id(self):
        with self.assertRaises(b.qb.ProtocolError):
            self.exercise("id")
