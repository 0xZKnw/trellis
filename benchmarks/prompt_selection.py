"""Experimental, lossy retrieval for line-oriented documents. Never pass chat history here."""

from __future__ import annotations

import re
from collections import defaultdict

WORD = re.compile(r"\b(?:\w{3,}|[^\W\d_]\d|\d[^\W\d_])\b")
CORRECTION = re.compile(
    r"^\s*[-*> ]*(?:correction|rectification|erratum|correctif|update|amendment|mise à jour)\b",
    re.IGNORECASE,
)


def terms(text: str) -> set[str]:
    return {word.casefold() for word in WORD.findall(text)}


def neighborhood(index: int, count: int) -> tuple[int, int]:
    """Half-open range of the hit and its immediate neighbors.

    pre: 0 <= index < count
    post: 0 <= __return__[0] <= index < __return__[1] <= count
    post: __return__[1] - __return__[0] <= 3
    post: index == 0 or __return__[0] < index
    post: index == count - 1 or __return__[1] > index + 1
    """
    return max(0, index - 1), min(count, index + 2)


def rare(frequency: int, line_count: int) -> bool:
    """Only terms present on at most three lines and 1/12 of the document qualify.

    pre: 0 <= frequency <= line_count
    post: __return__ == (1 <= frequency <= 3 and 12 * frequency <= line_count)
    """
    return 0 < frequency <= min(3, line_count // 12)


def select(document: str, question: str) -> str:
    """Keep entire lines in order. Prefer the original over a weak or costly selection."""
    lines = document.splitlines(keepends=True)
    if len(lines) < 16:
        return document
    # Four distinct lines already disqualify a term. No need to store later positions.
    positions: dict[str, list[int]] = defaultdict(list)
    for i, line in enumerate(lines):
        for word in terms(line):
            if len(positions[word]) < 4:
                positions[word].append(i)

    scores: dict[int, int] = defaultdict(int)
    for word in terms(question):
        if rare(len(positions[word]), len(lines)):
            weight = 2 if any(c.isdigit() for c in word) else int(len(word) >= 4)
            for i in positions[word]:
                scores[i] += weight
    hits = {i for i, score in scores.items() if score >= 2}
    if not hits:
        return document

    # Preserve the first lexical hop. Only expand names or identifiers further
    # to avoid following common words across unrelated parts of the document.
    exact: dict[int, set[str]] = {}
    frontier = hits
    for depth in range(2):
        linked = set()
        for i in frontier:
            for word in WORD.findall(lines[i]):
                refs = positions[word.casefold()]
                if depth == 0 and len(word) >= 4 and len(refs) == 2:
                    linked.update(refs)
                elif 2 <= len(refs) <= 3 and (word[0].isupper() or any(c.isdigit() for c in word)):
                    # A header such as "Content-Type" is not a reference to "content".
                    for j in refs:
                        if j not in hits and j not in linked:
                            if j not in exact:
                                exact[j] = set(WORD.findall(lines[j]))
                            if word in exact[j]:
                                linked.add(j)
        frontier = linked - hits
        if not frontier:
            break
        hits.update(frontier)

    keep = hits.copy()
    for i in hits:
        if not lines[i].rstrip().endswith((".", "!", "?")):
            keep.update(range(*neighborhood(i, len(lines))))
        elif i + 1 < len(lines) and CORRECTION.match(lines[i + 1]):
            keep.add(i + 1)
    # A row without its column labels can reverse the meaning of the values.
    if any(lines[i].lstrip().startswith("|") for i in keep):
        header = None
        for i, line in enumerate(lines):
            if not line.lstrip().startswith("|"):
                header = None
            elif (
                i
                and lines[i - 1].lstrip().startswith("|")
                and re.fullmatch(r"\s*\|(?:[ \t]*:?-+:?[ \t]*\|)+\s*", line)
            ):
                header = i - 1
            if header is not None and i in keep:
                keep.update((header, header + 1))

    result = []
    previous = -1
    for i in sorted(keep):
        if i > previous + 1:
            result.append("[…]\n")
        result.append(lines[i])
        previous = i
    if previous < len(lines) - 1:
        result.append("[…]\n")
    excerpt = "".join(result)
    return excerpt if len(excerpt) * 2 <= len(document) else document


def prepare(
    document: str, question: str, *, full: bool, matched_header: bool = False
) -> tuple[str, bool]:
    if not document.strip() or not question.strip():
        raise ValueError("Both a document and a question are required")
    evidence = document if full else select(document, question)
    header = (
        "Document (les coupures éventuelles sont indiquées par […]):"
        if full and not matched_header
        else "Document ([…] = coupure). Respecte le format demandé, sans ajout."
    )
    return f"{header}\n{evidence}\n\nQuestion : {question}", not full and evidence == document


def prompt(document: str, question: str, *, full: bool) -> str:
    return prepare(document, question, full=full)[0]
