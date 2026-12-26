#!/usr/bin/env python3
"""Qualify two Trellis Blood JSONL bridge executables with paired CPU-safe harness.

The production CLI refuses to start without --authorize-gpu, takes the shared
GPU lock for the whole run, records fingerprints/power/GPU isolation probes,
and only concludes on speed when workloads, texts and fingerprints all match.
It never starts a window.  The test suite drives the same production runner
with fake CPU child processes and fake probes only.

Example (only when the GPU session has been explicitly authorized):

  python3 tools/inference/models/qualify_bridge.py --authorize-gpu \
      --control ./old/lfm3_blood --candidate ./build/bin/lfm3_blood \
      --model "$MODEL_DIR" --draft "$DRAFT_DIR" --include-target \
      --output ".bench/qualify-$(date +%Y%m%d-%H%M%S)"
"""

from __future__ import annotations

import argparse
import fcntl
import hashlib
import json
import math
import os
import platform
import re
import select
import signal
import statistics
import subprocess
import sys
import tempfile
import time
from collections import deque
from collections.abc import Sequence
from contextlib import suppress
from dataclasses import dataclass
from pathlib import Path
from typing import Any

SCHEMA = "trellis-blood-qualify-bridge-v1"
MAX_LINE = 8_000_000
MAX_CONTEXT = 262144
MIB = 1024 * 1024
GIB = 1024 * MIB
COMPILER_NAMES = frozenset(
    {
        "blood",
        "blood-dev",
        "lfm3_blood",
        "lfm3_release",
        "mlxl3",
        "mlxl3-rs",
        "llama-server",
        "llama-cli",
        "clang",
        "clang++",
        "swiftc",
        "xcodebuild",
        "rustc",
        "cargo",
        "gcc",
        "g++",
        "metal",
        "metal-tt",
        "ld64.lld",
    }
)

PROMPTS = {
    "text": (
        "Explique en français, en deux paragraphes clairs et sans liste, pourquoi "
        "les forêts jouent un rôle important dans le cycle du carbone et comment "
        "leur gestion influence la quantité de carbone stockée."
    ),
    "code": (
        "Écris en Python une fonction merge_intervals(intervals) qui fusionne des "
        "intervalles qui se chevauchent ou se touchent, puis donne un exemple court. "
        "Réponds uniquement avec le code dans un bloc Markdown."
    ),
}
# Short, distinct warm-up prompt from stock-protocol/PROTOCOL.md.  It must
# never equal (or be a prefix of) a measured prompt: stock Nano ignores
# reuse_prompt_cache and snapshots a shared prefix on a 128-token boundary.
WARMUP_PROMPT = "Réponds uniquement : OK"
H_MIN = 32
FORBIDDEN_INHERITED_PREFIXES = ("MLXL3_", "TRELLIS_", "BLOOD_", "NEMO_")
STOCK_COLD_ENV = {
    "MLXL3_PROMPT_CACHE_MIB": "0",
    "MLXL3_QWEN4_PROMPT_CACHE": "0",
    "MLXL3_QWEN4_PREFIX_STORE": "0",
    "TRELLIS_NANO_BLOCK": "0",
}

METRICS = (
    ("wall_seconds", "s"),
    ("ttft_seconds", "s"),
    ("first_delta_wall_seconds", "s"),
    ("prefill_seconds", "s"),
    ("decode_seconds", "s"),
    ("elapsed_seconds", "s"),
    ("interface_overhead_seconds", "s"),
    ("interface_ttft_delta_seconds", "s"),
    ("prefill_tps", "tok/s"),
    ("decode_tps", "tok/s"),
    ("peak_rss_mib", "MiB"),
    ("rss_after_mib", "MiB"),
    ("driver_delta_mib", "MiB"),
)
RATIO_METRICS = {
    "wall_seconds": "lower_is_better",
    "ttft_seconds": "lower_is_better",
    "first_delta_wall_seconds": "lower_is_better",
    "prefill_seconds": "lower_is_better",
    "decode_seconds": "lower_is_better",
    "elapsed_seconds": "lower_is_better",
    "prefill_tps": "higher_is_better",
    "decode_tps": "higher_is_better",
    "peak_rss_mib": "lower_is_better",
}


class QualifyError(RuntimeError):
    pass


class AuthorizationError(QualifyError):
    pass


class InvalidRunError(QualifyError):
    """The run is not admissible: busy machine, bad environment, changed files."""


class DivergenceError(QualifyError):
    def __init__(self, message: str, details: dict[str, Any]):
        super().__init__(message)
        self.details = details


class ContaminationError(InvalidRunError):
    pass


class OperationTimeout(QualifyError):
    pass


class ProtocolError(QualifyError):
    pass


class EngineError(QualifyError):
    pass


class MemoryLimitError(QualifyError):
    pass


class ProbeError(QualifyError):
    pass


@dataclass
class Variant:
    label: str
    binary: Path
    draft: Path | None


@dataclass
class BenchmarkConfig:
    control: Path
    candidate: Path
    model: Path
    output: Path
    lock: Path
    control_draft: Path | None = None
    candidate_draft: Path | None = None
    include_target: bool = False
    draft_width: int = 3
    context_length: int = 2048
    max_tokens: int = 96
    temperature: float = 0.2
    top_k: int = 80
    repetition_penalty: float = 1.05
    seed: int = 1729
    runs: int = 6
    warmup: int = 1
    cases: tuple[str, ...] = ("text", "code")
    h_min: int = H_MIN
    request_timeout: float = 120.0
    startup_timeout: float = 240.0
    lock_timeout: float = 300.0
    # PROTOCOL.md budget: 12 GiB RSS per process, shared GPU lock.
    rss_limit_mib: float = 12288.0
    gpu_busy_percent: int = 10
    driver_limit_mib: float = 4096.0
    stabilization_timeout: float = 2.0
    stabilization_interval: float = 0.2
    power_source: str = "AC"


def default_gpu_lock_path() -> Path:
    # tools/inference/models/qualify_bridge.py -> trellis-blood -> Documents/mix-stq1_0/...
    return (
        Path(__file__).resolve().parents[4]
        / "mix-stq1_0"
        / "build"
        / "lfm3-dflash2"
        / "gpu.lock"
    )


def _is_number(value: Any) -> bool:
    return (
        isinstance(value, (int, float))
        and not isinstance(value, bool)
        and math.isfinite(value)
    )


def _is_int(value: Any) -> bool:
    return type(value) is int


def _sha256_text(text: str) -> str:
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def _brief(event: Any, limit: int = 300) -> str:
    text = json.dumps(event, ensure_ascii=False, separators=(",", ":"))
    return text if len(text) <= limit else text[: limit - 3] + "..."


def _short_error(exc: BaseException) -> str:
    return f"{type(exc).__name__}: {exc}"


def common_prefix_chars(left: str, right: str) -> int:
    """Length of the common decoded prefix, in Unicode code points.

    The bridge protocol streams text, not token ids, so this is a conservative
    text-prefix lower bound.  A horizon rerun must still verify that every
    sample produces exactly H generated tokens with identical text.
    """
    limit = min(len(left), len(right))
    index = 0
    while index < limit and left[index] == right[index]:
        index += 1
    return index


def isolated_environment(root: Path, *, stock: bool = False) -> dict[str, str]:
    """Build a clean per-process environment without inherited MLXL3/TRELLIS state.

    HOME, XDG_CACHE_HOME, MLXL3_HOME, HF_HOME and TMPDIR are fresh directories
    below `root`.  Only PATH/USER/LANG are copied from the parent, matching
    stock-protocol/plan.json env_policy.  For stock control processes the
    prompt-cache switches are forced off explicitly; the Blood candidate gets
    only its own clean environment and CLI arguments.
    """
    root = Path(root)
    root.mkdir(parents=True, exist_ok=True)
    env: dict[str, str] = {}
    for key in ("PATH", "USER", "LANG"):
        value = os.environ.get(key)
        if value:
            env[key] = value
    env.setdefault("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
    env.setdefault("LANG", "en_US.UTF-8")
    for key, sub in (
        ("HOME", "home"),
        ("XDG_CACHE_HOME", "cache"),
        ("MLXL3_HOME", "mlxl3-home"),
        ("HF_HOME", "hf-home"),
        ("TMPDIR", "tmp"),
    ):
        subdir = root / sub
        subdir.mkdir(parents=True, exist_ok=True)
        env[key] = str(subdir)
    if stock:
        env.update(STOCK_COLD_ENV)
        prefix = root / "qwen4-prefix"
        prefix.mkdir(parents=True, exist_ok=True)
        env["MLXL3_QWEN4_PREFIX_STORE_DIR"] = str(prefix)
    return env


# ---------------------------------------------------------------------------
# Fingerprints


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(4 * MIB), b""):
            digest.update(chunk)
    return digest.hexdigest()


def fingerprint_file(path: Path) -> dict[str, Any]:
    resolved = path.resolve()
    return {
        "path": str(resolved),
        "size_bytes": resolved.stat().st_size,
        "sha256": sha256_file(resolved),
    }


def fingerprint_tree(root: Path) -> dict[str, Any]:
    resolved = root.resolve()
    entries = []
    tree = hashlib.sha256()
    for path in sorted(resolved.rglob("*")):
        if not path.is_file():
            continue
        relative = path.relative_to(resolved).as_posix()
        size = path.stat().st_size
        digest = sha256_file(path)
        entries.append({"path": relative, "size_bytes": size, "sha256": digest})
        tree.update(f"{relative}\0{size}\0{digest}\n".encode())
    return {
        "root": str(resolved),
        "tree_sha256": tree.hexdigest(),
        "files": entries,
    }


def collect_artifacts(config: BenchmarkConfig, variants: Sequence[Variant]) -> dict[str, Any]:
    binaries = {}
    for variant in variants:
        resolved = variant.binary.resolve()
        if str(resolved) not in binaries:
            binaries[str(resolved)] = fingerprint_file(resolved)
    drafts = []
    seen_drafts = set()
    for variant in variants:
        if variant.draft is None:
            continue
        key = (variant.label, str(variant.draft.resolve()))
        if key in seen_drafts:
            continue
        seen_drafts.add(key)
        drafts.append(
            {"label": variant.label, "path": str(variant.draft.resolve()), **fingerprint_tree(variant.draft)}
        )
    harness = Path(__file__).resolve()
    return {
        "binaries": [binaries[key] for key in sorted(binaries)],
        "model": fingerprint_tree(config.model),
        "drafts": drafts,
        "harness": fingerprint_file(harness),
    }


