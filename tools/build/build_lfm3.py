"""Stage LFM3 with local sibling packages in a fresh temporary Blood workspace and build it."""

from __future__ import annotations

import argparse
import contextlib
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
from collections.abc import Iterator
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BLOOD_VERSION = "0.0.24"

# (workspace member / directory name, local source, include FFI shim directory)
PACKAGES = (
    ("lfm3", ROOT / "engine/src", True),
    ("metal", ROOT.parent / "blood-metal" / "metal", True),
    ("exl3", ROOT.parent / "blood-exl3" / "exl3", False),
    ("safetensors", ROOT.parent / "blood-safetensors" / "safetensors", False),
    ("tokenizers", ROOT.parent / "blood-tokenizers" / "tokenizers", False),
    ("sampling", ROOT.parent / "blood-sampling" / "sampling", False),
    ("nn_metal", ROOT.parent / "blood-nn-metal" / "nn_metal", False),
    ("attention", ROOT.parent / "blood-attention" / "attention", False),
    ("sampling_metal", ROOT / "engine/sampling_metal", False),
    ("generation", ROOT.parent / "blood-generation" / "generation", False),
    ("jinja", ROOT.parent / "blood-jinja" / "jinja", False),
    ("kv_cache", ROOT.parent / "blood-kv-cache" / "kv_cache", False),
    ("compute_graph", ROOT.parent / "blood-compute-graph" / "compute_graph", False),
)

EXTERNAL_GIT_DEP = re.compile(r"\bsource\s*:\s*\.Git\b")
EXL3_PATCH = ROOT / "engine/patches" / "exl3"
EXL3_PATCH_FILES = ("exl3.blood", "kernels.blood", "mpp.blood")
METAL_PATCH = ROOT / "engine/patches" / "metal"
DEP_BLOCK_START = re.compile(r"\bDep\s*\{")


class StageError(Exception):
    pass


def _matching_brace(text: str, open_index: int) -> int:
    depth = 0
    in_string = False
    escaped = False
    for i in range(open_index, len(text)):
        ch = text[i]
        if in_string:
            if escaped:
                escaped = False
            elif ch == "\\":
                escaped = True
            elif ch == '"':
                in_string = False
            continue
        if ch == '"':
            in_string = True
        elif ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
            if depth == 0:
                return i
    raise StageError("unbalanced braces in dependency manifest")


def patch_metal_dependency(text: str) -> str:
    """Unify all Metal users on a single local FFI implementation."""
    out: list[str] = []
    pos = 0
    replaced = 0
    for match in DEP_BLOCK_START.finditer(text):
        if match.start() < pos:
            continue
        open_index = text.find("{", match.start())
        close_index = _matching_brace(text, open_index)
        block = text[match.start() : close_index + 1]
        if ".Git" not in block:
            continue
        if not re.search(r'\bname\s*:\s*"metal"', block):
            raise StageError("unexpected external dependency in a Metal package")
        out.append(text[pos : match.start()])
        out.append('Dep { name: "metal", allow_ffi: true }')
        pos = close_index + 1
        replaced += 1
    out.append(text[pos:])
    patched = "".join(out)
    if replaced and "ffi:" in text and "ffi:" not in patched:
        raise StageError("staging a Metal package lost its FFI declaration")
    return patched


def _stage_package(
    src: Path, dst: Path, include_shim: bool, *, flat: bool = False
) -> None:
    """Copy only Blood sources, package manifests and (for metal) its FFI shim."""
    dst.mkdir(parents=True, exist_ok=False)
    # One namespace. Keep staged names stable for source-based fixtures.
    names = {"models_registry.blood"}
    for root, dirs, files in os.walk(src, followlinks=False):
        root_path = Path(root)
        dirs[:] = sorted(
            d
            for d in dirs
            if not d.startswith(".")
            and d != "__pycache__"
            and not (root_path / d).is_symlink()
        )
        rel_dir = root_path.relative_to(src)
        in_shim = include_shim and bool(rel_dir.parts) and rel_dir.parts[0] == "shim"
        parent = dst / rel_dir
        for name in sorted(files):
            if not (name.endswith(".blood") or in_shim):
                continue
            path = root_path / name
            if not path.is_file():
                continue
            target = parent / name
            if flat:
                if path.is_symlink():
                    raise StageError(f"linked engine source: {path}")
                if name.endswith(".blood"):
                    if rel_dir.parts and name.casefold() == "package.blood":
                        raise StageError(f"nested engine manifest: {path}")
                    if name.casefold() in names:
                        raise StageError(f"conflicting engine source name: {path}")
                    names.add(name.casefold())
                    target = dst / name
            if target.parent != dst:
                target.parent.mkdir(parents=True, exist_ok=True)
            if in_shim:
                shutil.copy2(path, target)
            else:
                # Staged sources are disposable. Keep their timestamps fresh
                # and the manifests writable, even from a read-only checkout.
                with path.open("rb") as source, target.open("wb") as out:
                    shutil.copyfileobj(source, out)
    if not (dst / "package.blood").is_file():
        raise StageError(f"missing package manifest: {src / 'package.blood'}")


def apply_exl3_patch(workspace: Path) -> None:
    """Overlay the repository's EXL3 changes (K=4..8 + Mul1 MPP) on the staged package."""
    dest = workspace / "exl3"
    if not dest.is_dir():
        raise StageError("staged exl3 package directory is missing")
    sources = sorted(EXL3_PATCH.glob("*.blood"))
    names = {source.name for source in sources}
    for name in EXL3_PATCH_FILES:
        if name not in names:
            raise StageError(f"missing EXL3 overlay source: {EXL3_PATCH / name}")
    for source in sources:
        if not source.is_file():
            raise StageError(f"missing EXL3 overlay source: {source}")
        shutil.copyfile(source, dest / source.name)


