"""Private Qwen4 MTP inputs for one benchmark process at a time."""

from __future__ import annotations

import hashlib
import json
import os
import re
import stat
import tempfile
from collections.abc import Iterator
from contextlib import contextmanager
from dataclasses import dataclass
from pathlib import Path

CACHE = "qwen4-mtp-q4-v1"
WEIGHTS = "draft_head_q4.safetensors"
METADATA = "draft_head_q4.json"
CHECKSUM = "projection.sha256"
# Native Qwen4 bounds: at most 248319 rows of 256 U32 words and two
# 32-element F16 vectors, plus the 8-byte length and 1 MiB header.
LIMITS = {WEIGHTS: 8 + 2**20 + 248319 * 1152, METADATA: 2**21, CHECKSUM: 64}


def isolate(env: dict[str, str]) -> Path:
    """Blood uses HOME. Rust looks for Drafts alongside MLXL3_MODELS_DIR."""
    root = Path(env["HOME"]) / "Library/Application Support/io.mlxl3.desktop"
    models = root / "Models"
    models.mkdir(parents=True)
    env["MLXL3_MODELS_DIR"] = str(models)
    drafts = root / "Drafts"
    drafts.mkdir()
    return drafts


@contextmanager
def _directory(path: Path) -> Iterator[int]:
    # Pin every component, including the key directory, without resolving links.
    flags = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW
    fd = os.open(path.anchor or ".", flags)
    try:
        for part in path.parts[1 if path.anchor else 0 :]:
            child = os.open(part, flags, dir_fd=fd)
            os.close(fd)
            fd = child
        yield fd
    finally:
        os.close(fd)


def _copy(fd: int, name: str, dest: Path) -> str:
    # Nonblocking open prevents a FIFO from hanging before fstat rejects it.
    flags = os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK
    digest = hashlib.sha256()
    with os.fdopen(os.open(name, flags, dir_fd=fd), "rb") as src:
        info = os.fstat(src.fileno())
        if not stat.S_ISREG(info.st_mode) or info.st_nlink != 1:
            raise ValueError(f"{name} must be a regular file with one link")
        if not 0 < info.st_size <= LIMITS[name]:
            raise ValueError(f"invalid {name} size")
        with (dest / name).open("xb") as out:
            left = info.st_size
            while left:
                chunk = src.read(min(left, 1024 * 1024))
                if not chunk:
                    raise ValueError(f"truncated {name}")
                out.write(chunk)
                digest.update(chunk)
                left -= len(chunk)
            if src.read(1) or os.fstat(src.fileno()).st_mtime_ns != info.st_mtime_ns:
                raise ValueError(f"changed {name} during copy")
    return digest.hexdigest()


@dataclass(frozen=True)
class CompactHead:
    source: Path
    projection_sha256: str
    metadata_sha256: str

    def identity(self) -> dict[str, str]:
        return {
            "key": self.source.name.lower(),
            "projection_sha256": self.projection_sha256,
            "metadata_sha256": self.metadata_sha256,
        }

    @classmethod
    def load(cls, source: Path, dest: Path) -> CompactHead:
        if not re.fullmatch("[0-9a-fA-F]{64}", source.name):
            raise ValueError("expected one SHA-256 key directory")
        with _directory(source) as fd:
            if set(os.listdir(fd)) != set(LIMITS):
                raise ValueError("expected the three Qwen4 compact head files")
            hashes = {name: _copy(fd, name, dest) for name in LIMITS}
        if (dest / CHECKSUM).read_bytes() != hashes[WEIGHTS].encode("ascii"):
            raise ValueError("projection.sha256 does not match compact weights")
        if not isinstance(json.loads((dest / METADATA).read_bytes()), dict):
            raise ValueError("expected compact head metadata object")
        return cls(source, hashes[WEIGHTS], hashes[METADATA])

    @classmethod
    def parse(cls, source: Path) -> CompactHead:
        # Validate before acquiring the GPU lock or opening the output ledger.
        with tempfile.TemporaryDirectory(prefix="tb-head-") as work:
            return cls.load(source, Path(work))

    def stage(self, drafts: Path) -> None:
        # Never publish a partial copy or let a changed input enter a later arm.
        with tempfile.TemporaryDirectory(dir=drafts) as work:
            pending = Path(work) / self.source.name.lower()
            pending.mkdir()
            if self.load(self.source, pending) != self:
                raise ValueError("compact head changed between runs")
            root = drafts / CACHE
            root.mkdir()
            pending.rename(root / pending.name)