# ---------------------------------------------------------------------------
# System probes (never called by the unit tests against the real machine)


class SystemProbes:
    # Only the bridge owned by this block may be resident during a measurement.
    bridge_pid: int | None = None

    def power(self) -> dict[str, Any]:
        try:
            battery = subprocess.check_output(
                ["pmset", "-g", "batt"], text=True, timeout=5
            )
            modes = subprocess.check_output(
                ["pmset", "-g", "custom"], text=True, timeout=5
            )
        except (OSError, subprocess.SubprocessError) as exc:
            raise ProbeError(f"cannot read power state: {exc}") from exc
        first_line = battery.splitlines()[0] if battery.splitlines() else ""
        if "AC Power" in first_line:
            source = "AC"
        elif "Battery Power" in battery:
            source = "Battery"
        else:
            raise ProbeError("cannot determine AC/Battery power source from pmset")
        section = modes.split(f"{source} Power:")[-1].split("Power:")[0]
        match = re.search(r"lowpowermode\s+(\d+)", section)
        if match is None:
            raise ProbeError(f"cannot read lowpowermode for {source} Power")
        percent = re.search(r"(\d+)%", battery)
        return {
            "source": source,
            "lowpowermode": int(match.group(1)),
            "battery_percent": int(percent.group(1)) if percent else None,
        }

    def gpu(self) -> dict[str, Any]:
        try:
            data = subprocess.check_output(
                ["ioreg", "-r", "-c", "AGXAccelerator", "-d", "1"],
                text=True,
                timeout=5,
            )
        except (OSError, subprocess.SubprocessError) as exc:
            raise ProbeError(f"cannot read AGXAccelerator state: {exc}") from exc

        def value(key: str) -> int:
            match = re.search(f'"{re.escape(key)}"=(\\d+)', data)
            if match is None:
                raise ProbeError(f"missing {key} in ioreg output")
            return int(match.group(1))

        return {
            "utilization_percent": value("Device Utilization %"),
            "in_use_mib": value("In use system memory") // MIB,
        }

    def compilers(self) -> list[str]:
        try:
            output = subprocess.check_output(
                ["ps", "-axo", "pid=,comm="], text=True, timeout=5
            )
        except (OSError, subprocess.SubprocessError) as exc:
            raise ProbeError(f"cannot list processes: {exc}") from exc
        found = []
        for line in output.splitlines():
            parts = line.strip().split(None, 1)
            if len(parts) != 2:
                continue
            pid, command = parts
            name = os.path.basename(command)
            if name in COMPILER_NAMES and pid != str(self.bridge_pid):
                found.append(f"{pid} {command}")
        return found


def _validate_power(state: Any) -> dict[str, Any]:
    if not isinstance(state, dict):
        raise ProbeError("power probe did not return an object")
    source = state.get("source")
    low = state.get("lowpowermode")
    if source not in ("AC", "Battery") or not _is_int(low) or low not in (0, 1):
        raise ProbeError(f"malformed power probe result: {state!r}")
    return state


def _validate_gpu(state: Any) -> dict[str, Any]:
    if not isinstance(state, dict):
        raise ProbeError("GPU probe did not return an object")
    util = state.get("utilization_percent")
    memory = state.get("in_use_mib")
    if not _is_int(util) or not 0 <= util <= 100 or not _is_int(memory) or memory < 0:
        raise ProbeError(f"malformed GPU probe result: {state!r}")
    return state


def _validate_compilers(value: Any) -> list[str]:
    if not isinstance(value, list) or not all(isinstance(item, str) for item in value):
        raise ProbeError("compiler probe must return a list of strings")
    return value


def capture_isolation(probes: Any) -> dict[str, Any]:
    return {
        "power": _validate_power(probes.power()),
        "gpu": _validate_gpu(probes.gpu()),
        "compilers": _validate_compilers(probes.compilers()),
    }


def isolation_problem(state: dict[str, Any], config: BenchmarkConfig, before: dict[str, Any] | None = None) -> str | None:
    power = state["power"]
    if power["source"] != config.power_source or power["lowpowermode"] != 0:
        return (
            f"power must remain {config.power_source} with low power mode off "
            f"(got {power['source']}, lowpowermode={power['lowpowermode']})"
        )
    if state["compilers"]:
        return "compiler/calculation process active: " + "; ".join(state["compilers"][:4])
    gpu = state["gpu"]
    if gpu["utilization_percent"] > config.gpu_busy_percent:
        return (
            f"GPU busy: {gpu['utilization_percent']}% > "
            f"{config.gpu_busy_percent}%"
        )
    if before is not None:
        delta = gpu["in_use_mib"] - before["gpu"]["in_use_mib"]
        if delta > config.driver_limit_mib:
            return (
                f"concurrent GPU memory growth {delta} MiB > "
                f"{config.driver_limit_mib:g} MiB"
            )
    return None


def capture_stabilized_isolation(
    probes: Any,
    config: BenchmarkConfig,
    before: dict[str, Any] | None = None,
) -> tuple[dict[str, Any], str | None, dict[str, Any]]:
    """Probe GPU immediately after work, then poll within a bounded window.

    The immediate probe is kept raw but never used alone to accuse the run of
    contamination: the same engine may still be draining its own work.  The
    verdict uses the last sample after the bounded stabilization window.
    """
    started = time.monotonic()
    deadline = started + config.stabilization_timeout
    immediate = _validate_gpu(probes.gpu())
    polls = [
        {
            "elapsed_seconds": 0.0,
            "utilization_percent": immediate["utilization_percent"],
            "in_use_mib": immediate["in_use_mib"],
        }
    ]
    last = immediate
    elapsed = 0.0
    while True:
        now = time.monotonic()
        if now >= deadline:
            elapsed = now - started
            break
        pause = min(config.stabilization_interval, max(0.0, deadline - now))
        if pause > 0:
            time.sleep(pause)
        last = _validate_gpu(probes.gpu())
        elapsed = time.monotonic() - started
        polls.append(
            {
                "elapsed_seconds": round(elapsed, 6),
                "utilization_percent": last["utilization_percent"],
                "in_use_mib": last["in_use_mib"],
            }
        )
        gpu_ok = last["utilization_percent"] <= config.gpu_busy_percent
        if before is not None:
            gpu_ok = gpu_ok and (
                max(0, last["in_use_mib"] - before["gpu"]["in_use_mib"])
                <= config.driver_limit_mib
            )
        if gpu_ok:
            break
    state = {
        "power": _validate_power(probes.power()),
        "gpu": last,
        "compilers": _validate_compilers(probes.compilers()),
    }
    problem = isolation_problem(state, config, before)
    raw = {
        "stabilization_seconds": round(elapsed, 6),
        "stabilization_timeout_seconds": config.stabilization_timeout,
        "polls": polls,
    }
    return state, problem, raw


def preflight(probes: Any, config: BenchmarkConfig, environment: dict[str, Any]) -> None:
    for key in ("MTL_DEBUG_LAYER", "MTL_CAPTURE_ENABLED"):
        if os.environ.get(key) == "1":
            raise InvalidRunError(f"{key}=1 must be disabled for measurements")
    state = capture_isolation(probes)
    environment["preflight"] = {
        "captured_at": time.time(),
        "power": state["power"],
        "gpu": state["gpu"],
        "compilers": state["compilers"],
        "loadavg": list(os.getloadavg()) if hasattr(os, "getloadavg") else None,
    }
    problem = isolation_problem(state, config)
    if problem is not None:
        raise InvalidRunError(problem)


# ---------------------------------------------------------------------------
# Shared GPU lock


def acquire_shared_lock(path: Path, timeout: float, on_wait: Any | None = None) -> int:
    path = path.expanduser()
    if not path.parent.is_dir():
        raise QualifyError(f"GPU lock directory does not exist: {path.parent}")
    try:
        fd = os.open(path, os.O_CREAT | os.O_RDWR, 0o644)
    except OSError as exc:
        raise QualifyError(f"cannot open GPU lock {path}: {exc}") from exc
    deadline = time.monotonic() + timeout
    announced = False
    try:
        while True:
            try:
                fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
                return fd
            except BlockingIOError:
                if not announced:
                    if on_wait is not None:
                        on_wait(path)
                    announced = True
                if time.monotonic() >= deadline:
                    raise QualifyError(f"timed out waiting for GPU lock {path}")
                time.sleep(0.05)
    except BaseException:
        with suppress(OSError):
            os.close(fd)
        raise


def release_lock(fd: int | None) -> None:
    if fd is None:
        return
    with suppress(OSError):
        fcntl.flock(fd, fcntl.LOCK_UN)
    with suppress(OSError):
        os.close(fd)


# ---------------------------------------------------------------------------
# JSONL bridge client


def tree_rss_bytes(pid: int) -> int | None:
    try:
        output = subprocess.check_output(
            ["ps", "-axo", "pid=,ppid=,rss="],
            stderr=subprocess.DEVNULL,
            text=True,
            timeout=2,
        )
    except (OSError, subprocess.SubprocessError):
        return None
    children: dict[int, list[int]] = {}
    rss: dict[int, int] = {}
    for line in output.splitlines():
        parts = line.split()
        if len(parts) != 3:
            continue
        try:
            p, pp, kb = int(parts[0]), int(parts[1]), int(parts[2])
        except ValueError:
            continue
        children.setdefault(pp, []).append(p)
        rss[p] = kb * 1024
    if pid not in rss:
        return None
    total = 0
    stack = [pid]
    seen = set()
    while stack:
        current = stack.pop()
        if current in seen:
            continue
        seen.add(current)
        total += rss.get(current, 0)
        stack.extend(children.get(current, ()))
    return total


