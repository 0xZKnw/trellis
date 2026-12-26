"""Count native source in Trellis snapshots. Read only, no checkout or dependencies.

python3 tools/metrics/count_sources.py --repo . --rev HEAD
python3 tools/metrics/count_sources.py --repo /path/to/refs.git --rev bc0dff5b
python3 tools/metrics/count_sources.py --tree /path/to/partial/export --files

Each physical source line (including comments) belongs to one category and one
language. Whole lines inside Metal literals move out of their host language.
This is a repository-specific lexical estimate, not compiler reachability or
an attribution of authorship. Prefer --repo for immutable, complete inputs.
"""

from __future__ import annotations

import argparse
import hashlib
import io
import json
import os
import re
import subprocess
from bisect import bisect_right
from collections import Counter
from collections.abc import Iterator
from pathlib import Path, PurePosixPath

LANG = {
    ".blood": "Blood",
    ".rs": "Rust",
    ".m": "Objective-C",
    ".mm": "Objective-C++",
    ".metal": "Metal",
    ".msl": "Metal",
    ".swift": "Swift",
    ".c": "C",
    ".cc": "C++",
    ".cpp": "C++",
    ".h": "Header",
    ".hpp": "Header",
}
SKIP = {
    ".git",
    ".blood",
    ".bench",
    ".stage",
    "docs",
    "target",
    "dist",
    "build",
    "benchmarks",
    "node_modules",
    "__pycache__",
    "fixtures",
}
# "models" under an application source tree contains implementations. Outside
# these roots it is a checkpoint directory and must stay out of the report.
APP_ROOTS = {("engine", "src"), ("desktop", "app"), ("server", "app")}

# Nonstandard names reached only through cfg(test) / cfg(kani) modules
# in native/src at the reference revision bc0dff5b. Audit when refreshing.
TEST_MODULES = {
    "flash_cache_profile.rs",
    "flash_profile.rs",
    "gpu/mtp_campaign.rs",
    "lfm3_ar9_bounds.rs",
    "linear/q27_kernel_lab.rs",
    "qwen35_head_lane.rs",
    "qwen35_q27_anatomy.rs",
    "qwen4/direct_gdn_oracle.rs",
    "qwen4/hc_row_oracle.rs",
    "qwen4/profile.rs",
    "qwen4_moe/iexpert.rs",
    "ssd_moe/grouped_micro.rs",
    "ssd_moe/row_oracle.rs",
}
SOURCES = Iterator[tuple[str, bytes]]


def app_source(path: PurePosixPath) -> bool:
    return path.parts[:2] in APP_ROOTS or path.parts[:1] == ("lfm3",)


def include_directory(p: PurePosixPath) -> bool:
    # tools/build and tools/inference/models contain checked-in test sources.
    # Other build and model stores are excluded, including from raw tree walks.
    if p.parts in {("tools", "build"), ("tools", "inference", "models")}:
        return True
    return p.name not in SKIP and (p.name != "models" or app_source(p))


def eligible(name: str) -> bool:
    p = PurePosixPath(name)
    return p.suffix in LANG and all(include_directory(d) for d in p.parents)


def snapshot(root: Path) -> SOURCES:
    for folder, dirs, names in os.walk(root):
        rel_dir = PurePosixPath(Path(folder).relative_to(root))
        dirs[:] = sorted(d for d in dirs if include_directory(rel_dir / d))
        for name in sorted(names):
            p = Path(folder, name)
            rel = p.relative_to(root).as_posix()
            if eligible(rel) and not p.is_symlink() and p.is_file():
                yield rel, p.read_bytes()


def git(root: Path, *args: str) -> list[str]:
    return ["git", "--no-optional-locks", "-C", str(root), *args]


def tracked(root: Path, commit: str) -> SOURCES:
    """Read only regular files in a pinned commit, also in a bare repository."""
    tree = subprocess.check_output(git(root, "ls-tree", "-r", "-z", commit))
    with subprocess.Popen(
        git(root, "cat-file", "--batch"), stdin=subprocess.PIPE, stdout=subprocess.PIPE
    ) as proc:
        assert proc.stdin and proc.stdout
        for entry in tree.split(b"\0"):
            if not entry:
                continue
            meta, raw = entry.split(b"\t", 1)
            mode, _, oid = meta.split()
            name = raw.decode()
            if mode not in (b"100644", b"100755") or not eligible(name):
                continue
            proc.stdin.write(oid + b"\n")
            proc.stdin.flush()
            info = proc.stdout.readline().split()
            if len(info) != 3 or info[:2] != [oid, b"blob"]:
                raise ValueError(f"{name}: missing blob")
            size = int(info[2])
            data = proc.stdout.read(size)
            if len(data) != size or proc.stdout.read(1) != b"\n":
                raise ValueError(f"{name}: truncated blob")
            yield name, data
        proc.stdin.close()
        if proc.wait():
            raise ValueError("git cat-file failed")


