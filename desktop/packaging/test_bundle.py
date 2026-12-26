import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import atomic_swap
import audit_macho


class BundleTests(unittest.TestCase):
    def test_allowed_frameworks_and_runtime_exclusions(self):
        for path in [
            "/System/Library/Frameworks/Metal.framework/Versions/A/Metal",
            "/usr/lib/libSystem.B.dylib",
        ]:
            audit_macho.check_dependency(path, "trellis")
        for path in [
            "@rpath/libmlx.dylib",
            "/usr/lib/libmlx.dylib",
            "/usr/lib/libpython3.12.dylib",
            "/usr/lib/libpi.dylib",
            "/opt/homebrew/lib/libextra.dylib",
            "/usr/lib/../../tmp/sidecar.dylib",
        ]:
            with self.subTest(path=path), self.assertRaises(audit_macho.AuditError):
                audit_macho.check_dependency(path, "trellis")

    def test_rpath_and_empty_otool_output(self):
        binary = Path("trellis")
        with patch.object(audit_macho, "run_otool", return_value=""), self.assertRaises(audit_macho.AuditError):
            audit_macho.dependencies("otool", binary)
        raw = "Load command 3\n cmd LC_RPATH\n cmdsize 40\n path @loader_path (offset 12)\n"
        with patch.object(audit_macho, "run_otool", return_value=raw):
            self.assertEqual(audit_macho.rpaths("otool", binary), ["@loader_path"])

    def test_publication_and_rejection_of_symlink(self):
        with tempfile.TemporaryDirectory() as tmp:
            stage = Path(tmp) / "stage"
            out = Path(tmp) / "out"
            stage.mkdir()
            (stage / "sample").write_text("one")
            atomic_swap.atomic_publish(str(stage), str(out))
            stage.mkdir()
            (stage / "sample").write_text("two")
            atomic_swap.atomic_publish(str(stage), str(out))
            self.assertEqual((out / "sample").read_text(), "two")
            self.assertEqual((stage / "sample").read_text(), "one")
            link = Path(tmp) / "link"
            link.symlink_to(out)
            with self.assertRaises(atomic_swap.SwapError):
                atomic_swap.atomic_publish(str(stage), str(link))

    def test_expected_macho_set_has_three_executables(self):
        self.assertEqual(
            audit_macho.EXPECTED_MACHO,
            frozenset(
                {
                    "Contents/MacOS/trellis",
                    "Contents/MacOS/lfm3_blood",
                    "Contents/MacOS/trellis-server",
                }
            ),
        )

    def test_audit_requires_three_binaries_and_rejects_extra_macho(self):
        with tempfile.TemporaryDirectory() as tmp:
            bundle = Path(tmp) / "Trellis Blood.app"
            macos = bundle / "Contents" / "MacOS"
            macos.mkdir(parents=True)
            for name in ("trellis", "lfm3_blood", "trellis-server"):
                (macos / name).write_bytes(b"\xcf\xfa\xed\xfe")
            with patch.object(audit_macho, "check_macho", return_value=0), patch(
                "builtins.print"
            ):
                audit_macho.audit(bundle, "otool")
                (macos / "trellis-server").unlink()
                with self.assertRaises(audit_macho.AuditError):
                    audit_macho.audit(bundle, "otool")
                (macos / "trellis-server").write_bytes(b"\xcf\xfa\xed\xfe")
                (macos / "sidecar.dylib").write_bytes(b"\xcf\xfa\xed\xfe")
                with self.assertRaises(audit_macho.AuditError):
                    audit_macho.audit(bundle, "otool")
