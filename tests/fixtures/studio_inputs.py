"""Tiny checkpoints and pinned metadata doubles for Studio regression tests."""

import json
import math
import struct
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import Mock

import numpy as np
import quantization_studio as studio
from safetensors.numpy import save_file


def source(tmp_path):
    tmp_path = tmp_path / "source"
    tmp_path.mkdir()
    (tmp_path / "config.json").write_text(
        json.dumps({"model_type": "lfm2", "tie_word_embeddings": True})
    )
    (tmp_path / "tokenizer.json").write_text("{}")
    save_file(
        {
            "model.layers.0.feed_forward.w1.weight": np.zeros((128, 128), np.float16),
            "scalar": np.array(1, np.float32),
        },
        tmp_path / "model.safetensors",
    )
    return tmp_path


def inkling_source(source):
    config = {
        "model_type": "inkling2_loop",
        "text_config": {
            "num_hidden_layers": 1,
            "n_routed_experts": 2,
            "hidden_size": 128,
            "intermediate_size": 128,
        },
        "quantization_config": {"quant_method": "modelopt", "quant_algo": "NVFP4"},
    }
    (source / "config.json").write_text(json.dumps(config))
    prefix = "model.llm.layers.0.mlp.experts."
    weights = {
        prefix + key + suffix: np.ones((2, r, c), np.uint8)
        for key, r in [("w13_weight", 256), ("w2_weight", 128)]
        for suffix, c in [("", 64), ("_scale", 8)]
    }
    weights["model.llm.norm.weight"] = np.ones(128, np.float32)
    save_file(weights, source / "model.safetensors")
    (source / "model.safetensors.index.json").write_text(
        json.dumps(
            {
                "weight_map": dict.fromkeys(weights, "model.safetensors"),
            }
        )
    )
    save_file({"draft": np.ones((1,), np.float32)}, source / "mtp.safetensors")
    return source


INKLING_MINI_GEOMETRY = {
    "num_hidden_layers": 24,
    "n_routed_experts": 128,
    "hidden_size": 2304,
    "intermediate_size": 1152,
}


def limited_space(inkling_source, monkeypatch):
    config_path = inkling_source / "config.json"
    config = json.loads(config_path.read_text())
    config["text_config"] = INKLING_MINI_GEOMETRY
    config_path.write_text(json.dumps(config))
    packed = {
        f"model.llm.layers.{layer}.mlp.experts.{projection}{suffix}": np.zeros(1, np.uint8)
        for layer in range(24)
        for projection in ("w13_weight", "w2_weight")
        for suffix in ("", "_scale")
    }
    save_file(packed, inkling_source / "model.safetensors")
    (inkling_source / "model.safetensors.index.json").write_text(
        json.dumps({"weight_map": dict.fromkeys(packed, "model.safetensors")})
    )
    sidecar = inkling_source / "mtp.safetensors"
    original_stat = Path.stat

    def source_stat(path, *args, **kwargs):
        stat = original_stat(path, *args, **kwargs)
        if path == sidecar:
            return SimpleNamespace(
                st_mode=stat.st_mode, st_mtime_ns=stat.st_mtime_ns, st_size=4_490_000_000
            )
        return stat

    monkeypatch.setattr(Path, "stat", source_stat)
    monkeypatch.setattr(studio.shutil, "disk_usage", lambda _: SimpleNamespace(free=58 * 1024**3))


def remote_inkling(inkling_source, monkeypatch):
    import huggingface_hub

    revision = "a" * 40
    model = {"model_type": "inkling2_loop", "revision": revision, "source": "fixture/Inkling"}
    (inkling_source / "config.json").write_text(json.dumps({"text_config": INKLING_MINI_GEOMETRY}))
    api = Mock()
    api.model_info.return_value.siblings = [
        SimpleNamespace(rfilename=name, size=size)
        for name, size in [
            ("model-00001-of-00001.safetensors", 19_500_000_000),
            ("mtp.safetensors", 635_000_000),
            ("config.json", 1000),
        ]
    ]
    api.parse_safetensors_file_metadata.return_value.tensors = {
        "model.llm.norm.weight": SimpleNamespace(data_offsets=(0, 3_855_000_000)),
        "model.llm.layers.0.mlp.experts.w13_weight": SimpleNamespace(
            data_offsets=(3_855_000_000, 10_000_000_000)
        ),
    }
    monkeypatch.setattr(huggingface_hub, "HfApi", lambda: api)
    fetch = Mock(return_value=str(inkling_source / "config.json"))
    monkeypatch.setattr(huggingface_hub, "hf_hub_download", fetch)
    return model, api, fetch


QWEN_TEXT = {
    "tie_word_embeddings": True,
    "layer_types": ["linear_attention", "linear_attention", "linear_attention", "full_attention"],
    "vocab_size": 248320,
}


def flash_source(tmp_path):
    root = tmp_path / "flash"
    root.mkdir()
    text = {
        "model_type": "qwen4_exp_text",
        "hidden_size": 128,
        "moe_intermediate_size": 128,
        "vocab_size": 96,
        "num_hidden_layers": 1,
        "num_experts": 2,
        "num_experts_per_tok": 1,
        "layer_types": ["full_attention"],
        "mtp": {"num_hidden_layers": 1},
    }
    (root / "config.json").write_text(json.dumps({"model_type": "qwen4_exp", "text_config": text}))
    (root / "tokenizer.json").write_text("{}")
    shapes = {"lm_head.weight": [96, 128], "model.language_model.embed_tokens.weight": [96, 128]}
    for prefix in ("model.language_model.layers.0", "mtp.layers.0"):
        shapes.update(
            {
                prefix + ".mlp.experts.gate_up_proj": [2, 256, 128],
                prefix + ".mlp.experts.down_proj": [2, 128, 128],
                prefix + ".mlp.gate.weight": [2, 128],
            }
        )
    for shard, condition in (("base.safetensors", False), ("mtp.safetensors", True)):
        offset, header = 0, {}
        for key, shape in shapes.items():
            if key.startswith("mtp.") == condition:
                end = offset + 2 * math.prod(shape)
                header[key] = {"dtype": "BF16", "shape": shape, "data_offsets": [offset, end]}
                offset = end
        data = json.dumps(header).encode()
        data += b" " * (-len(data) % 8)
        (root / shard).write_bytes(struct.pack("<Q", len(data)) + data + bytes(offset))
    index = {k: ("mtp.safetensors" if k.startswith("mtp.") else "base.safetensors") for k in shapes}
    (root / "model.safetensors.index.json").write_text(json.dumps({"weight_map": index}))
    return root


def remote_flash(flash_source, monkeypatch):
    import huggingface_hub as hub

    files = {f.name: f.stat().st_size for f in flash_source.iterdir()}
    files.update({"corpus.txt": 1 << 30, "nested/extra.safetensors": 2 << 30})
    downloads = []

    def metadata(repo, name, revision):
        downloads.append(name)
        assert revision == "a" * 40
        assert name in {"config.json", "model.safetensors.index.json"}
        return str(flash_source / name)

    def info(repo, revision, files_metadata):
        assert files_metadata and revision in {"main", "a" * 40}
        return SimpleNamespace(
            sha="a" * 40,
            safetensors=None,
            siblings=[SimpleNamespace(rfilename=k, size=v) for k, v in files.items()],
        )

    monkeypatch.setattr(hub, "hf_hub_download", metadata)
    monkeypatch.setattr(hub, "HfApi", lambda: SimpleNamespace(model_info=info))
    return files, downloads
