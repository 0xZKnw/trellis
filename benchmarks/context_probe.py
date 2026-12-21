"""Experimental alternative to line selection for structured, long documents."""

from __future__ import annotations

import re

from benchmarks.context_matrix import excerpt
from benchmarks.context_passages import OPTION, passages
from benchmarks.prompt_selection import CORRECTION, prepare, select


def supports_count(matches: int) -> bool:
    """Only serve bounded, nonempty counts.

    pre: matches >= 0
    post: not __return__ or 1 <= matches <= 8
    post: matches == 0 or matches >= 9 or __return__
    """
    return 0 < matches <= 8


def probe(doc: str, q: str) -> str:
    hashes = re.findall(r"\b[0-9a-fA-F]{32,64}\b", q)
    short = re.findall(r"\b[0-9a-fA-F]{7,12}\b", q)
    codes = re.findall(r"\b[A-Z]+[0-9]{3,}\b", q)
    lines = doc.splitlines(keepends=True)
    if len(hashes) > 1:
        hits = []
        for key in hashes:
            matches = [i for i, line in enumerate(lines) if key in line]
            if len(matches) != 1:
                return select(doc, q)
            hits.extend(matches)
        return excerpt(doc, hits)
    if len(codes) == 1 and re.search(r"\b(combien|how many)\b", q, re.IGNORECASE):
        pattern = re.compile(r"\b" + re.escape(codes[0]) + r"\b")
        hits = [i for i, line in enumerate(lines) if pattern.search(line)]
        if supports_count(len(hits)):
            return excerpt(doc, hits)
    base = select(doc, q)
    if len(short) != 1 or base == doc:
        return base
    retained = set(base.splitlines(keepends=True))
    heads = [
        i
        for i, line in enumerate(lines[:-1])
        if short[0] in line
        and line in retained
        and line.lstrip().startswith(("- ", "* "))
        and lines[i + 1].lstrip().startswith(("- ", "* "))
    ]
    if not heads:
        return base
    return excerpt(
        doc, [i for i, line in enumerate(lines) if line in retained] + [i + 1 for i in heads]
    )


IDENTIFIER = re.compile(r"\b[A-Za-z]{1,8}[0-9]{2,}\b")
COUNT = re.compile(r"\b(combien|how many)\b", re.IGNORECASE)


def include_history(matches: int) -> bool:
    """Keep verbatim histories for small lists. Never cap the number of records.

    pre: matches >= 0
    post: not __return__ or 1 <= matches <= 32
    post: matches == 0 or matches >= 33 or __return__
    """
    return 0 < matches <= 32


# Only an immediately adjacent continuation can inherit a subject.
LOCAL_SUBJECT = re.compile(
    r"^(?:(?:ce|cette|this|the previous) (?P<noun>dossier|compte|projet|fiche|ticket|case|record|file|account|item)|celui-ci|celle-ci|"
    r"le précédent|la précédente|ce dernier|cette dernière|it)\b",
    re.IGNORECASE,
)


def continuation(line: str) -> str:
    body = CORRECTION.sub("", line, count=1).lstrip(" \t:—-")
    return body if LOCAL_SUBJECT.match(body) else ""


def linked_rows(lines: list[str], identifier: str) -> set[int]:
    """Visit each reachable ID and row once, including adjacent local amendments."""
    positions: dict[str, list[int]] = {}
    for i, line in enumerate(lines):
        for key in {code.casefold() for code in IDENTIFIER.findall(line)}:
            positions.setdefault(key, []).append(i)
    pending = [identifier.casefold()]
    hits: set[int] = set()
    while pending:
        for i in positions.pop(pending.pop(), ()):
            while i not in hits:
                hits.add(i)
                pending.extend(key.casefold() for key in IDENTIFIER.findall(lines[i]))
                i += 1
                if i == len(lines):
                    break
                follow = lines[i].strip()
                if not continuation(follow) and not (
                    CORRECTION.match(follow) and not IDENTIFIER.search(follow)
                ):
                    break
    return hits


INITIAL = re.compile(
    r"\b(?:au (?:départ|début|commencement)|à l['’]origine|initialement|à la première mention|"
    r"initial(?:ly|e|es|s)?|d['’]origine|at (?:first|the (?:start|beginning))|originally|on first mention)\b",
    re.IGNORECASE,
)
NON_SNAPSHOT = re.compile(
    r"\b(?:avant|après|hier|depuis|lors|pendant|entre|jamais|premier|deuxième|"
    r"au moment|à la date|à mi-parcours|la semaine|dernier mois|autrefois|jadis|à cette époque|"
    r"before|after|yesterday|since|during|between|ever|as of|previously|at the time|last week|last month|"
    r"pas|not|non|plus|moins|except|sauf|excluding|without|sans|\d+)\b",
    re.IGNORECASE,
)
STATE_LINE = re.compile(
    r"(?:(?:le|la|the) )?(?P<noun>dossier|compte|projet|fiche|record|file|account|case|item|ticket) "
    r"(?P<key>[a-z]{1,8}\d{2,}) (?:est|is) (?:(?:désormais|maintenant|now) )?"
    r"(?P<state>actif|active|réactivé[e]?|reactivated|inactif|inactive|désactivé[e]?|deactivated)"
    r"(?: (?:définitivement|again|permanently))?"
    r"(?: (?:dans le groupe|in (?:the )?group) (?P<group>[a-z]{1,8}\d{2,}))?\.?",
    re.IGNORECASE,
)


