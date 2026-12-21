"""Oracles for paired context retrieval, including corrupt and interrupted bridges."""

import io
import json
from pathlib import Path
from types import SimpleNamespace

import numpy as np
import pytest

from benchmarks import context_matrix as lab
from benchmarks.prompt_selection import prepare


def test_corpus_and_matching():
    cases = list(lab.cases())
    assert len(set(cases)) == len(cases) == 50
    for kind, doc, q, a in cases:
        assert (
            prepare(doc, q, full=True, matched_header=True)[0].splitlines()[0]
            == prepare(doc, q, full=False)[0].splitlines()[0]
        )
        if kind == "global":
            assert doc.count(" Urgent.") == int(a)
            assert lab.route("adaptive", doc, q, None) == doc
        else:
            assert all(value in doc for value in a.split("/"))
        if kind in {"id", "multi", "link", "recent"}:
            excerpt = lab.route("adaptive", doc, q, None)
            assert len(excerpt) < len(doc)
            assert all(value in excerpt for value in a.split("/"))
            assert excerpt.endswith("\n".join(doc.splitlines()[-2:]))


def test_archive_and_routing(tmp_path):
    p = tmp_path / "doc.npz"
    doc = "\n".join(f"row {i}" for i in range(40)) + "\n\n"
    x = np.eye(40, 1024, dtype=np.float32)
    np.savez(p, text=doc, vectors=x)
    hits = lab.rank(p, doc, x[7:8])
    assert hits == [7, 0, 1]
    assert lab.route("semantic", doc, "?", lambda: hits) == "row 0\nrow 1\n[…]\nrow 7\n[…]\n"
    assert lab.route("adaptive", doc, "?", lambda: hits).endswith("row 39\n\n")
    with pytest.raises(ValueError, match="Stale"):
        lab.rank(p, doc + "x", x[7:8])
    with pytest.raises(ValueError):
        lab.excerpt(doc, [-1])
    with pytest.raises(ValueError):
        lab.route("unknown", doc, "?", None)


@pytest.mark.parametrize(
    "data", [[], [[1]], np.ones((2, 1024)), np.zeros((1, 1024)), np.full((1, 1024), np.nan)]
)
def test_bad_vectors(data):
    with pytest.raises(ValueError):
        lab.validate(data, 1)


@pytest.mark.parametrize(
    "event",
    [
        {},
        {"type": "embeddings", "request_id": "2", "prompt_tokens": 2},
        {"type": "error", "message": "test"},
    ],
)
def test_bad_event(event):
    client = SimpleNamespace(
        count=0,
        process=SimpleNamespace(stdin=io.StringIO(), kill=lambda: None),
        event=lambda deadline: event,
    )
    with pytest.raises(ValueError, match="Embedding"):
        lab.embed(client, ["query: hello"])


def test_partial(tmp_path, monkeypatch):
    args = SimpleNamespace(
        holdout=False,
        output=tmp_path / "result.json",
        binary=Path(__file__),
        encoder=tmp_path,
        model=tmp_path,
    )

    def abort(*_):
        raise KeyboardInterrupt

    monkeypatch.setattr(lab, "matrix", abort)
    with pytest.raises(KeyboardInterrupt):
        lab.run(args)
    assert json.loads(args.output.read_text())["status"] == "failed"
    with pytest.raises(FileExistsError):
        lab.run(args)


def test_real_protocol(tmp_path):
    import sys

    binary = tmp_path / "engine"
    binary.write_text(f"""#!{sys.executable}
import json,sys
print(json.dumps(dict(type='ready')),flush=True)
for line in sys.stdin:
    msg=json.loads(line)
    event=dict(request_id=msg['request_id'])
    if msg['type']=='embed':
        assert msg['truncate'] is False
        def unit(s):
            i=int("Buses" in s)
            return [0]*i+[1]+[0]*(1023-i)
        event.update(type="embeddings",data=[unit(s) for s in msg['input']],prompt_tokens=2)
    else:
        assert not msg['reuse_prompt_cache']
        text=msg['messages'][0]['content']
        answer={lab.lookup(12, 6)[2]!r} if "lot 0006" in text else "incorrect"
        print(json.dumps(dict(event,type="delta",text=answer)),flush=True)
        event.update(type='complete',token_hash='abc',cache_context=[],
            stats=dict(prompt_tokens=64,generated_tokens=1,cached_prompt_tokens=0,
            evaluated_prompt_tokens=64,ttft_seconds=.1,prefill_seconds=.08,
            memory=dict(mlx_peak_bytes=100,process_lifetime_peak_bytes=123)))
    print(json.dumps(event),flush=True)
""")
    binary.chmod(0o700)
    args = SimpleNamespace(
        holdout=False,
        binary=binary,
        output=tmp_path / "result.json",
        encoder=tmp_path,
        model=tmp_path,
    )
    lab.run(args)
    report = json.loads(args.output.read_text())
    assert report["status"] == "complete" and len(report["rows"]) == 50
    for row in report["rows"]:
        for name, mode in row["modes"].items():
            assert not mode["correct"]
            assert mode["estimated_s"] >= mode["first_text_s"]
            if name == "semantic":
                assert mode["query_s"] > 0
            if mode["fallback"]:
                assert mode["prompt_sha256"] == row["modes"]["full"]["prompt_sha256"]


def test_long_fixtures():
    import re

    from benchmarks import context_register as reg

    assert [i for i in range(50) if reg.paired(i)] == list(range(0, 50, 5))
    samples = list(reg.registers())
    assert len({doc for _, doc, _, _ in samples}) == 50
    for kind, doc, q, a in samples:
        short = lab.select(doc, q)
        assert len(short) < len(doc) // 10
        for source in (doc, short):
            numbers = re.findall(r"\b\d{4}\b", q)
            if kind == "link":
                contract = q.split("contrat ")[1].split()[0]
                numbers = re.findall(rf"contrat {contract} correspond au lot (\d+)", source)
            codes = []
            for number in numbers:
                matches = re.findall(
                    rf"(?:Lot|lot) {number} : (?:son nouveau code est|code) (\d+)", source
                )
                assert len(matches) == (2 if kind == "correction" else 1)
                codes.append(matches[-1])
            assert "/".join(codes) == a


def test_incomplete_long_run(tmp_path, monkeypatch):
    from benchmarks import context_register as reg

    monkeypatch.setattr(reg, "registers", list)
    args = SimpleNamespace(binary=Path(__file__), output=tmp_path / "failed.json", model=tmp_path)
    with pytest.raises(ValueError, match="Invalid registers"):
        reg.run(args)
    assert json.loads(args.output.read_text())["status"] == "failed"


def test_guarded_holdout():
    first = set(lab.cases())
    unseen = list(lab.cases(holdout=True))
    assert len(set(unseen)) == 50 and not first.intersection(unseen)
    for kind, doc, q, a in unseen:
        if kind == "translation":
            hits: list[int] = []

            def fetch(hits=hits):
                hits.append(0)
                return [0]

            assert lab.route("guarded", doc, q, fetch) != doc and hits == [0]
            assert a in doc
            continue
        evidence = lab.route("guarded", doc, q, None)
        if kind in {"global", "notes"}:
            assert evidence == doc
        else:
            assert len(evidence) < len(doc)
            assert all(value in evidence for value in a.split("/"))
            if kind != "multi":
                assert evidence == lab.select(doc, q)
            else:
                assert evidence.endswith("\n".join(doc.splitlines()[-2:]))
