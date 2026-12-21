"""CPU model and ExLlama loader doubles for Rust capture tests."""

import json
import sys
from types import SimpleNamespace

import capture_lfm25_router as target
import torch


def features(layer, row, shape=(1, 2048)):
    values = torch.arange(2048).remainder(19).to(torch.float16) / 16
    return (values + row + layer / 8).reshape(shape)


def quant_modules():
    modules = {}
    for layer in target.LAYERS:
        module = SimpleNamespace(
            device="cpu",
            cfg=SimpleNamespace(router_logits_bsz1=torch.zeros((1, 64), dtype=torch.float16)),
            result=(
                torch.tensor([[4, 1, 9, 3]], dtype=torch.int64),
                torch.tensor([[0.125, 0.25, 0.125, 0.5]], dtype=torch.float16),
            ),
            calls=[],
            corrupt=None,
        )

        def routing(bsz, cfg, hidden, params, *, module=module):
            module.calls.append((bsz, cfg, hidden, params))
            with torch.no_grad():
                cfg.router_logits_bsz1.copy_(
                    hidden.reshape(-1)[:64].reshape(cfg.router_logits_bsz1.shape) + 0.5
                )
                if module.corrupt is not None:
                    cfg.router_logits_bsz1[0, 0] = module.corrupt
            return module.result

        module.routing_fn = routing
        modules[layer] = module
    return modules


class Gate(torch.nn.Module):
    def __init__(self):
        super().__init__()
        self.weight = torch.nn.Parameter(torch.zeros((), dtype=torch.bfloat16))
        self.logits = torch.zeros((1, 64), dtype=torch.bfloat16)
        self.result = (
            self.logits,
            torch.tensor([[0.125, 0.25, 0.125, 0.5]], dtype=torch.float32),
            torch.tensor([[4, 1, 9, 3]], dtype=torch.int64),
        )

    def forward(self, hidden):
        with torch.no_grad():
            self.logits.copy_(hidden.reshape(1, 2048)[:, :64])
        return self.result


def teacher_gates():
    return {layer: Gate() for layer in target.LAYERS}


def call_quant(module, hidden):
    return module.routing_fn(1, module.cfg, hidden, {"sentinel": object()})


def fill_capture(capture, modules, kind, rows):
    for row in range(rows):
        capture.begin(row)
        for layer, module in modules.items():
            hidden = features(layer, row)
            if kind == "quant":
                assert call_quant(module, hidden) is module.result
            else:
                assert module(hidden.to(torch.bfloat16)) is module.result
        capture.finish()


class FakeTeacher:
    def __init__(self, failure=None):
        self.device, self.implementation = "cpu", "grouped_mm"
        self.failure, self.calls = failure, []
        self.modules = {}
        for layer, gate in teacher_gates().items():
            gate.weight = torch.nn.Parameter(
                torch.full((64, 2048), layer / 8, dtype=torch.bfloat16)
            )
            self.modules[layer] = SimpleNamespace(
                gate=gate, expert_bias=torch.full((64,), layer / 128, dtype=torch.float32)
            )

    def get_submodule(self, name):
        return self.modules[int(name.split(".")[2])]

    def get_experts_implementation(self):
        return {"": self.implementation}

    def _optimize_model_for_decode(self):
        from contextlib import contextmanager

        @contextmanager
        def optimized():
            original = self.implementation
            self.implementation = "wrong" if self.failure == "backend" else "batched_mm"
            try:
                yield
            finally:
                self.implementation = original

        return optimized()

    def __call__(self, *, input_ids, past_key_values, use_cache, logits_to_keep):
        assert use_cache and logits_to_keep == 0
        token = int(input_ids.item())
        count = 0 if past_key_values is None else past_key_values.get_seq_length()
        self.calls.append((token, count))
        hooked = bool(self.modules[2].gate._forward_hooks)
        for layer, module in self.modules.items():
            if self.failure == "missing_layer" and layer == 20:
                continue
            hidden = features(layer, token).to(torch.bfloat16)
            if self.failure == "capture_nonfinite" and layer == 2:
                hidden[0, 0] = float("nan")
            module.gate(hidden)
        if self.failure == "hook_interrupt" and hooked:
            raise RuntimeError("teacher hook forward interrupted")
        if self.failure == "interrupt":
            raise RuntimeError("teacher interrupted")
        logits = torch.arange(target.VOCABULARY, dtype=torch.bfloat16)[None, None]
        if self.failure == "passive_change" and hooked:
            logits = logits + 1
        if self.failure == "nonfinite":
            logits = logits * float("inf")
        elif self.failure == "shape":
            logits = logits[..., :-1]
        cache = SimpleNamespace(get_seq_length=lambda: count + 1)
        if self.failure == "cache_missing":
            cache = None
        elif self.failure == "cache_stale":
            cache = SimpleNamespace(get_seq_length=lambda: count)
        return SimpleNamespace(logits=logits, past_key_values=cache)


