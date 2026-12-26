"""Preserve the offline reference bytes and attributions during migration."""

import hashlib
import json
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FIXTURES = ROOT / "tests" / "fixtures"
MANIFEST = json.loads((FIXTURES / "manifest.json").read_text(encoding="utf-8"))


class MigrationFixtures(unittest.TestCase):
    def test_inventory(self):
        rows = MANIFEST["files"]
        files = {
            path.relative_to(FIXTURES).as_posix()
            for path in FIXTURES.rglob("*")
            if path.is_file()
        } - {"manifest.json", ".gitattributes", "README.md", ".DS_Store"}
        self.assertEqual(MANIFEST["count"], 91)
        self.assertEqual(len(rows), MANIFEST["count"])
        self.assertCountEqual([row["path"] for row in rows], files)
        self.assertEqual(sum(row["bytes"] for row in rows), MANIFEST["bytes"])
        for row in rows:
            with self.subTest(path=row["path"]):
                source = FIXTURES / row["path"]
                self.assertFalse(source.is_symlink())
                data = source.read_bytes()
                self.assertEqual(len(data), row["bytes"])
                self.assertEqual(hashlib.sha256(data).hexdigest(), row["sha256"])

    def test_licenses(self):
        self.assertEqual(len(MANIFEST["licenses"]), 5)
        for name, digest in MANIFEST["licenses"].items():
            with self.subTest(license=name):
                self.assertIn(
                    name,
                    {"LICENSE"}
                    | {
                        p.relative_to(ROOT).as_posix()
                        for p in (ROOT / "LICENSES").glob("*.txt")
                    },
                )
                self.assertEqual(
                    hashlib.sha256((ROOT / name).read_bytes()).hexdigest(), digest
                )