def category(name: str, data: bytes) -> str:
    """The order makes mixed-origin or test files mutually exclusive."""
    p = PurePosixPath(name)
    parts = {part.lower() for part in p.parts[:-1]}
    desktop = name.startswith("desktop/app/")
    if (
        (desktop and p.name == "image_catalog_data.blood")
        or name == "native/src/ziggurat_f32.rs"
        or "external" in parts
    ):
        return "external-data"
    if "generated" in parts or re.match(
        rb"(?i)^//[!/]?[^\n]{0,100}\b(?:generated by|generated from|auto-generated|do not edit)\b",
        data,
    ):
        return "generated"
    if (
        parts.intersection({"tests", "test", "fast-contracts"})
        or p.stem in {"tests", "test", "updater_probe"}
        or p.stem.endswith(("_tests", "_test"))
        or p.stem.startswith(("check_", "test_"))
        or (desktop and p.name == "scenes.blood")
        or name.startswith("native/src/flash_cache_profile/")
        or name.removeprefix("native/src/") in TEST_MODULES
    ):
        return "tests"
    if p.name in {"package.blood", "workspace.blood", "build.rs"}:
        return "auxiliary"
    if name.startswith("server/llm_api/") or parts.intersection(
        {"vendor", "third_party", "third-party"}
    ):
        return "vendor"
    if name.startswith("native/blood/"):
        return "blood-sidecar"
    if name.removeprefix("engine/").startswith(("patches/", "sampling_metal/")):
        return "dependency-overlays"
    if not app_source(p) and parts.intersection(
        {"bench", "scripts", "tools", "packaging", "integrations", "runtime", "bridge-build"}
    ):
        return "auxiliary"
    if name.startswith("apps/MLXL3Windows/"):
        return "windows"
    return "maintained"


# Mask strings, character literals and comments for brace matching. This also
# keeps quoted source examples and Rust lifetime annotations out of the parser.
LITERAL = re.compile(
    rb"//[^\n]*|/\*.*?\*/"
    rb'|(?P<raw>\b[bc]?r(?P<h>#{0,255})".*?"(?P=h)|R"(?P<tag>\w*)\(.*?\)(?P=tag)"|""".*?""")'
    rb'|"(?:\\.|[^"\\])*"|'
    rb"'(?:\\.|[^'\\\n])'",
    re.DOTALL,
)
MSL = re.compile(rb"(?m)^[ \t]*(?:#include\s*<metal[_/>]|using namespace metal;|kernel\s+void\s)")
RUST_ATTR = re.compile(rb"(?m)^[ \t]*#\[(?P<attr>[^\]]+)\]")
BLOOD_TEST = re.compile(rb"(?m)^[ \t]*test[ \t]+(?=\{)")
DELIM = re.compile(rb"[(){}\[\];,]")


def test_attr(attr: bytes) -> bool:
    """Select tests and Kani-only items. cfg(any(test, feature=...)) is shared."""
    s = b"".join(attr.split())
    return bool(
        re.fullmatch(
            rb"test|kani::proof|cfg\((?:test|kani|any\(test,kani\)|any\(kani,test\)"
            rb"|all\((?:test|kani),.*\)|all\([^()]+,(?:test|kani)\))\)",
            s,
        )
    )


def item_end(mask: bytes, pos: int) -> int:
    """Find a balanced item, statement or field after a test attribute."""
    depth = 0
    for m in DELIM.finditer(mask, pos):
        token = m[0]
        if token in b"([{":
            depth += 1
        elif token in b")]}":
            depth -= 1
            if depth < 0:
                raise ValueError(f"unbalanced test item at byte {pos}")
            if (
                token == b"}"
                and depth == 0
                and not mask[m.end() : m.end() + 100].lstrip().startswith(b"else")
            ):
                return m.start()
        elif depth == 0 and (
            token == b";" or re.match(rb"[ \t\r]*(?:\n|$)", mask[m.end() : m.end() + 128])
        ):
            return m.start()
    raise ValueError(f"unterminated test item at byte {pos}")


