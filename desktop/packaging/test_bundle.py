import json
import plistlib
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import atomic_swap
import audit_macho
import check_updater_launch


class BundleTests(unittest.TestCase):
    def test_updater_probe_serves_a_release_list_even_for_one_download(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            payload = root / "Trellis-Desktop-v1.2.3-b4-arm64.dmg"
            payload.write_bytes(b"abc")
            check_updater_launch.make_release(root, payload, "v1.2.3")
            feed = json.loads((root / "release.json").read_text())
        self.assertIsInstance(feed, list)
        self.assertEqual(len(feed), 1)
        self.assertEqual(feed[0]["tag_name"], "v1.2.3")
        (asset,) = feed[0]["assets"]
        self.assertEqual(asset["size"], 3)
        self.assertEqual(
            asset["digest"], "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        )
        self.assertEqual(
            asset["browser_download_url"],
            f"https://github.com/0xZKnw/trellis/releases/download/v1.2.3/{payload.name}",
        )

    def test_release_versions_match_the_installed_app(self):
        here = Path(__file__).parent
        root = here.parents[1]
        info = plistlib.loads((here / "Info.plist").read_bytes())
        self.assertEqual(info["CFBundleIdentifier"], "io.mlxl3.desktop")
        self.assertEqual(info["CFBundleExecutable"], "MLXL3Studio")
        self.assertEqual(info["CFBundleDisplayName"], "Trellis")
        self.assertEqual(info["CFBundleName"], "Trellis")
        version = info["CFBundleShortVersionString"]
        self.assertRegex(version, r"^[0-9]+\.[0-9]+\.[0-9]+$")
        self.assertGreater(int(info["CFBundleVersion"]), 0)
        self.assertIn(
            f'@"Trellis-Desktop/{version}"',
            (root / "desktop/app/macos/preview_mac.m").read_text(),
        )
        for src in ("desktop/app", "engine/src", "server/app"):
            with self.subTest(package=src):
                package = (root / src / "package.blood").read_text()
                self.assertIn(f'version: "{version}"', package)
        for src, name in (
            ("desktop/app/updater/updater.blood", "UPDATER_CURRENT_VERSION"),
            ("engine/src/bridge/bridge.blood", "bridge_VERSION"),
        ):
            with self.subTest(source=src):
                self.assertIn(
                    f'const {name}: str = "{version}"', (root / src).read_text()
                )

    def test_binary_deployment_target_must_fit_the_bundle(self):
        def check(minos, advertised):
            load_commands = f"Load command 3\n cmd LC_BUILD_VERSION\n platform 1\n minos {minos}\n sdk 27.2\n"
            audit_macho.check_deployment_target(load_commands, advertised, "trellis")

        check("15.0", "15.0")
        check("15.0.0", "15")
        check("14.10", "15.0")
        for actual, advertised in [
            ("15.0", "13.0"),
            ("15.0.1", "15.0"),
            ("15.10", "15.9"),
            ("15.x", "15"),
            ("15.0", ""),
            ("15.0", "15.0.0.1"),
        ]:
            with (
                self.subTest(actual=actual, advertised=advertised),
                self.assertRaises(audit_macho.AuditError),
            ):
                check(actual, advertised)
        with self.assertRaises(audit_macho.AuditError):
            audit_macho.check_deployment_target("", "15.0", "trellis")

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
        with (
            patch.object(audit_macho, "run_otool", return_value=""),
            self.assertRaises(audit_macho.AuditError),
        ):
            audit_macho.dependencies("otool", binary)
        raw = "Load command 3\n cmd LC_RPATH\n cmdsize 40\n path @loader_path (offset 12)\n"
        self.assertEqual(audit_macho.rpaths(raw), ["@loader_path"])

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

    def test_expected_macho_set_includes_pi(self):
        self.assertEqual(
            audit_macho.EXPECTED_MACHO,
            frozenset(
                {
                    "Contents/MacOS/MLXL3Studio",
                    "Contents/MacOS/lfm3_blood",
                    "Contents/MacOS/trellis-server",
                    "Contents/Resources/pi/pi",
                    "Contents/Resources/pi/native/darwin/prebuilds/darwin-arm64/darwin-platform.node",
                }
            ),
        )

    def test_audit_requires_five_binaries_and_rejects_extra_macho(self):
        with tempfile.TemporaryDirectory() as tmp:
            bundle = Path(tmp) / "Trellis Desktop.app"
            macos = bundle / "Contents" / "MacOS"
            macos.mkdir(parents=True)
            (bundle / "Contents/Info.plist").write_bytes(
                plistlib.dumps({"LSMinimumSystemVersion": "15.0"})
            )
            (macos / "trellis").symlink_to("MLXL3Studio")
            for name in audit_macho.EXPECTED_MACHO:
                (bundle / name).parent.mkdir(parents=True, exist_ok=True)
                (bundle / name).write_bytes(b"\xcf\xfa\xed\xfe")
            commands = "cmd LC_BUILD_VERSION\n minos 15.1\n sdk 27.2\n"
            with (
                patch.object(audit_macho, "dependencies", return_value=[]),
                patch.object(audit_macho, "run_otool", return_value=commands),
                self.assertRaisesRegex(audit_macho.AuditError, "requires macOS 15.1"),
            ):
                audit_macho.audit(bundle, "otool")
            with (
                patch.object(audit_macho, "check_macho", return_value=0),
                patch("builtins.print"),
            ):
                audit_macho.audit(bundle, "otool")
                alias = macos / "trellis"
                alias.unlink()
                with self.assertRaises(audit_macho.AuditError):
                    audit_macho.audit(bundle, "otool")
                for target in (
                    "../../MLXL3Studio",
                    "lfm3_blood",
                    str(macos / "MLXL3Studio"),
                ):
                    alias.symlink_to(target)
                    with self.assertRaises(audit_macho.AuditError):
                        audit_macho.audit(bundle, "otool")
                    alias.unlink()
                alias.symlink_to("MLXL3Studio")
                (macos / "trellis-server").unlink()
                with self.assertRaises(audit_macho.AuditError):
                    audit_macho.audit(bundle, "otool")
                (macos / "trellis-server").write_bytes(b"\xcf\xfa\xed\xfe")
                (macos / "sidecar.dylib").write_bytes(b"\xcf\xfa\xed\xfe")
                with self.assertRaises(audit_macho.AuditError):
                    audit_macho.audit(bundle, "otool")
