"""Oracles for optional document selection and the bridge experiment."""

import argparse
import json
import random
import subprocess
import sys
from pathlib import Path

import pytest

from benchmarks import eval_prompt_selection as trial
from benchmarks.prompt_selection import neighborhood, prompt, select


def test_neighborhood_exhaustive():
    for n in range(1, 81):
        for i in range(n):
            assert list(range(*neighborhood(i, n))) == [j for j in range(n) if abs(j - i) <= 1]


def test_unicode_order_links_neighbors_and_exact_question():
    lines = ["bruit répétitif\r\n"] * 80
    lines[10:13] = ["A\r\n", "Saphir = 528\r\n", "B\r\n"]
    lines[75:78] = ["C\r\n", "Dossier ÉTOILE → Saphir\r\n", "D\r\n"]
    doc = "".join(lines)
    query = "Dossier étoile ?\nDonne le code sans commentaire.  "
    expected = "[…]\nA\r\nSaphir = 528\r\nB\r\n[…]\nC\r\nDossier ÉTOILE → Saphir\r\nD\r\n[…]\n"
    assert select(doc, query) == expected
    assert prompt(doc, query, full=False).endswith(expected + "\n\nQuestion : " + query)
    assert prompt(doc, query, full=True).endswith(doc + "\n\nQuestion : " + query)


def test_fallback():
    for doc, question in [
        ("liste 111\n" * 15, "111"),
        ("nom\n" * 60, "Où est Zoé ?"),
        ("nom\n" * 60, "nom"),
        ("nom\n" * 50 + "item999 " + "z" * 1024, "item999"),
    ]:
        assert select(doc, question) == doc


@pytest.mark.parametrize(("doc", "question"), [("  ", "code"), ("doc", "\n")])
def test_blank(doc, question):
    with pytest.raises(ValueError):
        prompt(doc, question, full=False)


def test_random_exact_anchors_in_source_order():
    rng = random.Random(72)
    for n in range(60, 160):
        rows = [f"pièce Z{i:03d} code {50000 + i}" for i in range(n)]
        places = rng.sample(range(n), 3)
        query = " ".join(f"Z{i:03d}" for i in places)
        got = select("\n".join(rows), query).splitlines()
        assert [x for x in got if x != "[…]"] == [
            row for i, row in enumerate(rows) if any(abs(i - k) <= 1 for k in places)
        ]


@pytest.fixture
def fixture_engine(tmp_path):
    def make(action):
        engine = tmp_path / "engine"
        engine.write_text(f"""#!{sys.executable}
import json,sys,time
action = {action!r}
def send(**event):
    print(json.dumps(event), flush=True)
if action=='silent':
    time.sleep(20)
if action=='broken':
    print('invalid',flush=True)
    sys.exit(0)
send(type='ready')
for line in sys.stdin:
    body=json.loads(line)
    assert body['reuse_prompt_cache'] is False and not body['mtp']
    assert body['reasoning_effort']=='none' and body['temperature']==0
    request=body['request_id']
    if action=='eof': break
    if action=='error':
        send(type='error', message='bad',request_id=request)
        break
    if action!='empty':
        send(type='delta',request_id=request,text='42')
    send(type='complete',request_id=request,token_hash='abc',cache_context=[],
        stats=dict(prompt_tokens=64,generated_tokens=1,cached_prompt_tokens=int(action=='cache'),
            evaluated_prompt_tokens=64,ttft_seconds=float('nan') if action=='nan' else 1,
            prefill_seconds=0.9,memory=dict(mlx_peak_bytes=100,process_lifetime_peak_bytes=123)))
""")
        engine.chmod(0o700)
        return engine

    return make


def test_ask_cli(fixture_engine, tmp_path):
    doc = tmp_path / "text"
    doc.write_text("entry\n" * 60 + "alpha522 = 42")
    result = subprocess.run(
        [
            sys.executable,
            "-m",
            "benchmarks.eval_prompt_selection",
            "--binary",
            str(fixture_engine("ok")),
            "--model",
            str(tmp_path),
            "ask",
            str(doc),
            "alpha522 ?",
        ],
        check=True,
        capture_output=True,
        text=True,
        timeout=10,
    )
    row = json.loads(result.stdout)
    assert row["answer"] == "42" and not row["fallback"]
    assert row["total_client_s"] >= row["first_text_s"] > 0


