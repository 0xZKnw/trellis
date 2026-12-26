"""Run release tests for all 20 sibling Blood packages and summarize the results.

Each sibling is copied into a temporary workspace with its own BLOOD_DB.
Locked dependencies are fetched there before running release tests.
Test processes are serialized under an exclusive fcntl flock using GPU_LOCK.

The default GPU lock is ../mix-stq1_0/build/lfm3-dflash2/gpu.lock when it
exists; otherwise a per-user temporary lock file is used. Missing package
directories, failed commands, zero-test suites, failed tests, and malformed
test reports all fail verification.
"""

from __future__ import annotations

import argparse
import contextlib
import fcntl
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from build_lfm3 import BLOOD_VERSION

ROOT = Path(__file__).resolve().parents[2]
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

# blood-llm-api 42c35aa uses .Blood http only in its example. Match the exact
# 0.0.19 lock so a local edit or any newer lock is checked as supplied.
LEGACY_LLM_LOCK = "ed3012fa72eccdaef0fae4b54597e0954646d9a60cf1767635085a54cdf59e8f"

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


def run_command(
    command: list[str], cwd: Path, db: Path
) -> subprocess.CompletedProcess[str]:
    try:
        return subprocess.run(
            command,
            cwd=str(cwd),
            env={
                "BLOOD_TOOLCHAIN": BLOOD_VERSION,
                **os.environ,
                "BLOOD_DB": str(db),
                "BLOOD_NO_VERDICT_CACHE": "1",
            },
            capture_output=True,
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


def run_package(
    blood: str, source: Path, target: str, lock_path: Path
) -> subprocess.CompletedProcess[str]:
    with tempfile.TemporaryDirectory(prefix=f"verify-{target}-") as tmp:
        db = Path(tmp) / "db"
        package = Path(tmp) / source.name
        shutil.copytree(
            source,
            package,
            ignore=shutil.ignore_patterns(".git", ".blood", "__pycache__"),
        )
        lock = package / "package.lock"
        if lock.is_file():
            if (
                source.name == "blood-llm-api"
                and hashlib.sha256(lock.read_bytes()).hexdigest() == LEGACY_LLM_LOCK
            ):
                print(
                    "blood-llm-api: using server/package.lock in temporary copy",
                    flush=True,
                )
                shutil.copyfile(ROOT / "server" / "package.lock", lock)
            result = run_command([blood, "pkg", "fetch"], package, db)
            if result.returncode:
                raise VerifyError(
                    f"blood pkg fetch failed (exit {result.returncode})\n"
                    + tail(result.stderr or result.stdout)
                )
        with gpu_lock(lock_path):
            return run_command(
                [blood, "--json", "test", target, "--release"], package, db
            )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description=__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument(
        "--blood",
        default=os.environ.get("BLOOD")
        or str(Path.home() / ".blood" / "bin" / "blood"),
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

        try:
            result = run_package(blood, pkg_dir, target, lock_path)
        except (OSError, VerifyError) as exc:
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

        counts = {
            key: report.get(key, -1)
            for key in (
                "picked",
                "executed",
                "cached",
                "passed",
                "failed",
                "skipped",
                "refused",
                "exit_code",
            )
        }
        if not all(type(value) is int and value >= 0 for value in counts.values()):
            report_failure(
                label,
                f"malformed test counts in JSON report {counts}",
                result.stderr or str(report.get("message") or report.get("error", "")),
            )
            failed_packages += 1
            continue

        passed = counts["passed"]
        failed = counts["failed"]
        skipped = counts["skipped"]
        total_passed += passed
        total_failed += failed
        total_skipped += skipped

        issues: list[str] = []
        if result.returncode != 0:
            issues.append(f"exit {result.returncode}")
        if counts["exit_code"] != 0:
            issues.append(f"exit_code={counts['exit_code']}")
        if counts["refused"] != 0:
            issues.append(f"{counts['refused']} refused")
        if report.get("release") is not True or report.get("listing") is not False:
            issues.append("expected a release test report")
        if report.get("ok") is not True:
            issues.append(f"ok={report.get('ok')!r}")
        if failed != 0:
            issues.append(f"{failed} failed")
        if passed == 0:
            issues.append("zero tests passed")
        if (
            counts["executed"] < passed
            or counts["picked"] < counts["executed"]
            or counts["cached"]
        ):
            issues.append("inconsistent or cached test verdicts")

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
        print(f"PASS {label}: {passed} passed, " + ", ".join(extras), flush=True)

    package_count = len(PACKAGE_SUFFIXES)
    summary = f"{total_passed} tests passed, {total_failed} failed" + (
        f", {total_skipped} skipped" if total_skipped else ""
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
