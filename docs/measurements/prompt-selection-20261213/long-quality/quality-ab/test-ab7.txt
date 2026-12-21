"""Independent checks for the very-long-context evaluation."""

import json
import re
from collections import Counter
from pathlib import Path
from types import SimpleNamespace

import pytest

from benchmarks import context_long as lab


def test_source_and_generation_bounds():
    for source in (1, 128000, 131071, 131072, 131073, 262120, 262121):
        for prompt in (source, source + 24, 262120, 262121):
            if source <= prompt:
                assert lab.in_range(source, prompt) == (source >= 2**17 and prompt <= 2**18 - 24)


@pytest.mark.parametrize("fresh", [False, True])
def test_reference_answers(fresh):
    counts: Counter[str] = Counter()
    for kind, doc, q, a, proof in lab.cases(fresh=fresh):
        counts[kind] += 1
        assert proof and all(fragment in doc for fragment in proof)
        if kind in {"sha", "commit", "larger"}:
            sizes = []
            for sha in re.findall(r"[a-f0-9]{64}", q) or [proof[-1]]:
                lines = [
                    line for line in doc.splitlines() if sha in line and "arm64.tar.gz" in line
                ]
                assert len(lines) == 1 and ".tar.gz.sha256" not in lines[0]
                size = re.search(r"([0-9,]+) bytes", lines[0])
                assert size is not None
                sizes.append(int(size[1].replace(",", "")))
            if kind == "commit":
                assert proof[0] in q
                assert sum(proof[0] in note and proof[-1] in note for note in lab.notes()) == 1
            assert len(sizes) == (2 if kind == "larger" else 1)
            assert str(max(sizes)) == a
        elif kind == "count":
            (group,) = re.findall(r"G\d+", q)
            assert doc.count(f"au groupe {group}.") == int(a) == len(proof)
        elif kind == "revision":
            (ticket,) = re.findall(r"ticket (Z\d+)", proof[0])
            assert ticket in proof[-1] and proof[-1].endswith(f"par {a}.")
            assert doc.index(proof[-1]) - doc.index(proof[0]) > 200000
        else:
            ids = re.findall(r"\b\d{4}\b", q)
            if kind == "link":
                contract = q.split("contrat ")[1].split()[0]
                ids = re.findall(rf"contrat {contract} correspond au lot (\d+)", doc)
            values = []
            for number in ids:
                matches = re.findall(
                    rf"(?:Lot|lot) {number} : (?:son nouveau code est|code) (\d+)", doc
                )
                assert len(matches) == (2 if kind == "correction" else 1)
                values.append(matches[-1])
            assert "/".join(values) == a
    assert counts == dict.fromkeys(("larger", "commit", "count") if fresh else lab.FAMILIES, 10)


@pytest.mark.parametrize("size", [2, 9001])
def test_bad_register(size):
    with pytest.raises(ValueError):
        next(lab.registers(size=size))


def test_measure_errors_and_refusal_to_compress():
    doc = "one record"

    class Tokens:
        def encode(self, s, **kwargs):
            return SimpleNamespace(ids=range(131072 if s == doc else 131125))

    result = lab.measure(Tokens(), "count", doc, "Count?", "1", [doc])
    assert result["skip"] == "fallback" and "correct" not in result
    with pytest.raises(ValueError, match="reference"):
        lab.measure(Tokens(), "count", doc, "Count?", "1", ["missing"])
    short = SimpleNamespace(encode=lambda *_, **kwargs: SimpleNamespace(ids=[1]))
    with pytest.raises(ValueError, match="length"):
        lab.measure(short, "count", doc, "Count?", "1", [doc])


def test_failure_report(tmp_path, monkeypatch):
    def interrupted(*args):
        raise KeyboardInterrupt

    monkeypatch.setattr(lab, "evaluate", interrupted)
    args = SimpleNamespace(model=Path("test"), output=tmp_path / "test.json")
    with pytest.raises(KeyboardInterrupt):
        lab.run(args)
    assert json.loads(args.output.read_text())["status"] == "failed"
    with pytest.raises(FileExistsError):
        lab.run(args)


