"""Offline child processes and fake driver for tuning diagnostics."""

import copy
import hashlib
import json
import os
import struct
import sys
from pathlib import Path
from types import SimpleNamespace

import diagnose_lfm25_routes as routes
import diagnose_lfm25_tuning as target

LEGACY = (
    Path(__file__).resolve().parents[2]
    / "docs/measurements/quant-lfm25-diagnostics35-36-20261015/diagnostic23-original.py.txt"
)


def cache_bytes(*keys):
    return b"EX3ATUNE\x01\0\0\0\x20\0\0\0" + b"".join(
        struct.pack("<QiiiiII", key, 2, 128, 132, 1, 0, 0) for key in keys
    )


def plan():
    return {
        "windows": {name: list(range(1024)) for name in ("window1", "window5")},
        "shards": routes.V2_SHARDS.copy(),
    }


def legacy_report():
    return {
        "status": "complete",
        "publication": False,
        "windows": {
            name: {
                "shape": [1024, 128000],
                "dtype": "float16",
                "bytes": 262144128,
                "sha256": "0" * 64,
                "token_sha256": digest,
            }
            for name, digest in target.WINDOW_HASHES.items()
        },
    }


def synthetic_plan(monkeypatch):
    digest = hashlib.sha256(struct.pack("<1024I", *range(1024))).hexdigest()
    monkeypatch.setattr(routes, "WINDOW_HASHES", {"window1": digest, "window5": digest})
    monkeypatch.setattr(target, "WINDOW_HASHES", {"window1": digest, "window5": digest})


def setup_run(tmp_path, monkeypatch, *, failure=None):
    cache = tmp_path / "cache-a.bin"
    output = tmp_path / "out"
    legacy_output = tmp_path / "diagnostic23"
    monkeypatch.setattr(target, "LEGACY_OUTPUT", legacy_output)
    observed = []

    def metadata():
        assert os.environ["EXLLAMAV3_TUNE_CACHE"] == str(cache)
        observed.append("metadata")
        return {"test_only": True}

    monkeypatch.setattr(target, "runtime_metadata", metadata)
    monkeypatch.setattr(target, "flags", lambda: {"test_only": True})
    old_volume = object()

    def raw(windows, shards):
        assert os.environ["EXLLAMAV3_TUNE_CACHE"] == str(cache)
        assert windows == plan()["windows"] and shards == plan()["shards"]
        assert raw.__globals__["volume"] is not old_volume
        raw.__globals__["volume"].commit()
        observed.append("original")
        legacy_output.mkdir()
        data = legacy_report()
        if failure == "incomplete":
            data["windows"].pop("window1")
        (legacy_output / "report.json").write_text(json.dumps(data))
        cache.write_bytes(cache_bytes(1, 2) if failure != "retune" else cache_bytes(3))
        if failure == "exception":
            raise RuntimeError("original child failure")
        if failure == "different_report":
            return {**data, "extra": True}
        return data

    monkeypatch.setitem(raw.__globals__, "volume", old_volume)

    def load(path):
        assert path == LEGACY and os.environ["EXLLAMAV3_TUNE_CACHE"] == str(cache)
        observed.append("load")
        return raw

    monkeypatch.setattr(target, "load_legacy", load)
    return cache, output, legacy_output, observed, raw, old_volume


def fake_driver(tmp_path, monkeypatch, failure):
    properties = SimpleNamespace(
        name="H100 fake", total_memory=80 * 1024**3, multi_processor_count=132, major=9, minor=0
    )
    fake = SimpleNamespace(
        cuda=SimpleNamespace(get_device_properties=lambda _: properties),
        version=SimpleNamespace(cuda="12.8"),
        backends=SimpleNamespace(
            cuda=SimpleNamespace(matmul=SimpleNamespace(allow_tf32=False)),
            cudnn=SimpleNamespace(allow_tf32=True),
        ),
        get_float32_matmul_precision=lambda: "highest",
        are_deterministic_algorithms_enabled=lambda: False,
    )
    monkeypatch.setitem(sys.modules, "torch", fake)
    monkeypatch.setattr(target, "MODEL", tmp_path)
    monkeypatch.setattr(target.importlib.metadata, "version", lambda _: "test-only")
    for name in ("config.json", "quantization_config.json"):
        (tmp_path / name).write_text(
            json.dumps(
                {"model_type": "lfm2_moe", "quant_method": "exl3", "tensor_storage": {"x": "f16"}}
                if failure != "config"
                else []
            )
        )

    def driver(command, **kwargs):
        assert command == ["nvidia-smi", "--query-gpu=driver_version", "--format=csv,noheader"]
        assert kwargs["timeout"] == 10 and kwargs["check"] is True
        return SimpleNamespace(stdout="550.0\n" if failure != "driver" else "")

    monkeypatch.setattr(target.subprocess, "run", driver)


