"""Verify the offline desktop inputs and copy only the resources used at runtime."""

from __future__ import annotations

import argparse
import hashlib
from pathlib import Path

MANIFEST = Path(__file__).with_name("assets.sha256")
BUILD_ONLY = {"AppDockIcon.png", "TrellisMarks.svg"}


def check_assets(resources: Path, stage: Path | None = None) -> None:
    for line in MANIFEST.read_text(encoding="utf-8").splitlines():
        digest, name = line.split("  ", 1)
        if Path(name).is_absolute() or ".." in Path(name).parts:
            raise ValueError(f"invalid asset path: {name}")
        source = resources / name
        data = source.read_bytes()
        if hashlib.sha256(data).hexdigest() != digest:
            raise ValueError(f"unexpected SHA-256 for {source}")
        if stage is not None and name not in BUILD_ONLY:
            target = stage / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
            target.chmod(0o644)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("resources", type=Path)
    parser.add_argument("--stage", type=Path)
    args = parser.parse_args()
    try:
        check_assets(args.resources, args.stage)
    except (OSError, ValueError) as error:
        parser.exit(1, f"desktop assets: {error}\n")
    print("Desktop source assets verified")


if __name__ == "__main__":
    main()
