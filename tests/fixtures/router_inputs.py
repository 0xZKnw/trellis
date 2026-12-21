"""Tiny two-shard checkpoints and capture tensors for Rust tests."""

import hashlib
import json
from pathlib import Path

import recalibrate_lfm25_router as target
import torch
from safetensors.torch import save_file


def captures():
    x = torch.tensor([[1.0], [2.0], [3.0], [4.0]], dtype=torch.float16)
    source = torch.tensor([[3, 1], [2, 3], [5, 4], [2, 3]], dtype=torch.bfloat16)
    return x, torch.zeros((4, 2), dtype=torch.float16), source, torch.zeros(2)


def fixture_checkpoint(root: Path):
    root.mkdir()
    gates = {
        f"model.layers.{i}.feed_forward.gate.weight": torch.zeros((2, 3), dtype=torch.float16)
        for i in (2, 3)
    }
    prefix = "model.layers.2.feed_forward.experts.0.w1"
    a = {
        next(iter(gates)): next(iter(gates.values())),
        prefix + ".trellis": torch.arange(16, dtype=torch.int16).reshape(1, 1, 16),
        prefix + ".mcg": torch.tensor(-877912083, dtype=torch.int32),
    }
    b = {
        list(gates)[1]: list(gates.values())[1],
        prefix + ".suh": torch.ones(16, dtype=torch.float16),
        prefix + ".svh": -torch.ones(16, dtype=torch.float16),
    }
    for i in (2, 3):
        b[f"model.layers.{i}.feed_forward.expert_bias"] = torch.tensor(
            [0.125, -0.125], dtype=torch.float32
        )
    owners = {}
    for index, values in enumerate((a, b), 1):
        name = f"model-{index:05}-of-00002.safetensors"
        save_file(values, root / name, metadata={"format": "pt"})
        owners.update({key: name for key in values})
    (root / "model.safetensors.index.json").write_text(
        json.dumps({"weight_map": owners, "metadata": {"preserved": True}})
    )
    (root / "config.json").write_text(json.dumps({"model_type": "lfm2_moe"}))
    (root / "quantization_config.json").write_text(
        json.dumps(
            {
                "quant_method": "exl3",
                "tensor_storage": {
                    prefix: {
                        "quant_format": "exl3",
                        "stored_tensors": {prefix + ".trellis": {"shape": [1, 1, 16]}},
                    }
                },
            }
        )
    )
    (root / "tokenizer.json").write_text("{}")
    return gates


def directory_sha(root):
    return {
        p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in root.iterdir() if p.is_file()
    }


def cli_fixture(tmp_path, monkeypatch):
    source, teacher, quant, output = [
        tmp_path / name for name in ("source", "teacher", "quant", "output")
    ]
    gates = fixture_checkpoint(source)
    teacher.mkdir()
    quant.mkdir()
    teacher_parameters = {}
    for layer in (2, 3):
        key = f"model.layers.{layer}.feed_forward.gate.weight"
        teacher_parameters[key] = gates[key].to(torch.bfloat16)
        teacher_parameters[key.removesuffix("gate.weight") + "expert_bias"] = torch.zeros(2)
        save_file(
            {
                "x": torch.ones((8, 3), dtype=torch.float16),
                "zq": torch.zeros((8, 2), dtype=torch.float16),
            },
            quant / f"layer-{layer}.safetensors",
        )
        save_file(
            {"zsource": torch.tensor([[2.0, 1.0]] * 8, dtype=torch.bfloat16)},
            teacher / f"layer-{layer}.safetensors",
        )
    save_file(gates, quant / "routing-parameters.safetensors")
    save_file(teacher_parameters, teacher / "routing-parameters.safetensors")
    for name, value in (
        ("LAYERS", (2, 3)),
        ("FEATURES", 3),
        ("EXPERTS", 2),
        ("SAMPLES", 8),
        ("MIN_SAMPLES", 2),
        ("TOP_K", 1),
    ):
        monkeypatch.setattr(target, name, value)
    monkeypatch.setattr(torch.cuda, "is_available", lambda: False)
    return source, teacher, quant, output, gates
