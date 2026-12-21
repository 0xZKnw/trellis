"""Small, query-local index for long prose. Positions refer to the unmodified source."""

from __future__ import annotations

import math
import re
from collections import Counter

OPTION = re.compile(r"^[ \t]*[A-H][.)][ \t]+", re.MULTILINE)
WORDS = re.compile(r"\w{2,}")
STOP = frozenset(
    [
        "the",
        "and",
        "was",
        "are",
        "this",
        "that",
        "for",
        "from",
        "with",
        "which",
        "what",
        "does",
        "how",
        "who",
        "where",
        "when",
        "have",
        "has",
        "were",
        "can",
        "not",
        "only",
        "answer",
        "correct",
        "option",
        "letter",
        "reply",
        "following",
        "these",
        "their",
        "about",
        "des",
        "les",
        "une",
        "dans",
        "que",
        "qui",
        "sur",
        "est",
        "pour",
        "avec",
        "quel",
        "quelle",
        "quels",
        "quelles",
        "combien",
        "chiffres",
        "seuls",
        "digits",
    ]
)


def span(start: int, size: int) -> tuple[int, int]:
    """Overlap consecutive 384-character blocks, clamping both edges.

    pre: 0 <= start < size
    post: 0 <= __return__[0] <= start < __return__[1] <= size
    post: __return__[1] - __return__[0] <= 544
    post: __return__[1] >= min(size, start + 384)
    """
    return max(0, start - 80), min(size, start + 464)


def widen(lo: int, hi: int, size: int) -> tuple[int, int]:
    """Keep local qualifications around a ranked hit.

    pre: 0 <= lo < hi <= size
    post: 0 <= __return__[0] <= lo < hi <= __return__[1] <= size
    post: __return__[1] - __return__[0] <= hi - lo + 832
    """
    return max(0, lo - 416), min(size, hi + 416)


def choice_windows(
    doc: str,
    choices: list[str],
    matches: list[tuple[int, set[str]]],
    weights: dict[str, float],
    selected: list[tuple[int, int]],
) -> list[tuple[int, int]]:
    """Retain the original hits and seek evidence specific to each alternative."""
    options = [set(WORDS.findall(choice.casefold())) - STOP for choice in choices]
    frequency = Counter(word for option in options for word in option)
    anchors = selected.copy()
    for option in options:
        distinct = {word for word in option if frequency[word] == 1 and word in weights}
        if not distinct:
            continue
        best = 0.0
        pos = None
        for start, hits in matches:
            score = sum(weights[w] for w in sorted(hits & distinct))
            if score > best:
                best, pos = score, start
        if pos is not None:
            anchors.append(span(pos, len(doc)))
    merged: list[tuple[int, int]] = []
    for left, right in sorted(anchors):
        lo, hi = widen(left, right, len(doc))
        if merged and lo <= merged[-1][1]:
            merged[-1] = (merged[-1][0], max(hi, merged[-1][1]))
        else:
            merged.append((lo, hi))
    return merged


def reflow(text: str) -> str:
    """Join hard-wrapped prose only. Keep the boundaries of code, tables and lists."""
    if "```" in text or "\t" in text or "|" in text:
        return text
    lines = text.split("\n")
    for i, line in enumerate(lines[:-1]):
        nxt = lines[i + 1]
        if (
            len(line) >= 36
            and len(nxt) >= 12
            and line[0].isalpha()
            and nxt[0].islower()
            and line[-1].isalpha()
            and line.count(" ") >= 4
            and nxt.count(" ") >= 2
        ):
            lines[i] += " "
        else:
            lines[i] += "\n"
    return "".join(lines)


def passages(doc: str, question: str) -> str:
    """Rank by inverse block frequency. Require local evidence even for multiple choice."""
    if len(doc) < 4096:
        return doc
    stem, *choices = OPTION.split(question)
    terms = set(WORDS.findall(stem.casefold())) - STOP
    wanted = terms | (set(WORDS.findall(" ".join(choices).casefold())) - STOP)
    if not wanted:
        return doc
    counts: Counter[str] = Counter()
    matches: list[tuple[int, set[str]]] = []
    for start in range(0, len(doc), 384):
        lo, hi = span(start, len(doc))
        hits = wanted.intersection(WORDS.findall(doc[lo:hi].casefold()))
        if hits:
            counts.update(hits)
            matches.append((start, hits))
    blocks = math.ceil(len(doc) / 384)
    weights = {
        w: math.log((blocks + 1) / (n + 1)) * (2 if w in terms else 1)
        for w, n in counts.items()
        if 2 * n < blocks
    }
    # A rare proper name can be the only lexical anchor in a paraphrase.
    names = {w.casefold() for w in WORDS.findall(stem) if w[0].isupper() and len(w) >= 4}
    scored = []
    for start, hits in matches:
        keys = sorted(hits.intersection(weights))
        if not keys:
            continue
        if len(keys) == 1:
            w = keys[0]
            if counts[w] > 3 or (
                w not in names and not any(c.isdigit() for c in w) and not choices
            ):
                continue
        score = sum(weights[w] for w in keys)
        scored.append((-score, start))
    selected: list[tuple[int, int]] = []
    seen = set()
    for _, start in sorted(scored):
        lo, hi = span(start, len(doc))
        # Include the rest of a short line or sentence cut at a block boundary.
        left = doc.rfind("\n", max(0, lo - 96), lo)
        if left >= 0:
            lo = left + 1
        else:
            lo = max(0, lo - 96)
        if hi < len(doc) and doc[hi - 1] != "\n":
            right = doc.find("\n", hi, hi + 96)
            hi = right + 1 if right >= 0 else min(len(doc), hi + 96)
        if doc[lo:hi] in seen or any(lo < b and a < hi for a, b in selected):
            continue
        selected.append((lo, hi))
        seen.add(doc[lo:hi])
        if len(selected) == 4:
            break
    if not selected:
        return doc
    if 2 <= len(choices) <= 8 and 12000 <= len(doc) <= 100000:
        selected = choice_windows(doc, choices, matches, weights, selected)
    result = []
    prev = 0
    for a, b in sorted(selected):
        if a > prev:
            result.append("[…]")
        result.append(doc[a:b])
        prev = b
    if prev < len(doc):
        result.append("[…]")
    rendered = "\n".join(result)
    if 2 <= len(choices) <= 8 and 12000 <= len(doc) <= 100000 and rendered != doc:
        return reflow(rendered)
    return rendered