class FakeQuantized:
    def __init__(self, failure=None):
        self.failure, self.calls, self.unloads = failure, [], 0
        self.modules = quant_modules()
        for layer, module in self.modules.items():
            module.routing_cfg = SimpleNamespace(
                gate_tensor=torch.full((2048, 64), layer / 8, dtype=torch.float16)
            )
            module.e_score_correction_bias = torch.full((64,), layer / 128, dtype=torch.float32)
        self.originals = {layer: module.routing_fn for layer, module in self.modules.items()}

    def forward(self, tokens, params):
        assert tokens.shape == (1, 1), "Actual imposed input must remain one token"
        batch_size, maximum = params["batch_shape"]
        assert batch_size >= tokens.shape[0], "Batch size too large for cache"
        assert maximum % 256 == 0, "Cache sequence length must be a multiple of256"
        assert tokens.shape[0] * maximum <= params["cache"].max_num_tokens, (
            "Cache too small for batch shape"
        )
        assert 0 <= params["past_len"] < maximum
        token = int(tokens.item())
        self.calls.append((token, params["past_len"], params["cache"], params["batch_shape"]))
        assert params["attn_mode"] == "flash_attn"
        for layer, module in self.modules.items():
            call_quant(module, features(layer, token))
        if self.failure == "interrupt":
            raise RuntimeError("quantized interrupted")
        logits = torch.arange(target.VOCABULARY, dtype=torch.float16)[None, None]
        if self.failure == "nonfinite":
            logits = logits * float("inf")
        elif self.failure == "shape":
            logits = logits[..., :-1]
        elif self.failure == "f16_overflow":
            logits = logits.float() + 1e10
        elif (
            self.failure == "passive_change" and self.modules[2].routing_fn is not self.originals[2]
        ):
            logits = logits + 1
        return logits

    def unload(self):
        self.unloads += 1


def quant_cache(capacity=256):
    return SimpleNamespace(max_num_tokens=capacity)


def tiny_plan():
    return {
        "train": {"input_ids": [[0, 1], [2]]},
        "validation": {"input_ids": [[3, 4], [5]]},
        "final": {
            "chat-holdout": {"input_ids": [6, 7]},
            "cjk-holdout": {"input_ids": [8]},
        },
    }


def fake_quant_loader(model):
    def load(folder, sequences, phase, report):
        assert not model.calls
        return (
            model,
            {name: quant_cache(2048) for name, _ in sequences},
            [quant_cache(), quant_cache()] if phase == "train" else [],
            model.modules.copy(),
        )

    return load


def loader(tmp_path, monkeypatch, failure):
    import hashlib
    import importlib.metadata

    folder = tmp_path / "model"
    folder.mkdir()
    shard = folder / "model.safetensors"
    shard.write_bytes(b"disposable checkpoint fixture")
    expected = hashlib.sha256(shard.read_bytes()).hexdigest()
    monkeypatch.setattr(
        target, "V2_SHARDS", {shard.name: expected if failure != "sha" else "0" * 64}
    )
    config_hashes = {}
    for name in target.V2_CONFIGS:
        path = folder / name
        path.write_text(json.dumps({"fixture": name}))
        config_hashes[name] = hashlib.sha256(path.read_bytes()).hexdigest()
    monkeypatch.setattr(target, "V2_CONFIGS", config_hashes)
    if failure == "config":
        (folder / "config.json").write_text('{"changed":true}')
    elif failure == "config_missing":
        (folder / "config.json").unlink()
    events = []
    config = SimpleNamespace(
        infer_params=SimpleNamespace(no_reconstruct=failure == "no_reconstruct")
    )
    mlps = [
        SimpleNamespace(
            mlp=SimpleNamespace(
                key=f"model.layers.{layer}.feed_forward",
                is_quantized=failure != "not_fused",
                bc=object(),
            )
        )
        for layer in target.LAYERS
        if failure != "missing" or layer != 39
    ]

    class Model:
        def __init__(self):
            self.modules = mlps
            self.loaded = False
            self.unloads = 0

        @classmethod
        def from_config(cls, actual):
            assert actual is config
            events.append("model")
            return model

        def load(self, **kwargs):
            assert kwargs == {"device": "cuda:0", "max_output_size": 1}
            events.append("load")
            if failure == "load":
                raise RuntimeError("load interrupted")
            self.loaded = True

        def unload(self):
            self.unloads += 1
            events.append("unload")

    model = Model()

    class Cache:
        def __init__(self, actual, *, max_num_tokens, max_batch_size):
            assert actual is model and not model.loaded
            assert max_num_tokens % 256 == 0 and max_batch_size == 1
            self.capacity = max_num_tokens
            events.append(("cache", max_num_tokens))

    monkeypatch.setitem(
        sys.modules,
        "exllamav3",
        SimpleNamespace(
            Cache=Cache,
            Config=SimpleNamespace(from_directory=lambda directory: config),
            Model=Model,
        ),
    )
    monkeypatch.setitem(
        sys.modules,
        "quantize_lfm25_modal",
        SimpleNamespace(check_converter_sources=lambda path: {"checked": str(path)}),
    )
    distribution = importlib.metadata.distribution
    version = importlib.metadata.version
    monkeypatch.setattr(
        importlib.metadata,
        "distribution",
        lambda name: (
            SimpleNamespace(locate_file=lambda path: folder / path)
            if name == "exllamav3"
            else distribution(name)
        ),
    )
    monkeypatch.setattr(
        importlib.metadata,
        "version",
        lambda name: "1.5.4" if name == "exllamav3" else version(name),
    )
    monkeypatch.setattr(torch.cuda, "get_device_name", lambda index: "CPU fixture")
    return folder, model, events
