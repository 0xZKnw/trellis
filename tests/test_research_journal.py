"""Every dated note should be reachable through the monthly research indexes."""

import re
from collections import Counter
from datetime import date
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def test_research_notes_are_listed_once_in_their_month():
    journal = ROOT / "docs/research"
    home = (journal / "README.md").read_text(encoding="utf-8")
    months = sorted(journal.glob("????-??.md"))
    notes = sorted(journal.glob("*/*.md"))
    assert months and notes
    assert Counter(re.findall(r"\]\((\d{4}-\d\d\.md)\)", home)) == Counter(
        month.name for month in months
    )
    days = []
    listed = []
    for month in months:
        day = None
        for line in month.read_text(encoding="utf-8").splitlines():
            if line.startswith("## "):
                heading = re.fullmatch(r"## \[(\d{4}-\d\d-\d\d)\]\(\1/\)", line)
                assert heading, (month, line)
                day = heading[1]
                assert date.fromisoformat(day).isoformat() == day
                assert day.startswith(f"{month.stem}-"), (month, day)
                days.append(day)
            for path in re.findall(r"\]\((\d{4}-\d\d-\d\d/[^)]+\.md)\)", line):
                assert path.startswith(f"{day}/"), (month, day, path)
                listed.append(journal / path)

    assert Counter(days) == Counter({note.parent.name for note in notes})
    assert Counter(listed) == Counter(notes)