def kill_process_tree(proc: subprocess.Popen, grace: float = 2.0) -> None:
    if proc.poll() is not None:
        return
    try:
        proc.wait(timeout=grace)
        return
    except subprocess.TimeoutExpired:
        pass
    with suppress(OSError):
        os.killpg(proc.pid, signal.SIGTERM)
    with suppress(OSError):
        proc.terminate()
    try:
        proc.wait(timeout=2.0)
        return
    except subprocess.TimeoutExpired:
        pass
    with suppress(OSError):
        os.killpg(proc.pid, signal.SIGKILL)
    with suppress(OSError):
        proc.kill()
    with suppress(OSError, subprocess.SubprocessError):
        proc.wait(timeout=5.0)


class BridgeClient:
    def __init__(
        self,
        argv: Sequence[str],
        env: dict[str, str],
        label: str,
        rss_limit_mib: float,
        context_length: int,
        env_root: Any | None = None,
    ):
        self.label = label
        self.context_length = context_length
        self.rss_limit_bytes = int(rss_limit_mib * MIB)
        self.env_root = env_root
        self.require_nano_reused = False
        # Kept open for the process lifetime and closed in close(); TemporaryFile has no context scope here.
        self.stderr_file = tempfile.TemporaryFile()  # noqa: SIM115
        try:
            self.proc = subprocess.Popen(
                list(argv),
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=self.stderr_file,
                bufsize=0,
                env=env,
                start_new_session=True,
            )
        except OSError as exc:
            self.stderr_file.close()
            if env_root is not None:
                with suppress(OSError):
                    env_root.cleanup()
            raise ProtocolError(
                f"{label}: cannot execute {argv[0]}: {exc}"
            ) from exc
        self.fd = self.proc.stdout.fileno()
        os.set_blocking(self.fd, False)
        self.stdin_fd = self.proc.stdin.fileno()
        os.set_blocking(self.stdin_fd, False)
        self.buffer = bytearray()
        self.eof = False
        self.recent: deque = deque(maxlen=20)
        self.peak_rss = 0
        self.request_peak_rss = 0
        self.next_rss_check = 0.0

    def stderr_tail(self, limit: int = 4000) -> str:
        try:
            fd = self.stderr_file.fileno()
            size = os.fstat(fd).st_size
            start = max(0, size - limit)
            return os.pread(fd, size - start, start).decode("utf-8", "replace").strip()
        except (OSError, ValueError):
            return ""

    def _sample_rss(self, force: bool = False) -> int | None:
        now = time.monotonic()
        if not force and now < self.next_rss_check:
            return None
        self.next_rss_check = now + 0.05
        rss = tree_rss_bytes(self.proc.pid)
        if rss is not None:
            self.peak_rss = max(self.peak_rss, rss)
            self.request_peak_rss = max(self.request_peak_rss, rss)
            if self.peak_rss > self.rss_limit_bytes:
                raise MemoryLimitError(
                    f"{self.label}: RSS {self.peak_rss / MIB:.1f} MiB exceeds "
                    f"{self.rss_limit_bytes / MIB:.1f} MiB cap"
                )
        return rss

    def send_raw(self, data: bytes, deadline: float) -> None:
        view = memoryview(data)
        while view:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise OperationTimeout(f"{self.label}: timed out writing request")
            try:
                _, writable, _ = select.select([], [self.stdin_fd], [], min(remaining, 0.2))
            except InterruptedError:
                continue
            if not writable:
                continue
            try:
                written = os.write(self.stdin_fd, view)
            except BlockingIOError:
                continue
            except (BrokenPipeError, OSError, ValueError) as exc:
                raise ProtocolError(f"{self.label}: cannot write stdin: {exc}") from exc
            if not isinstance(written, int) or written <= 0:
                raise ProtocolError(f"{self.label}: stdin write made no progress")
            view = view[written:]

    def send_json(self, obj: dict[str, Any], deadline: float) -> None:
        line = json.dumps(obj, ensure_ascii=False, separators=(",", ":")) + "\n"
        self.send_raw(line.encode("utf-8"), deadline)

    def _parse_line(self, raw: bytes) -> dict[str, Any] | None:
        if len(raw) > MAX_LINE:
            raise ProtocolError(f"{self.label}: event line exceeds {MAX_LINE} bytes")
        try:
            text = raw.decode("utf-8")
        except UnicodeDecodeError as exc:
            raise ProtocolError(f"{self.label}: invalid UTF-8 stdout: {exc}") from exc
        if not text.strip():
            return None
        try:
            event = json.loads(text)
        except json.JSONDecodeError as exc:
            raise ProtocolError(
                f"{self.label}: non-JSON stdout line: {text[:200]!r}"
            ) from exc
        if not isinstance(event, dict) or not isinstance(event.get("type"), str):
            raise ProtocolError(f"{self.label}: malformed event: {text[:200]!r}")
        self.recent.append(event)
        return event

    def next_event(self, deadline: float, label: str) -> dict[str, Any]:
        while True:
            newline = self.buffer.find(b"\n")
            if newline >= 0:
                raw = bytes(self.buffer[:newline])
                del self.buffer[: newline + 1]
                event = self._parse_line(raw)
                if event is not None:
                    return event
                continue
            if len(self.buffer) > MAX_LINE:
                raise ProtocolError(f"{self.label}: unterminated line exceeds {MAX_LINE} bytes")
            now = time.monotonic()
            if now >= deadline:
                raise OperationTimeout(f"{self.label}: timed out waiting for {label}")
            self._sample_rss()
            if self.eof:
                if self.buffer.strip():
                    raw = bytes(self.buffer)
                    self.buffer.clear()
                    event = self._parse_line(raw)
                    if event is not None:
                        return event
                    continue
                rc = self.proc.poll()
                detail = self.stderr_tail(800)
                raise ProtocolError(
                    f"{self.label}: stdout closed while waiting for {label}"
                    + (f" (exit {rc})" if rc is not None else "")
                    + (f": {detail}" if detail else "")
                )
            timeout = max(0.0, min(0.05, deadline - time.monotonic()))
            try:
                readable, _, _ = select.select([self.fd], [], [], timeout)
            except InterruptedError:
                continue
            if not readable:
                continue
            try:
                chunk = os.read(self.fd, 65536)
            except BlockingIOError:
                continue
            if chunk:
                self.buffer.extend(chunk)
                if len(self.buffer) > MAX_LINE and b"\n" not in self.buffer:
                    raise ProtocolError(f"{self.label}: unterminated line exceeds {MAX_LINE} bytes")
            else:
                self.eof = True

    def wait_ready(
        self,
        model_name: str,
        context_length: int,
        dflash_active: bool,
        timeout: float,
    ) -> dict[str, Any]:
        deadline = time.monotonic() + timeout
        seen_loading = False
        while True:
            event = self.next_event(deadline, "loading/ready")
            kind = event.get("type")
            if kind == "loading":
                if event.get("model") != model_name:
                    raise ProtocolError(
                        f"{self.label}: loading model {event.get('model')!r} != {model_name!r}"
                    )
                seen_loading = True
            elif kind == "ready":
                if not seen_loading:
                    raise ProtocolError(f"{self.label}: ready event before loading")
                if event.get("model") != model_name:
                    raise ProtocolError(
                        f"{self.label}: ready model {event.get('model')!r} != {model_name!r}"
                    )
                protocol = event.get("bridge_protocol")
                if not _is_int(protocol) or protocol != 1:
                    raise ProtocolError(
                        f"{self.label}: bridge_protocol must be 1, got {protocol!r}"
                    )
                if event.get("backend") != "metal" or event.get("mlx_enabled") is not False:
                    raise ProtocolError(f"{self.label}: expected native Metal with MLX disabled")
                limit = event.get("context_limit")
                if not _is_int(limit) or limit != context_length:
                    raise ProtocolError(
                        f"{self.label}: context_limit {limit!r} != {context_length}"
                    )
                model_limit = event.get("model_context_limit")
                if model_limit is not None and (
                    not _is_int(model_limit) or model_limit < context_length
                ):
                    raise ProtocolError(f"{self.label}: invalid model_context_limit {model_limit!r}")
                if event.get("dflash_active") is not dflash_active:
                    raise ProtocolError(
                        f"{self.label}: dflash_active {event.get('dflash_active')!r} "
                        f"!= expected {dflash_active!r}"
                    )
                load_seconds = event.get("load_seconds")
                if not _is_number(load_seconds) or load_seconds < 0:
                    raise ProtocolError(
                        f"{self.label}: invalid ready load_seconds {load_seconds!r}"
                    )
                return event
            elif kind == "error":
                raise EngineError(f"{self.label}: startup error: {event.get('message')!r}")
            else:
                raise ProtocolError(
                    f"{self.label}: unexpected {kind!r} during startup ({_brief(event)})"
                )

    def request(
        self,
        request: dict[str, Any],
        timeout: float,
        rss_limit_mib: float,
        *,
        dflash_active: bool,
        allow_missing_dflash: bool,
        allow_short: bool = False,
    ) -> dict[str, Any]:
        self.rss_limit_bytes = int(rss_limit_mib * MIB)
        rid = request["request_id"]
        label = f"{self.label}/{rid}"
        self.request_peak_rss = 0
        self._sample_rss(force=True)
        deadline = time.monotonic() + timeout
        start = time.perf_counter_ns()
        self.send_json(request, deadline)
        streamed: list[str] = []
        first_delta_wall: float | None = None
        context_seen = False
        generation_mode: dict[str, Any] | None = None
        while True:
            event = self.next_event(deadline, f"response to {rid}")
            kind = event.get("type")
            if event.get("request_id") != rid:
                raise ProtocolError(
                    f"{label}: expected request_id {rid!r}, got {event.get('request_id')!r} "
                    f"({_brief(event)})"
                )
            if kind == "generation_mode":
                if generation_mode is not None:
                    raise ProtocolError(f"{label}: duplicate generation_mode")
                if event.get("mtp_active") is not False:
                    raise ProtocolError(
                        f"{label}: mtp_active must be False, got {event.get('mtp_active')!r}"
                    )
                if event.get("dflash_active") is not dflash_active:
                    raise ProtocolError(
                        f"{label}: generation_mode.dflash_active "
                        f"{event.get('dflash_active')!r} != {dflash_active!r}"
                    )
                proposals = event.get("dflash_proposals")
                if proposals is not None and (
                    not _is_int(proposals)
                    or proposals < 0
                    or (not dflash_active and proposals != 0)
                    or (dflash_active and proposals == 0)
                ):
                    raise ProtocolError(
                        f"{label}: incoherent dflash_proposals {proposals!r} "
                        f"(dflash_active={dflash_active!r})"
                    )
                generation_mode = event
            elif kind == "context_usage":
                if context_seen:
                    raise ProtocolError(f"{label}: duplicate context_usage")
                if streamed:
                    raise ProtocolError(f"{label}: context_usage arrived after delta")
                used = event.get("used_tokens")
                limit = event.get("context_limit")
                if not _is_int(used) or used <= 0 or not _is_int(limit) or limit <= 0:
                    raise ProtocolError(f"{label}: malformed context_usage ({_brief(event)})")
                context_seen = True
                context_usage = (used, limit)
            elif kind == "delta":
                if not context_seen:
                    raise ProtocolError(f"{label}: delta arrived before context_usage")
                phase = event.get("phase")
                text = event.get("text")
                if phase != "answer" or not isinstance(text, str):
                    raise ProtocolError(f"{label}: malformed delta ({_brief(event)})")
                if text:
                    if first_delta_wall is None:
                        first_delta_wall = (time.perf_counter_ns() - start) / 1e9
                    streamed.append(text)
            elif kind == "complete":
                if not context_seen:
                    raise ProtocolError(f"{label}: complete arrived before context_usage")
                wall_seconds = (time.perf_counter_ns() - start) / 1e9
                self._sample_rss(force=True)
                answer = "".join(streamed)
                if not answer:
                    raise ProtocolError(f"{label}: no answer delta text was streamed")
                final_text = event.get("assistant_context")
                if not isinstance(final_text, str):
                    raise ProtocolError(f"{label}: complete.assistant_context is missing")
                if final_text != answer:
                    raise ProtocolError(
                        f"{label}: streamed answer {answer!r} != complete.assistant_context {final_text!r}"
                    )
                stats = validate_stats(
                    event.get("stats"),
                    request["max_tokens"],
                    self.context_length,
                    label,
                    dflash_active=dflash_active,
                    allow_missing_dflash=allow_missing_dflash,
                    allow_short=allow_short,
                    stop_reason=event.get("stop_reason"),
                    require_nano_reused=self.require_nano_reused,
                )
                if context_usage != (stats["prompt_tokens"], stats["context_limit"]):
                    raise ProtocolError(
                        f"{label}: context_usage {context_usage} inconsistent with stats "
                        f"prompt={stats['prompt_tokens']} limit={stats['context_limit']}"
                    )
                return {
                    "answer": answer,
                    "stats": stats,
                    "wall_seconds": wall_seconds,
                    "first_delta_wall_seconds": first_delta_wall,
                    "peak_rss_bytes": self.request_peak_rss or None,
                    "rss_after_bytes": tree_rss_bytes(self.proc.pid),
                    "stop_reason": event.get("stop_reason"),
                    "generation_mode": generation_mode,
                    "process_peak_rss_bytes": self.peak_rss or None,
                }
            elif kind == "cancelled":
                raise ProtocolError(f"{label}: generation was cancelled unexpectedly")
            elif kind == "error":
                raise EngineError(f"{label}: engine error: {event.get('message')!r}")
            else:
                raise ProtocolError(f"{label}: unexpected {kind!r} event ({_brief(event)})")

    def close(self) -> None:
        proc = self.proc
        with suppress(OSError, ValueError):
            if proc.stdin is not None:
                proc.stdin.close()
        kill_process_tree(proc, grace=2.0)
        if proc.stdout is not None:
            with suppress(OSError):
                proc.stdout.close()
        with suppress(OSError):
            self.stderr_file.close()
        env_root = getattr(self, "env_root", None)
        if env_root is not None:
            self.env_root = None
            with suppress(OSError):
                env_root.cleanup()


