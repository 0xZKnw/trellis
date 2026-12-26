"""Verify the shared GPU lock without touching an installed app or a model."""

from __future__ import annotations

import fcntl
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import gpu_lock

ROOT = Path(__file__).resolve().parents[2]


class SharedGpuLock(unittest.TestCase):
    def test_inference_imports_do_not_probe_for_a_writable_directory(self) -> None:
        # CrossHair loads the API workload in an interpreter where writes are
        # forbidden. Include the standalone layout without a legacy GPU lock.
        with tempfile.TemporaryDirectory() as work:
            root = Path(work) / "repo"
            shutil.copytree(
                ROOT / "tools/inference",
                root / "tools/inference",
                ignore=shutil.ignore_patterns("__pycache__"),
            )
            (root / "tools/build").mkdir()
            shutil.copyfile(
                ROOT / "tools/build/gpu_lock.py", root / "tools/build/gpu_lock.py"
            )
            subprocess.run(
                [
                    sys.executable,
                    "-IB",
                    "-c",
                    """
import sys, tempfile
sys.path.insert(0, "tools/inference")
def forbidden():
    raise AssertionError("probing a writable temporary directory during import")
tempfile.gettempdir = forbidden
import stress_api, check_acceleration, bench_muse
""",
                ],
                cwd=root,
                env={},
                check=True,
                timeout=10,
            )

    def test_existing_legacy_location_and_explicit_overrides(self) -> None:
        with (
            tempfile.TemporaryDirectory() as work,
            patch.dict(os.environ, {}, clear=True),
        ):
            legacy = Path(work) / "legacy"
            lock = legacy / "build/lfm3-dflash2/gpu.lock"
            self.assertEqual(
                gpu_lock.default_lock_path(legacy),
                Path(tempfile.gettempdir()) / "blood-gpu.lock",
            )
            self.assertFalse(legacy.exists())
            lock.parent.mkdir(parents=True)
            lock.touch()
            self.assertEqual(gpu_lock.default_lock_path(legacy), lock)
            os.environ["LFM3_GPU_LOCK"] = str(legacy / "lock with spaces")
            self.assertEqual(
                gpu_lock.default_lock_path(legacy), legacy / "lock with spaces"
            )
            os.environ["GPU_LOCK"] = str(legacy / "other")
            self.assertEqual(gpu_lock.default_lock_path(legacy), legacy / "other")

    def test_two_fresh_checkouts_contend_then_release(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            env = dict(os.environ, TMPDIR=str(root), HOME=str(root))
            for key in ("GPU_LOCK", "LFM3_GPU_LOCK", "PYTHONPATH"):
                env.pop(key, None)
            files = (
                "tools/build/gpu_lock.py",
                "tools/inference/models/qualify_bridge.py",
                "tools/inference/api/check_local_api.py",
                "desktop/packaging/check_native.py",
                "tools/desktop_smoke/run_desktop_smoke.py",
            )
            for name in ("clone1", "clone2"):
                for file in files:
                    dest = root / name / file
                    dest.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copyfile(ROOT / file, dest)
            probe = """
from pathlib import Path
import json, runpy, sys
sys.path.insert(0, "tools/inference/models")
import qualify_bridge as qb
lock = qb.default_gpu_lock_path()
if runpy.run_path('tools/inference/api/check_local_api.py')['default_gpu_lock_path']() != lock:
    raise ValueError("local API")
for script, name in [
    ('desktop/packaging/check_native.py', 'DEFAULT_LOCK'),
    ('tools/desktop_smoke/run_desktop_smoke.py', 'DEFAULT_GPU_LOCK'),
]:
    if runpy.run_path(script)[name] != lock:
        raise ValueError(script)
try:
    fd = qb.acquire_shared_lock(lock, 0)
except qb.QualifyError as err:
    if 'timed out waiting' not in str(err):
        raise
    held = False
else:
    held = True
    qb.release_lock(fd)
print(json.dumps([str(lock.resolve()), held]))
"""
            lock = root / "blood-gpu.lock"

            def check(name: str, expected: bool) -> None:
                out = subprocess.check_output(
                    [sys.executable, "-B", "-c", probe],
                    cwd=root / name,
                    env=env,
                    timeout=10,
                    text=True,
                )
                self.assertEqual(json.loads(out), [str(lock), expected])

            with lock.open("a") as owner:
                fcntl.flock(owner, fcntl.LOCK_EX | fcntl.LOCK_NB)
                check("clone1", False)
                check("clone2", False)
            check("clone2", True)
            self.assertFalse((root / "mix-stq1_0").exists())
