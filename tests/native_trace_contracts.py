"""CrossHair entry points for the production Metal trace analyzer."""

from scripts import analyze_native_metal_trace as trace


def crosshair_composite_keeps_order_and_repetition(a: int, b: int) -> tuple[str, ...] | None:
    """Actual parser of two independently selected valid labels.

    pre: 0 <= a < 4 and 0 <= b < 4
    post: _ == (("a", "Z", "_", "a1")[a], ("a", "Z", "_", "a1")[b])
    """
    names = ("a", "Z", "_", "a1")
    return trace._kernel_sequence("mlxl3.kernel/" + names[a] + " & mlxl3.kernel/" + names[b])


def crosshair_bounded_sequence_is_whole(label: str | None) -> tuple[str, ...] | None:
    """No partial attribution for bounded arbitrary Unicode labels.

    pre: label is None or len(label) <= 128
    post: _ is None or len(_) > 0
    post: _ is None or label == " & ".join("mlxl3.kernel/" + name for name in _)
    """
    return trace._kernel_sequence(label)


def crosshair_two_interval_union(a: int, b: int, c: int, d: int) -> int:
    """Actual helper versus independent two-interval inclusion/exclusion.

    pre: a <= b and c <= d
    post: _ == (b - a) + (d - c) - max(0, min(b, d) - max(a, c))
    """
    return trace.interval_union_ns([(a, b), (c, d)])
