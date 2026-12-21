"""CPU routing buffers and checkpoint loader for Rust integration tests."""

import json
from types import SimpleNamespace

import torch


def routes(steps=3, key="layer", offset=0):
    return {
        key: (
            torch.tensor([[offset + n, 10, 20, 30] for n in range(steps)], dtype=torch.long),
            torch.tensor([[0.125, 0.25, 0.125, 0.5]] * steps, dtype=torch.float16),
        )
    }


def module():
    ids = torch.empty((1, 4), dtype=torch.long)
    weights = torch.empty((1, 4), dtype=torch.float16)

    def routing(bsz, cfg, hidden, params):
        assert bsz == 1
        ids.copy_(torch.tensor([[int(hidden.item()), 10, 20, 30]]))
        weights.copy_(torch.tensor([[0.125, 0.25, 0.125, 0.5]], dtype=torch.float16))
        return ids, weights

    return SimpleNamespace(device="cpu", routing_fn=routing, ids=ids, weights=weights)


def install(tmp_path, monkeypatch, failure):
    import importlib.metadata
    import sys

    import diagnose_lfm25_routes as target
    import quantize_lfm25_modal as base

    folder = tmp_path / "data"
    source = folder / "hf/hub/models--LiquidAI--LFM2.5-24B-A2B/snapshots" / target.SOURCE_REVISION
    source.mkdir(parents=True)
    (source / "model.safetensors.index.json").write_text(
        json.dumps({"weight_map": {str(i): name for i, name in enumerate(target.SOURCE_SHARDS)}})
    )
    live, events, calls = [], [], []

    class Config:
        @staticmethod
        def from_directory(path):
            return SimpleNamespace(
                kind="v2" if path.endswith("/v2/output") else "source",
                infer_params=SimpleNamespace(no_reconstruct=False),
            )

    class Model:
        def __init__(self, config):
            self.config, self.caches = config, []
            self.modules = [
                SimpleNamespace(
                    mlp=SimpleNamespace(
                        key=key,
                        is_quantized=config.kind == "v2",
                        bc=object() if config.kind == "v2" and failure != "not_fused" else None,
                    )
                )
                for key in target.LAYERS
            ]

        @staticmethod
        def from_config(config):
            assert not live
            return Model(config)

        def load(self, **kwargs):
            assert not live and len(self.caches) == (2 if self.config.kind == "source" else 10)
            assert kwargs == {"device": "cuda:0", "max_output_size": 1}
            live.append(self)
            events.append("load-" + self.config.kind)

        def unload(self):
            assert live == [self]
            live.clear()
            events.append("unload-" + self.config.kind)

    def cache(model, **kwargs):
        assert not live and kwargs == {"max_num_tokens": 1024, "max_batch_size": 1}
        result = object()
        model.caches.append(result)
        return result

    def fake_artifact(path):
        sha = target.SOURCE_SHARDS.get(path.name, target.V2_SHARDS.get(path.name, "0" * 64))
        return {"path": str(path), "bytes": 100, "sha256": sha}

    def decode(model, actual_cache, tokens, modules, path, replay, ids_only):
        assert live == [model] and actual_cache in model.caches
        assert len(tokens) == 1024 and tuple(modules) == target.LAYERS
        arm = path.name.split("-")[0]
        calls.append(arm)
        if replay is None:
            offset = 1 if arm == "source" else 2
            payload = {key: routes(steps=1, offset=offset)["layer"] for key in modules}
        else:
            payload = replay
        if failure == "wrong_imposition" and arm == "source_routes":
            payload = {key: routes(steps=1, offset=2)["layer"] for key in modules}
        digest = "normal" if arm in ("normal", "own_routes") else arm
        if failure == "own_replay" and arm == "own_routes":
            digest = "changed"
        return payload, {"path": str(path), "sha256": digest}

    # One-row deterministic tensors keep this orchestration test small; the real trace boundary
    # is exercised separately with actual tensor buffers and full-vocabulary saved logits.
    real_comparison = target.route_comparison
    monkeypatch.setattr(target, "route_comparison", lambda a, b, _: real_comparison(a, b, 1))
    monkeypatch.setattr(target, "decode_window", decode)
    monkeypatch.setattr(target, "artifact", fake_artifact)
    monkeypatch.setattr(
        target,
        "compare_logits",
        lambda *_: {
            "tokens": 1024,
            "kl": 1.0 if failure == "ids_control" else 0.0,
            "greedy_matches": 1024,
        },
    )
    monkeypatch.setattr(base, "check_converter_sources", lambda _: {"pinned": True})
    monkeypatch.setattr(
        importlib.metadata,
        "distribution",
        lambda _: SimpleNamespace(locate_file=lambda _: tmp_path),
    )
    monkeypatch.setattr(importlib.metadata, "version", lambda _: "test-only")
    monkeypatch.setattr(torch.cuda, "get_device_name", lambda _: "CPU fake")
    monkeypatch.setattr(torch.cuda, "empty_cache", lambda: None)
    monkeypatch.setitem(
        sys.modules, "exllamav3", SimpleNamespace(Cache=cache, Config=Config, Model=Model)
    )
    monkeypatch.setitem(
        sys.modules,
        "exllamav3.ext",
        SimpleNamespace(exllamav3_ext=SimpleNamespace(routing_sel_norm=lambda *_: None)),
    )
    return folder, live, events, calls
