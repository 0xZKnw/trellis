"""Opt-in Metal integration tests for the shipped bridge. Does not download weights."""

from __future__ import annotations

import argparse
import fcntl
import json
import os
import signal
import subprocess
import tempfile
from collections.abc import Iterator
from contextlib import contextmanager
from pathlib import Path
from typing import Any

from bench_trellis import Case

ROOT = Path(__file__).resolve().parents[1]
BINARY = ROOT / "desktop/dist/Trellis Blood.app/Contents/MacOS/lfm3_blood"
LOCK = ROOT.parent / "mix-stq1_0/build/lfm3-dflash2/gpu.lock"


def timeout(*_: object) -> None:
    raise TimeoutError("bridge did not return a terminal event")


@contextmanager
def bridge(binary: Path, model: Path, *options: str) -> Iterator[subprocess.Popen[str]]:
    args = [str(binary), "bridge", str(model), "--context-length", "2048", *options]
    with tempfile.TemporaryDirectory(prefix="trellis-bridge-") as home:
        env = dict(os.environ, HOME=home, MLXL3_HOME=home + "/settings")
        draft_root = Path("Library/Application Support/io.mlxl3.desktop/Drafts")
        if (Path.home() / draft_root).is_dir():
            link = Path(home) / draft_root
            link.parent.mkdir(parents=True)
            link.symlink_to(Path.home() / draft_root)
        with subprocess.Popen(
            args, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, env=env
        ) as process:
            try:
                exchange(process, "ready")
                yield process
            finally:
                if process.stdin:
                    process.stdin.close()
                try:
                    process.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()


def exchange(
    process: subprocess.Popen[str], until: str, **payload: Any
) -> dict[str, Any]:
    assert process.stdout and process.stdin
    signal.alarm(180)
    try:
        if payload:
            process.stdin.write(json.dumps(payload) + "\n")
            process.stdin.flush()
        for line in process.stdout:
            item = json.loads(line)
            if item.get("type") == "error":
                raise ValueError(item.get("message"))
            if item.get("type") == until:
                return dict(item)
        raise RuntimeError("unexpected bridge EOF")
    finally:
        signal.alarm(0)


def cache_check(process: subprocess.Popen[str]) -> None:
    turns = [
        ("A", True, ""),
        ("A", True, " Yes."),
        ("B", True, " Yes. No."),
        ("B", False, " Yes. No. Maybe."),
        ("B", True, " Entirely different."),
    ]
    hits = []
    for index, (owner, enabled, suffix) in enumerate(turns):
        result = exchange(
            process,
            "complete",
            type="generate",
            request_id=f"cache-{index}",
            rendered_prompt="<|im_start|>user\nToday we need another example of a Latin word."
            + suffix,
            reuse_prompt_cache=enabled,
            conversation_id=owner,
            max_tokens=1,
            temperature=0,
            top_p=1,
            repetition_penalty=1,
        )
        hits.append(result["stats"]["cached_prompt_tokens"])
    print("cached prompt tokens", hits)
    assert hits[0] == 0 and hits[1] > 0 and hits[2:] == [0, 0, 0], hits


