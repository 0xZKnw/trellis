"""The source folders may change, the compiled Blood package must not."""

from __future__ import annotations

import os
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import build_lfm3 as build


class TemporaryWorkspace(unittest.TestCase):
    def test_build_and_store_are_disposable_even_on_interrupt(self) -> None:
        for error in (None, OSError, KeyboardInterrupt):
            with (
                self.subTest(error=error),
                patch.object(build, "stage_workspace") as stage,
                patch.dict(os.environ, BLOOD_DB="caller", BLOOD_CACHE_DIR="shared"),
            ):
                try:
                    with build.temporary_workspace() as (root, env):
                        stage.assert_called_once_with(root)
                        db = Path(env["BLOOD_DB"])
                        self.assertEqual(root.parent, db.parent)
                        self.assertNotEqual(root, db)
                        self.assertEqual(os.environ["BLOOD_DB"], "caller")
                        self.assertEqual(env["BLOOD_CACHE_DIR"], "shared")
                        db.mkdir()
                        (db / "cache").write_bytes(b"data")
                        if error:
                            raise error()
                except (KeyboardInterrupt, OSError) as exc:
                    self.assertIs(type(exc), error)
                else:
                    self.assertIsNone(error)
                self.assertFalse(root.parent.exists())

    def test_failed_stage_removes_incomplete_sources(self) -> None:
        with patch.object(
            build, "stage_workspace", side_effect=build.StageError("missing")
        ) as stage:
            with (
                self.assertRaisesRegex(build.StageError, "missing"),
                build.temporary_workspace(),
            ):
                self.fail("An incomplete stage should never reach the compiler")
            self.assertFalse(stage.call_args.args[0].parent.exists())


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

    def test_disposable_sources_do_not_inherit_stale_dates(self) -> None:
        source = self.source("models/kernel.blood")
        source.chmod(0o444)
        os.utime(source, (946684800, 946684800))
        shim = self.source("shim/codec.m")
        shim.chmod(0o755)
        build._stage_package(self.src, self.dst, True, flat=True)
        copy = self.dst / source.name
        self.assertEqual(copy.read_bytes(), source.read_bytes())
        self.assertNotEqual(source.stat().st_mtime_ns, copy.stat().st_mtime_ns)
        self.assertNotEqual(source.stat().st_ino, copy.stat().st_ino)
        self.assertEqual(
            (self.dst / "shim/codec.m").stat().st_mode, shim.stat().st_mode
        )
        copy.write_bytes(b"overlay")
        self.assertEqual(source.read_text(), "namespace test\n")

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
