#!/usr/bin/env python3
"""Validate LFM3 Rust forward reference and optionally a Blood LFM3 decoder.

Runs the local Rust Trellis CLI (`forward`) and, unless `--reference-only` is
given, the Blood executable (`<lfm3_blood> MODEL_DIR --tokens ... --generate 1
--logits FILE`). For each short prompt it compares the raw 128000-vocabulary
logits at the last prompt position (first next-token logits).

No model copies or persistent dumps are written. All temporary files live in a
temp directory, and every GPU subprocess runs while holding an exclusive flock
on the shared GPU lock file.

Run with the existing venv Python:
    ../mix-stq1_0/.venv/bin/python tools/inference/models/check_lfm3.py --reference-only
    ../mix-stq1_0/.venv/bin/python tools/inference/models/check_lfm3.py --blood ./build/bin/lfm3_blood
"""

from __future__ import annotations

import argparse
import fcntl
import json
import math
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from contextlib import contextmanager
from pathlib import Path
from runpy import run_path

try:
    import numpy as np
except ImportError as exc:  # pragma: no cover - environment guidance
    print(
        "FAIL: numpy is required; run with ../mix-stq1_0/.venv/bin/python",
        file=sys.stderr,
    )
    raise SystemExit(1) from exc

VOCAB = 128000
RUST_LOGITS_BYTES = VOCAB * 4
DEFAULT_CASES = [
    (124894,),
    (124894, 123, 456),
    (124894, 123, 456, 789),
    (124894, 123, 456, 789, 1001),
]
DEFAULT_MEMORY_MB = 12288
# The Metal reference also writes caches under the disposable HOME. The
# former 64 MiB limit caused SIGXFSZ on the three-token Rust forward pass.
FSIZE_LIMIT_BYTES = 256 * 1024 * 1024

SCRIPT = Path(__file__).resolve()
TRELLIS_ROOT = SCRIPT.parents[3]
DOCS_ROOT = TRELLIS_ROOT.parent


class CheckError(RuntimeError):
    pass


def default_mix_root() -> Path:
    raw = os.environ.get("LFM3_MIX_ROOT") or os.environ.get("MIX_STQ1_0")
    if raw:
        return Path(raw).expanduser()
    return DOCS_ROOT / "mix-stq1_0"


def default_rust_binary(mix_root: Path) -> Path:
    raw = os.environ.get("LFM3_RUST_BIN") or os.environ.get("MLXL3_RS")
    if raw:
        return Path(raw).expanduser()
    candidates = [
        mix_root / "build/lfm3-dflash2/ar8-a/mlxl3-rs",
        mix_root / "target/release/mlxl3-rs",
    ]
    for candidate in candidates:
        if candidate.is_file():
            return candidate
    return candidates[0]


def default_model_dir(mix_root: Path) -> Path:
    raw = os.environ.get("LFM3_MODEL")
    if raw:
        return Path(raw).expanduser()
    return mix_root / "models/LFM3-1.7B-EXL3-5bpw"


def default_blood_binary() -> Path:
    raw = os.environ.get("LFM3_BLOOD")
    if raw:
        return Path(raw).expanduser()
    return TRELLIS_ROOT / "build/bin/lfm3_blood"


def default_lock_path(mix_root: Path) -> Path:
    helper = TRELLIS_ROOT / "tools/build/gpu_lock.py"
    return Path(run_path(str(helper))["default_lock_path"](mix_root))