def regions(data: bytes, lang: str) -> tuple[set[int], set[int]]:
    """Return zero-based line numbers for inline tests and standalone MSL bodies."""
    starts = [0] + [m.end() for m in re.finditer(rb"\n", data)]
    metal: set[int] = set()
    tests: set[int] = set()

    def hide(m: re.Match[bytes]) -> bytes:
        if m["raw"] and MSL.search(m[0]):
            # Opening and closing delimiters stay in the host language.
            metal.update(
                range(bisect_right(starts, m.start()), bisect_right(starts, m.end() - 1) - 1)
            )
        return re.sub(rb"[^\n]+", lambda x: b" " * len(x[0]), m[0])

    masked = LITERAL.sub(hide, data)
    if lang not in ("Rust", "Blood"):
        return tests, metal
    end = -1
    for m in (RUST_ATTR if lang == "Rust" else BLOOD_TEST).finditer(masked):
        if m.start() <= end or (lang == "Rust" and not test_attr(m["attr"])):
            continue
        end = item_end(masked, m.end())
        tests.update(range(bisect_right(starts, m.start()) - 1, bisect_right(starts, end)))
    return tests, metal


def classify(name: str, data: bytes) -> Counter[tuple[str, str, str]]:
    """Count each LF-delimited line and original byte once, even without final LF."""
    lang = LANG[PurePosixPath(name).suffix]
    if lang == "Header" and name.startswith("native/shaders/"):
        lang = "Metal header"
    base = category(name, data)
    tests, metal = set[int](), set[int]()
    if lang not in {"Metal", "Metal header", "C"}:
        tests, metal = regions(data, lang)
    totals: Counter[tuple[str, str, str]] = Counter()
    for i, line in enumerate(io.BytesIO(data)):
        group = (
            "tests"
            if i in tests
            and base in {"maintained", "windows", "dependency-overlays", "blood-sidecar"}
            else base
        )
        language = "Metal embedded" if i in metal else lang
        totals[group, language, "lines"] += 1
        totals[group, language, "nonblank"] += bool(line.strip())
        totals[group, language, "bytes"] += len(line)
    return totals


Metrics = Counter[tuple[str, str, str]]
Table = dict[str, dict[str, dict[str, int]]]


def report(sources: SOURCES, revision: str, details: bool) -> dict[str, object]:
    by_group: Metrics = Counter()
    by_section: Metrics = Counter()
    rows = []
    hashes = []
    for name, data in sources:
        try:
            counts = classify(name, data)
        except ValueError as exc:
            raise ValueError(f"{name}: {exc}") from exc
        hashes.append(name.encode() + b"\0" + hashlib.sha256(data).digest())
        section = (
            "/".join(PurePosixPath(name).parts[:2])
            if name.startswith(("apps/", "native/"))
            else name.split("/")[0]
        )
        # Keep the engine section stable across the lfm3/ -> engine/src/ move.
        if section == "lfm3":
            section = "engine"
        for (group, lang, metric), value in counts.items():
            by_group[group, lang, metric] += value
            if group == "maintained":
                by_section[section, lang, metric] += value
            if details and value and metric == "lines":
                rows.append([name, group, lang, value])

    def table(counter: Metrics) -> Table:
        result: Table = {}
        for (group, lang, metric), value in sorted(counter.items()):
            result.setdefault(group, {}).setdefault(lang, {})[metric] = value
        return result

    output = {
        "revision": revision,
        "source_files": len(hashes),
        "inventory_sha256": hashlib.sha256(b"".join(sorted(hashes))).hexdigest(),
        "categories": table(by_group),
        "maintained_sections": table(by_section),
    }
    if details:
        output["file_lines"] = sorted(rows)
    return output


def main() -> None:
    cli = argparse.ArgumentParser(description=__doc__)
    source = cli.add_mutually_exclusive_group(required=True)
    source.add_argument("--repo", type=Path)
    source.add_argument("--tree", type=Path, help="already filtered, possibly partial export")
    cli.add_argument("--rev", help="commit, branch or tag (default HEAD)")
    cli.add_argument(
        "--files", action="store_true", help="include file/category/language/line rows"
    )
    cfg = cli.parse_args()
    if cfg.repo:
        commit = (
            subprocess.check_output(
                git(
                    cfg.repo,
                    "rev-parse",
                    "--verify",
                    "--end-of-options",
                    (cfg.rev or "HEAD") + "^{commit}",
                )
            )
            .decode()
            .strip()
        )
        inputs = tracked(cfg.repo, commit)
    else:
        if cfg.rev or not cfg.tree.is_dir():
            cli.error("--tree requires an existing export directory and no --rev")
        commit, inputs = "directory snapshot", snapshot(cfg.tree)
    print(json.dumps(report(inputs, commit, cfg.files), indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()
