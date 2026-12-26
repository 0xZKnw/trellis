#!/usr/bin/env python3
"""Check an actual synthetic MoE prefill, including progress and final logits."""

from __future__ import annotations

import argparse
import array
import fcntl
import hashlib
import json
import math
import re
import subprocess
import sys
import time
from pathlib import Path

import qualify_bridge as qb

# Maximum context, final logit count. Explicit token IDs bypass tokenizers.
SPECS = {
    "nemochonk": (327680, 262144),
    "qwen4_moe": (262144, 248320),
    "muse_glimmer": (4096, 202048),
}
STEP = re.compile(r"PREFILL completed=(\d+) total=(\d+) elapsed_ns=(\d+)")
RSS_LIMIT = 12 * 1024**3


def prompt(arch: str, tokens: int) -> str:
    if arch not in SPECS or not 1 <= tokens <= SPECS[arch][0]:
        raise ValueError(f"unsupported model or token count: {arch}, {tokens}")
    # Reproduce the original Muse and Qwen diagnostics; two digits per ID
    # keep the longest Nano input below the macOS argument size limit.
    mul, block = (37, 23) if arch == "muse_glimmer" else (29, 17)
    return ",".join(str(10 + (i * mul + i // block) % 90) for i in range(tokens))


def validate(arch: str, tokens: int, output: bytes, status: str, logits: bytes) -> dict:
    expected = f"PROMPT {prompt(arch, tokens)}\nGENERATED \n".encode()
    if output != expected:
        raise ValueError("unexpected input echo or generated tokens")
    done = elapsed = steps = 0
    timing = None
    for line in status.splitlines():
        if line.startswith("PREFILL"):
            match = STEP.fullmatch(line)
            if not match or timing is not None:
                raise ValueError("malformed or late progress event")
            count, total, ns = map(int, match.groups())
            if total != tokens or not done < count <= tokens or ns <= elapsed:
                raise ValueError("inconsistent prefill progress")
            done, elapsed, steps = count, ns, steps + 1
        elif line.startswith("TIMING"):
            if timing is not None or done != tokens:
                raise ValueError("duplicate timing or incomplete prefill")
            timing = {}
            for field in line.split()[1:]:
                key, _, value = field.partition("=")
                if key in timing or not value.isdecimal():
                    raise ValueError("invalid timing field")
                timing[key] = int(value)
    if (
        not timing
        or timing.get("prompt") != tokens
        or timing.get("generated") != 0
        or not elapsed <= timing.get("prefill_ns", 0) <= timing.get("total_ns", 0)
    ):
        raise ValueError("missing or inconsistent final timing")
    if len(logits) != 4 * SPECS[arch][1]:
        raise ValueError("incorrect logit count")
    values = array.array("f", logits)
    if sys.byteorder != "little":
        values.byteswap()
    if not all(map(math.isfinite, values)):
        raise ValueError("nonfinite logits")
    return dict(steps=steps, timing=timing, logits=len(values), top=values.index(max(values)),
                logits_sha256=hashlib.sha256(logits).hexdigest())


def run(engine: Path, model: Path, dest: Path, tokens: int, timeout: int, lock: Path):
    config = model / "config.json"
    arch = json.loads(config.read_bytes())["model_type"]
    ids = prompt(arch, tokens)
    if timeout <= 0:
        raise ValueError("timeout must be positive")
    result = dict(architecture=arch, tokens=tokens, engine_sha256=qb.sha256_file(engine),
                  config_sha256=qb.sha256_file(config), passed=False, sampled_peak_rss_bytes=None)
    with lock.open("rb") as guard:
        fcntl.flock(guard, fcntl.LOCK_EX | fcntl.LOCK_NB)
        dest.mkdir(mode=0o700, parents=True, exist_ok=False)
        out, err, logits = (dest / f for f in ("stdout", "stderr", "logits.bin"))
        args = [engine, model, "--tokens", ids, "--context-length", str(tokens),
                "--generate", "0", "--logits", logits, "--timings", "--prefill", "--prefill-progress"]
        start = time.monotonic()
        try:
            with out.open("xb") as stdout, err.open("xb") as stderr:
                child = subprocess.Popen(args, stdout=stdout, stderr=stderr,
                                         stdin=subprocess.DEVNULL, pass_fds=(guard.fileno(),))
                try:
                    while True:
                        remaining = timeout - (time.monotonic() - start)
                        if remaining <= 0:
                            raise TimeoutError("wall time limit reached")
                        try:
                            code = child.wait(timeout=min(1.0, remaining))
                            break
                        except subprocess.TimeoutExpired:
                            rss = qb.tree_rss_bytes(child.pid)
                            if rss is not None:
                                result["sampled_peak_rss_bytes"] = max(
                                    rss, result["sampled_peak_rss_bytes"] or 0)
                                if rss > RSS_LIMIT:
                                    raise MemoryError("sampled RSS exceeded 12 GiB")
                finally:
                    if child.poll() is None:
                        child.kill()
                    result["exit_code"] = child.wait()
            if code:
                raise RuntimeError(f"engine exited with code {code}; see stderr")
            if qb.sha256_file(engine) != result["engine_sha256"]:
                raise RuntimeError("engine changed during prefill")
            if qb.sha256_file(config) != result["config_sha256"]:
                raise RuntimeError("model configuration changed during prefill")
            result.update(validate(arch, tokens, out.read_bytes(), err.read_text(), logits.read_bytes()))
            result["passed"] = True
        except BaseException as exc:
            result["error"] = f"{type(exc).__name__}: {exc}"
            raise
        finally:
            result["wall_seconds"] = time.monotonic() - start
            if err.exists():
                for line in err.read_text(errors="replace").splitlines():
                    if STEP.fullmatch(line):
                        result["last_reported_progress"] = line
            summary = json.dumps(result, indent=2)
            (dest / "summary.json").write_text(summary + "\n")
            print(summary)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("engine", type=Path)
    parser.add_argument("model", type=Path)
    parser.add_argument("output", type=Path, help="new directory for logs, logits and summary")
    parser.add_argument("--tokens", type=int, required=True)
    parser.add_argument("--timeout", type=int, default=6900, help="wall time limit in seconds")
    parser.add_argument("--authorize-gpu", action="store_true", required=True)
    args = parser.parse_args()
    run(args.engine.resolve(), args.model.resolve(), args.output.resolve(),
        args.tokens, args.timeout, qb.default_gpu_lock_path())


if __name__ == "__main__":
    main()
