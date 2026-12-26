"""Compare the signed MoE engine's Qwen4 logits or Nano greedy IDs with an external Rust oracle.

Run once per model. The registry, subprocess home and raw tensors are disposable.
This is a numerical diagnostic, not a performance benchmark.
"""

import argparse
import hashlib
import json
import tempfile
from pathlib import Path

import check_lfm3 as cf
import check_moe
import qualify_bridge as qb

# "Quelle est la capitale de la France ?" with reasoning disabled.
PREFIXES = {
    "nemochonk": (
        262144,
        [1, 3, 47288, 1739, 1440, 49938, 1291, 1440, 10188, 3103, 4, 34, 35],
    ),
    "qwen4_moe": (
        248320,
        [
            248045,
            8678,
            198,
            24342,
            286,
            4879,
            369,
            716,
            310,
            974,
            13,
            248046,
            198,
            248045,
            846,
            198,
            227350,
            1725,
            1147,
            178048,
            401,
            1147,
            9338,
            907,
            248046,
            198,
            248045,
            74455,
            198,
            248068,
            248069,
        ],
    ),
}


def compare_nano(args, model, ids, registry, *, work_dir, **limits):
    """The Rust nemo command exposes greedy IDs and reports EOS separately."""
    rust_text, blood_text = work_dir / "rust.txt", work_dir / "blood.txt"
    rust_err = work_dir / "rust.err"
    cf.run_capped(
        [
            args.rust.resolve(),
            "--registry",
            registry,
            "nemo",
            model,
            "--prompt",
            check_moe.FRANCE,
            "--max-tokens",
            "32",
        ],
        stdout_path=rust_text,
        stderr_path=rust_err,
        label="Rust nemo",
        **limits,
    )
    result = json.loads(rust_err.read_text())
    cf.run_capped(
        [
            args.engine.resolve(),
            model,
            "--prompt",
            check_moe.FRANCE,
            "--generate",
            "32",
        ],
        stdout_path=blood_text,
        stderr_path=work_dir / "blood.err",
        label="Blood nemo",
        **limits,
    )
    prompt, generated, text = blood_text.read_text().split("\n", 2)
    if prompt != "PROMPT " + ",".join(map(str, ids)) or result["prompt_tokens"] != len(
        ids
    ):
        raise ValueError("unexpected input")
    if not generated.startswith("GENERATED "):
        raise ValueError("missing generated IDs")
    got = [int(x) for x in generated.removeprefix("GENERATED ").split(",")]
    expected = result["ids"] + ([2] if result["eos"] else [])
    print(
        json.dumps(
            {"rust_including_eos": expected, "blood": got, "text": text.rstrip("\n")},
            ensure_ascii=False,
        )
    )
    if (
        not got
        or got != expected
        or text.rstrip("\n") != rust_text.read_text().rstrip("\n")
    ):
        raise ValueError("greedy reply mismatch")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("model", type=Path)
    parser.add_argument("--engine", type=Path, default=check_moe.ENGINE)
    parser.add_argument("--rust", type=Path, required=True)
    parser.add_argument(
        "--first", action="store_true", help="compare only the first input token"
    )
    args = parser.parse_args()
    model = args.model.resolve(strict=True)
    config = json.loads((model / "config.json").read_bytes())
    vocab, ids = PREFIXES[config["model_type"]]
    if args.first:
        if config["model_type"] == "nemochonk":
            parser.error("--first is only available for Qwen4")
        ids = ids[:1]
    # The LFM3 checker validates shapes and all token IDs against these globals.
    # This script handles one checkpoint in its own process.
    cf.VOCAB = vocab
    cf.RUST_LOGITS_BYTES = 4 * vocab
    print(model.name, ids, flush=True)
    for exe in (args.engine, args.rust):
        print(exe, hashlib.sha256(exe.read_bytes()).hexdigest(), flush=True)
    with (
        tempfile.TemporaryDirectory(prefix="tb-compare-") as tmp,
        cf.acquire_lock(qb.default_gpu_lock_path()),
    ):
        root = Path(tmp)
        registry = root / "registry.json"
        registry.write_text('{"version":1,"models":{}}\n')
        kw = {
            "work_dir": root,
            "env": cf.make_subprocess_env(root),
            "timeout_s": 180,
            "memory_mb": 12288,
        }
        state = qb.capture_isolation(qb.SystemProbes())
        print(state, flush=True)
        if state["power"]["lowpowermode"] or state["compilers"]:
            raise RuntimeError("low power mode or concurrent calculation")
        if config["model_type"] == "nemochonk":
            return compare_nano(args, model, ids, registry, **kw)
        rust = cf.run_rust_forward(args.rust.resolve(), model, registry, ids, **kw)
        blood = cf.run_blood_logits(args.engine.resolve(), model, ids, **kw)
        metrics = cf.compute_comparison(rust, blood)
        print(json.dumps(metrics, allow_nan=False))
        if metrics["finite_rust"] != vocab or metrics["finite_blood"] != vocab:
            raise ValueError("nonfinite logits")
        if metrics["top1_blood"] != metrics["top1_rust"]:
            raise ValueError("top-1 mismatch")


if __name__ == "__main__":
    main()
