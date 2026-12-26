#!/usr/bin/env python3
"""Audit a packaged Trellis Desktop.app with otool, without executing the bundle.

The bundle is self-contained and links only macOS system libraries:
- only Contents/MacOS/MLXL3Studio, Contents/MacOS/lfm3_blood and
  Contents/MacOS/trellis-server, Pi and its pinned native module may be Mach-O.
- every dependency reported by ``otool -L`` must live under a system prefix;
- MLX, Rune, pi, Python and other language/embedded runtimes are refused in
  dependency paths even when they live under a system prefix;
- the only allowed link is the local CLI alias trellis -> MLXL3Studio;
- LC_RPATH load commands and extra Mach-O files are refused.
"""

from __future__ import annotations

import argparse
import os
import plistlib
import re
import subprocess
import sys
from pathlib import Path

EXPECTED_MACHO = frozenset(
    {
        "Contents/MacOS/MLXL3Studio",
        "Contents/MacOS/lfm3_blood",
        "Contents/MacOS/trellis-server",
        "Contents/Resources/pi/pi",
        "Contents/Resources/pi/native/darwin/prebuilds/darwin-arm64/darwin-platform.node",
    }
)

SYSTEM_PREFIXES = (
    "/usr/lib/",
    "/System/Library/",
    "/Library/Apple/System/Library/",
)

# Substrings chosen to match libmlx.dylib, libpython3.12.dylib, libnode.dylib,
# pi/pi, mlx.metallib, runtimes, etc. "pi" is short enough to need boundaries.
BANNED_SUBSTRINGS = (
    "mlx",
    "rune",
    "python",
    "javascriptcore",
    "node",
    "bun",
    "deno",
    "ruby",
    "perl",
    "lua",
    "php",
    "tcl",
    "jvm",
    "java",
    "dotnet",
    "coreclr",
    "mono",
    "wasm",
    "quickjs",
    "spidermonkey",
    "graal",
    "julia",
    "erlang",
    "elixir",
    "ocaml",
    "ghc",
    "runtime",
)

BANNED_PATTERNS = ((re.compile(r"(^|[/_.-])(?:lib)?pi($|[/_.-])"), "pi"),)

MACHO_MAGICS = frozenset(
    {
        b"\xfe\xed\xfa\xce",
        b"\xce\xfa\xed\xfe",
        b"\xfe\xed\xfa\xcf",
        b"\xcf\xfa\xed\xfe",
        b"\xca\xfe\xba\xbe",
        b"\xbe\xba\xfe\xca",
        b"\xca\xfe\xba\xbf",
        b"\xbf\xba\xfe\xca",
    }
)

DEPENDENCY_RE = re.compile(r"^\s*(?P<dep>.+?)\s+\(compatibility version ")


class AuditError(Exception):
    pass


def banned_hit(text: str) -> str | None:
    lower = text.lower()
    for token in BANNED_SUBSTRINGS:
        if token in lower:
            return token
    for pattern, label in BANNED_PATTERNS:
        if pattern.search(lower):
            return label
    return None


def is_macho(path: Path) -> bool:
    try:
        with path.open("rb") as handle:
            magic = handle.read(4)
    except OSError:
        return False
    return magic in MACHO_MAGICS


def run_otool(otool: str, *args: str) -> str:
    command = [otool, *args]
    try:
        result = subprocess.run(
            command,
            capture_output=True,
            timeout=30,
            text=True,
            check=False,
        )
    except (OSError, subprocess.TimeoutExpired) as exc:
        raise AuditError(f"cannot run {otool}: {exc}") from exc
    if result.returncode != 0:
        detail = result.stderr.strip() or result.stdout.strip()
        raise AuditError(f"{' '.join(command)} failed ({result.returncode}): {detail}")
    return result.stdout


def dependencies(otool: str, path: Path) -> list[str]:
    output = run_otool(otool, "-L", str(path))
    deps = []
    for line in output.splitlines():
        match = DEPENDENCY_RE.match(line)
        if match:
            deps.append(match.group("dep").strip())
    if not deps:
        raise AuditError(f"otool -L reported no dependencies for {path}")
    return deps


def system_version(raw: str) -> tuple[int, int, int]:
    match = re.fullmatch(r"([0-9]+)(?:\.([0-9]+))?(?:\.([0-9]+))?", raw)
    if not match:
        raise AuditError(f"invalid macOS version {raw!r}")
    return int(match[1]), int(match[2] or 0), int(match[3] or 0)