def parse_args(argv=None):
    parser = argparse.ArgumentParser(
        description=__doc__.splitlines()[0],
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog=(
            "Environment overrides: LFM3_RUST_BIN (or MLXL3_RS), LFM3_MODEL, "
            "LFM3_BLOOD, LFM3_GPU_LOCK, LFM3_MIX_ROOT.\n"
            "Default paths are resolved relative to this script's sibling "
            "mix-stq1_0 checkout."
        ),
    )
    parser.add_argument("--rust", type=Path, help="Rust mlxl3-rs binary")
    parser.add_argument("--model", type=Path, help="LFM3 model directory")
    parser.add_argument("--blood", type=Path, help="Blood lfm3_blood executable")
    parser.add_argument("--lock", type=Path, help="GPU flock lock file")
    parser.add_argument("--mix-root", type=Path, help="mix-stq1_0 checkout path")
    parser.add_argument(
        "--reference-only",
        action="store_true",
        help="only run and validate the Rust reference; do not invoke Blood",
    )
    parser.add_argument(
        "--case",
        action="append",
        default=None,
        metavar="ID,ID,...",
        help="override prompt cases (repeatable comma-separated token IDs)",
    )
    parser.add_argument("--rust-timeout", type=float, default=180.0, help="seconds per Rust run")
    parser.add_argument("--blood-timeout", type=float, default=600.0, help="seconds per Blood run")
    parser.add_argument(
        "--memory-mb",
        type=int,
        default=DEFAULT_MEMORY_MB,
        help="RSS cap per subprocess (MiB)",
    )
    parser.add_argument("--max-kl", type=float, default=0.01, help="fail if KL(Rust||Blood) exceeds")
    parser.add_argument("--max-abs", type=float, default=0.5, help="fail if max abs delta exceeds")
    parser.add_argument("--max-rms", type=float, default=0.1, help="fail if RMS delta exceeds")
    parser.add_argument(
        "--allow-top1-mismatch",
        action="store_true",
        help="do not fail solely because top-1 token differs",
    )
    args = parser.parse_args(argv)
    for name in ("rust_timeout", "blood_timeout"):
        value = getattr(args, name)
        if not math.isfinite(value) or value <= 0:
            parser.error(f"--{name.replace('_', '-')} must be positive and finite")
    if args.memory_mb <= 0:
        parser.error("--memory-mb must be positive")
    if args.max_kl < 0 or args.max_abs < 0 or args.max_rms < 0:
        parser.error("thresholds must be non-negative")
    return args


def parse_cases(raw_cases):
    if raw_cases is None:
        return list(DEFAULT_CASES)
    cases = []
    for raw in raw_cases:
        if not raw:
            raise CheckError("empty --case")
        tokens = []
        for part in raw.split(","):
            if not part or not part.isdigit():
                raise CheckError(f"invalid token in --case: {raw!r}")
            token = int(part)
            if not 0 <= token < VOCAB:
                raise CheckError(f"token {token} outside [0, {VOCAB})")
            tokens.append(token)
        if not tokens:
            raise CheckError(f"empty token list in --case: {raw!r}")
        cases.append(tuple(tokens))
    return cases