def state_evidence(rows: list[str], group: str, question: str) -> str | None:
    """Group explicit status histories only. Ambiguous events keep the original rendering."""
    status = re.findall(r"\b(inactifs?|inactives?|actifs?|actives?)\b", question, re.IGNORECASE)
    if len(status) != 1 or NON_SNAPSHOT.search(question):
        return None
    initial = bool(INITIAL.search(question))
    requested = not status[0].lower().startswith("in")
    histories: dict[str, list[str]] = {}
    current: dict[str, bool] = {}
    noun = None
    previous = None
    for row in rows:
        local = continuation(row.strip())
        if local and previous:
            subject = LOCAL_SUBJECT.match(local)
            if not subject or not noun or (subject["noun"] and subject["noun"].casefold() != noun):
                return None
            event = STATE_LINE.fullmatch(f"{noun} {previous}" + local[subject.end() :])
        else:
            event = STATE_LINE.fullmatch(row.strip())
        if not event:
            return None
        key = event["key"].casefold()
        membership = event["group"]
        entity = event["noun"].casefold()
        if noun is not None and noun != entity:
            return None
        noun = entity
        if membership is None:
            if key not in histories:
                return None
        elif membership.casefold() != group.casefold():
            return None
        previous = key
        histories.setdefault(key, []).append(row)
        if initial and key in current:
            continue
        current[key] = event["state"].casefold() in {
            "active",
            "actif",
            "réactivé",
            "réactivée",
            "reactivated",
        }
    out = []
    if include_history(len(rows)):
        if not any(len(h) > 1 for h in histories.values()):
            return None
        out.append("Historique par identifiant, du plus ancien au plus récent :")
        out.extend(" → ".join(history) for history in histories.values())
    label = "Actifs / Active" if requested else "Inactifs / Inactive"
    snapshot = "État initial demandé" if initial else "Dernier état demandé"
    out.append(f"{snapshot} — {label}")
    records = [key.upper() for key, value in current.items() if value == requested]
    out.extend(f"{i}. {key}" for i, key in enumerate(records, 1))
    if not records:
        out.append("Liste vide / Empty list")
    return "\n".join(out)


DIGITS = re.compile(r"\b(digits only|chiffres seuls)\b", re.IGNORECASE)
ID_PATTERN = r"[a-z]{1,8}\d{2,}"
LINK = re.compile(rf"({ID_PATTERN})\s*(?:→|->|=>)\s*({ID_PATTERN})\.?", re.IGNORECASE)
VALUE = re.compile(rf"({ID_PATTERN})\s*=\s*\d+\.?", re.IGNORECASE)


def ordered_path(rows: list[str], start: str) -> str | None:
    """Reorder only a complete, unbranched path ending in one numeric assignment."""
    edges: dict[str, tuple[str, str]] = {}
    end = None
    for row in rows:
        edge = LINK.fullmatch(row.strip())
        if edge:
            key, target = edge[1].casefold(), edge[2].casefold()
            if key in edges:
                return None
            edges[key] = (target, row)
        else:
            value = VALUE.fullmatch(row.strip())
            if not value or end is not None:
                return None
            end = (value[1].casefold(), row)
    if not edges or not end or end[0] in edges:
        return None
    path = []
    node = start.casefold()
    while node in edges:
        node, line = edges.pop(node)
        path.append(line)
    if edges or node != end[0] or len(path) != len(rows) - 1:
        return None
    return "\n".join([*path, end[1]])


ADMIT = re.compile(
    rf"({ID_PATTERN}) (?:admits|admet) ({ID_PATTERN}) (?:as a member|comme membre)\.?",
    re.IGNORECASE,
)
MEMBER = re.compile(
    rf"({ID_PATTERN}) (joins|leaves|stays in|remains in|rejoint|quitte|reste membre de|est exclu de|reste membre|est exclu) (?:group|le groupe|du groupe) ({ID_PATTERN})\.?",
    re.IGNORECASE,
)