def check_deployment_target(output: str, minimum: str, relative: str) -> None:
    # Each arm64 executable must be usable on the oldest advertised system.
    targets = re.findall(r"^[ \t]*minos[ \t]+(\S+)[ \t]*$", output, re.MULTILINE)
    if len(targets) != 1:
        raise AuditError(f"{relative}: expected one macOS deployment target")
    if system_version(targets[0]) > system_version(minimum):
        raise AuditError(
            f"{relative}: requires macOS {targets[0]}, bundle advertises {minimum}"
        )


def rpaths(output: str) -> list[str]:
    found = []
    in_rpath = False
    for line in output.splitlines():
        stripped = line.strip()
        if stripped.startswith("cmd "):
            in_rpath = stripped == "cmd LC_RPATH"
            continue
        if in_rpath and stripped.startswith("path "):
            value = stripped[len("path ") :]
            value = value.split(" (offset", 1)[0].strip()
            found.append(value)
    return found


def check_dependency(dep: str, relative: str) -> None:
    hit = banned_hit(dep)
    if hit is not None:
        raise AuditError(f"{relative}: forbidden runtime dependency ({hit!r}): {dep}")
    if not dep.startswith(SYSTEM_PREFIXES) or os.path.normpath(dep) != dep:
        raise AuditError(
            f"{relative}: dependency outside macOS system locations: {dep}"
        )


def check_macho(otool: str, bundle: Path, path: Path, minimum: str) -> int:
    relative = path.relative_to(bundle).as_posix()
    deps = dependencies(otool, path)
    for dep in deps:
        check_dependency(dep, relative)
    output = run_otool(otool, "-l", str(path))
    check_deployment_target(output, minimum, relative)
    found_rpaths = rpaths(output)
    if found_rpaths:
        raise AuditError(
            f"{relative}: unexpected LC_RPATH (self-contained bundle): "
            + ", ".join(found_rpaths)
        )
    print(f"audit OK: {relative} ({len(deps)} system dependencies)")
    return len(deps)


def audit(bundle: Path, otool: str) -> None:
    if not bundle.is_dir():
        raise AuditError(f"not an app bundle directory: {bundle}")

    cli = bundle / "Contents/MacOS/trellis"
    if not cli.is_symlink() or os.readlink(cli) != "MLXL3Studio":
        raise AuditError("missing or invalid Desktop CLI alias")
    machos = []
    for root, dirs, files in os.walk(bundle, followlinks=False):
        dirs.sort()
        for name in dirs + files:
            path = Path(root) / name
            if path != cli and path.is_symlink():
                relative = path.relative_to(bundle).as_posix()
                raise AuditError(f"symlink in bundle is not allowed: {relative}")
        for name in sorted(files):
            path = Path(root) / name
            if path != cli and is_macho(path):
                machos.append(path)

    found = {path.relative_to(bundle).as_posix() for path in machos}
    missing = sorted(EXPECTED_MACHO - found)
    extra = sorted(found - EXPECTED_MACHO)
    if missing:
        raise AuditError("missing expected Mach-O binary: " + ", ".join(missing))
    if extra:
        raise AuditError("unexpected Mach-O binary in bundle: " + ", ".join(extra))

    try:
        info = plistlib.loads((bundle / "Contents/Info.plist").read_bytes())
    except (OSError, plistlib.InvalidFileException) as exc:
        raise AuditError(f"cannot read Info.plist: {exc}") from exc
    if not isinstance(info, dict) or not isinstance(
        info.get("LSMinimumSystemVersion"), str
    ):
        raise AuditError("missing LSMinimumSystemVersion in Info.plist")
    total = 0
    for path in sorted(machos):
        total += check_macho(otool, bundle, path, info["LSMinimumSystemVersion"])
    print(
        f"audit_macho: OK ({len(found)} Mach-O binaries, "
        f"{total} dependencies, system-only, no forbidden runtime)"
    )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bundle", type=Path, help="path to Trellis Desktop.app")
    parser.add_argument(
        "--otool",
        default="otool",
        help="otool executable to run (default: otool)",
    )
    args = parser.parse_args(argv)
    bundle = args.bundle.expanduser().resolve()
    try:
        audit(bundle, args.otool)
    except AuditError as exc:
        print(f"audit_macho: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
