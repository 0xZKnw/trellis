"""Fail on missing proof cases, unreachable witnesses or inconclusive verdicts."""

from __future__ import annotations

import argparse
import os
import re
import signal
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]

# Minimum assertion count per CBMC invocation and minimum coverage goals per
# witness pass, in script order. Reducing a bound needs a reviewed change here.
BOUNDS = {
    "agent_batch": ((25,), (34,)),
    "desktop_runtime": ((29,), (14,)),
    "dflash_projection": ((13,), (8,)),
    "embed_attention": ((77,), (5,)),
    "embed_gemm": ((31, 32), (3, 4)),
    "grouped_lists": ((33,), (6,)),
    "grouped_windows": ((14,), (6,)),
    "lfm_compact": ((26,), (5,)),
    "lfm_mcg": ((53,), (3,)),
    "lfm_qmm": ((80,), (6,)),
    "mul1": ((114,) * 24, (5,)),
    "mul1_tiles": ((74, 75, 76), (4, 4, 4)),
    "muse_down": ((5,), (8,)),
    "muse_draft": ((13, 93), (9, 4)),
    "muse_qmm": ((266,) * 9, (11,)),
    "muse_ring": ((20,), (5,)),
    "muse_votes": ((89,), (32,)),
    "nano_cache": ((29,), (8,)),
    "nano_dense": ((62,), (6,)),
    "nano_gdp": ((101,), (6,)),
    "nano_pool": ((62,), (6,)),
    "nano_scores": ((115,), (18,)),
    "qconvert_codec": ((113,) + (26,) * 7, (15,)),
    "qimg_attention": ((98,), (5,)),
    "qimg_qmm": ((91,), (6,)),
    "qwen_argmax": ((10,), (3,)),
    "qwen_bounds": ((98,), (5,)),
    "qwen_bt4": ((102, 102), (5, 7)),
    "qwen_capture": ((81,), (12,)),
    "qwen_cycle": ((40,), (9,)),
    "qwen_grouped": ((122,), (6,)),
    "qwen_hc": ((76,), (5,)),
    "qwen_projection": ((129,), (265,)),
    "qwen_tail": ((71,), (3,)),
    "svg": ((67,), (9,)),
    "topk": ((63,), (10,)),
    "vision": ((13,), (6,)),
}
OPTIONAL_CBMC = {"mul1", "muse_ring", "qwen_argmax", "qwen_bt4", "qwen_tail"}
CONTRACTS = {
    "ci_suite.complete": 4,
    "stress_api.window_size": 3,
    "stress_api.schedule": 4,
    "bench_context.window": 3,
    "bench_trellis.muse_counts": 3,
    "bench_pairs.percentile_index": 2,
    "bench_media.token_count_ok": 2,
    "bench_media_generation.svg_progress_valid": 3,
    "bilingual.passed": 3,
    "muse_bench_laws": 3,
}


def bounded_counts(name: str, log: str) -> tuple[int, int]:
    checks, goals = BOUNDS[name]
    if (
        name == "agent_batch"
        and log.splitlines().count("resume mutation rejected") != 1
    ):
        raise ValueError("agent_batch: missing or duplicate resume mutation verdict")
    rows = re.findall(r"^\*\* (\d+) of (\d+) (failed|covered)\b", log, re.MULTILINE)
    verified = [int(n) for failures, n, k in rows if k == "failed" and failures == "0"]
    covered = [int(n) for reached, n, k in rows if k == "covered" and reached == n]
    if (
        "VERIFICATION FAILED" in log
        or "VERIFICATION ERROR" in log
        or len(rows) != len(checks) + len(goals)
        or log.splitlines().count("VERIFICATION SUCCESSFUL") != len(checks)
        or len(verified) != len(checks)
        or len(covered) != len(goals)
        or any(n < want for n, want in zip(verified, checks))
        or any(n < want for n, want in zip(covered, goals))
    ):
        raise ValueError(
            f"{name}: expected at least {checks} checks and {goals} witnesses; got {rows}"
        )
    return sum(verified), sum(covered)


def confirmed(target: str, log: str) -> int:
    lines = [line for line in log.splitlines() if line.strip()]
    module = re.escape(target.split(".")[0])
    pattern = re.compile(
        rf"((?:[^:\n]*/)?{module}\.py):([1-9][0-9]*): info: Confirmed over all paths\."
    )
    results = [m for line in lines if (m := pattern.fullmatch(line))]
    if (
        len(lines) != CONTRACTS[target]
        or len({m[1] for m in results}) != 1
        or len({m[2] for m in results}) != len(lines)
    ):
        raise ValueError(
            f"{target}: missing, duplicate or unconfirmed CrossHair verdict"
        )
    return len(lines)


def checked(command: list[str], timeout: int) -> str:
    with subprocess.Popen(
        command,
        cwd=ROOT,
        start_new_session=True,
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
    ) as proc:
        try:
            log, _ = proc.communicate(timeout=timeout)
        except BaseException:
            try:
                os.killpg(proc.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            proc.wait()
            raise
        if proc.returncode:
            print(log, file=sys.stderr)
            raise subprocess.CalledProcessError(proc.returncode, command)
        return log


def report(line: str) -> None:
    print(line, flush=True)
    if path := os.environ.get("GITHUB_STEP_SUMMARY"):
        with Path(path).open("a", encoding="utf-8") as summary:
            print(f"- {line}", file=summary)


def bounded() -> None:
    files = {f.stem.removeprefix("verify_") for f in HERE.glob("verify_*.sh")}
    if files != BOUNDS.keys():
        raise ValueError(
            f"unregistered or missing proof scripts: {files ^ BOUNDS.keys()}"
        )
    total = hits = 0
    for name in BOUNDS:
        cmd = ["sh", str(HERE / f"verify_{name}.sh")]
        if name in OPTIONAL_CBMC:
            cmd.append("--cbmc")
        print(f"Checking {name}", flush=True)
        log = checked(cmd, 720)
        try:
            properties, witnesses = bounded_counts(name, log)
        except ValueError:
            print(log, file=sys.stderr)
            raise
        report(f"`{name}` — {properties} CBMC properties, {witnesses} reachable goals")
        total += properties
        hits += witnesses
    report(f"**{len(BOUNDS)} harnesses, {total} properties, {hits} reachable goals**")


def symbolic() -> None:
    total = 0
    for target in CONTRACTS:
        command = [
            "crosshair",
            "check",
            "--report_all",
            "--per_condition_timeout",
            "20",
            "--analysis_kind",
            "asserts" if target == "muse_bench_laws" else "PEP316",
            target,
        ]
        log = checked(command, 120)
        print(log, end="", flush=True)
        total += confirmed(target, log)
    report(f"**CrossHair confirmed {total} contracts across {len(CONTRACTS)} targets**")
    rank = checked([sys.executable, "-B", str(HERE / "verify_rank.py")], 90).strip()
    if (
        rank
        != "Verified binary64 comparisons and rank over real scores across 136 size/index pairs"
    ):
        raise ValueError(f"incomplete Z3 result: {rank}")
    report(rank)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("group", choices=["bounded", "symbolic"])
    if parser.parse_args().group == "bounded":
        bounded()
    else:
        symbolic()