def members(rows: list[str], group: str, q: str) -> str | None:
    """Keep verbatim events and list current IDs only for explicit roster queries."""
    if (
        not re.search(r"\b(members?|membres?)\b", q, re.IGNORECASE)
        or not re.search(
            r"\b(remain|restent|still|currently|actuellement|à la fin|at the end)\b",
            q,
            re.IGNORECASE,
        )
        or NON_SNAPSHOT.search(q)
        or INITIAL.search(q)
    ):
        return None
    active: dict[str, bool] = {}
    for line in rows:
        admit = ADMIT.fullmatch(line.strip())
        if admit:
            roster, key = admit.groups()
            present = True
        else:
            event = MEMBER.fullmatch(line.strip())
            if not event:
                return None
            key, action, roster = event.groups()
            present = action.casefold() not in ("leaves", "quitte", "est exclu", "est exclu de")
            if action.casefold() not in ("joins", "rejoint") and key.casefold() not in active:
                return None
        if roster.casefold() != group.casefold():
            return None
        active[key.casefold()] = present
    current = [key.upper() for key, value in active.items() if value]
    listing = "\n".join(f"{i}. {key}" for i, key in enumerate(current, 1))
    return "\n".join(
        [*rows, "Membres restants / Remaining members", listing or "Liste vide / Empty list"]
    )


def response_format(q: str) -> str:
    if DIGITS.search(q):
        if len(re.findall(r"\b[0-9a-fA-F]{32,64}\b", q)) >= 2:
            return q + "\nExact digits only. Do not round. No Markdown."
        if (
            re.search(r"\b(revised|revision|révision|révisé)\b", q, re.IGNORECASE)
            and re.search(r"\b(final|finale|définitif|définitive)\b", q, re.IGNORECASE)
            and not re.search(r"\b(sum|somme|total|difference|différence)\b", q, re.IGNORECASE)
        ):
            q += "\nFor a revised value, a final replacement supersedes the earlier figure. Do not add them."
        return q + "\nOutput raw digits only. No Markdown, units, steps or explanation."
    if re.search(
        r"\b(only (?:the |a )?(?:single )?letter|letter only|lettre seule)\b", q, re.IGNORECASE
    ):
        return q + "\nOutput a single uppercase letter. No Markdown or explanation."
    return q


def structured(doc: str, q: str, *, group_states: bool = True) -> tuple[str, bool]:
    """Format evidence before inference. No answer parsing or reference values."""
    if not doc.strip() or not q.strip():
        raise ValueError("Both a document and a question are required")
    if len(OPTION.findall(q)) >= 2:
        evidence = passages(doc, q)
        return prepare(evidence, response_format(q), full=True, matched_header=True)[
            0
        ], evidence == doc
    keys = IDENTIFIER.findall(q)
    counting = COUNT.search(q)
    evidence = probe(doc, q)
    if len(keys) == 1 and len(re.findall(r"\d", keys[0])) >= 3:
        lines = doc.splitlines(keepends=True)
        hits = linked_rows(lines, keys[0])
        if hits and counting:
            # Number evidence lines, not entities. Multiple mentions can denote one item.
            ordered = [lines[i].rstrip("\r\n") for i in sorted(hits)]
            grouped = state_evidence(ordered, keys[0], q) if group_states else None
            if grouped is None and group_states:
                grouped = members(ordered, keys[0], q)
            if grouped is not None:
                evidence = grouped
                if DIGITS.search(q):
                    q += (
                        "\nCount only the initial state list. Digits only, no Markdown."
                        if INITIAL.search(q)
                        else "\nCount only the final list. Digits only, no Markdown."
                    )
                return prepare(evidence, q, full=True, matched_header=True)[0], evidence == doc
            else:
                if re.search(r"\b(distincts?|unique[s]?)\b", q, re.IGNORECASE):
                    ordered = list(dict.fromkeys(ordered))
                numbered = "\n".join(f"{n}. {line}" for n, line in enumerate(ordered, 1))
                evidence = "Extraits numérotés en ordre de lecture (coupures omises) :\n" + numbered
        elif hits:
            path = ordered_path([lines[i].strip() for i in sorted(hits)], keys[0])
            if (
                path
                and not re.search(
                    r"\b(id|identifier|identifiant|key|clé|node|nœud)\b", q, re.IGNORECASE
                )
                and re.search(
                    r"\b(final|finale|follow|suivant|flèches?|arrows?|links?|liens?)\b",
                    q,
                    re.IGNORECASE,
                )
            ):
                links, _, assignment = path.rpartition("\n")
                evidence = f"{links}\nAssigned value / Valeur attribuée (après =)\n{assignment}"
            elif evidence == doc:
                if len(hits) < len(lines):
                    evidence = excerpt(doc, hits)
            else:
                kept = set(evidence.splitlines(keepends=True))
                if any(lines[i] not in kept for i in hits):
                    hits.update(i for i, line in enumerate(lines) if line in kept)
                    evidence = excerpt(doc, hits) if len(hits) < len(lines) else doc
    if (
        evidence == doc
        and not keys
        and not re.search(
            r"\b(all|every|total|summary|summari[sz]e|tous|toutes|résume|synthèse)\b",
            q,
            re.IGNORECASE,
        )
    ):
        evidence = passages(doc, q)
    return prepare(evidence, response_format(q), full=True, matched_header=True)[0], evidence == doc
