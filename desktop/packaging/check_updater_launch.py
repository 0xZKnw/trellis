"""Exercise the real updater through LaunchServices on Apple Silicon.

Run after desktop's blood pkg fetch and an engine build:
    python3 -B desktop/packaging/check_updater_launch.py /path/to/lfm3_blood

No app window, user profile, GitHub access or privileged installation is needed.
All bundles share one per-test identifier distinct from the installed app.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import plistlib
import shutil
import subprocess
import tarfile
import tempfile
import time
import uuid
from pathlib import Path

HERE = Path(__file__).resolve().parent
DESKTOP = HERE.parent
NAME = "Trellis Desktop.app"
MAIN = Path("Contents/MacOS/MLXL3Studio")
# Upgrade a disposable install to this checkout's release.
INFO = plistlib.loads((HERE / "Info.plist").read_bytes())
OLD = "0.1.0"
NEW = INFO["CFBundleShortVersionString"]
BUILD = int(INFO["CFBundleVersion"])
ENGINE = NEW


def run(*args: str | Path, cwd: Path | None = None) -> None:
    subprocess.run(args, cwd=cwd, check=True, timeout=120)


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def stage(root: Path, identifier: str) -> Path:
    workspace = root / "build"
    # Blood 0.0.24 resolves the frozen lock from its user package cache. A
    # fresh checkout has no .blood/pkgs to copy into the disposable workspace.
    shutil.copytree(DESKTOP / "app", workspace / "app")
    for name in ("package.lock", "workspace.blood"):
        shutil.copyfile(DESKTOP / name, workspace / name)
    # Replace only the interactive entry point in a private copy. Keep all
    # updater code, timeouts, open calls and process exit checks intact.
    main = workspace / "app/main.blood"
    declarations, entry, _ = main.read_text().partition("pub fn main()")
    assert entry
    main.write_text(declarations)
    shutil.copyfile(HERE / "updater_probe.blood", workspace / "app/updater_probe.blood")
    worker = workspace / "app/updater/updater_install.blood"
    actual = "io.mlxl3.desktop"
    source = worker.read_text()
    assert actual in source
    worker.write_text(source.replace(actual, identifier))
    return workspace


def build(workspace: Path, identifier: str, version: str, number: int) -> Path:
    bundle = workspace.parent / version / NAME
    executable = bundle / MAIN
    executable.parent.mkdir(parents=True)
    metadata = workspace / "app/updater/updater.blood"
    declaration = f'UPDATER_CURRENT_VERSION: str = "{NEW}"'
    source = metadata.read_text()
    assert source.count(declaration) == 1
    metadata.write_text(source.replace(declaration, declaration.replace(NEW, version)))
    run(
        "blood",
        "build",
        "trellis.main",
        "--db",
        workspace.parent / "db",
        "-o",
        executable,
        cwd=workspace,
    )
    metadata.write_text(source)
    (executable.parent / "trellis").symlink_to(executable.name)
    for tool in ("lfm3_blood", "trellis-server"):
        shutil.copy("/usr/bin/true", executable.parent / tool)
    info = {
        "CFBundleIdentifier": identifier,
        "CFBundleName": "Trellis updater fixture",
        "CFBundlePackageType": "APPL",
        "CFBundleExecutable": "MLXL3Studio",
        "CFBundleShortVersionString": version,
        "CFBundleVersion": str(number),
        "LSBackgroundOnly": True,
    }
    (bundle / "Contents/Info.plist").write_bytes(plistlib.dumps(info))
    run("codesign", "--force", "--deep", "--sign", "-", bundle)
    return bundle


def make_release(folder: Path, payload: Path, tag: str) -> None:
    base = "https://github.com/0xZKnw/trellis/releases"
    release = {
        "tag_name": tag,
        "html_url": f"{base}/tag/{tag}",
        "assets": [
            {
                "name": payload.name,
                "browser_download_url": f"{base}/download/{tag}/{payload.name}",
                "size": payload.stat().st_size,
                "digest": f"sha256:{digest(payload)}",
            }
        ],
    }
    # Desktop checks the /releases list, including when only one release exists.
    (folder / "release.json").write_text(json.dumps([release]))


def event(folder: Path, name: str) -> list[str]:
    path = folder / f"event-{name}"
    return path.read_text().splitlines() if path.exists() else []


def wait_for(folder: Path, expected: str) -> None:
    root = folder / "Updates"
    deadline = time.monotonic() + 150
    while time.monotonic() < deadline:
        status = (root / "state").read_text() if (root / "state").exists() else ""
        if event(folder, "error") or status == "failed":
            break
        if (
            status == expected
            and not (root / "lock").exists()
            and (expected != "restored" or event(folder, "restored"))
        ):
            return
        time.sleep(0.1)
    events = {p.name: p.read_text() for p in folder.glob("event-*")}
    raise AssertionError((expected, status, events, list(root.iterdir())))


def check(folder: Path, old: Path, new: Path, dmg: Path, engine: Path) -> None:
    scenario = folder.name
    root = folder / "Updates"
    root.mkdir(parents=True)
    (folder / "scenario").write_text(scenario)
    installed = folder / NAME
    # A dereferenced CLI alias changes the sealed bundle before the updater sees it.
    shutil.copytree(old, installed, symlinks=True)
    assert os.readlink(installed / MAIN.with_name("trellis")) == MAIN.name
    run("codesign", "--verify", "--deep", "--strict", installed)
    if scenario == "engine":
        payload = root / f"Trellis-Blood-Engine-v{ENGINE}-arm64.tar.gz"
        with tarfile.open(payload, "w:gz") as archive:
            archive.add(engine, arcname="bin/lfm3_blood")
        tag = f"blood-engine-v{ENGINE}"
    else:
        payload = root / dmg.name
        shutil.copyfile(dmg, payload)
        tag = f"v{NEW}"
    make_release(folder, payload, tag)
    print(f"Starting {scenario} through LaunchServices", flush=True)
    run("/usr/bin/open", "-g", "-n", installed)
    expected = "restored" if scenario == "rollback" else "installed"
    wait_for(folder, expected)
    assert event(folder, "start")[0] == event(folder, "handoff")[0] == OLD
    assert os.readlink(installed / MAIN.with_name("trellis")) == MAIN.name
    assert digest(installed / MAIN) == digest(
        (new if scenario == "app" else old) / MAIN
    )
    run("codesign", "--verify", "--deep", "--strict", installed)
    assert not list(folder.rglob(".trellis-blood-install.*"))
    assert not (root / "healthy").exists() and not (root / "handoff").exists()
    if scenario != "rollback":
        assert not payload.exists()
    if scenario == "engine":
        selected = root / "engine/lfm3_blood"
        assert event(folder, f"launch-engine-{ENGINE}")[:3] == [
            OLD,
            ENGINE,
            str(selected),
        ]
        assert digest(selected) == digest(engine)
        env = dict(os.environ, HOME=str(folder), MLXL3_HOME=str(folder / "models"))
        output = subprocess.check_output(
            [selected, "list", "--json"], env=env, text=True, timeout=15
        )
        assert json.loads(output) == []
        # A symlink can have the expected digest without being the regular
        # executable that the installer wrote. Refuse it on the next launch.
        moved = folder / "relocated"
        selected.parent.rename(moved)
        selected.parent.symlink_to(moved, target_is_directory=True)
        run("/usr/bin/open", "-g", "-n", installed)
        for _ in range(150):
            if event(folder, "installed"):
                break
            time.sleep(0.1)
        fallback = installed / "Contents/MacOS/lfm3_blood"
        observed = event(folder, "installed")
        assert observed[:3] == [OLD, OLD, str(fallback)], observed
    else:
        assert event(folder, f"launch-app-{NEW}")[0] == NEW
        if scenario == "rollback":
            assert event(folder, "restored")[0] == OLD
    print(f"Passed {scenario}: {expected}", flush=True)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("engine", type=Path)
    args = parser.parse_args()
    engine = args.engine.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="trellis updater ") as tmp:
        root = Path(tmp).resolve()
        identifier = f"org.trellis.updater.test-{uuid.uuid4().hex}"
        workspace = stage(root, identifier)
        old = build(workspace, identifier, OLD, 8)
        new = build(workspace, identifier, NEW, BUILD)
        assert digest(old / MAIN) != digest(new / MAIN)
        dmg = root / f"Trellis-Desktop-v{NEW}-b{BUILD}-arm64.dmg"
        run(
            "hdiutil",
            "create",
            "-quiet",
            "-srcfolder",
            new.parent,
            "-format",
            "UDZO",
            dmg,
        )
        for scenario in ("app", "engine", "rollback"):
            check(root / scenario, old, new, dmg, engine)


if __name__ == "__main__":
    main()