@pytest.mark.parametrize(
    "failure", ["silent", "broken", "eof", "empty", "cache", "nan", "error", "wrong"]
)
def test_failed_report(fixture_engine, tmp_path, failure):
    args = argparse.Namespace(
        binary=fixture_engine(failure),
        model=tmp_path,
        out=tmp_path / "result.json",
        mode="pilot",
        timeout=0.5 if failure == "silent" else 3,
    )
    with pytest.raises(trial.BridgeError):
        trial.run(args)
    data = json.loads(args.out.read_text())
    assert data["status"] == "failed" and data["error"]
    assert "parity" not in data


def test_interrupted_report(tmp_path, monkeypatch):
    def interrupted(*args):
        raise KeyboardInterrupt

    monkeypatch.setattr(trial, "evaluate", interrupted)
    args = argparse.Namespace(
        binary=Path(sys.executable), model=tmp_path, out=tmp_path / "result", mode="quality"
    )
    with pytest.raises(KeyboardInterrupt):
        trial.run(args)
    assert json.loads(args.out.read_text())["status"] == "failed"


def test_weak_match_cannot_hide_the_answer():
    doc = "Stock en zone 1.\n" * 40 + "La capitale allemande est en zone 5.\nParis est en zone 6."
    assert select(doc, "Zone de la capitale française ?") == doc


def test_complete_records_do_not_pull_in_unrelated_codes():
    lines = ["Lot de pièces, code 11800."] * 40
    lines[10] = "Le dossier Rubis renvoie à Milan."
    lines[30] = "Milan a pour code 49186."
    got = select("\n".join(lines), "Code du dossier Rubis ?")
    assert lines[10] in got and lines[30] in got and "11800" not in got


def test_shared_rare_term_keeps_both_candidates():
    doc = "Stock banal.\n" * 40 + "La capitale allemande est en zone 5.\nParis est en zone 6."
    got = select(doc, "Zone de la capitale française ?")
    assert "zone 5" in got and "zone 6" in got


def test_quality_report_flags_one_sided_regression(tmp_path, monkeypatch, fixture_engine):
    monkeypatch.setattr(trial, "questions", lambda: [("A", "document", "question", "42")])
    original = trial.Client.ask

    def change_answer(self, document, question, full, budget, timeout):
        row = original(self, document, question, full, budget, timeout)
        if not full:
            row["answer"] = "1"
        return row

    monkeypatch.setattr(trial.Client, "ask", change_answer)
    args = argparse.Namespace(
        binary=fixture_engine("ok"),
        model=tmp_path,
        out=tmp_path / "report",
        mode="quality",
        timeout=3,
    )
    trial.run(args)
    report = json.loads(args.out.read_text())
    assert report["status"] == "quality_regression" and report["regressions"] == ["A"]
    assert [row["correct"] for row in report["rows"]] == [True, False]


def test_empty_holdout_cannot_pass(tmp_path, monkeypatch, fixture_engine):
    monkeypatch.setattr(trial, "holdout", list)
    args = argparse.Namespace(
        binary=fixture_engine("ok"),
        model=tmp_path,
        out=tmp_path / "report",
        mode="holdout",
        timeout=3,
    )
    with pytest.raises(ValueError, match="Missing"):
        trial.run(args)
    assert json.loads(args.out.read_text())["status"] == "failed"


def test_two_hop_reference_and_late_correction():
    lines = ["Registre ordinaire."] * 100
    lines[81] = "Service Dune : bureau Antares."
    lines[33] = "Bureau Antares : code provisoire 30234."
    lines[34] = "Correction : code final 00291."
    lines[65] = "Ticket P817 : service Dune."
    doc = "\n".join(lines)
    sample = select(doc, "Quel est le code du ticket P817 ?")
    assert len(sample) < len(doc) // 3
    assert [s for s in sample.splitlines() if s != "[…]"] == [lines[i] for i in (33, 34, 65, 81)]


def test_repeated_name_and_short_id():
    lines = ["Entrée sans détail."] * 100
    lines[4] = "Compte R7 : client Cargo."
    lines[12] = "Cargo est partenaire."
    lines[32] = "Contact de Cargo : Lise."
    lines[95] = "Compte B625 : Marc."
    sample = select("\n".join(lines), "Contacts des comptes B625 et R7 ?")
    assert "Lise" in sample and "Marc" in sample and "Entrée" not in sample