def _counter(stats: dict[str, Any], aliases: tuple[str, ...], label: str, name: str) -> tuple[int | None, bool]:
    """Return a normalized integer counter and whether any alias was present.

    Stock builds emit either `dflash_proposed` or `dflash_proposed_tokens`
    (and the MTP equivalents) depending on the backend.  Null aliases on
    disabled backends are treated as absent; ints must be non-negative and
    aliases present together must agree.
    """
    values = []
    for key in aliases:
        if key in stats and stats[key] is not None:
            value = stats[key]
            if not _is_int(value) or value < 0:
                raise ProtocolError(f"{label}: stats.{key} must be a non-negative integer")
            values.append((key, value))
    if not values:
        return None, False
    first_key, first_value = values[0]
    for key, value in values[1:]:
        if value != first_value:
            raise ProtocolError(
                f"{label}: inconsistent {name} aliases: "
                f"{first_key}={first_value} != {key}={value}"
            )
    return first_value, True


def validate_stats(
    stats: Any,
    expected_max_tokens: int,
    context_length: int,
    label: str,
    *,
    dflash_active: bool,
    allow_missing_dflash: bool,
    allow_short: bool = False,
    stop_reason: str | None = None,
    require_nano_reused: bool = False,
) -> dict[str, Any]:
    if not isinstance(stats, dict):
        raise ProtocolError(f"{label}: complete.stats is not an object")
    counts = {}
    for key in (
        "prompt_tokens",
        "generated_tokens",
        "cached_prompt_tokens",
        "evaluated_prompt_tokens",
        "context_used",
        "context_limit",
    ):
        value = stats.get(key)
        if not _is_int(value) or value < 0:
            raise ProtocolError(f"{label}: stats.{key} must be a non-negative integer, got {value!r}")
        counts[key] = value
    if counts["prompt_tokens"] <= 0:
        raise ProtocolError(f"{label}: stats.prompt_tokens must be positive")
    if counts["cached_prompt_tokens"] != 0:
        raise ProtocolError(
            f"{label}: benchmark requires a cold request (cached_prompt_tokens="
            f"{counts['cached_prompt_tokens']} != 0)"
        )
    expected_evaluated = counts["prompt_tokens"] - counts["cached_prompt_tokens"]
    if counts["evaluated_prompt_tokens"] != expected_evaluated:
        raise ProtocolError(
            f"{label}: evaluated_prompt_tokens {counts['evaluated_prompt_tokens']} "
            f"!= {expected_evaluated}"
        )
    if counts["generated_tokens"] > expected_max_tokens:
        raise ProtocolError(
            f"{label}: generated_tokens {counts['generated_tokens']} > max_tokens "
            f"{expected_max_tokens}"
        )
    if counts["generated_tokens"] != expected_max_tokens:
        short_reason = stop_reason if stop_reason is not None else stats.get("stop_reason")
        if not allow_short or short_reason in (None, "length", "max_tokens"):
            raise ProtocolError(
                f"{label}: generated_tokens {counts['generated_tokens']} != max_tokens "
                f"{expected_max_tokens}"
            )
    if counts["context_limit"] != context_length:
        raise ProtocolError(
            f"{label}: context_limit {counts['context_limit']} != {context_length}"
        )
    if counts["context_used"] != counts["prompt_tokens"] + counts["generated_tokens"]:
        raise ProtocolError(
            f"{label}: context_used {counts['context_used']} != prompt + generated"
        )
    if counts["context_used"] > counts["context_limit"]:
        raise ProtocolError(f"{label}: context_used exceeds context_limit")
    body = {}
    # A short warm-up that stops at EOS on its first token has no decode span;
    # the stock Nano bridge reports decode_tps=null in that exact case.  Such a
    # row is never a speed sample, so normalize only this allow_short edge case.
    no_decode_span = bool(allow_short and counts["generated_tokens"] <= 1)
    for key in ("ttft_seconds", "elapsed_seconds", "prefill_tps", "decode_tps"):
        value = stats.get(key)
        if key == "decode_tps" and no_decode_span and value in (None, 0, 0.0):
            body[key] = 0.0
            continue
        if not _is_number(value) or value < 0:
            raise ProtocolError(f"{label}: stats.{key} must be finite and non-negative")
        body[key] = float(value)
    if body["elapsed_seconds"] <= 0:
        raise ProtocolError(f"{label}: stats.elapsed_seconds must be positive")
    if body["prefill_tps"] <= 0 or (
        body["decode_tps"] <= 0 and not no_decode_span
    ):
        raise ProtocolError(f"{label}: stats prefill_tps/decode_tps must be positive")
    if body["ttft_seconds"] > body["elapsed_seconds"] + 1e-6:
        raise ProtocolError(
            f"{label}: ttft_seconds {body['ttft_seconds']} exceeds elapsed_seconds "
            f"{body['elapsed_seconds']}"
        )
    prefill = stats.get("prefill_seconds")
    if prefill is None:
        prefill = counts["evaluated_prompt_tokens"] / body["prefill_tps"]
    elif not _is_number(prefill) or prefill < 0:
        raise ProtocolError(f"{label}: stats.prefill_seconds must be finite and non-negative")
    decode = stats.get("decode_seconds")
    if decode is None:
        decode = (
            0.0
            if no_decode_span
            else max(counts["generated_tokens"] - 1, 0) / body["decode_tps"]
        )
    elif not _is_number(decode) or decode < 0:
        raise ProtocolError(f"{label}: stats.decode_seconds must be finite and non-negative")
    body["prefill_seconds"] = float(prefill)
    body["decode_seconds"] = float(decode)
    blocks, has_blocks = _counter(stats, ("dflash_blocks",), label, "dflash blocks")
    proposed, has_proposed = _counter(
        stats, ("dflash_proposed", "dflash_proposed_tokens"), label, "dflash proposed"
    )
    accepted, has_accepted = _counter(
        stats, ("dflash_accepted", "dflash_accepted_tokens"), label, "dflash accepted"
    )
    counters: dict[str, Any] = {
        "dflash_blocks": blocks,
        "dflash_proposed": proposed,
        "dflash_accepted": accepted,
    }
    any_dflash = has_blocks or has_proposed or has_accepted
    if any_dflash and not (has_blocks and has_proposed and has_accepted):
        present = [
            name
            for name, has in (
                ("dflash_blocks", has_blocks),
                ("dflash_proposed", has_proposed),
                ("dflash_accepted", has_accepted),
            )
            if has
        ]
        raise ProtocolError(
            f"{label}: partial dflash counters present ({', '.join(present)}); "
            "all three or none are required"
        )
    if not any_dflash:
        # Only an explicit legacy baseline (control without draft) may omit the
        # dflash counters; all enabled and candidate/target runs require them.
        if not allow_missing_dflash:
            raise ProtocolError(
                f"{label}: missing dflash counters "
                f"({'dflash active' if dflash_active else 'dflash disabled'})"
            )
    else:
        assert blocks is not None and proposed is not None and accepted is not None
        if dflash_active:
            if blocks > proposed:
                raise ProtocolError(f"{label}: dflash blocks {blocks} exceeds proposed {proposed}")
            if accepted > proposed:
                raise ProtocolError(
                    f"{label}: dflash accepted {accepted} exceeds proposed {proposed}"
                )
            if blocks == 0 and (proposed != 0 or accepted != 0):
                raise ProtocolError(
                    f"{label}: dflash blocks=0 is inconsistent with "
                    f"proposed={proposed}, accepted={accepted}"
                )
            if blocks > 0 and proposed == 0:
                raise ProtocolError(
                    f"{label}: dflash blocks={blocks} requires proposed > 0"
                )
        elif blocks != 0 or proposed != 0 or accepted != 0:
            raise ProtocolError(
                f"{label}: dflash counters must be zero when disabled "
                f"(blocks={blocks}, proposed={proposed}, accepted={accepted})"
            )

    nano = stats.get("nano_reused_tokens")
    if nano is not None:
        if not _is_int(nano) or nano < 0:
            raise ProtocolError(f"{label}: stats.nano_reused_tokens must be a non-negative integer")
        if nano != 0:
            raise ProtocolError(
                f"{label}: benchmark requires a cold request (nano_reused_tokens={nano} != 0)"
            )
    elif require_nano_reused:
        raise ProtocolError(f"{label}: missing stats.nano_reused_tokens for Nano cache check")

    stats_mtp_flag = stats.get("mtp_active")
    if stats_mtp_flag is not None:
        if not isinstance(stats_mtp_flag, bool):
            raise ProtocolError(f"{label}: stats.mtp_active must be a boolean")
        if stats_mtp_flag:
            raise ProtocolError(f"{label}: stats.mtp_active must be false in primary arms")
    mtp_proposed, has_mtp_proposed = _counter(
        stats, ("mtp_proposed", "mtp_proposed_tokens"), label, "mtp proposed"
    )
    mtp_accepted, has_mtp_accepted = _counter(
        stats, ("mtp_accepted", "mtp_accepted_tokens"), label, "mtp accepted"
    )
    mtp_blocks, has_mtp_blocks = _counter(stats, ("mtp_blocks",), label, "mtp blocks")
    if has_mtp_proposed != has_mtp_accepted:
        raise ProtocolError(f"{label}: partial mtp counters (proposed/accepted)")
    if has_mtp_proposed:
        assert mtp_proposed is not None and mtp_accepted is not None
        if mtp_accepted > mtp_proposed:
            raise ProtocolError(
                f"{label}: mtp accepted {mtp_accepted} exceeds proposed {mtp_proposed}"
            )
        if mtp_proposed != 0 or mtp_accepted != 0:
            raise ProtocolError(
                f"{label}: mtp counters must be zero when mtp is disabled "
                f"(proposed={mtp_proposed}, accepted={mtp_accepted})"
            )
    if has_mtp_blocks and mtp_blocks not in (0, None):
        raise ProtocolError(
            f"{label}: mtp_blocks must be zero when mtp is disabled (got {mtp_blocks})"
        )

    stats_stop_reason = stats.get("stop_reason")
    if stats_stop_reason is not None and not isinstance(stats_stop_reason, str):
        raise ProtocolError(f"{label}: stats.stop_reason must be a string")
    if stop_reason is not None and not isinstance(stop_reason, str):
        raise ProtocolError(f"{label}: complete.stop_reason must be a string")
    if (
        stop_reason is not None
        and stats_stop_reason is not None
        and stop_reason != stats_stop_reason
    ):
        raise ProtocolError(
            f"{label}: complete.stop_reason {stop_reason!r} != "
            f"stats.stop_reason {stats_stop_reason!r}"
        )
    stop_reason = stop_reason if stop_reason is not None else stats_stop_reason
    return {
        **counts,
        **body,
        **counters,
        "nano_reused_tokens": nano,
        "mtp_proposed": mtp_proposed,
        "mtp_accepted": mtp_accepted,
        "mtp_blocks": mtp_blocks,
        "stop_reason": stop_reason,
    }