def legacy_capture():
    row = {"shape": [1024, 128000], "dtype": "float16", "bytes": 262144128, "sha256": "0" * 64}
    return {
        "status": "complete",
        "windows": {name: copy.deepcopy(row) for name in ("window1", "window5")},
    }


def routes_capture():
    row = legacy_capture()["windows"]["window1"]
    row.update(
        routes={"bytes": 100, "layers": 38, "tokens_per_layer": 1024, "top_k": 4},
        replay_bitexact=True,
        normal_comparison={"kl": 0.0, "tokens": 1024, "greedy_matches": 1024},
    )
    return {
        "status": "complete",
        "ids_only": "approved",
        "arms": {
            arm: {name: copy.deepcopy(row) for name in ("window1", "window5")}
            for arm in ("source", "normal", "own_routes", "source_routes", "own_ids", "source_ids")
        },
    }


def runner(tmp_path, monkeypatch):
    import diagnose_lfm25_tuning_modal as target

    legacy = tmp_path / "legacy.py"
    legacy.write_bytes(b"pinned legacy fixture")
    monkeypatch.setattr(target, "LEGACY", legacy)
    monkeypatch.setattr(target, "LEGACY_SHA256", hashlib.sha256(legacy.read_bytes()).hexdigest())
    monkeypatch.setattr(target, "DATA", tmp_path / "tuning37")
    monkeypatch.setattr(target, "LEGACY_CAPTURE", tmp_path / "diagnostic23")
    monkeypatch.setattr(target, "validate_plan", lambda plan: plan)
    commits = []
    monkeypatch.setattr(target, "volume", SimpleNamespace(commit=lambda: commits.append(True)))
    return target, commits


def install_child(target, monkeypatch, failure=None):
    commands = []

    def child(command, log, timeout):
        assert len(command) == 8 and command[2] == "/opt/mlxl3/diagnose_lfm25_tuning.py"
        stage, plan, folder, cache, legacy = command[3:]
        folder, cache = Path(folder), Path(cache)
        assert stage == target.STAGES[len(commands)]
        assert timeout == (540 if stage == "routes-a" else 480)
        assert json.loads(Path(plan).read_text()) == {"frozen": True}
        assert Path(legacy) == target.LEGACY
        assert Path(log) == target.DATA / f"{stage}.log"
        assert not folder.exists() and not target.LEGACY_CAPTURE.exists()
        before = target.cache_snapshot(cache)
        assert before["exists"] == (stage in ("warm-a", "routes-a"))
        commands.append(command)
        failing = stage == "routes-a" if failure == "route_arm" else stage == "warm-a"
        if failing and failure in ("timeout", "error"):
            raise (
                TimeoutError("silent stage")
                if failure == "timeout"
                else RuntimeError("stage failed")
            )
        folder.mkdir()
        capture_dir = folder / "capture"
        capture_dir.mkdir()
        cache.write_bytes((cache.read_bytes() if cache.exists() else b"") + stage.encode())
        if failure == "tamper_a" and stage == "cold-b":
            (target.DATA / "cache-a.bin").write_bytes(b"unexpected independent-child mutation")
        capture = routes_capture() if stage == "routes-a" else legacy_capture()
        if failing and failure == "incomplete_capture":
            capture["status"] = "running"
        if failing and failure == "window":
            capture["windows"].pop("window5")
        if failing and failure == "route_arm":
            capture["arms"].pop("source_ids")
        path = capture_dir / "report.json"
        path.write_text(json.dumps(capture))
        envelope = {
            "status": "complete",
            "stage": stage,
            "cache_path": str(cache),
            "cache_before": before,
            "cache_after": target.cache_snapshot(cache),
            "capture_report": str(path),
            "legacy_sha256": target.LEGACY_SHA256,
            "publication": False,
            "causal_interpretation": False,
        }
        if failing and failure == "incomplete_run":
            envelope["status"] = "running"
        elif failing and failure == "wrong_cache":
            envelope["cache_path"] = str(target.DATA / "cache-b.bin")
        elif failing and failure == "wrong_sha":
            envelope["legacy_sha256"] = "1" * 64
        elif failing and failure == "before":
            envelope["cache_before"]["sha256"] = "2" * 64
        elif failing and failure == "after":
            envelope["cache_after"]["sha256"] = "2" * 64
        elif failing and failure == "left_legacy":
            target.LEGACY_CAPTURE.mkdir()
        elif failing and failure == "lost_cache":
            cache.unlink()
        run = folder / "run.json"
        run.write_text(
            "{truncated"
            if failing and failure == "invalid_json"
            else "[]"
            if failing and failure == "list_json"
            else json.dumps(envelope)
        )

    monkeypatch.setattr(target.base, "run_logged", child)
    return commands
