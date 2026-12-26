from bench_muse import outcome, variants


def verify_no_visible_answer(i: int, step: int, j: int) -> None:
    assert 0 <= i < 6 and 0 <= j < 6 and 0 <= step < 2
    text = ("", "x", "CEDRE-724", "MIEL-482", "Bien noté", "REPRIS-29")[j % 6]
    assert (
        outcome(
            ("fr", "doc127", "hello-low", "hello-xhigh", "code", "cancel")[i % 6],
            step % 2,
            text,
            [],
            False,
        )
        != "ok"
    )


def verify_missing_tool(text: str, visible: bool) -> None:
    assert outcome("weather", 0, text, [], visible) != "ok"


def verify_commands(name: str) -> None:
    assert len(variants(name)) in (0, 1, 2, 4)