@contextmanager
def acquire_lock(lock_path: Path):
    if not lock_path.parent.is_dir():
        raise CheckError(f"GPU lock directory does not exist: {lock_path.parent}")
    with lock_path.open("a") as handle:
        try:
            fcntl.flock(handle.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            print(f"waiting for exclusive GPU lock {lock_path} ...", flush=True)
            fcntl.flock(handle.fileno(), fcntl.LOCK_EX)
        yield


def kill_process_group(proc: subprocess.Popen):
    try:
        os.killpg(proc.pid, signal.SIGKILL)
    except ProcessLookupError:
        pass
    try:
        proc.wait(timeout=5)
    except subprocess.TimeoutExpired:
        proc.kill()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            pass


def tree_rss_bytes(root_pid: int):
    """Return RSS of root_pid and descendants in bytes, or None if unknown."""
    try:
        result = subprocess.run(
            ["ps", "-axo", "pid=,ppid=,rss="],
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
            timeout=2,
            check=False,
        )
    except (OSError, subprocess.TimeoutExpired):
        return None
    if result.returncode != 0:
        return None
    children: dict[int, list[int]] = {}
    rss = {}
    for line in result.stdout.splitlines():
        parts = line.split()
        if len(parts) != 3:
            continue
        try:
            pid, ppid, rss_kb = int(parts[0]), int(parts[1]), int(parts[2])
        except ValueError:
            continue
        children.setdefault(ppid, []).append(pid)
        rss[pid] = rss_kb * 1024
    total = 0
    seen = set()
    stack = [root_pid]
    while stack:
        pid = stack.pop()
        if pid in seen:
            continue
        seen.add(pid)
        total += rss.get(pid, 0)
        stack.extend(children.get(pid, []))
    return total


def tail_file(path: Path, limit: int = 1500) -> str:
    try:
        data = path.read_bytes()
    except OSError:
        return ""
    text = data[-limit:].decode("utf-8", errors="replace").strip()
    return text


def run_capped(
    cmd,
    *,
    timeout_s: float,
    memory_mb: int,
    env: dict,
    stdout_path: Path,
    stderr_path: Path,
    label: str,
):
    """Run cmd with wall timeout, CPU/file-size rlimits, and RSS polling."""
    cpu_soft = max(1, math.ceil(timeout_s)) + 2
    cpu_hard = cpu_soft + 5

    # Apply limits in an isolated interpreter before exec, avoiding Python
    # callbacks between fork and exec in a process importing NumPy.
    launcher = (
        "import os,resource,sys;"
        f"resource.setrlimit(resource.RLIMIT_CPU, ({cpu_soft},{cpu_hard}));"
        f"resource.setrlimit(resource.RLIMIT_FSIZE, ({FSIZE_LIMIT_BYTES},)*2);"
        "os.execv(sys.argv[1], sys.argv[1:])"
    )

    memory_limit = memory_mb * 1024 * 1024
    with open(stdout_path, "wb") as out_fh, open(stderr_path, "wb") as err_fh:
        try:
            proc = subprocess.Popen(
                [sys.executable, "-I", "-S", "-c", launcher, *map(str, cmd)],
                stdin=subprocess.DEVNULL,
                stdout=out_fh,
                stderr=err_fh,
                env=env,
                cwd=str(stdout_path.parent),
                start_new_session=True,
            )
        except OSError as exc:
            raise CheckError(f"{label}: could not start {cmd[0]!r}: {exc}") from exc

        started = time.monotonic()
        next_memory_check = started
        while True:
            returncode = proc.poll()
            if returncode is not None:
                break
            now = time.monotonic()
            if now - started > timeout_s:
                kill_process_group(proc)
                raise CheckError(
                    f"{label}: timed out after {timeout_s:.1f}s; stderr: "
                    f"{tail_file(stderr_path)!r}"
                )
            if now >= next_memory_check:
                rss = tree_rss_bytes(proc.pid)
                if rss is not None and rss > memory_limit:
                    kill_process_group(proc)
                    raise CheckError(
                        f"{label}: RSS {rss / (1024 * 1024):.1f} MiB exceeded cap "
                        f"{memory_mb} MiB"
                    )
                next_memory_check = now + 0.2
            time.sleep(0.05)

    if returncode != 0:
        stderr_tail = tail_file(stderr_path)
        if returncode < 0:
            how = f"signal {-returncode}"
        else:
            how = f"exit {returncode}"
        raise CheckError(f"{label}: failed ({how}); stderr: {stderr_tail!r}")
    return returncode


def make_subprocess_env(tmp_root: Path) -> dict:
    env = os.environ.copy()
    # Prevent experimental DFlash overrides from changing the forward pass.
    for key in ("MLXL3_LFM3_DFLASH2", "MLXL3_LFM3_WIDTH"):
        env.pop(key, None)
    dirs = {
        "HOME": tmp_root / "home",
        "TMPDIR": tmp_root / "tmp",
        "XDG_CACHE_HOME": tmp_root / "cache",
        "MLXL3_HOME": tmp_root / "mlxl3-home",
        "HF_HOME": tmp_root / "hf",
    }
    for key, path in dirs.items():
        path.mkdir(parents=True, exist_ok=True)
        env[key] = str(path)
    env["TRANSFORMERS_CACHE"] = str(tmp_root / "hf" / "transformers")
    env["PYTHONDONTWRITEBYTECODE"] = "1"
    return env


def decode_f16_bits(bits):
    values = np.asarray(bits, dtype=np.uint16).view(np.float16).astype(np.float64)
    return values


def parse_rust_forward(stdout_path: Path, tokens):
    try:
        text = stdout_path.read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError) as exc:
        raise CheckError(f"Rust forward output unreadable: {exc}") from exc
    lines = text.splitlines()
    if len(lines) != len(tokens):
        raise CheckError(
            f"Rust forward emitted {len(lines)} JSON rows for {len(tokens)} tokens"
        )
    last_values = None
    for index, (line, expected_token) in enumerate(zip(lines, tokens)):
        if not line.strip():
            raise CheckError(f"Rust forward row {index} is blank")
        try:
            row = json.loads(line)
        except ValueError as exc:
            raise CheckError(f"Rust forward row {index} is invalid JSON: {exc}") from exc
        if not isinstance(row, dict):
            raise CheckError(f"Rust forward row {index} is not a JSON object")
        token = row.get("token")
        if type(token) is not int or token != expected_token:
            raise CheckError(
                f"Rust forward row {index} token {token!r} != imposed {expected_token}"
            )
        bits = row.get("logits")
        if not isinstance(bits, list) or len(bits) != VOCAB:
            length = len(bits) if isinstance(bits, list) else type(bits).__name__
            raise CheckError(
                f"Rust forward row {index} logits shape invalid (len={length}, expected {VOCAB})"
            )
        if not all(type(v) is int and 0 <= v <= 65535 for v in bits):
            raise CheckError(f"Rust forward row {index} has non-u16 logits bits")
        if index == len(tokens) - 1:
            last_values = decode_f16_bits(bits)
    if last_values is None or last_values.shape != (VOCAB,):
        raise CheckError("Rust forward did not return the expected last logits vector")
    return last_values


