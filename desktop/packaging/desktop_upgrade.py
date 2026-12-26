"""Build the additional installer recognized by Trellis Desktop 3.0.9.

The old updater verifies the MLX runtime manifest, then calls list and
runtime-info before it can launch the new app. Only the migration DMG
contains this exact published runtime. Desktop itself uses lfm3_blood.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import plistlib
import shutil
import stat
import subprocess
import tarfile
from pathlib import Path

import audit_macho

ARCHIVE = "MLXL3-Engine-v3.0.6-arm64.tar.gz"
ARCHIVE_SHA256 = "faa341d81ea5be11bd366594f370476ee42abed947d6cebb69c73f2e898a2313"
RUNTIME = Path("Contents/Resources/runtime")
INFO = Path("Contents/Info.plist")
FILES = {"mlxl3", "libmlx.dylib", "libjaccl.dylib", "mlx.metallib"}
METADATA = "engine.json"
EXPECTED = FILES | {METADATA}
EXECUTABLES = FILES - {"mlx.metallib"}
MINIMUM = "26.2"


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(f"Trellis Desktop upgrade: {message}")


def digest(stream) -> str:
    sha = hashlib.sha256()
    for block in iter(lambda: stream.read(1024 * 1024), b""):
        sha.update(block)
    return sha.hexdigest()


def validate_manifest(raw: bytes) -> dict:
    data = json.loads(raw)
    require(
        data["schema"] == 1
        and data.get("backend") is None
        and data["version"] == "3.0.6"
        and data["release_tag"] == "engine-v3.0.6"
        and data["architecture"] == "arm64"
        and data["minimum_macos"] == MINIMUM + ".0"
        and data["minimum_app_version"] == "1.4.0"
        and data["bridge_protocol"] == 1
        and set(data["files"]) == FILES,
        "unexpected engine manifest",
    )
    return data["files"]


def runtime(archive: Path, folder: Path, stage: bool) -> None:
    # Keep one open file for the digest and extraction. No archive-defined
    # paths, permissions, symlinks or special files enter the bundle.
    with archive.open("rb") as source:
        require(digest(source) == ARCHIVE_SHA256, "wrong engine archive digest")
        source.seek(0)
        with tarfile.open(fileobj=source, mode="r:gz") as tar:
            members = tar.getmembers()
            require(
                len(members) == len(EXPECTED)
                and {m.name for m in members} == EXPECTED
                and all(m.isfile() for m in members),
                "unexpected archive layout",
            )
            if stage:
                folder.mkdir()
                for member in members:
                    payload = tar.extractfile(member)
                    if payload is None:
                        raise ValueError("missing archive entry")
                    path = folder / member.name
                    with path.open("xb") as target:
                        shutil.copyfileobj(payload, target)
                    path.chmod(0o755 if member.name in EXECUTABLES else 0o644)
            require(
                stat.S_ISDIR(folder.lstat().st_mode)
                and {p.name for p in folder.iterdir()} == EXPECTED
                and all(stat.S_ISREG((folder / f).lstat().st_mode) for f in EXPECTED),
                "incomplete runtime or unexpected link",
            )
            manifest = tar.extractfile(METADATA)
            if manifest is None:
                raise ValueError("missing engine manifest")
            raw = manifest.read()
            require(raw == (folder / METADATA).read_bytes(), "changed engine manifest")
            for name, record in validate_manifest(raw).items():
                file = folder / name
                require(file.stat().st_size == record["size"], f"wrong size of {name}")
                with file.open("rb") as handle:
                    require(
                        digest(handle) == record["sha256"], f"wrong digest of {name}"
                    )
                if name in EXECUTABLES:
                    require(os.access(file, os.X_OK), f"non-executable {name}")
                    subprocess.run(["lipo", file, "-verify_arch", "arm64"], check=True)
                    subprocess.run(
                        ["codesign", "--verify", "--strict", file], check=True
                    )


def check_app(app: Path, source: Path, archive: Path, stage: bool) -> None:
    require(app.resolve() != source.resolve(), "use a disposable copy")
    audit_macho.audit(source, "otool")
    subprocess.run(["codesign", "--verify", "--deep", "--strict", source], check=True)
    expected = plistlib.loads((source / INFO).read_bytes())
    require(
        source.name == app.name == "Trellis Desktop.app"
        and expected["CFBundleIdentifier"] == "io.mlxl3.desktop"
        and expected["CFBundleExecutable"] == "MLXL3Studio",
        "unexpected application identity",
    )
    require(
        all(
            not (app / parent).is_symlink()
            for parent in (INFO, *RUNTIME.parents, RUNTIME)
        ),
        "unexpected bundle link",
    )
    if stage:
        require(
            (source / INFO).read_bytes() == (app / INFO).read_bytes(), "plist mismatch"
        )
    expected["LSMinimumSystemVersion"] = MINIMUM
    if stage:
        (app / INFO).write_bytes(plistlib.dumps(expected, sort_keys=False))
    require(plistlib.loads((app / INFO).read_bytes()) == expected, "wrong metadata")
    runtime(archive, app / RUNTIME, stage)
    if not stage:
        subprocess.run(["codesign", "--verify", "--deep", "--strict", app], check=True)
        for relative in audit_macho.EXPECTED_MACHO:
            file = app / relative
            require(stat.S_ISREG(file.lstat().st_mode), f"missing {relative}")
            audit_macho.check_macho("otool", app, file, MINIMUM)
        require(
            os.readlink(app / "Contents/MacOS/trellis") == "MLXL3Studio",
            "invalid CLI alias",
        )


def main() -> None:
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("action", choices=["stage", "verify"])
    cli.add_argument("archive", type=Path)
    cli.add_argument("source", type=Path)
    cli.add_argument("app", type=Path)
    args = cli.parse_args()
    check_app(args.app, args.source, args.archive, args.action == "stage")
    print(f"Trellis Desktop migration {args.action} OK")


if __name__ == "__main__":
    main()
