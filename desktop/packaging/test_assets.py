"""Offline checks for the exact inputs used by the desktop bundle."""

import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from xml.etree import ElementTree as ET

import check_assets

DESKTOP = Path(__file__).resolve().parents[1]
RESOURCES = DESKTOP / "resources"


class Assets(unittest.TestCase):
    def test_pinned_sources_include_all_font_licenses_and_wikitext(self):
        names = [line.split("  ", 1)[1] for line in check_assets.MANIFEST.read_text().splitlines()]
        expected = {"AppIcon.png", "AppDockIcon.png", "TrellisMarks.svg", "calibration/NOTICE", "calibration/wikitext2.txt"}
        expected.update(
            p.relative_to(RESOURCES).as_posix()
            for p in (RESOURCES / "Fonts").rglob("*")
            if p.is_file() and not p.name.startswith(".")
        )
        self.assertCountEqual(names, expected)
        self.assertEqual(sum(name.endswith(".ttf") for name in names), 9)
        self.assertEqual(sum(name.startswith("Fonts/OpenMonoNerd-licenses/") for name in names), 17)
        check_assets.check_assets(RESOURCES)

    def test_svg_symbols_match_the_original_code_points(self):
        codes = (DESKTOP / "packaging/marks.txt").read_text().split()
        sprite = ET.parse(RESOURCES / "TrellisMarks.svg").getroot()
        self.assertEqual(sprite.attrib["viewBox"], "0 0 20 20")
        self.assertEqual([s.attrib["id"] for s in sprite], ["u" + code for code in codes])
        self.assertTrue(all(len(s) for s in sprite))

    def test_corruption_and_missing_notice_are_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for path in RESOURCES.iterdir():
                if path.name != "calibration":
                    (root / path.name).symlink_to(path)
            (root / "calibration").mkdir()
            with self.assertRaises(FileNotFoundError):
                check_assets.check_assets(root)
            (root / "calibration/NOTICE").write_text("wrong notice")
            with self.assertRaisesRegex(ValueError, "calibration/NOTICE"):
                check_assets.check_assets(root)

    def test_assets_mode_does_not_fetch_a_checkout(self):
        with tempfile.TemporaryDirectory() as tmp:
            dest = Path(tmp) / "unused"
            git = Path(tmp) / "git"
            git.write_text("#!/bin/sh\nexit 90\n")
            git.chmod(0o755)
            subprocess.run(
                ["bash", str(DESKTOP.parent / "tools/build/checkout_blood.sh"), str(dest), "assets"],
                check=True,
                stdout=subprocess.PIPE,
                env={**os.environ, "PATH": tmp + os.pathsep + os.environ["PATH"]},
            )
            self.assertFalse(dest.exists())

    def test_native_lock_without_an_external_checkout(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            repo = root / "repo"
            for name in ("desktop/packaging/check_native.py", "tools/build/gpu_lock.py"):
                (repo / name).parent.mkdir(parents=True)
                shutil.copyfile(DESKTOP.parent / name, repo / name)

            def lock(**overrides):
                result = subprocess.check_output(
                    [sys.executable, "-IB", "-c",
                     "import runpy; print(runpy.run_path('desktop/packaging/check_native.py')['DEFAULT_LOCK'])"],
                    cwd=repo, env={"TMPDIR": str(root), **overrides}, text=True, timeout=10,
                )
                return Path(result.strip())

            self.assertEqual(lock(), root / "blood-gpu.lock")
            legacy = root / "mix-stq1_0/build/lfm3-dflash2/gpu.lock"
            legacy.parent.mkdir(parents=True)
            legacy.touch()
            self.assertEqual(lock(), legacy)
            shared, old = str(root / "shared lock"), str(root / "old")
            self.assertEqual(lock(LFM3_GPU_LOCK=old), Path(old))
            self.assertEqual(lock(GPU_LOCK=shared), Path(shared))
            self.assertEqual(lock(GPU_LOCK=shared, LFM3_GPU_LOCK=old), Path(shared))
