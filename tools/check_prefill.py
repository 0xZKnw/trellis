#!/usr/bin/env python3
"""Compare two Blood executables at fixed causal positions."""
import argparse
import fcntl
import hashlib
import math
from pathlib import Path
import struct
import subprocess
import tempfile


def forward(executable, model, ids, path):
    p = subprocess.run(
        [executable.resolve(), model, "--tokens", ",".join(map(str, ids)),
         "--generate", "4", "--logits", path],
        capture_output=True, text=True, timeout=120,
    )
    if p.returncode:
        raise RuntimeError(f"{executable}: {p.stderr[-1024:]}")
    raw = path.read_bytes()
    values = struct.unpack("<128000f", raw)
    if not all(map(math.isfinite, values)):
        raise ValueError(f"{executable}: non-finite logits")
    top = max(range(len(values)), key=values.__getitem__)
    line = next(s for s in p.stdout.splitlines() if s.startswith("GENERATED "))
    if int(line.split()[1].split(",")[0]) != top:
        raise ValueError(f"{executable}: incorrect argmax")
    return hashlib.sha256(raw).hexdigest(), top, line


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("reference", "candidate", "model", "lock"):
        parser.add_argument(arg, type=Path)
    parser.add_argument("--lengths", type=int, nargs="+", default=[1, 8, 32, 128, 256, 263, 499],
                        help="prompt lengths; both executables must fit four additional tokens")
    args = parser.parse_args()
    if not all(1 <= n <= 8192 - 4 for n in args.lengths) or len(set(args.lengths)) != len(args.lengths):
        parser.error("lengths must be distinct integers in 1..8188")
    # Distinct, fixed inputs across the 7-tap convolution wrap, 256-token
    # sliding window, partial batches and the second full window.
    tokens = [124894] + [1 + (i * 7919 + 103) % 120000 for i in range(max(args.lengths) - 1)]
    with args.lock.open("a") as lock, tempfile.TemporaryDirectory() as work:
        fcntl.flock(lock, fcntl.LOCK_EX)
        for n in args.lengths:
            ref, new = (
                forward(exe, args.model, tokens[:n], Path(work) / f"{n}-{i}.f32")
                for i, exe in enumerate((args.reference, args.candidate))
            )
            if new != ref:
                raise ValueError(f"{n} tokens: {ref} != {new}")
            print(f"{n:3} tokens: identical logits {new[0][:16]} and {new[2]}", flush=True)


if __name__ == "__main__":
    main()
