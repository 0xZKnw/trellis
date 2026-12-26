"""Verify the production embedding ranking function, including ties."""

from __future__ import annotations

import z3
from bilingual import rank


def check_comparisons() -> None:
    # Non-NaN IEEE values have a total order, identifying the two zeros.
    a, b = z3.FPs("a b", z3.Float64())
    solver = z3.Solver()
    solver.set(timeout=10000)
    solver.add(z3.Not(z3.fpIsNaN(a)), z3.Not(z3.fpIsNaN(b)))
    if solver.check() != z3.sat:
        raise RuntimeError("unreachable comparison domain")
    solver.add(z3.Or(z3.Not(z3.fpGEQ(a, a)), (a >= b) != z3.Not(b > a)))
    if solver.check() != z3.unsat:
        raise RuntimeError("binary64 comparison laws were not established")


def main() -> None:
    check_comparisons()
    scores = [z3.Real(f"s{i}") for i in range(16)]
    solver = z3.Solver()
    solver.set(timeout=10000)
    checked = 0
    for n in range(1, 17):
        solver.add(scores[n - 1] >= -1.0, scores[n - 1] <= 1.0)
        if solver.check() != z3.sat:
            raise RuntimeError(f"unreachable score domain at size {n}")
        for i in range(n):
            # Use the comparison order only. The production rank() sums
            # Boolean comparisons and never performs arithmetic on scores.
            result = rank(scores[:n], i)
            winner = z3.And(*(scores[i] > scores[j] for j in range(n) if i != j))
            expected = z3.And(result >= 1, result <= n, (result == 1) == winner)
            solver.push()
            solver.add(z3.Not(expected))
            verdict = solver.check()
            if verdict != z3.unsat:
                example = (
                    solver.model() if verdict == z3.sat else solver.reason_unknown()
                )
                raise RuntimeError(f"rank({n}, {i}) {verdict} {example}")
            solver.pop()
            checked += 1
    if checked != 136:
        raise RuntimeError("incomplete rank verification")
    print(
        f"Verified binary64 comparisons and rank over real scores across {checked} size/index pairs"
    )


if __name__ == "__main__":
    main()