def run_rust_forward(
    rust_bin: Path,
    model_dir: Path,
    registry_path: Path,
    tokens,
    *,
    work_dir: Path,
    env: dict,
    timeout_s: float,
    memory_mb: int,
):
    case_dir = Path(tempfile.mkdtemp(prefix="rust-", dir=work_dir))
    stdout_path = case_dir / "stdout.jsonl"
    stderr_path = case_dir / "stderr.txt"
    cmd = [
        rust_bin,
        "--registry",
        registry_path,
        "forward",
        model_dir,
        "--tokens",
        ",".join(str(t) for t in tokens),
    ]
    label = f"Rust forward tokens={list(tokens)}"
    run_capped(
        cmd,
        timeout_s=timeout_s,
        memory_mb=memory_mb,
        env=env,
        stdout_path=stdout_path,
        stderr_path=stderr_path,
        label=label,
    )
    values = parse_rust_forward(stdout_path, tokens)
    shutil.rmtree(case_dir, ignore_errors=True)
    return values


def run_blood_logits(
    blood_bin: Path,
    model_dir: Path,
    tokens,
    *,
    work_dir: Path,
    env: dict,
    timeout_s: float,
    memory_mb: int,
):
    case_dir = Path(tempfile.mkdtemp(prefix="blood-", dir=work_dir))
    stdout_path = case_dir / "stdout.txt"
    stderr_path = case_dir / "stderr.txt"
    logits_path = case_dir / "logits.f32"
    cmd = [
        blood_bin,
        model_dir,
        "--tokens",
        ",".join(str(t) for t in tokens),
        "--generate",
        "1",
        "--logits",
        logits_path,
    ]
    label = f"Blood tokens={list(tokens)}"
    try:
        run_capped(
            cmd,
            timeout_s=timeout_s,
            memory_mb=memory_mb,
            env=env,
            stdout_path=stdout_path,
            stderr_path=stderr_path,
            label=label,
        )
        if not logits_path.is_file() or logits_path.is_symlink():
            raise CheckError(f"{label}: did not write a regular logits file")
        size = logits_path.stat().st_size
        if size != RUST_LOGITS_BYTES:
            raise CheckError(
                f"{label}: logits file is {size} bytes, expected {RUST_LOGITS_BYTES} "
                f"({VOCAB} little-endian f32)"
            )
        values = np.fromfile(logits_path, dtype="<f4").astype(np.float64)
        if values.shape != (VOCAB,):
            raise CheckError(f"{label}: decoded logits shape {values.shape} != ({VOCAB},)")
        return values
    finally:
        # Never keep logits dumps beyond this invocation.
        try:
            logits_path.unlink()
        except FileNotFoundError:
            pass
        shutil.rmtree(case_dir, ignore_errors=True)


def finite_summary(values):
    finite = np.isfinite(values)
    return int(finite.sum())


def topk_info(values, k=5):
    order = np.argsort(-values, kind="stable")[:k]
    return [int(i) for i in order.tolist()], [float(values[i]) for i in order]


def log_softmax(values):
    max_value = float(np.max(values))
    shifted = values - max_value
    lse = max_value + math.log(float(np.sum(np.exp(shifted))))
    return values - lse


