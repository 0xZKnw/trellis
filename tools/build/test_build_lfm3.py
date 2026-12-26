"""The source folders may change, the compiled Blood package must not."""

from __future__ import annotations

import tempfile
import unittest
from pathlib import Path

import build_lfm3 as build


class Layout(unittest.TestCase):
    def setUp(self) -> None:
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        base = Path(work.name)
        self.src, self.dst = base / "src", base / "lfm3"
        self.src.mkdir()
        (self.src / "package.blood").touch()

    def source(self, name: str) -> Path:
        p = self.src / name
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text("namespace test\n")
        return p

    def test_engine_layout(self) -> None:
        self.source("models/a/tests.blood")
        self.source("models/b/kernel.blood")
        self.source("models/b/ignore.log")
        self.source("shim/codec.m")
        build._stage_package(self.src, self.dst, True, flat=True)
        self.assertEqual(
            {str(f.relative_to(self.dst)) for f in self.dst.rglob("*") if f.is_file()},
            {"tests.blood", "kernel.blood", "package.blood", "shim/codec.m"},
        )

    def test_sibling_packages_retain_directories(self) -> None:
        self.source("sub/test.blood")
        build._stage_package(self.src, self.dst, False)
        self.assertTrue((self.dst / "sub/test.blood").is_file())

    def test_duplicate_basename(self) -> None:
        self.source("models/a/entry.blood")
        self.source("models/b/Entry.blood")
        with self.assertRaisesRegex(build.StageError, "conflicting"):
            build._stage_package(self.src, self.dst, True, flat=True)

    def test_registry_is_reserved(self) -> None:
        self.source("bridge/models_registry.blood")
        with self.assertRaisesRegex(build.StageError, "conflicting"):
            build._stage_package(self.src, self.dst, True, flat=True)

    def test_embedded_package(self) -> None:
        self.source("extra/package.blood")
        with self.assertRaisesRegex(build.StageError, "manifest"):
            build._stage_package(self.src, self.dst, True, flat=True)

    def test_no_linked_sources(self) -> None:
        (self.src / "link.blood").symlink_to(self.src / "package.blood")
        with self.assertRaisesRegex(build.StageError, "linked"):
            build._stage_package(self.src, self.dst, True, flat=True)
