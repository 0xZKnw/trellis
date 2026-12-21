"""Local Modal child and scoring doubles for Rust regression tests."""

import hashlib
import json
from pathlib import Path
from types import SimpleNamespace


def runner(tmp_path, monkeypatch):
    import recalibrate_lfm25_router_modal as target

    monkeypatch.setattr(target, "DATA", tmp_path / "router38")
    monkeypatch.setattr(target, "FIT", tmp_path / "fit")
    monkeypatch.setattr(target, "CACHE", tmp_path / "cache.bin")
    monkeypatch.setattr(target, "CACHE_SOURCE", tmp_path / "prior-cache.bin")
    target.CACHE_SOURCE.write_bytes(bytes(176))
    monkeypatch.setattr(target, "CACHE_SHA256", hashlib.sha256(bytes(176)).hexdigest())
    monkeypatch.setattr(target, "validate_plan", lambda p: p)
    monkeypatch.setattr(target, "V2_SHARDS", {"model.safetensors": "a" * 64})
    monkeypatch.setattr(target, "verified_teacher", lambda: {"status": "complete", "files": {}})
    commits = []
    monkeypatch.setattr(target, "volume", SimpleNamespace(commit=lambda: commits.append(True)))
    return target, commits


def fake_children(target, monkeypatch, failure=None):
    commands = []

    def child(command, log, timeout):
        assert command[:2] == [target.sys.executable, "-u"]
        assert 0 < timeout <= 2300
        name = Path(log).stem
        commands.append(name)
        if name == "quant-train" and failure == "timeout":
            raise TimeoutError("silent child")
        if name == "fit":
            target.FIT.mkdir()
            candidates = {}
            for label in target.ALPHAS:
                folder = target.FIT / label
                folder.mkdir()
                candidates[label] = {
                    "checkpointdir": str(folder),
                    "shards": {"model.safetensors": {"sha256": "a" * 64}},
                }
                (target.FIT / (label + ".gates.safetensors")).write_bytes(b"gate artifact")
            result = {"status": "complete", "candidates": candidates}
            folder = target.FIT
        else:
            folder = target.DATA / name
            folder.mkdir()
            expected = (
                {f"layer-{i}.safetensors" for i in range(2, 40)}
                | {"routing-parameters.safetensors"}
                if name in ("teacher", "quant-train")
                else set()
            )
            if name == "teacher" or name.startswith("validation-"):
                expected |= {f"validation-{i:02d}.npy" for i in range(12)}
            if name == "teacher" or name.startswith("final-"):
                expected |= {"chat-holdout.npy", "cjk-holdout.npy"}
            result = {
                "status": "running"
                if failure == "partial" and name == "quant-train"
                else "complete",
                "files": {n: {"bytes": 123, "sha256": "a" * 64} for n in expected},
                "passive_hook_control": {"bitexact": True},
                "model_files": {"model.safetensors": {"sha256": "a" * 64}},
            }
            if failure == "missing" and name == "quant-train":
                result["files"].pop("layer-2.safetensors")
            if failure == "reload" and name == "validation-alpha-025":
                result["model_files"]["model.safetensors"]["sha256"] = "b" * 64
            if failure == "passive" and name == "quant-train":
                result["passive_hook_control"]["bitexact"] = False
        if failure == "cache" and name == "quant-train":
            target.CACHE.write_bytes(b"X" * 176)
        if failure == "cache_append" and name == "quant-train":
            target.CACHE.write_bytes(target.CACHE.read_bytes() + b"duplicate-key-record")
        (folder / "report.json").write_text(json.dumps(result))

    monkeypatch.setattr(target.base, "run_logged", child)
    return commands


def final_scores(kl=0.1):
    return {
        "status": "complete",
        "cases": {
            name: {
                "kl": kl,
                "ppl": 10.0,
                "teacher_ppl": 9.0,
                "tokens": 1024,
                "labels_u32le_sha256": "a" * 64,
                "teacher": {"sha256": "b" * 64},
            }
            for name in ("chat-holdout", "cjk-holdout")
        },
    }


def install_scores(monkeypatch, selected):
    import evaluate_lfm25_router as scorer

    def score(plan, teacher, candidate, phase):
        if phase == "validation":
            return {"status": "complete", "fixture": str(candidate)}
        return final_scores(0.1 if candidate.name == "final-baseline" else 0.08)

    monkeypatch.setattr(scorer, "run_score", score)
    monkeypatch.setattr(scorer, "select_candidate", lambda *args: {"selected": selected})