def test_probe_boundaries():
    filler = "filler text.\n" * 80
    doc = "- Commit 7abcdef02.\n- Size 2.\n" + filler
    q = "Which size for 7abcdef02?"
    assert "Size 2" not in lab.select(doc, q)
    assert "Size 2" in lab.probe(doc, q)
    for n in range(1, 11):
        doc = filler + "G8031.\n" * n + "G80317.\n"
        excerpt = lab.probe(doc, "Combien de G8031 ?")
        assert (excerpt == doc) == (n > 8)
        assert excerpt.count("G8031.") == n
    x, y = "c" * 64, "d" * 64
    doc = f"{x} costs 5.\n" + filler + f"{y} costs 8."
    out = lab.probe(doc, f"Compare {x} and {y}")
    assert "costs 5." in out and "costs 8." in out and "filler" not in out


def test_bad_baseline(tmp_path):
    p = tmp_path / "old.json"
    p.write_text('{"status":"failed"}')
    with pytest.raises(ValueError):
        lab.baseline_results(p, {})
    row = {"skip": None, "result": {"answer": "test", "prompt_sha256": "a"}, "selected_sha256": "b"}
    meta = {"model": "demo", "binary_sha256": "digest", "tokenizer_sha256": "digest"}
    p.write_text(json.dumps(dict(meta, rows=[row] * 100, status="complete")))
    with pytest.raises(ValueError):
        lab.baseline_results(p, meta)


def test_structured_evidence():
    from benchmarks.context_probe import structured

    pad = "Filler.\n" * 70
    records = ["D123 from X442.", "X442 sends Y662.", "Y662 maps Z889.", "Z889 contains 42813."]
    doc = pad + pad.join(s + "\n" for s in records) + pad
    assert "42813" not in lab.probe(doc, "Code D123?")
    text, full = structured(doc, "Code D123?")
    assert not full and all(r in text for r in records)
    for n in range(1, 35):
        rows = [f"Item D{j + 100} in {'k' if j % 2 else 'K'}893." for j in range(n)]
        doc = pad + "\n".join([*rows, "D456 in K8933.", "Correction: D100 cancelled."])
        text, full = structured(doc, "How many active cases in K893?")
        assert not full
        assert all(r in text for r in rows) and "D100 cancelled" in text
        assert "D456" not in text
    with pytest.raises(ValueError):
        structured("", "?")


def test_structured_format_is_conditional():
    from benchmarks.context_probe import structured

    doc = "D101 in K123.\nD101 in K123.\nD102 in K123.\n" + "noise\n" * 70
    assert structured(doc, "How many distinct cases in K123?")[0].count("D101") == 1
    assert structured(doc, "How many entries in K123?")[0].count("D101") == 2
    q = "Compare " + "a" * 64 + " and " + "b" * 64
    assert "No Markdown" not in structured(doc, q)[0]
    assert "No Markdown" in structured(doc, q + " Digits only.")[0]


def test_desktop_oracles():
    from benchmarks.context_quality import desktop_cases

    counts: Counter[str] = Counter()
    for kind, doc, q, a, proof in desktop_cases():
        counts[kind] += 1
        assert proof and all(fragment in doc for fragment in proof)
        if kind == "dmg":
            sizes = []
            for sha in re.findall(r"[0-9a-f]{64}", q):
                (line,) = [ln for ln in doc.splitlines() if sha in ln]
                assert ".dmg`" in line
                (size,) = re.findall(r"([0-9,]+) bytes", line)
                sizes.append(int(size.replace(",", "")))
            assert len(sizes) == 2 and len(set(sizes)) == 2
            assert str((min if "smaller" in q else max)(sizes)) == a
        elif kind == "change":
            (group,) = re.findall(r"GX\d+", q)
            (key,) = re.findall(rf"projet {group} utilise la fiche (DR\d+)", doc)
            assert re.findall(
                rf"Correction de la fiche {key} : la valeur est désormais (\d+)", doc
            ) == [a]
        elif kind == "chain":
            (group,) = re.findall(r"GX\d+", q)
            (account,) = re.findall(rf"contrat {group} relève du compte (DR\d+)", doc)
            (office,) = re.findall(rf"compte {account} dépend du bureau (DR\d+)", doc)
            (safe,) = re.findall(rf"bureau {office} utilise le coffre (DR\d+)", doc)
            assert re.findall(rf"coffre {safe} a pour référence (\d+)", doc) == [a]
        else:
            (group,) = re.findall(r"GX\d+", q)
            keys = re.findall(
                rf"(DR\d+) (?:affecté à la zone|est actif dans le groupe) {group}\.", doc
            )
            excluded = set(re.findall(r"(DR\d+) est désactivé définitivement\.", doc))
            assert str(len(set(keys) - excluded)) == a
            assert bool(excluded) == (kind == "active")
            assert (len(set(keys)) < len(keys)) == (kind == "distinct")
    assert counts == dict.fromkeys(("dmg", "many", "active", "chain", "change", "distinct"), 10)