def test_names_do_not_match_lowercase_prose_on_second_hop():
    lines = ["routine."] * 70
    lines[1] = "Record M783 refers to Silver."
    lines[15] = "Silver points to Cloud."
    lines[21] = "Cloud contains 7135."
    lines[50] = "a dark cloud in the sky."
    excerpt = select("\n".join(lines), "Value of M783?")
    assert "7135" in excerpt and "dark" not in excerpt


def test_document_fallback_is_distinct_from_prompt_equality():
    doc = "texte court"
    query = "Réponds librement."
    selected, fallback = trial.prepare(doc, query, full=False)
    baseline, control = trial.prepare(doc, query, full=True)
    assert fallback and not control
    assert selected.endswith(doc + "\n\nQuestion : " + query)
    assert (
        baseline
        == "Document (les coupures éventuelles sont indiquées par […]):\n"
        + doc
        + "\n\nQuestion : "
        + query
    )


def test_anchor_boundary():
    for length in (16, 23, 24, 35, 36, 64):
        for count in range(1, 6):
            lines = ["ID R9."] * count + ["Divers."] * (length - count)
            doc = "\n".join(lines)
            excerpt = select(doc, "Identifiant R9 ?")
            assert (excerpt != doc) == (count <= 3 and count * 12 <= length)
            assert excerpt.count("ID R9.") == count


def test_markdown_columns_are_kept_across_gaps():
    header = "| Canal | Prix public | Prix membre |\n| :-- | --: | --: |\n"
    body = "".join(f"| Article N{i:03d} | {200 + i} | {100 + i} |\n" for i in range(60))
    doc = "Introduction.\n" + header + body
    snippet = select(doc, "Tarif de N040 et N050 ?")
    assert snippet.count(header) == 1
    assert "N040" in snippet and "N050" in snippet and "N021" not in snippet
    assert snippet.index("Prix public") < snippet.index("N040")


def test_table_headers_do_not_cross_blank_lines():
    doc = "| Wrong |\n| --- |\n| value |\n\n| Correct |\n| --- |\n" + "| item |\n" * 70 + "| Z821 |"
    snippet = select(doc, "Z821 ?")
    assert "Correct" in snippet and "Wrong" not in snippet


def test_structured_cli(fixture_engine, tmp_path):
    doc = tmp_path / "doc"
    doc.write_text("X123 in K893.\n" + "noise.\n" * 70 + "X125 in k893.")
    q = "How many cases in K893?"
    cmd = [
        sys.executable,
        "-m",
        "benchmarks.eval_prompt_selection",
        "--binary",
        str(fixture_engine("ok")),
        "--model",
        str(tmp_path),
        "ask",
        str(doc),
        q,
        "--structured",
    ]
    row = json.loads(
        subprocess.run(cmd, check=True, capture_output=True, text=True, timeout=10).stdout
    )
    assert row["answer"] == "42" and not row["fallback"]
    import hashlib

    from benchmarks.context_probe import structured

    assert (
        row["prompt_sha256"]
        == hashlib.sha256(structured(doc.read_text(), q)[0].encode()).hexdigest()
    )
    assert (
        subprocess.run([*cmd, "--full"], check=False, capture_output=True, timeout=10).returncode
        == 2
    )


def test_prose_choice_cli(fixture_engine, tmp_path):
    doc = tmp_path / "story.txt"
    doc.write_text(
        "Old news. " * 1100 + "The Riveland fair will open in Brixton. " + "Old news. " * 1100
    )
    query = "Where is the Riveland fair?\nA. Brixton\nB. York\nLetter only."
    result = subprocess.run(
        [
            sys.executable,
            "-m",
            "benchmarks.eval_prompt_selection",
            "--binary",
            str(fixture_engine("ok")),
            "--model",
            str(tmp_path),
            "ask",
            str(doc),
            query,
            "--structured",
        ],
        text=True,
        capture_output=True,
        check=True,
        timeout=10,
    )
    row = json.loads(result.stdout)
    assert not row["fallback"] and not row["full"]
    assert row["answer"] == "42"  # Never rewrite the bridge's output to match a choice.