def compute_comparison(rust_values, blood_values):
    finite_rust = finite_summary(rust_values)
    finite_blood = finite_summary(blood_values)
    top1_rust_ids, top1_rust_vals = topk_info(rust_values, 5)
    top1_blood_ids, top1_blood_vals = topk_info(blood_values, 5)
    result = {
        "finite_rust": finite_rust,
        "finite_blood": finite_blood,
        "top1_rust": top1_rust_ids[0],
        "top1_blood": top1_blood_ids[0],
        "top1_rust_logit": top1_rust_vals[0],
        "top1_blood_logit": top1_blood_vals[0],
        "top5_rust": top1_rust_ids,
        "top5_blood": top1_blood_ids,
        "top5_values_rust": top1_rust_vals,
        "top5_values_blood": top1_blood_vals,
        "top5_overlap": len(set(top1_rust_ids) & set(top1_blood_ids)),
        "top5_equal": top1_rust_ids == top1_blood_ids,
    }
    if finite_rust == VOCAB and finite_blood == VOCAB:
        delta = blood_values - rust_values
        logp_rust = log_softmax(rust_values)
        logp_blood = log_softmax(blood_values)
        kl = float(np.sum(np.exp(logp_rust) * (logp_rust - logp_blood)))
        result.update(
            {
                "kl": max(0.0, kl),
                "max_abs": float(np.max(np.abs(delta))),
                "rms": float(np.sqrt(np.mean(delta * delta))),
                "delta_abs_max_at": int(np.argmax(np.abs(delta))),
            }
        )
    return result


def fmt_top5(ids, values):
    return " ".join(f"{i}:{v:.4f}" for i, v in zip(ids, values))


def run_reference_only(args, cases, rust_bin, model_dir, registry_path, work_root, env):
    for tokens in cases:
        rust_values = run_rust_forward(
            rust_bin,
            model_dir,
            registry_path,
            tokens,
            work_dir=work_root,
            env=env,
            timeout_s=args.rust_timeout,
            memory_mb=args.memory_mb,
        )
        finite_rust = finite_summary(rust_values)
        if finite_rust != VOCAB:
            raise CheckError(
                f"Rust reference tokens={list(tokens)} has {finite_rust}/{VOCAB} finite logits"
            )
        top_ids, top_vals = topk_info(rust_values, 5)
        print(
            f"REF tokens={list(tokens)} finite={finite_rust}/{VOCAB} "
            f"top1={top_ids[0]} (logit={top_vals[0]:.6f}) "
            f"top5=[{fmt_top5(top_ids, top_vals)}] "
            f"min={float(np.min(rust_values)):.6f} max={float(np.max(rust_values)):.6f}",
            flush=True,
        )
    print(
        f"PASS reference-only: {len(cases)} Rust forward case(s) produced finite "
        f"{VOCAB}-way logits",
        flush=True,
    )