def test_paired_failure(tmp_path, monkeypatch):
    from benchmarks import context_quality as trial

    def fail(*args):
        raise KeyboardInterrupt

    monkeypatch.setattr(trial, "evaluate", fail)
    args = SimpleNamespace(model=Path("test"), output=tmp_path / "old.json", replay=None)
    with pytest.raises(KeyboardInterrupt):
        trial.run(args)
    with pytest.raises(ValueError):
        trial.old_results(args.output, {})
    with pytest.raises(FileExistsError):
        trial.run(args)


def test_common_platform_is_not_a_reference():
    from benchmarks.context_probe import structured

    doc = "- Commit 9bea55236.\n- Size 2.\n" + "arm64.tar.gz release.\n" * 70
    q = "Size of the arm64.tar.gz for commit 9bea55236?"
    text, fallback = structured(doc, q)
    assert not fallback and "Size 2" in text
    assert text == lab.prepare(lab.probe(doc, q), q, full=True, matched_header=True)[0]


def test_status_history_oracle():
    from benchmarks.context_probe import state_evidence
    from benchmarks.context_quality import state_cases

    rows = list(state_cases(confirm=True))
    assert len(rows) == 70
    answers = []
    for _, doc, q, expected, proof in rows:
        (group,) = re.findall(r"[A-Z]{2}\d{4}", q)
        result = state_evidence(proof, group, q)
        assert result and all(line in result for line in proof)
        ids = set()
        for line in doc.splitlines():
            if line not in proof:
                continue
            (key,) = re.findall(r"(?:PT|DR)\d+", line)
            if "désactivé" in line or "inactive" in line:
                ids.discard(key)
            else:
                ids.add(key)
        if "inact" in q:
            ids = set(re.findall(r"(?:PT|DR)\d+", " ".join(proof))) - ids
        assert len(ids) == int(expected)
        active = result.split("Dernier état demandé")[-1]
        assert set(re.findall(r"(?:PT|DR)\d+", active)) == ids
        answers.append(int(expected))
    assert min(answers[10:]) == 0 and max(answers[10:]) > 4


@pytest.mark.parametrize(
    "event",
    [
        "Case PT123 is not active.",
        "Case PT123 is inactive in group Z120.",
        "PT123 may be inactive.",
        "Account PT123 is inactive.",
    ],
)
def test_ambiguous_events(event):
    from benchmarks.context_probe import state_evidence

    rows = ["Case PT123 is active in group Z110.", event]
    assert state_evidence(rows, "Z110", "How many active cases in Z110?") is None


def test_implicit_correction_is_not_lost():
    from benchmarks.context_probe import structured

    def prompt(state):
        doc = (
            "Le dossier UA821 est actif dans le groupe PX7812.\n"
            f"Rectification : ce dossier est désormais {state}.\n"
            + "Filler.\n" * 70
            + "Le dossier UA822 est actif dans le groupe PX7812."
        )
        return structured(
            doc, "Combien de dossiers sont encore actifs dans le groupe PX7812 ? Chiffres seuls."
        )[0]

    assert prompt("actif") != prompt("inactif")
    assert "ce dossier est désormais inactif" in prompt("inactif")
    assert "UA821" not in prompt("inactif").split("Dernier état demandé")[-1]


def test_ref_closure_and_cycles():
    from benchmarks.context_probe import structured

    pad = "noise.\n" * 70
    for n in (4, 5, 16, 40, 120):
        edges = [f"KA{500 + j} → KA{501 + j}.\n" for j in range(n)]
        doc = pad + pad.join([*edges, f"KA{500 + n} → KA500.\n", f"KA{500 + n} = 47321.\n"]) + pad
        text, full = structured(doc, "Valeur finale de KA500 ?")
        assert not full and "47321" in text
        assert all(text.count(edge) == 1 for edge in edges)