# ---------------------------------------------------------------------------
# Benchmark runner


def variants_for(config: BenchmarkConfig) -> list[Variant]:
    control = Path(config.control).expanduser().resolve()
    candidate = Path(config.candidate).expanduser().resolve()
    control_draft = (
        Path(config.control_draft).expanduser().resolve()
        if config.control_draft is not None
        else None
    )
    candidate_draft = (
        Path(config.candidate_draft).expanduser().resolve()
        if config.candidate_draft is not None
        else None
    )
    variants = [Variant("control", control, control_draft), Variant("candidate", candidate, candidate_draft)]
    if config.include_target:
        variants.append(Variant("candidate-target", candidate, None))
    return variants


def validate_config(config: BenchmarkConfig) -> None:
    control = Path(config.control).expanduser().resolve()
    candidate = Path(config.candidate).expanduser().resolve()
    model = Path(config.model).expanduser().resolve()
    output = Path(config.output).expanduser()
    lock = Path(config.lock).expanduser()
    for label, binary in (("control", control), ("candidate", candidate)):
        if not binary.is_file() or not os.access(str(binary), os.X_OK):
            raise QualifyError(f"{label} binary is not executable: {binary}")
    if not model.is_dir():
        raise QualifyError(f"model directory does not exist: {model}")
    for name in ("model.safetensors", "tokenizer.json"):
        if not (model / name).is_file():
            raise QualifyError(f"missing {name} in model directory {model}")
    for label, draft in (
        ("control-draft", config.control_draft),
        ("candidate-draft", config.candidate_draft),
    ):
        if draft is None:
            continue
        resolved = Path(draft).expanduser().resolve()
        if not resolved.is_dir():
            raise QualifyError(f"{label} directory does not exist: {resolved}")
        for name in ("config.json", "model.safetensors"):
            if not (resolved / name).is_file():
                raise QualifyError(f"missing {name} in {label} directory {resolved}")
    if config.include_target and config.candidate_draft is None:
        raise QualifyError("include_target requires a candidate draft (--draft)")
    if not lock.parent.is_dir():
        raise QualifyError(f"GPU lock directory does not exist: {lock.parent}")
    if output.exists():
        raise QualifyError(f"output path already exists (refusing to overwrite): {output}")
    if not _is_int(config.runs) or config.runs < 6:
        raise QualifyError("runs must be at least 6 for a reportable qualification")
    if not _is_int(config.warmup) or config.warmup < 1:
        raise QualifyError("at least one warm-up is required")
    if not _is_int(config.context_length) or not 1 <= config.context_length <= MAX_CONTEXT:
        raise QualifyError(f"context_length must be in 1..{MAX_CONTEXT}")
    if not _is_int(config.max_tokens) or config.max_tokens <= 0:
        raise QualifyError("max_tokens must be positive")
    if not _is_int(config.top_k) or config.top_k < 0:
        raise QualifyError("top_k must be a non-negative integer")
    if not _is_number(config.temperature) or config.temperature < 0:
        raise QualifyError("temperature must be finite and non-negative")
    if not _is_number(config.repetition_penalty) or config.repetition_penalty <= 0:
        raise QualifyError("repetition_penalty must be finite and positive")
    if not _is_int(config.seed) or config.seed < 0:
        raise QualifyError("seed must be a non-negative integer")
    if not _is_int(config.draft_width) or not 1 <= config.draft_width <= 6:
        raise QualifyError("draft_width must be in 1..6")
    if not _is_int(config.h_min) or not 1 <= config.h_min <= config.max_tokens:
        raise QualifyError("h_min must be in 1..max_tokens")
    for name in (
        "request_timeout",
        "startup_timeout",
        "lock_timeout",
        "rss_limit_mib",
        "stabilization_timeout",
        "stabilization_interval",
    ):
        value = getattr(config, name)
        if not _is_number(value) or value <= 0:
            raise QualifyError(f"{name} must be finite and positive")
    if config.rss_limit_mib > 12288:
        raise QualifyError("rss_limit_mib must not exceed the 12288 MiB protocol budget")
    if config.stabilization_interval > config.stabilization_timeout:
        raise QualifyError("stabilization_interval must not exceed stabilization_timeout")
    if config.power_source not in ("AC", "Battery"):
        raise QualifyError("power_source must be AC or Battery")
    if not _is_int(config.gpu_busy_percent) or not 0 <= config.gpu_busy_percent <= 100:
        raise QualifyError("gpu_busy_percent must be in 0..100")
    if not _is_number(config.driver_limit_mib) or config.driver_limit_mib < 0:
        raise QualifyError("driver_limit_mib must be finite and non-negative")
    if not config.cases:
        raise QualifyError("at least one prompt case is required")
    unknown = [case for case in config.cases if case not in PROMPTS]
    if unknown:
        raise QualifyError(f"unknown prompt cases: {unknown}")
    if len(set(config.cases)) != len(config.cases):
        raise QualifyError("prompt cases must be unique")


def _config_dict(config: BenchmarkConfig) -> dict[str, Any]:
    return {
        "control": str(Path(config.control).expanduser().resolve()),
        "candidate": str(Path(config.candidate).expanduser().resolve()),
        "model": str(Path(config.model).expanduser().resolve()),
        "output": str(Path(config.output).expanduser().resolve()),
        "lock": str(Path(config.lock).expanduser().resolve()),
        "control_draft": str(Path(config.control_draft).expanduser().resolve())
        if config.control_draft is not None
        else None,
        "candidate_draft": str(Path(config.candidate_draft).expanduser().resolve())
        if config.candidate_draft is not None
        else None,
        "include_target": config.include_target,
        "draft_width": config.draft_width,
        "context_length": config.context_length,
        "max_tokens": config.max_tokens,
        "temperature": config.temperature,
        "top_k": config.top_k,
        "repetition_penalty": config.repetition_penalty,
        "seed": config.seed,
        "runs": config.runs,
        "h_min": config.h_min,
        "warmup": config.warmup,
        "cases": list(config.cases),
        "request_timeout": config.request_timeout,
        "startup_timeout": config.startup_timeout,
        "lock_timeout": config.lock_timeout,
        "rss_limit_mib": config.rss_limit_mib,
        "power_source": config.power_source,
        "gpu_busy_percent": config.gpu_busy_percent,
        "driver_limit_mib": config.driver_limit_mib,
        "stabilization_timeout": config.stabilization_timeout,
        "stabilization_interval": config.stabilization_interval,
        "prompts": {
            name: {"sha256": _sha256_text(PROMPTS[name]), "text": PROMPTS[name]}
            for name in config.cases
        },
    }


