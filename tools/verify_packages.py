#!/usr/bin/env python3
"""Run release tests for all 20 sibling Blood packages and summarize the results.

Each sibling directory `../blood-<suffix>` is tested with
`blood --json test <suffix with '-' -> '_'> --release`. If a sibling has a
`package.lock`, `blood pkg fetch` is run in that directory first. Test
processes are serialized under an exclusive fcntl flock using GPU_LOCK.

The default GPU lock is ../mix-stq1_0/build/lfm3-dflash2/gpu.lock when it
exists; otherwise a per-user temporary lock file is used. Missing package
directories, failed commands, zero-test suites, failed tests, and malformed
test reports all fail verification.
"""

from __future__ import annotations

import argparse
import contextlib
import fcntl
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_SIBLINGS = ROOT.parent
DEFAULT_MIX_LOCK = Path("mix-stq1_0/build/lfm3-dflash2/gpu.lock")

PACKAGE_SUFFIXES = (
    "metal",
    "exl3",
    "nn",
    "tensor",
    "tensor-metal",
    "safetensors",
    "tokenizers",
    "sampling",
    "attention",
    "compute-graph",
    "generation",
    "jinja",
    "kv-cache",
    "nn-metal",
    "sampling-metal",
    "moe",
    "quant",
    "speculative",
    "hub",
    "llm-api",
)

TAIL_LINES = 20
TAIL_CHARS = 2000


class VerifyError(RuntimeError):
    pass


def resolve_blood(value: str) -> str:
    path = Path(value).expanduser()
    if path.is_file():
        return str(path.resolve())
    found = shutil.which(value)
    if found:
        return found
    raise VerifyError(f"Blood executable not found: {value}")


def default_lock_path() -> Path:
    candidate = ROOT.parent / DEFAULT_MIX_LOCK
    if candidate.is_file():
        return candidate
    return Path(tempfile.gettempdir()) / "blood-gpu.lock"


@contextlib.contextmanager
def gpu_lock(path: Path):
    """Hold an exclusive fcntl flock on `path` for the duration of a GPU job."""
    path.parent.mkdir(parents=True, exist_ok=True)
    with open(path, "a+", encoding="utf-8") as handle:
        fcntl.flock(handle.fileno(), fcntl.LOCK_EX)
        try:
            yield
        finally:
            fcntl.flock(handle.fileno(), fcntl.LOCK_UN)


def run_command(command: list[str], cwd: Path) -> subprocess.CompletedProcess[str]:
    try:
        return subprocess.run(
            command,
            cwd=str(cwd),
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            errors="replace",
            check=False,
        )
    except OSError as exc:
        raise VerifyError(f"could not run {' '.join(command)}: {exc}") from exc


def tail(text: str, max_lines: int = TAIL_LINES, max_chars: int = TAIL_CHARS) -> str:
    lines = text.rstrip().splitlines()
    if not lines:
        return ""
    selected = "\n".join(lines[-max_lines:])
    if len(selected) > max_chars:
        selected = "..." + selected[-max_chars:]
    return selected


def parse_test_report(stdout: str) -> dict | None:
    text = stdout.strip()
    if not text:
        return None
    try:
        value = json.loads(text)
    except json.JSONDecodeError:
        start = text.find("{")
        end = text.rfind("}")
        if start < 0 or end <= start:
            return None
        try:
            value = json.loads(text[start : end + 1])
        except json.JSONDecodeError:
            return None
    return value if isinstance(value, dict) else None


def report_failure(label: str, message: str, output: str = "") -> None:
    print(f"FAIL {label}: {message}", file=sys.stderr, flush=True)
    detail = tail(output)
    if detail:
        for line in detail.splitlines():
            print(f"  {line}", file=sys.stderr, flush=True)