@pytest.mark.parametrize(
    "when", ["au départ", "initialement", "au début", "à l'origine", "at first", "initially"]
)
def test_initial_snapshot(when):
    from benchmarks.context_probe import structured

    doc = (
        "Le dossier UA821 est actif dans le groupe PX7812.\n"
        + "noise.\n" * 60
        + "Le dossier UA821 est désactivé."
    )
    text, full = structured(
        doc, f"Combien de dossiers étaient actifs {when} dans le groupe PX7812 ? Chiffres seuls."
    )
    assert not full and "Dernier état demandé" not in text
    assert "1. UA821" in text


def test_large_group_is_compact_and_complete():
    from benchmarks.context_probe import structured

    for n in [32, 33, 65, 257]:
        records = [f"Le dossier UA{800 + i} est actif dans le groupe PX7812." for i in range(n)]
        doc = "unrelated.\n" * 4000 + "\n".join(records)
        text, full = structured(
            doc, "Combien de dossiers sont encore actifs dans le groupe PX7812 ?"
        )
        assert not full and "unrelated" not in text
        assert set(re.findall(r"UA\d+", text)) == {f"UA{800 + i}" for i in range(n)}
        if n > 32:
            assert len(text) < len("\n".join(records))


def test_uncertain_reference_or_time_keeps_source():
    from benchmarks.context_probe import structured

    first = "Le dossier UA821 est actif dans le groupe PX7812.\n"
    q = "Combien de dossiers sont actifs dans le groupe PX7812 ?"
    for extra, query in [
        ("Rectification : ce compte est inactif.", q),
        ("Le dossier UA821 est désactivé.", q + " Après la deuxième mise à jour."),
        ("Le dossier UA821 est désactivé.", q + " À la date du 15 mai."),
    ]:
        prompt, _ = structured(first + extra, query)
        assert extra in prompt and "Dernier état demandé" not in prompt
    other = (
        "Le dossier UA777 est actif dans le groupe PX9999.\nRectification : ce dossier est inactif."
    )
    prompt, _ = structured(first + other, q)
    assert "UA777" not in prompt and "Rectification" not in prompt


def test_graph_against_fixed_point():
    import random

    from benchmarks.context_probe import linked_rows

    rng = random.Random(3471)
    for _ in range(50):
        edges = [set(rng.sample(range(48), 2)) for _ in range(rng.randrange(10, 80))]
        lines = [" | ".join(f"ND{n:03}" for n in edge) for edge in edges]
        reach = {0}
        while True:
            expanded = reach.union(*(edge for edge in edges if edge & reach))
            if reach == expanded:
                break
            reach = expanded
        assert linked_rows(lines, "nd000") == {i for i, edge in enumerate(edges) if edge & reach}


def test_ranked_prose_recovers_distant_names_and_choice_evidence():
    from benchmarks.context_probe import structured

    pad = "Le registre est en cours de lecture. " * 400
    choices = "\nA. Vence\nB. Auxerre\nC. Royan\nD. Arles\nReply with only the letter."
    for offset in range(0, 500, 33):
        doc = pad + "x " * offset + "Le festival de Belrive débute à Royan. " + pad
        text, fallback = structured(doc, "Où commence le festival de Belrive ?" + choices)
        assert not fallback and len(text) < 4000
        assert "festival de Belrive débute à Royan" in text
        assert "No Markdown" in text
    text, fallback = structured(pad + "Nerival abrite 3179 âmes. " + pad, "Population de Nerival ?")
    assert not fallback and "3179" in text
    for q in ["Résume ce registre.", "Population de Silvare ?", "Missing site?" + choices]:
        assert structured(pad, q)[1]


