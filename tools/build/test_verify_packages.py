"""Check workspace isolation and Blood 0.0.23 reports without running GPU tests."""

from __future__ import annotations

import hashlib
import io
import json
import os
import subprocess
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
from unittest.mock import patch

import verify_packages as verify

PASSED = {
    "ok": True,
    "release": True,
    "listing": False,
    "picked": 1,
    "executed": 1,
    "cached": 0,
    "passed": 1,
    "failed": 0,
    "skipped": 0,
    "refused": 0,
    "exit_code": 0,
}


class VerifyPackages(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        (self.root / "server").mkdir()
        (self.root / "server/package.lock").write_bytes(b"current")

    def verify(self, suffixes, runner):
        output = io.StringIO()
        for suffix in suffixes:
            (self.root / f"blood-{suffix}").mkdir(exist_ok=True)
        args = [
            "--siblings",
            str(self.root),
            "--blood",
            sys.executable,
            "--gpu-lock",
            str(self.root / "gpu.lock"),
        ]
        legacy = hashlib.sha256(b"legacy").hexdigest()
        with (
            patch.object(verify, "ROOT", self.root),
            patch.object(verify, "PACKAGE_SUFFIXES", suffixes),
            patch.object(verify, "LEGACY_LLM_LOCK", legacy, create=True),
            patch.object(subprocess, "run", runner),
            redirect_stdout(output),
            redirect_stderr(output),
        ):
            code = verify.main(args)
        return code, output.getvalue()

    def test_isolated_copy_and_database(self):
        dirs: dict[str, Path] = {}
        suffixes = ("nn", "nn-metal", "llm-api")
        for suffix in suffixes:
            package = self.root / f"blood-{suffix}"
            (package / ".blood").mkdir(parents=True)
            (package / "package.blood").touch()
            if suffix != "nn":
                (package / "package.lock").write_bytes(b"legacy")

        def runner(args, *, cwd, env, **kwargs):
            package, db = Path(cwd), Path(env["BLOOD_DB"])
            self.assertNotEqual(package.parent, self.root)
            self.assertEqual(package.parent, db.parent)
            self.assertNotEqual(package, db)
            self.assertEqual(env["BLOOD_NO_VERDICT_CACHE"], "1")
            self.assertTrue((package / "package.blood").exists())
            self.assertFalse((package / ".blood").exists())
            self.assertEqual(db, dirs.setdefault(package.name, db))
            if args[1:] == ["pkg", "fetch"]:
                expected = b"current" if package.name == "blood-llm-api" else b"legacy"
                self.assertEqual((package / "package.lock").read_bytes(), expected)
                (package / "receipt").touch()
            else:
                target = package.name[6:].replace("-", "_")
                self.assertEqual(args[1:], ["--json", "test", target, "--release"])
                self.assertEqual((package / "receipt").exists(), target != "nn")
            return subprocess.CompletedProcess(args, 0, json.dumps(PASSED), "")

        with patch.dict(os.environ, BLOOD_DB=str(self.root / "shared")):
            code, output = self.verify(suffixes, runner)
        self.assertEqual(code, 0, output)
        self.assertIn("3/3 packages", output)
        self.assertEqual(len(set(dirs.values())), 3)
        for name, db in dirs.items():
            self.assertFalse(db.parent.exists())
            self.assertFalse((self.root / name / "receipt").exists())
        self.assertEqual(
            (self.root / "blood-llm-api/package.lock").read_bytes(), b"legacy"
        )

    def test_edited_lock_fetch_failure_is_visible(self):
        package = self.root / "blood-llm-api"
        package.mkdir()
        (package / "package.lock").write_bytes(b"edited")
        copies = []

        def runner(args, *, cwd, **kwargs):
            copies.append(Path(cwd))
            self.assertEqual(args[1:], ["pkg", "fetch"])
            self.assertEqual((Path(cwd) / "package.lock").read_bytes(), b"edited")
            return subprocess.CompletedProcess(args, 1, "", "wrong pin")

        code, output = self.verify(("llm-api",), runner)
        self.assertEqual(code, 1, output)
        self.assertIn("wrong pin", output)
        self.assertEqual(len(copies), 1)
        self.assertFalse(copies[0].exists())

    def test_release_report(self):
        cases = [
            (PASSED, 0),
            (dict(PASSED, skipped=1), 0),
            (dict(PASSED, refused=1), 1),
            (dict(PASSED, failed=1), 1),
            (dict(PASSED, exit_code=1), 1),
            (dict(PASSED, listing=True), 1),
            (dict(PASSED, release=False), 1),
            (dict(PASSED, executed=0), 1),
            (dict(PASSED, picked=0), 1),
            (dict(PASSED, cached=1), 1),
            (dict(PASSED, passed=0), 1),
            (dict(PASSED, ok=False), 1),
            (dict(PASSED, skipped=-1), 1),
            (dict(PASSED, failed=False), 1),
        ]
        for key in PASSED:
            cases.append(({k: v for k, v in PASSED.items() if k != key}, 1))
        for report, expected in cases:
            with self.subTest(report=report):

                def runner(args, report=report, **kwargs):
                    return subprocess.CompletedProcess(args, 0, json.dumps(report), "")

                code, output = self.verify(("nn",), runner)
                self.assertEqual(code, expected, output)
