#!/usr/bin/env python3
"""Retrieve a word across the DFlash2 cutoff using the real target and draft."""
import argparse
import fcntl
from pathlib import Path
import re
import subprocess

import check_context as cc


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("binary", "model", "lock", "draft"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    # One proposal can fit after the anchor. The answer has three tokens
    # plus EOS, so it must finish with at least one ordinary target step.
    count = 32766
    cfg = cc.FR_CONFIG
    spec = cc.pick_case_spec(2033876888317970917, "high", cfg, set(), set())
    spec["value"] = "boussole"
    helper = cc.TokenizerHelper(cc.find_tokenizer_python(), args.model.resolve() / "tokenizer.json")
    try:
        case = cc.build_exact_case(helper, cfg, spec, count, locate_needle=True)
    finally:
        helper.close()
    cc.print_prepared(case, 32768, "DFlash cutoff")
    cmd = [args.binary.resolve(), args.model, "--prompt", case["content"],
           "--generate", "12", "--timings", "--dflash2", args.draft]
    with args.lock.open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        proc = subprocess.run(cmd, text=True, capture_output=True, timeout=600)
    if proc.returncode:
        raise SystemExit(proc.stderr[-1000:])
    print(proc.stderr.strip())
    prompt, output, answer = proc.stdout.split("\n", 2)
    if not prompt.startswith("PROMPT ") or len(prompt.split(",")) != count:
        raise SystemExit("wrong input length")
    if not re.search(r"^DFLASH blocks=1 proposed=1 accepted=[01]$", proc.stderr, re.M):
        raise SystemExit("expected exactly one draft proposal")
    if not output.startswith("GENERATED ") or len(output.split(",")) < 4 or not output.endswith(",124900"):
        raise SystemExit(f"generation did not finish beyond the cutoff: {output}")
    if answer.strip() != spec["value"]:
        raise SystemExit(f"unexpected retrieval: {answer!r}")
    print(f"PASS: recovered {answer.strip()!r}, {output}, target continued beyond 32768")


if __name__ == "__main__":
    main()