def test_linear_path_in_traversal_order_without_unrelated_neighbors():
    from benchmarks.context_probe import structured

    pad = "unrelated material\n" * 100
    lines = ["GC303 = 55441", "GC302 -> GC303", "GC301 -> GC302"]
    doc = pad + pad.join(row + "\n" for row in lines) + pad
    text, fallback = structured(doc, "Follow the links from GC301. Digits only.")
    assert not fallback and "unrelated" not in text
    assert text.index("GC301") < text.index("GC302") < text.index("GC303") < text.index("55441")
    assert "No Markdown" in text
    branch = doc + "GC302 -> GC304\nGC304 = 9276\n"
    text, _ = structured(branch, "Final value of GC301?")
    assert "9276" in text and "55441" in text


def test_membership_counts_entities_and_preserves_ambiguous_events():
    from benchmarks.context_probe import structured

    doc = (
        "unrelated\n" * 80
        + "TX193 admits KL441 as a member.\nKL442 joins group TX193.\nKL441 leaves group TX193.\n"
    )
    q = "How many members remain in TX193? Digits only."
    text, _ = structured(doc, q)
    assert "1. KL442" in text and "KL441 leaves" in text
    for extra in ["KL442 may leave group TX193.", "KL442 leaves group TX194."]:
        text, _ = structured(doc + extra, q)
        assert extra in text and "1. KL442" not in text
    for other in [
        "How many members joined TX193?",
        "How many members remain in TX193 before noon?",
    ]:
        assert "1. KL442" not in structured(doc, other)[0]


def test_unique_name_wrap_keeps_the_whole_line():
    from benchmarks.context_probe import structured

    pad = "noise.\n" * 1500
    line = "The event in Belerone counted exactly 12345 people yesterday."
    for offset in range(0, 384, 7):
        doc = pad + "x" * offset + "\n" + line + "\n" + pad
        text, full = structured(doc, "Attendance at Belerone?")
        assert not full and line in text


def test_path_permutations_and_invalid_graphs():
    import itertools

    from benchmarks.context_probe import ordered_path

    chain = ["AA101 -> BB202", "BB202 → CC303", "CC303 => DD404", "DD404 = 197"]
    for rows in itertools.permutations(chain):
        assert ordered_path(list(rows), "aa101") == "\n".join(chain)
    for bad in [
        chain[:-1],
        chain + ["DD404 = 198"],
        chain + ["CC303 -> AA101"],
        chain + ["DD404 -> AA101"],
        chain + ["ZZ102 -> AA101"],
        ["AA101 -> AA101", "AA101 = 1"],
    ]:
        assert ordered_path(bad, "AA101") is None


def test_roster_against_sets():
    import random

    from benchmarks.context_probe import members

    rng = random.Random(92157)
    q = "How many members remain in KH721?"
    for _ in range(50):
        current: set[str] = set()
        events = []
        for _ in range(30):
            key = f"K{rng.randrange(100, 111)}"
            if key in current and rng.choice([True, False]):
                events.append(f"{key.lower()} leaves group KH721.")
                current.remove(key)
            else:
                events.append(f"{key} joins group kh721.")
                current.add(key)
            text = members(events, "KH721", q)
            assert text is not None
            expected = text.split("Remaining members\n")[-1]
            assert set(re.findall(r"K\d+", expected)) == current
            assert expected.count(". ") == len(current)


def test_passages_are_bounded_source_slices_even_in_unicode():
    from benchmarks.context_passages import passages

    pad = "± Ωmega 🙂" * 250
    for blocks in (1, 2, 4, 8, 16):
        keys = [f"Signal{i:03}" for i in range(blocks)]
        doc = pad + pad.join(f"\n{k} bascule à minuit.\n" for k in keys) + pad
        text = passages(doc, " ".join(keys))
        parts = [s.strip() for s in text.split("[…]") if s.strip()]
        assert len(parts) == min(4, blocks)
        assert all(len(p) <= 736 and p in doc for p in parts)
        assert [doc.index(p) for p in parts] == sorted(doc.index(p) for p in parts)
    assert passages("tiny", "tiny") == "tiny"
    assert passages(pad * 3, "?!") == pad * 3


def test_terminal_assignment_is_not_the_number_in_the_identifier():
    from benchmarks.context_probe import structured

    doc = "noise.\n" * 70 + "AZ512 -> AZ619.\nAZ619 = 91873."
    text, _ = structured(doc, "Follow links from AZ512. Give the terminal number. Digits only.")
    assert "Assigned value" in text and "AZ619 = 91873." in text
    assert (
        "Assigned value"
        not in structured(doc, "Follow links from AZ512. Which identifier is reached?")[0]
    )