def fetch_package(blood: str, pkg_dir: Path) -> tuple[bool, str]:
    """Fetch locked dependencies when package.lock exists."""
    if not (pkg_dir / "package.lock").is_file():
        return True, ""
    try:
        result = run_command([blood, "pkg", "fetch"], pkg_dir)
    except VerifyError as exc:
        return False, str(exc)
    if result.returncode != 0:
        detail = result.stderr or result.stdout
        return False, f"blood pkg fetch failed (exit {result.returncode})\n{detail}"
    return True, ""


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description=__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument(
        "--blood",
        default=os.environ.get("BLOOD") or str(Path.home() / ".blood" / "bin" / "blood"),
        help="Blood executable (default: $BLOOD or ~/.blood/bin/blood)",
    )
    parser.add_argument(
        "--gpu-lock",
        default=os.environ.get("GPU_LOCK") or None,
        help="GPU flock path (default: $GPU_LOCK, else mix-stq1_0 lock if present)",
    )
    parser.add_argument(
        "--siblings",
        default=str(DEFAULT_SIBLINGS),
        help="directory containing blood-* sibling packages (default: repository parent)",
    )
    args = parser.parse_args(argv)

    siblings = Path(args.siblings).expanduser().resolve()
    raw_lock = (args.gpu_lock or "").strip()
    lock_path = Path(raw_lock).expanduser() if raw_lock else default_lock_path()

    missing = [
        suffix
        for suffix in PACKAGE_SUFFIXES
        if not (siblings / f"blood-{suffix}").is_dir()
    ]
    if missing:
        for suffix in missing:
            print(
                f"FAIL blood-{suffix}: missing package directory "
                f"{siblings / f'blood-{suffix}'}",
                file=sys.stderr,
            )
        print(
            f"verify-libs: FAIL {len(missing)} of {len(PACKAGE_SUFFIXES)} "
            "package directories are absent",
            file=sys.stderr,
        )
        return 1

    try:
        blood = resolve_blood(args.blood)
    except VerifyError as exc:
        print(f"verify-libs: FAIL {exc}", file=sys.stderr)
        return 1

    print(
        f"verify-libs: testing {len(PACKAGE_SUFFIXES)} packages "
        f"(gpu lock: {lock_path})",
        flush=True,
    )

    failed_packages = 0
    total_passed = 0
    total_failed = 0
    total_skipped = 0

    for suffix in PACKAGE_SUFFIXES:
        pkg_dir = siblings / f"blood-{suffix}"
        target = suffix.replace("-", "_")
        label = f"blood-{suffix} ({target})"

        ok, fetch_error = fetch_package(blood, pkg_dir)
        if not ok:
            report_failure(label, fetch_error.splitlines()[0], "\n".join(fetch_error.splitlines()[1:]))
            failed_packages += 1
            continue

        command = [blood, "--json", "test", target, "--release"]
        try:
            with gpu_lock(lock_path):
                result = run_command(command, pkg_dir)
        except VerifyError as exc:
            report_failure(label, str(exc))
            failed_packages += 1
            continue

        report = parse_test_report(result.stdout)
        if report is None:
            detail = result.stderr or result.stdout
            report_failure(
                label,
                f"missing or malformed JSON test report (exit {result.returncode})",
                detail,
            )
            failed_packages += 1
            continue

        passed_raw = report.get("passed")
        failed_raw = report.get("failed", 0)
        skipped_raw = report.get("skipped", 0)
        if not all(
            isinstance(value, int) and not isinstance(value, bool) and value >= 0
            for value in (passed_raw, failed_raw, skipped_raw)
        ):
            report_failure(
                label,
                "malformed test counts in JSON report "
                f"(passed={passed_raw!r}, failed={failed_raw!r}, skipped={skipped_raw!r})",
                result.stderr,
            )
            failed_packages += 1
            continue

        passed = passed_raw
        failed = failed_raw
        skipped = skipped_raw
        total_passed += passed
        total_failed += failed
        total_skipped += skipped

        issues: list[str] = []
        if result.returncode != 0:
            issues.append(f"exit {result.returncode}")
        if report.get("ok") is not True:
            issues.append(f"ok={report.get('ok')!r}")
        if failed != 0:
            issues.append(f"{failed} failed")
        if passed == 0:
            issues.append("zero tests passed")

        if issues:
            report_failure(
                label,
                f"{', '.join(issues)} (passed={passed}, failed={failed})",
                result.stderr,
            )
            failed_packages += 1
            continue

        extras = ["0 failed"]
        if skipped:
            extras.append(f"{skipped} skipped")
        cached = report.get("cached")
        if isinstance(cached, int) and not isinstance(cached, bool) and cached > 0:
            extras.append(f"{cached} cached")
        print(f"PASS {label}: {passed} passed, " + ", ".join(extras), flush=True)

    package_count = len(PACKAGE_SUFFIXES)
    summary = (
        f"{total_passed} tests passed, {total_failed} failed"
        + (f", {total_skipped} skipped" if total_skipped else "")
    )
    if failed_packages:
        print(
            f"verify-libs: FAIL {package_count - failed_packages}/{package_count} "
            f"packages passed; {summary}; {failed_packages} package(s) failed",
            file=sys.stderr,
            flush=True,
        )
        return 1

    print(
        f"verify-libs: PASS {package_count}/{package_count} packages; {summary}",
        flush=True,
    )
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except KeyboardInterrupt:
        print("verify-libs: interrupted", file=sys.stderr)
        sys.exit(130)