def verify(binary: Path, model: Path, draft: Path | None) -> None:
    family = json.loads((model / "config.json").read_text())["model_type"]
    if family == "lfm3":
        if not draft:
            raise ValueError("--draft is required with LFM3")
        options = ["--dflash2", str(draft), "--draft-width", "15"]
        widths = [0, 1, 2, 3, 6, 7, 8, 14, 15]
        mode = "dflash"
    elif family in ("qwen4_moe", "nemochonk"):
        options = ["--mtp", "--mtp-depth", "1"]
        widths = [0, 1, 2, 3] if family == "qwen4_moe" else [0, 1, 2]
        mode = "mtp"
    else:
        raise ValueError(f"unsupported test family {family}")
    prompts = [
        (0.0, "Count from 1 to 25 in English. Only give the numbers, comma separated.")
    ]
    if family == "lfm3":
        prompts += [
            (0.0, "Write a long paragraph about the history of the telescope."),
            (0.55, "Count from 1 to 50. Only give the numbers, comma separated."),
        ]
    if family == "qwen4_moe":
        # Keep the greedy depth-3 turn first. It writes every GDN snapshot.
        # The sampled turn can then reject the second proposal and restore
        # a partial block, which exposed the packed-history stride mismatch.
        prompts.append((0.6, "Count from 1 to 25 in English."))
    if family == "nemochonk":
        prompts.append(
            (0.0, "What is the capital of Portugal? Answer in one sentence.")
        )
        if os.environ.get("MLXL3_NEMO_MTP_COUPLED") == "1":
            prompts += [
                (0.6, "Count from 1 to 25 in English. Only give the numbers."),
                (0.85, "Explique en français les couleurs du ciel au crépuscule."),
            ]
    # On LFM3 v2 5 bpw the different reduction order of wide EXL3 projections
    # first changed ID 123 of a 516-token code prompt. Keep the whole turn.
    cases = [(t, text, 75 if family == "lfm3" else 16) for t, text in prompts]
    if family == "lfm3":
        cases.append((0.0, Case("code", 453, 128, 0).prompt(), 128))
    if family == "qwen4_moe":
        # A 523-token prefill exposed a verification-only reduction mismatch.
        cases.append((0.0, Case("text", 454, 128, 0).prompt(), 128))
    if family == "nemochonk" and os.environ.get("MLXL3_NEMO_MTP_COUPLED") == "1":
        cases.append((0.55, Case("text", 454, 64, 0.55).prompt(), 64))
    with bridge(binary, model, *options) as process:
        for index, (temperature, text, limit) in enumerate(cases):
            baseline = None
            for width in widths:
                option = {"width" if mode == "dflash" else "depth": max(1, width)}
                exchange(
                    process,
                    mode + "_status",
                    type="set_" + mode,
                    request_id="mode",
                    enabled=width > 0,
                    **option,
                )
                result = exchange(
                    process,
                    "complete",
                    type="generate",
                    request_id=f"case-{index}-{width}",
                    temperature=temperature,
                    seed=42,
                    top_p=1,
                    repetition_penalty=1,
                    max_tokens=limit,
                    reuse_prompt_cache=False,
                    messages=[{"role": "user", "content": text}],
                )
                stats = result["stats"]
                if family == "nemochonk" and temperature:
                    assert stats["mtp_sampling"] is bool(width), stats
                proposed = stats[mode + "_proposed"]
                accepted = stats[mode + "_accepted"]
                print(
                    model.name, temperature, width, accepted, "/", proposed, flush=True
                )
                assert (proposed > 0) == bool(width) and 0 <= accepted <= proposed, (
                    stats
                )
                signature = (
                    result["token_hash"],
                    result["stop_reason"],
                    stats["generated_tokens"],
                    result["assistant_context"],
                )
                assert signature[0] and signature[1]
                if width == 0:
                    baseline = signature
                elif signature != baseline:
                    raise ValueError(
                        f"{model.name} case {index}, width {width}: token, stop or text mismatch"
                    )
        if family != "nemochonk":
            exchange(
                process,
                mode + "_status",
                type="set_" + mode,
                request_id="off",
                enabled=False,
            )
            cache_check(process)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("models", nargs="+", type=Path)
    parser.add_argument("--draft", type=Path)
    parser.add_argument("--engine", type=Path, default=BINARY)
    parser.add_argument("--lock", type=Path, default=LOCK)
    args = parser.parse_args()
    signal.signal(signal.SIGALRM, timeout)
    args.lock.parent.mkdir(parents=True, exist_ok=True)
    with args.lock.open("a+") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        for directory in args.models:
            verify(
                args.engine.resolve(strict=True),
                directory.resolve(strict=True),
                args.draft,
            )