def test_choice_evidence_keeps_competing_options_and_context():
    from benchmarks.context_probe import structured

    pad = "Une note de service ordinaire. " * 95
    popular = [
        f"Export du dossier Rivage mandat cuivre validé en avril. Annexe {i}." for i in range(6)
    ]
    other = [
        "Le lot Mercure est maintenu.",
        "La facture Orme sera annulée.",
        "Le reçu Sésame est absent.",
    ]
    doc = pad.join([*popular, *other]) + pad
    q = (
        "Quel dossier reste valide ?\nA. Rivage mandat cuivre validé en avril"
        "\nB. Mercure\nC. Orme\nD. Sésame\nReply with only the letter."
    )
    prompt, full = structured(doc, q)
    evidence = prompt.split("\n\nQuestion : ")[0]
    assert not full and all(item in evidence for item in other)
    assert evidence.index(other[0]) < evidence.index(other[1]) < evidence.index(other[2])
    assert len(evidence) < len(doc) // 2


def test_choice_passage_keeps_the_qualification_after_the_hit():
    from benchmarks.context_probe import structured

    pad = "general meeting notes " * 700
    fact = "The Orion archive budget decision is provisional."
    correction = "The request was subsequently denied."
    doc = pad + fact + "\n" + "See quarterly minutes. " * 16 + "\n" + correction + "\n" + pad
    q = "What is the Orion archive budget decision?\nA. Approved.\nB. Rejected.\nC. Undecided."
    text, full = structured(doc, q)
    assert not full and fact in text and correction in text


def test_choice_windows_union_and_order():
    import random

    from benchmarks.context_passages import choice_windows

    rng = random.Random(8023)
    for _ in range(60):
        size = rng.randrange(12000, 30000)
        anchors = [(i, i + 120) for i in rng.sample(range(size - 120), 4)]
        windows = choice_windows("x" * size, ["A", "B"], [], {}, anchors)
        expected: set[int] = set()
        for start, end in anchors:
            expected.update(i for i in range(start - 416, end + 416) if 0 <= i < size)
        assert [i for start, end in windows for i in range(start, end)] == sorted(expected)


def test_choices_cannot_depend_on_option_order():
    import itertools

    from benchmarks.context_passages import passages

    pad = "more notes " * 480
    sections = ["Dorian sails at dawn.", "Alwyn stays home.", "Camille returns at night."]
    doc = pad + pad.join(sections) + pad
    prompts = set()
    for permutation in itertools.permutations(["Dorian", "Alwyn", "Camille"]):
        q = "Who sails?\n" + "\n".join(
            f"{letter}. {name}" for letter, name in zip("ABC", permutation, strict=True)
        )
        prompts.add(passages(doc, q))
    assert len(prompts) == 1 and all(s in next(iter(prompts)) for s in sections)


@pytest.mark.parametrize(
    ("size", "wide"), [(11999, False), (12000, True), (100000, True), (100001, False)]
)
def test_choice_context_budget_edges(size, wide):
    from benchmarks.context_passages import passages

    doc = "Orion archive decision. ".ljust(size, "x")
    q = "What is the Orion archive decision?"
    point = passages(doc, q)
    choice = passages(doc, q + "\nA. Accepted.\nB. Denied.")
    assert len(point) < 800 and "Orion" in point
    assert (len(choice) == len(point) + 416) if wide else (choice == point)


def test_no_local_evidence_preserves_full_source_for_choices():
    from benchmarks.context_probe import structured

    doc = "Conclusions trimestrielles. " * 600
    prompt, full = structured(doc, "Quel résultat ?\nA. Positif\nB. Négatif")
    assert full and doc in prompt


def test_reflow_preserves_structure_and_words():
    from benchmarks.context_passages import reflow

    line = "This paragraph has several words in its first line"
    continuation = "and continues without any punctuation."
    assert reflow(line + "\n" + continuation) == line + " " + continuation
    for boundary in ("\n\n", "\n- ", "\n2. ", "\n  ", " |\n", "\n42 ", ".\n", "\n```\n"):
        text = line + boundary + continuation
        assert reflow(text) == text