def _bridge_argv(config: BenchmarkConfig, variant: Variant, model: Path) -> list[str]:
    argv = [
        str(variant.binary),
        "bridge",
        str(model),
        "--context-length",
        str(config.context_length),
    ]
    if variant.draft is not None:
        argv += [
            "--dflash2",
            str(variant.draft.resolve()),
            "--draft-width",
            str(config.draft_width),
        ]
    return argv


def _request_body(
    config: BenchmarkConfig,
    variant: Variant,
    case_name: str,
    kind: str,
    repetition: int | None,
    warmup_index: int | None,
    startup_block: int,
) -> dict[str, Any]:
    suffix = (
        f"warmup{startup_block}-{warmup_index}"
        if kind == "warmup"
        else f"r{repetition}"
    )
    rid = f"qualify-{variant.label}-{case_name}-{suffix}"
    # Warm-ups use a short distinct prompt, never a measured prompt or its
    # prefix.  This avoids stock Nano's unconditional prefix snapshot/cache.
    content = WARMUP_PROMPT if kind == "warmup" else PROMPTS[case_name]
    dflash = variant.draft is not None
    body = {
        "type": "generate",
        "request_id": rid,
        "conversation_id": f"qualify-cold-{variant.label}-{case_name}-{suffix}",
        "messages": [{"role": "user", "content": content}],
        "max_tokens": config.max_tokens,
        "temperature": config.temperature,
        "top_k": config.top_k,
        "top_p": 1.0,
        "min_p": 0.0,
        "repetition_penalty": config.repetition_penalty,
        "presence_penalty": 0.0,
        "frequency_penalty": 0.0,
        "seed": config.seed,
        "reasoning_effort": "none",
        "reuse_prompt_cache": False,
        "memory_saver": False,
        "mtp": False,
        "mtp_depth": 1,
        "mtp_head_path": "",
        "dflash2": dflash,
        "dflash_mode": config.draft_width if dflash else 1,
        "mcp_enabled": False,
        "tools": [],
        "stop": [],
    }
    return body


def _write_json_atomic(path: Path, objs: Any) -> None:
    tmp = path.with_name(path.name + ".tmp")
    tmp.write_text(
        json.dumps(objs, ensure_ascii=False, indent=2, allow_nan=False) + "\n",
        encoding="utf-8",
    )
    os.replace(tmp, path)


def _summarize(samples: Sequence[dict[str, Any]], variants: Sequence[Variant], cases: Sequence[str]) -> dict[str, Any]:
    summary = {}
    for variant in variants:
        summary[variant.label] = {}
        for case_name in cases:
            rows = [
                row
                for row in samples
                if row["variant"] == variant.label and row["case"] == case_name
            ]
            entry = {"n_samples": len(rows), "metrics": {}}
            for key, unit in METRICS:
                values = [
                    float(row[key])
                    for row in rows
                    if _is_number(row.get(key))
                ]
                if values:
                    entry["metrics"][key] = {
                        "unit": unit,
                        "n": len(values),
                        "median": round(statistics.median(values), 9),
                        "min": round(min(values), 9),
                        "max": round(max(values), 9),
                        "range": round(max(values) - min(values), 9),
                    }
                else:
                    entry["metrics"][key] = None
            summary[variant.label][case_name] = entry
    return summary


def _summarize_loads(loads: Sequence[dict[str, Any]], variants: Sequence[Variant]) -> dict[str, Any]:
    summary = {}
    for variant in variants:
        rows = [row for row in loads if row["variant"] == variant.label]
        entry = {"n_loads": len(rows), "metrics": {}}
        for key, unit in (
            ("load_wall_seconds", "s"),
            ("engine_load_seconds", "s"),
            ("rss_after_load_mib", "MiB"),
        ):
            values = [float(row[key]) for row in rows if _is_number(row.get(key))]
            if values:
                entry["metrics"][key] = {
                    "unit": unit,
                    "n": len(values),
                    "median": round(statistics.median(values), 9),
                    "min": round(min(values), 9),
                    "max": round(max(values), 9),
                    "range": round(max(values) - min(values), 9),
                }
            else:
                entry["metrics"][key] = None
        summary[variant.label] = entry
    return summary


def _compare(summary: dict[str, Any], variants: Sequence[Variant], cases: Sequence[str]) -> dict[str, Any]:
    control = "control"
    comparisons = {}
    for variant in variants:
        if variant.label == control:
            continue
        comparisons[variant.label] = {}
        for case_name in cases:
            c_entry = summary[control][case_name]["metrics"]
            v_entry = summary[variant.label][case_name]["metrics"]
            per_metric = {}
            for key, direction in RATIO_METRICS.items():
                c_stat = c_entry.get(key)
                v_stat = v_entry.get(key)
                if not c_stat or not v_stat or c_stat["median"] <= 0:
                    per_metric[key] = None
                    continue
                ratio = v_stat["median"] / c_stat["median"]
                per_metric[key] = {
                    "control_median": c_stat["median"],
                    "variant_median": v_stat["median"],
                    "ratio_variant_over_control": round(ratio, 9),
                    "direction": direction,
                }
            comparisons[variant.label][case_name] = per_metric
    return comparisons


def _render_markdown(report: dict[str, Any]) -> str:
    lines = [
        "# Trellis Blood bridge qualification",
        "",
        f"- Status: **{report['status']}**",
        f"- Schema: `{report['schema']}`",
        f"- Conclusion: {report.get('conclusion', {}).get('reason', '')}",
    ]
    if report.get("error"):
        lines.append(f"- Error: `{report['error']}`")
    lines += ["", "## Artifacts", ""]
    artifacts = report.get("fingerprints") or {}
    if artifacts.get("model"):
        lines.append(f"- model tree sha256: `{artifacts['model']['tree_sha256']}`")
    for item in artifacts.get("binaries", []):
        lines.append(f"- binary `{item['path']}` sha256: `{item['sha256']}`")
    for item in artifacts.get("drafts", []):
        lines.append(
            f"- draft ({item['label']}) `{item['root']}` sha256: `{item['tree_sha256']}`"
        )
    lines += ["", "## Loads (one engine per block, unloaded before switch)", ""]
    for load in report.get("loads") or []:
        lines.append(
            f"- block {load.get('repetition')} / {load.get('variant')}: "
            f"load_wall={load.get('load_wall_seconds')}s, "
            f"engine_load={load.get('engine_load_seconds')}s, "
            f"rss_after_load_mib={load.get('rss_after_load_mib')}"
        )
    load_summary = report.get("load_summary")
    if load_summary:
        for label, entry in load_summary.items():
            parts = []
            for key, stat in entry["metrics"].items():
                if stat:
                    parts.append(
                        f"{key} median={stat['median']} range={stat['range']} (n={stat['n']})"
                    )
            lines.append(f"- {label} load summary: " + ", ".join(parts))
    lines += ["", "## Summary (measured samples only)", ""]
    summary = report.get("summary")
    if summary:
        for label, per_case in summary.items():
            for case_name, entry in per_case.items():
                lines.append(f"### {label} / {case_name} (n={entry['n_samples']})")
                lines.append("")
                lines.append("| metric | median | min | max | range | unit |")
                lines.append("| --- | ---: | ---: | ---: | ---: | --- |")
                for key, _unit in METRICS:
                    stat = entry["metrics"].get(key)
                    if stat is None:
                        continue
                    lines.append(
                        f"| {key} | {stat['median']} | {stat['min']} | {stat['max']} | "
                        f"{stat['range']} | {stat['unit']} |"
                    )
                lines.append("")
    else:
        lines.append("No speed conclusion: run is not valid for comparison.")
    if report.get("comparisons"):
        lines += ["", "## Ratios (variant / control; same model and parameters)", ""]
        for variant, per_case in report["comparisons"].items():
            for case_name, per_metric in per_case.items():
                for key, item in per_metric.items():
                    if item:
                        lines.append(
                            f"- {variant}/{case_name}/{key}: ratio={item['ratio_variant_over_control']} "
                            f"({item['direction']})"
                        )
    if report.get("divergences"):
        lines += ["", "## Divergences", ""]
        for item in report["divergences"]:
            lines.append(f"- {json.dumps(item, ensure_ascii=False)}")
    return "\n".join(lines) + "\n"