def apply_metal_patch(workspace: Path) -> None:
    """Overlay local Metal ABI additions on the staged metal package."""
    if not METAL_PATCH.is_dir():
        return
    dest_root = workspace / "metal"
    if not dest_root.is_dir():
        raise StageError("staged metal package directory is missing")
    for source in sorted(METAL_PATCH.rglob("*")):
        if not source.is_file():
            continue
        rel = source.relative_to(METAL_PATCH)
        if rel.is_absolute() or ".." in rel.parts:
            raise StageError(f"unsafe Metal overlay path: {rel}")
        dest = dest_root / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, dest)


def stage_workspace(workspace: Path) -> None:
    """Create the staged workspace contents inside an existing empty directory."""
    if not workspace.is_dir():
        raise StageError(f"workspace directory does not exist: {workspace}")
    if any(workspace.iterdir()):
        raise StageError(f"refusing to stage into a non-empty directory: {workspace}")

    members: list[str] = []
    for name, src, include_shim in PACKAGES:
        if not src.is_dir():
            raise StageError(f"missing local package directory: {src}")
        _stage_package(src, workspace / name, include_shim, flat=name == "lfm3")
        members.append(name)
    # Same registry parser, exclusive lock and atomic writer as Desktop.
    registry = (ROOT / "desktop/app/models/models_registry.blood").read_text(
        encoding="utf-8"
    )
    (workspace / "lfm3/models_registry.blood").write_text(
        registry.replace("namespace trellis", "namespace lfm3", 1), encoding="utf-8"
    )
    apply_exl3_patch(workspace)
    apply_metal_patch(workspace)
    # Keep the stdio peer beside the staged packages, independent of checkout path.
    shutil.copyfile(
        ROOT / "tools/inference/bridge/mock_mcp_server.py",
        workspace / "mock_mcp_server.py",
    )

    members_list = ", ".join(f'"{name}"' for name in members)
    (workspace / "workspace.blood").write_text(
        f'Workspace {{\n    members: [{members_list}]\n    toolchain: "{BLOOD_VERSION}"\n}}\n',
        encoding="utf-8",
    )

    for manifest in sorted(workspace.glob("*/package.blood")):
        text = manifest.read_text(encoding="utf-8")
        if manifest.parent.name in {"exl3", "nn_metal", "attention", "sampling_metal"}:
            patched = patch_metal_dependency(text)
            if patched != text:
                manifest.write_text(patched, encoding="utf-8")
                text = patched
        if EXTERNAL_GIT_DEP.search(text):
            rel = manifest.relative_to(workspace)
            raise StageError(f"external .Git dependency remains in staged {rel}")


@contextlib.contextmanager
def temporary_workspace(
    prefix: str = "trellis-lfm3-",
) -> Iterator[tuple[Path, dict[str, str]]]:
    """Keep Blood 0.0.24's per-checkout store beside the temporary sources.

    A fresh path per build would otherwise leave a full compiler database in
    the user's cache. The package cache stays shared. Only the child process
    sees this BLOOD_DB override.
    """
    with tempfile.TemporaryDirectory(prefix=prefix) as tmp:
        root = Path(tmp).resolve()
        stage = root / "workspace"
        stage.mkdir()
        stage_workspace(stage)
        yield stage, dict(os.environ, BLOOD_DB=str(root / "db"))


def _resolve_blood(value: str) -> Path:
    path = Path(value).expanduser()
    if path.exists():
        return path.resolve()
    found = shutil.which(value)
    if found:
        return Path(found).resolve()
    raise StageError(f"Blood executable not found: {value}")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--test",
        action="store_true",
        help="run LFM3 host tests instead of building the CLI",
    )
    parser.add_argument(
        "--blood",
        default=os.environ.get("BLOOD")
        or str(Path.home() / ".blood" / "bin" / "blood"),
        help="Blood executable (default: ~/.blood/bin/blood)",
    )
    parser.add_argument(
        "--output",
        default=str(ROOT / "build/bin/lfm3_blood"),
        help="output binary path (default: build/bin/lfm3_blood)",
    )
    args = parser.parse_args(argv)

    output = Path(args.output).expanduser().resolve()
    try:
        blood = _resolve_blood(args.blood)
        if output.exists() and output.is_dir():
            raise StageError(f"output path is a directory: {output}")
        if not args.test:
            output.parent.mkdir(exist_ok=True, parents=True)
        command = (
            [str(blood), "test", "lfm3", "--release"]
            if args.test
            else [str(blood), "build", "lfm3.main", "--release", "-o", str(output)]
        )
        if args.test and os.environ.get("TB_SVG_FULL_CLIP_CHECKPOINT"):
            command.append(
                "--timeout=lfm3.svg checkpoint full CLIP and projector "
                "from synthetic SAM features=1800"
            )
        with temporary_workspace() as (stage, env):
            print(f"staging LFM3 workspace: {stage}", flush=True)
            print("+ " + " ".join(command), flush=True)
            try:
                result = subprocess.run(command, cwd=stage, env=env, check=False)
            except OSError as exc:
                raise StageError(f"could not run Blood ({blood}): {exc}") from exc
        if result.returncode != 0:
            return result.returncode
        if not args.test:
            print(f"built {output}", flush=True)
        return 0
    except StageError as exc:
        print(f"build_lfm3: {exc}", file=sys.stderr)
        return 1


def _on_sigterm(signum: int, frame: object) -> None:
    raise KeyboardInterrupt


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, _on_sigterm)
    try:
        sys.exit(main())
    except KeyboardInterrupt:
        print("build_lfm3: interrupted", file=sys.stderr)
        sys.exit(130)