def run_full(args, cases, rust_bin, blood_bin, model_dir, registry_path, work_root, env):
    failures = []
    for tokens in cases:
        rust_values = run_rust_forward(
            rust_bin,
            model_dir,
            registry_path,
            tokens,
            work_dir=work_root,
            env=env,
            timeout_s=args.rust_timeout,
            memory_mb=args.memory_mb,
        )
        if finite_summary(rust_values) != VOCAB:
            raise CheckError(f"Rust reference tokens={list(tokens)} has non-finite logits")
        blood_values = run_blood_logits(
            blood_bin,
            model_dir,
            tokens,
            work_dir=work_root,
            env=env,
            timeout_s=args.blood_timeout,
            memory_mb=args.memory_mb,
        )
        metrics = compute_comparison(rust_values, blood_values)
        print(
            f"CASE tokens={list(tokens)} finite_rust={metrics['finite_rust']}/{VOCAB} "
            f"finite_blood={metrics['finite_blood']}/{VOCAB}",
            flush=True,
        )
        print(
            f"  rust  top1={metrics['top1_rust']} ({metrics['top1_rust_logit']:.6f}) "
            f"top5=[{fmt_top5(metrics['top5_rust'], metrics['top5_values_rust'])}]",
            flush=True,
        )
        print(
            f"  blood top1={metrics['top1_blood']} ({metrics['top1_blood_logit']:.6f}) "
            f"top5=[{fmt_top5(metrics['top5_blood'], metrics['top5_values_blood'])}]",
            flush=True,
        )
        reasons = []
        if metrics["finite_rust"] != VOCAB:
            reasons.append(f"non-finite Rust logits ({metrics['finite_rust']}/{VOCAB})")
        if metrics["finite_blood"] != VOCAB:
            reasons.append(f"non-finite Blood logits ({metrics['finite_blood']}/{VOCAB})")
            print(
                f"  compare top1_match={metrics['top1_rust'] == metrics['top1_blood']} "
                f"top5_overlap={metrics['top5_overlap']}/5 kl=nan max_abs=nan rms=nan",
                flush=True,
            )
        else:
            top1_match = metrics["top1_rust"] == metrics["top1_blood"]
            print(
                f"  compare top1_match={top1_match} top5_equal={metrics['top5_equal']} "
                f"top5_overlap={metrics['top5_overlap']}/5 "
                f"kl={metrics['kl']:.6g} max_abs={metrics['max_abs']:.6g} "
                f"rms={metrics['rms']:.6g}",
                flush=True,
            )
            if metrics["kl"] > args.max_kl:
                reasons.append(f"KL {metrics['kl']:.6g} > {args.max_kl}")
            if metrics["max_abs"] > args.max_abs:
                reasons.append(f"max_abs {metrics['max_abs']:.6g} > {args.max_abs}")
            if metrics["rms"] > args.max_rms:
                reasons.append(f"rms {metrics['rms']:.6g} > {args.max_rms}")
            if not top1_match and not args.allow_top1_mismatch:
                reasons.append(
                    f"top1 mismatch (Rust {metrics['top1_rust']}, Blood {metrics['top1_blood']})"
                )
        if reasons:
            failures.append((tokens, reasons))
            for reason in reasons:
                print(f"  FAIL tokens={list(tokens)}: {reason}", flush=True)

    if failures:
        detail = "; ".join(
            f"{list(tokens)}: {', '.join(reasons)}" for tokens, reasons in failures
        )
        raise CheckError(f"{len(failures)} case(s) exceeded thresholds: {detail}")
    print(
        f"PASS: {len(cases)} case(s) matched within KL<={args.max_kl}, "
        f"max_abs<={args.max_abs}, rms<={args.max_rms}",
        flush=True,
    )


def main(argv=None):
    args = parse_args(argv)
    try:
        cases = parse_cases(args.case)
        mix_root = (args.mix_root or default_mix_root()).expanduser().resolve()
        rust_bin = (args.rust or default_rust_binary(mix_root)).expanduser().resolve()
        model_dir = (args.model or default_model_dir(mix_root)).expanduser().resolve()
        blood_bin = (args.blood or default_blood_binary()).expanduser().resolve()
        lock_path = (args.lock or default_lock_path(mix_root)).expanduser().resolve()

        if not rust_bin.is_file() or not os.access(rust_bin, os.X_OK):
            raise CheckError(f"Rust binary not found or not executable: {rust_bin}")
        if not model_dir.is_dir():
            raise CheckError(f"model directory not found: {model_dir}")
        converted = (
            "model-00001-of-00001.safetensors",
            "model.safetensors.index.json",
            "mlxl3_convert_report.json",
            "quantization_config.json",
        )
        if not (model_dir / "model.safetensors").is_file() and not all(
            (model_dir / name).is_file() for name in converted
        ):
            raise CheckError(f"missing LFM3 weights or incomplete Studio conversion in {model_dir}")
        if not args.reference_only and (not blood_bin.is_file() or not os.access(blood_bin, os.X_OK)):
            raise CheckError(
                f"Blood binary not found or not executable: {blood_bin} "
                f"(use --reference-only or --blood PATH)"
            )

        with tempfile.TemporaryDirectory(prefix="lfm3-check-") as tmp:
            tmp_root = Path(tmp)
            work_root = tmp_root / "work"
            work_root.mkdir()
            registry_path = tmp_root / "registry.json"
            registry_path.write_text(
                json.dumps({"version": 1, "models": {}}) + "\n", encoding="utf-8"
            )
            env = make_subprocess_env(tmp_root)

            with acquire_lock(lock_path):
                if args.reference_only:
                    run_reference_only(
                        args,
                        cases,
                        rust_bin,
                        model_dir,
                        registry_path,
                        work_root,
                        env,
                    )
                else:
                    run_full(
                        args,
                        cases,
                        rust_bin,
                        blood_bin,
                        model_dir,
                        registry_path,
                        work_root,
                        env,
                    )
        return 0
    except CheckError as exc:
        print(f"FAIL: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