def run_benchmark(
    config: BenchmarkConfig,
    *,
    authorized: bool = False,
    probes: Any | None = None,
    on_lock_wait: Any | None = None,
) -> dict[str, Any]:
    """Run the production benchmark with injected probes (tests use fake CPU children)."""
    if not authorized:
        raise AuthorizationError(
            "GPU measurement refused: pass --authorize-gpu only after getting explicit "
            "authorization from the GPU-owning session"
        )
    validate_config(config)
    probes = probes if probes is not None else SystemProbes()
    model = Path(config.model).expanduser().resolve()
    output = Path(config.output).expanduser()
    output.mkdir(parents=True, exist_ok=False)
    variants = variants_for(config)

    report: dict[str, Any] = {
        "schema": SCHEMA,
        "status": "running",
        "error": None,
        "conclusion": {"texts_match": None, "speed": None, "reason": "run in progress"},
        "config": _config_dict(config),
        "environment": {},
        "fingerprints": {},
        "fingerprints_after": {},
        "loads": [],
        "load_summary": None,
        "warmups": [],
        "samples": [],
        "summary": None,
        "comparisons": None,
        "divergences": [],
        "evidence": {
            "harness": "production JSONL bridge runner",
            "real_engine_started": False,
        },
    }
    _write_json_atomic(output / "config.json", report["config"])
    ledger = (output / "ledger.jsonl").open("x", encoding="utf-8")
    lock_fd: int | None = None
    clients: dict[str, BridgeClient] = {}
    reference_texts: dict[str, dict[str, Any]] = {}
    final_status = "failed"

    def ledger_write(row: dict[str, Any]) -> None:
        ledger.write(json.dumps(row, ensure_ascii=False, allow_nan=False) + "\n")
        ledger.flush()

    try:
        lock_fd = acquire_shared_lock(Path(config.lock), config.lock_timeout, on_lock_wait)
        environment = {
            "platform": platform.platform(),
            "machine": platform.machine(),
            "python": sys.version.split()[0],
            "loadavg_start": list(os.getloadavg()) if hasattr(os, "getloadavg") else None,
        }
        report["environment"] = environment
        preflight(probes, config, environment)
        artifacts_before = collect_artifacts(config, variants)
        report["fingerprints"] = artifacts_before

        def start_variant(
            variant: Variant, block_index: int, order_index: int
        ) -> BridgeClient:
            # Strict <= gpu_busy_percent check at the launch boundary (no
            # stabilization shortcut before spawning a new engine).
            pre_launch = capture_isolation(probes)
            pre_problem = isolation_problem(pre_launch, config)
            if pre_problem is not None:
                environment["refused_launch"] = pre_launch
                raise ContaminationError(
                    f"before launching {variant.label} block {block_index}: {pre_problem}"
                )
            argv = _bridge_argv(config, variant, model)
            env_root = tempfile.TemporaryDirectory(prefix="tb-qualify-env-")
            env = isolated_environment(Path(env_root.name), stock=False)
            load_start = time.perf_counter_ns()
            client = BridgeClient(
                argv,
                env,
                variant.label,
                config.rss_limit_mib,
                config.context_length,
                env_root=env_root,
            )
            if isinstance(probes, SystemProbes):
                probes.bridge_pid = client.proc.pid
                report["evidence"]["real_engine_started"] = True
            try:
                ready = client.wait_ready(
                    model.name,
                    config.context_length,
                    variant.draft is not None,
                    config.startup_timeout,
                )
                load_wall_seconds = (time.perf_counter_ns() - load_start) / 1e9
                rss_bytes = client._sample_rss(force=True)
                after, problem, raw = capture_stabilized_isolation(
                    probes, config, pre_launch
                )
                immediate = raw["polls"][0]
                load_row = {
                    "kind": "load",
                    "variant": variant.label,
                    "repetition": block_index,
                    "block_index": block_index,
                    "order_index": order_index,
                    "binary": str(variant.binary),
                    "draft": str(variant.draft) if variant.draft is not None else None,
                    "argv": argv,
                    "load_wall_seconds": load_wall_seconds,
                    "engine_load_seconds": float(ready.get("load_seconds")),
                    "rss_after_load_mib": round(rss_bytes / MIB, 3)
                    if rss_bytes is not None
                    else None,
                    "gpu_before_percent": pre_launch["gpu"]["utilization_percent"],
                    "gpu_before_mib": pre_launch["gpu"]["in_use_mib"],
                    "gpu_after_immediate_percent": immediate["utilization_percent"],
                    "gpu_after_immediate_mib": immediate["in_use_mib"],
                    "gpu_after_stabilized_percent": after["gpu"]["utilization_percent"],
                    "gpu_after_stabilized_mib": after["gpu"]["in_use_mib"],
                    "gpu_polls": raw["polls"],
                    "stabilization_seconds": raw["stabilization_seconds"],
                    "stabilization_timeout_seconds": raw["stabilization_timeout_seconds"],
                    "power_source": after["power"]["source"],
                    "lowpowermode": after["power"]["lowpowermode"],
                    "ready": {
                        key: ready.get(key)
                        for key in (
                            "bridge_protocol",
                            "backend",
                            "version",
                            "runtime_version",
                            "context_limit",
                            "model_context_limit",
                            "dflash_active",
                        )
                    },
                    "isolation_ok": problem is None,
                }
                report["loads"].append(load_row)
                ledger_write(load_row)
                if problem is not None:
                    raise ContaminationError(
                        f"during {variant.label} load block {block_index}: {problem}"
                    )
                return client
            except BaseException:
                if isinstance(probes, SystemProbes):
                    probes.bridge_pid = None
                client.close()
                raise

        def append_row(row: dict[str, Any], bucket: str) -> None:
            report[bucket].append(row)
            ledger_write(row)

        def check_reference(row: dict[str, Any]) -> None:
            case_name = row["case"]
            ref = reference_texts.get(case_name)
            if ref is None:
                reference_texts[case_name] = {
                    "text": row["text"],
                    "sha256": row["text_sha256"],
                    "prompt_tokens": row["prompt_tokens"],
                    "generated_tokens": row["generated_tokens"],
                    "source": f"{row['variant']}/{row['kind']}",
                }
                return
            problems = []
            if row["text_sha256"] != ref["sha256"]:
                problems.append("answer text differs")
            if row["prompt_tokens"] != ref["prompt_tokens"] or row["generated_tokens"] != ref["generated_tokens"]:
                problems.append(
                    f"token counts differ (prompt {row['prompt_tokens']} vs {ref['prompt_tokens']}, "
                    f"generated {row['generated_tokens']} vs {ref['generated_tokens']})"
                )
            if problems:
                prefix = common_prefix_chars(row["text"], ref["text"])
                horizon = min(config.max_tokens, prefix)
                details = {
                    "case": case_name,
                    "variant": row["variant"],
                    "kind": row["kind"],
                    "reference_source": ref["source"],
                    "reference_sha256": ref["sha256"],
                    "got_sha256": row["text_sha256"],
                    "reference_text": ref["text"],
                    "got_text": row["text"],
                    "problems": problems,
                    "common_prefix_chars": prefix,
                    "h_min": config.h_min,
                    "suggested_horizon_tokens": horizon if prefix >= config.h_min else None,
                    "horizon_rerun_required": prefix >= config.h_min,
                    "non_conclusive": True,
                }
                report["divergences"].append(details)
                raise DivergenceError(
                    f"non-conclusive divergence in {case_name} ({row['variant']}/{row['kind']}): "
                    + ", ".join(problems)
                    + f"; common prefix {prefix} chars"
                    + (
                        f", rerun at H={horizon} tokens required"
                        if prefix >= config.h_min
                        else f" < H_min={config.h_min}"
                    ),
                    details,
                )

        def perform(
            variant: Variant,
            case_name: str,
            kind: str,
            repetition: int | None,
            warmup_index: int | None,
            order_index: int,
            block_index: int,
        ) -> None:
            client = clients[variant.label]
            payload = _request_body(
                config,
                variant,
                case_name,
                kind,
                repetition,
                warmup_index,
                block_index,
            )
            before = capture_isolation(probes)
            pre_problem = isolation_problem(before, config)
            if pre_problem is not None:
                raise ContaminationError(f"before {variant.label}/{case_name}: {pre_problem}")
            rid = payload["request_id"]
            result = client.request(
                payload,
                config.request_timeout,
                config.rss_limit_mib,
                dflash_active=variant.draft is not None,
                allow_missing_dflash=variant.label == "control" and variant.draft is None,
                allow_short=kind == "warmup",
            )
            after, post_problem, raw = capture_stabilized_isolation(
                probes, config, before
            )
            immediate = raw["polls"][0]
            stats = result["stats"]
            wall = result["wall_seconds"]
            first_delta = result["first_delta_wall_seconds"]
            peak_bytes = result["peak_rss_bytes"]
            rss_after = result["rss_after_bytes"]
            row: dict[str, Any] = {
                "kind": kind,
                "warmup": kind == "warmup",
                "variant": variant.label,
                "case": case_name,
                "repetition": repetition,
                "block_index": block_index,
                "warmup_index": warmup_index,
                "order_index": order_index,
                "request_id": rid,
                "conversation_id": payload["conversation_id"],
                "prompt_sha256": _sha256_text(
                    payload["messages"][0]["content"]
                ),
                "text": result["answer"],
                "text_sha256": _sha256_text(result["answer"]),
                "text_length": len(result["answer"]),
                "prompt_tokens": stats["prompt_tokens"],
                "generated_tokens": stats["generated_tokens"],
                "evaluated_prompt_tokens": stats["evaluated_prompt_tokens"],
                "cached_prompt_tokens": stats["cached_prompt_tokens"],
                "context_used": stats["context_used"],
                "context_limit": stats["context_limit"],
                "request": payload,
                "dflash_active": variant.draft is not None,
                "generation_mode": result.get("generation_mode"),
                "nano_reused_tokens": stats.get("nano_reused_tokens"),
                "mtp_proposed": stats.get("mtp_proposed"),
                "mtp_accepted": stats.get("mtp_accepted"),
                "dflash_blocks": stats.get("dflash_blocks"),
                "dflash_proposed": stats.get("dflash_proposed"),
                "dflash_accepted": stats.get("dflash_accepted"),
                "ttft_seconds": stats["ttft_seconds"],
                "prefill_seconds": stats["prefill_seconds"],
                "decode_seconds": stats["decode_seconds"],
                "elapsed_seconds": stats["elapsed_seconds"],
                "prefill_tps": stats["prefill_tps"],
                "decode_tps": stats["decode_tps"],
                "wall_seconds": wall,
                "first_delta_wall_seconds": first_delta,
                "interface_overhead_seconds": wall - stats["elapsed_seconds"],
                "interface_ttft_delta_seconds": (
                    first_delta - stats["ttft_seconds"] if first_delta is not None else None
                ),
                "peak_rss_mib": round(peak_bytes / MIB, 3) if peak_bytes is not None else None,
                "process_peak_rss_mib": round(
                    (result.get("process_peak_rss_bytes") or 0) / MIB, 3
                )
                if result.get("process_peak_rss_bytes") is not None
                else None,
                "rss_after_mib": round(rss_after / MIB, 3) if rss_after is not None else None,
                "gpu_before_percent": before["gpu"]["utilization_percent"],
                "gpu_before_mib": before["gpu"]["in_use_mib"],
                "gpu_after_immediate_percent": immediate["utilization_percent"],
                "gpu_after_immediate_mib": immediate["in_use_mib"],
                "gpu_after_stabilized_percent": after["gpu"]["utilization_percent"],
                "gpu_after_stabilized_mib": after["gpu"]["in_use_mib"],
                "gpu_after_percent": after["gpu"]["utilization_percent"],
                "gpu_polls": raw["polls"],
                "stabilization_seconds": raw["stabilization_seconds"],
                "stabilization_timeout_seconds": raw["stabilization_timeout_seconds"],
                "driver_delta_mib": max(
                    0, after["gpu"]["in_use_mib"] - before["gpu"]["in_use_mib"]
                ),
                "power_source": after["power"]["source"],
                "lowpowermode": after["power"]["lowpowermode"],
                "isolation_ok": post_problem is None,
            }
            append_row(row, "warmups" if kind == "warmup" else "samples")
            if post_problem is not None:
                raise ContaminationError(
                    f"during {variant.label}/{case_name}: {post_problem}"
                )
            # Warm-ups are short, distinct prompts and never enter the
            # measured text/token reference comparison.
            if kind != "warmup":
                check_reference(row)

        # Campaign: exactly one engine at a time. Each block loads one variant,
        # runs startup-local warm-ups (excluded), measures every prompt case
        # once, and unloads before the next variant is launched. Variant order
        # alternates between blocks.
        for block_index in range(config.runs):
            count = len(variants)
            shift = (block_index // 2) % count
            base = variants[shift:] + variants[:shift]
            order = base if block_index % 2 == 0 else list(reversed(base))
            for order_index, variant in enumerate(order):
                client = start_variant(variant, block_index, order_index)
                clients[variant.label] = client
                try:
                    for warmup_index in range(config.warmup):
                        for case_name in config.cases:
                            perform(
                                variant,
                                case_name,
                                "warmup",
                                block_index,
                                warmup_index,
                                order_index,
                                block_index,
                            )
                    for case_name in config.cases:
                        perform(
                            variant,
                            case_name,
                            "sample",
                            block_index,
                            None,
                            order_index,
                            block_index,
                        )
                finally:
                    if isinstance(probes, SystemProbes):
                        probes.bridge_pid = None
                    active = clients.pop(variant.label, None)
                    if active is not None:
                        with suppress(BaseException):
                            active.close()

        final_state, final_problem, final_raw = capture_stabilized_isolation(
            probes, config, environment["preflight"]
        )
        if final_problem is not None:
            raise ContaminationError(f"at end of run: {final_problem}")
        artifacts_after = collect_artifacts(config, variants)
        report["fingerprints_after"] = artifacts_after
        environment["loadavg_end"] = list(os.getloadavg()) if hasattr(os, "getloadavg") else None
        environment["power_end"] = final_state["power"]
        environment["gpu_end"] = final_state["gpu"]
        environment["final_isolation"] = final_raw
        if artifacts_after != artifacts_before:
            raise InvalidRunError(
                "artifact fingerprints changed during the run; report is not comparable"
            )
        summary = _summarize(report["samples"], variants, config.cases)
        comparisons = _compare(summary, variants, config.cases)
        report["summary"] = summary
        report["comparisons"] = comparisons
        report["load_summary"] = _summarize_loads(report["loads"], variants)
        report["conclusion"] = {
            "texts_match": True,
            "speed": "valid",
            "reason": (
                f"{config.runs} measured repetitions per case and build; texts, token "
                "counts and fingerprints matched; isolated machine checks passed"
            ),
        }
        report["status"] = "ok"
        final_status = "ok"
    except AuthorizationError:
        raise
    except DivergenceError as exc:
        report["status"] = "invalid"
        report["error"] = _short_error(exc)
        report["conclusion"] = {
            "texts_match": False,
            "speed": None,
            "reason": "text or workload divergence: no speed conclusion",
        }
        report["summary"] = None
        report["comparisons"] = None
        final_status = "invalid"
    except ContaminationError as exc:
        report["status"] = "invalid"
        report["error"] = _short_error(exc)
        report["conclusion"] = {
            "texts_match": None if not report["divergences"] else False,
            "speed": None,
            "reason": "concurrent load or environment contamination: no speed conclusion",
        }
        report["summary"] = None
        report["comparisons"] = None
        final_status = "invalid"
    except InvalidRunError as exc:
        report["status"] = "invalid"
        report["error"] = _short_error(exc)
        report["conclusion"] = {
            "texts_match": None,
            "speed": None,
            "reason": "invalid run conditions: no speed conclusion",
        }
        report["summary"] = None
        report["comparisons"] = None
        final_status = "invalid"
    except BaseException as exc:  # noqa: BLE001 - report every failure
        report["status"] = "failed"
        report["error"] = _short_error(exc)
        report["conclusion"] = {
            "texts_match": None,
            "speed": None,
            "reason": "measurement failed: no speed conclusion",
        }
        report["summary"] = None
        report["comparisons"] = None
        final_status = "failed"
    finally:
        for client in clients.values():
            with suppress(BaseException):
                client.close()
        release_lock(lock_fd)
        if ledger is not None:
            with suppress(OSError):
                ledger.close()
        if report["status"] == "running":
            report["status"] = "failed"
            report["error"] = report["error"] or "interrupted"
            report["conclusion"] = {
                "texts_match": None,
                "speed": None,
                "reason": "measurement interrupted: no speed conclusion",
            }
            final_status = "failed"
        # Do not rely on the success path to write a report.
        if final_status not in ("ok", "invalid", "failed"):
            report["status"] = "failed"
        _write_json_atomic(output / "report.json", report)
        (output / "report.md").write_text(_render_markdown(report), encoding="utf-8")
    return report


# ---------------------------------------------------------------------------
# CLI


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description=__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument("--authorize-gpu", action="store_true",
                        help="explicit authorization from the GPU-owning session (required)")
    parser.add_argument("--power-source", choices=("AC", "Battery"), default="AC",
                        help="require the same power source throughout the comparison (default: AC)")
    parser.add_argument("--control", type=Path, required=True, help="control bridge executable")
    parser.add_argument("--candidate", type=Path, required=True, help="candidate bridge executable")
    parser.add_argument("--model", type=Path, required=True, help="model directory (same for all builds)")
    parser.add_argument("--draft", type=Path, default=None, help="DFlash2 draft directory for candidate")
    parser.add_argument("--control-draft", type=Path, default=None,
                        help="optional DFlash2 draft directory for control")
    parser.add_argument("--include-target", action="store_true",
                        help="also measure candidate with speculation disabled")
    parser.add_argument("--draft-width", type=int, default=3, choices=range(1, 7))
    parser.add_argument("--context-length", type=int, default=2048)
    parser.add_argument("--max-tokens", type=int, default=96)
    parser.add_argument("--temperature", type=float, default=0.2)
    parser.add_argument("--top-k", type=int, default=80)
    parser.add_argument("--repetition-penalty", type=float, default=1.05)
    parser.add_argument("--seed", type=int, default=1729)
    parser.add_argument("--runs", type=int, default=6, help="measured repetitions per case and build (>= 6)")
    parser.add_argument("--warmup", type=int, default=1, help="warm-up repetitions per case and build (excluded)")
    parser.add_argument("--output", type=Path, required=True, help="new output directory")
    parser.add_argument("--lock", type=Path, default=default_gpu_lock_path(),
                        help="shared GPU flock path")
    parser.add_argument("--request-timeout", type=float, default=120.0)
    parser.add_argument("--startup-timeout", type=float, default=240.0)
    parser.add_argument("--lock-timeout", type=float, default=300.0)
    parser.add_argument("--rss-limit-mib", type=float, default=12288.0)
    parser.add_argument("--gpu-busy-percent", type=int, default=10)
    parser.add_argument("--h-min", type=int, default=H_MIN,
                        help="minimum common text prefix (code points) before a horizon rerun (default: 32)")
    parser.add_argument("--driver-limit-mib", type=float, default=4096.0)
    parser.add_argument("--stabilization-timeout", type=float, default=2.0,
                        help="bounded post-request/post-load GPU stabilization window (seconds)")
    parser.add_argument("--stabilization-interval", type=float, default=0.2,
                        help="poll interval inside the stabilization window (seconds)")
    return parser


def main(argv: Sequence[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    if not args.authorize_gpu:
        print(
            "REFUSED: no measurement started. Explicit --authorize-gpu is required after "
            "the GPU-owning session authorizes the run; shared GPU lock will be held.",
            file=sys.stderr,
        )
        return 2
    if args.runs < 6:
        parser.error("--runs must be at least 6 for a reportable qualification")
    if args.warmup < 1:
        parser.error("--warmup must be at least 1")
    config = BenchmarkConfig(
        control=args.control,
        candidate=args.candidate,
        model=args.model,
        output=args.output,
        lock=args.lock,
        control_draft=args.control_draft,
        candidate_draft=args.draft,
        include_target=args.include_target,
        draft_width=args.draft_width,
        context_length=args.context_length,
        max_tokens=args.max_tokens,
        temperature=args.temperature,
        top_k=args.top_k,
        repetition_penalty=args.repetition_penalty,
        seed=args.seed,
        runs=args.runs,
        warmup=args.warmup,
        request_timeout=args.request_timeout,
        startup_timeout=args.startup_timeout,
        lock_timeout=args.lock_timeout,
        rss_limit_mib=args.rss_limit_mib,
        h_min=args.h_min,
        power_source=args.power_source,
        gpu_busy_percent=args.gpu_busy_percent,
        driver_limit_mib=args.driver_limit_mib,
        stabilization_timeout=args.stabilization_timeout,
        stabilization_interval=args.stabilization_interval,
    )

    def announce(path: Path) -> None:
        print(f"waiting for shared GPU lock {path} ...", file=sys.stderr, flush=True)

    try:
        report = run_benchmark(
            config, authorized=True, on_lock_wait=announce
        )
    except QualifyError as exc:
        print(f"FAIL: {exc}", file=sys.stderr)
        return 1
    report_path = Path(args.output).expanduser() / "report.json"
    print(f"status={report['status']} report={report_path}")
    if report["error"]:
        print(f"detail: {report['error']}", file=sys.stderr)
    return 0 if report["status"] == "ok" else 1


if __name__ == "__main__":
    sys.exit(main())
