"""Boundary tests for the separate 3.0.9 migration image."""

import hashlib
import io
import json
import tarfile
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import desktop_upgrade as upgrade


def manifest():
    return {
        "schema": 1,
        "version": "3.0.6",
        "release_tag": "engine-v3.0.6",
        "bridge_protocol": 1,
        "architecture": "arm64",
        "minimum_macos": "26.2.0",
        "minimum_app_version": "1.4.0",
        "files": {
            name: {
                "size": len(name),
                "sha256": hashlib.sha256(name.encode()).hexdigest(),
            }
            for name in upgrade.FILES
        },
    }


class DesktopUpgradeTests(unittest.TestCase):
    def test_metadata_is_specific_to_the_verified_runtime(self):
        valid = manifest()
        self.assertEqual(
            upgrade.validate_manifest(json.dumps(valid).encode()), valid["files"]
        )
        for key, wrong in {
            "schema": 2,
            "version": "3.0.7",
            "release_tag": "v3.0.6",
            "backend": "other",
            "bridge_protocol": 2,
            "architecture": "x86_64",
            "minimum_macos": "15.0",
            "minimum_app_version": "3.2.0",
            "files": {},
        }.items():
            with self.subTest(key=key), self.assertRaises(ValueError):
                upgrade.validate_manifest(json.dumps({**valid, key: wrong}).encode())

    def archive(self, root, extra=None):
        output = root / "engine.tar.gz"
        with tarfile.open(output, "w:gz") as archive:
            for name in sorted(upgrade.EXPECTED):
                data = (
                    json.dumps(manifest()).encode()
                    if name == "engine.json"
                    else name.encode()
                )
                record = tarfile.TarInfo(name)
                record.size = len(data)
                archive.addfile(record, io.BytesIO(data))
            if extra:
                archive.addfile(tarfile.TarInfo(extra))
        return output

    def test_archive_must_match_pin_before_writing(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            candidate = self.archive(root)
            with self.assertRaisesRegex(ValueError, "archive digest"):
                upgrade.runtime(candidate, root / "runtime", True)
            self.assertFalse((root / "runtime").exists())

    def test_unexpected_and_duplicate_members_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for extra in ("../unexpected", "mlxl3"):
                candidate = self.archive(root, extra)
                with (
                    patch.object(
                        upgrade,
                        "ARCHIVE_SHA256",
                        hashlib.sha256(candidate.read_bytes()).hexdigest(),
                    ),
                    self.assertRaisesRegex(ValueError, "archive layout"),
                ):
                    upgrade.runtime(candidate, root / "runtime", True)
                self.assertFalse((root / "runtime").exists())

    def test_mounted_copy_must_preserve_bytes_and_regular_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            candidate = self.archive(root)
            folder = root / "runtime"
            with (
                patch.object(
                    upgrade,
                    "ARCHIVE_SHA256",
                    hashlib.sha256(candidate.read_bytes()).hexdigest(),
                ),
                patch.object(upgrade.subprocess, "run") as run,
            ):
                upgrade.runtime(candidate, folder, True)
                upgrade.runtime(candidate, folder, False)
                self.assertEqual(run.call_count, 12)
                engine = folder / "mlxl3"
                engine.write_bytes(b"other")
                with self.assertRaisesRegex(ValueError, "wrong digest"):
                    upgrade.runtime(candidate, folder, False)
                engine.unlink()
                engine.symlink_to(folder / "mlx.metallib")
                with self.assertRaisesRegex(ValueError, "unexpected link"):
                    upgrade.runtime(candidate, folder, False)
