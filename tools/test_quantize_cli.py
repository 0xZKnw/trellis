"""CPU contract for the native JSONL worker, using a sparse BF16 fixture."""

from __future__ import annotations

import json
import math
import struct
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any


def fixture(root: Path) -> Path:
    source = root / "sparse BF16"
    source.mkdir()
    shapes = {
        "model.embed_tokens": [128000, 2048],
        "model.embedding_norm": [2048],
    }
    layers = []
    for layer in range(24):
        prefix = f"model.layers.{layer}."
        for norm in ("operator", "post_operator", "ffn", "post_ffn"):
            shapes[f"{prefix}{norm}_norm"] = [2048]
        for name in ("w1", "w2", "w3"):
            shapes[f"{prefix}feed_forward.{name}"] = (
                [2048, 7680] if name == "w2" else [7680, 2048]
            )
        if layer == 0 or layer % 2:
            layers.append("conv")
            shapes[prefix + "conv.conv"] = [2048, 1, 7]
            shapes[prefix + "conv.in_proj"] = [6144, 2048]
            shapes[prefix + "conv.out_proj"] = [2048, 2048]
        else:
            layers.append("full_attention" if layer % 4 else "sliding_attention")
            for name in ("k", "v", "q", "o", "gate"):
                rows = {"k": 512, "v": 512, "gate": 16}.get(name, 2048)
                shapes[f"{prefix}self_attn.{name}_proj"] = [rows, 2048]
            for name in ("k", "q"):
                shapes[f"{prefix}self_attn.{name}_norm"] = [128]
    config = {
        "model_type": "lfm3",
        "dtype": "bfloat16",
        "tie_word_embeddings": True,
        "max_position_embeddings": 262144,
        "hidden_size": 2048,
        "intermediate_size": 7680,
        "num_hidden_layers": 24,
        "num_attention_heads": 16,
        "num_key_value_heads": 4,
        "head_dim": 128,
        "conv_L_cache": 7,
        "vocab_size": 128000,
        "eos_token_id": 124900,
        "norm_eps": 1e-5,
        "sliding_window": 256,
        "layer_types": layers,
        "rope_parameters": {
            "full_attention": {
                "rope_type": "default",
                "partial_rotary_factor": 0.5,
                "rope_theta": 1000000.0,
            },
            "sliding_attention": {"rope_type": "default", "rope_theta": 10000.0},
        },
    }
    (source / "config.json").write_text(json.dumps(config))
    (source / "tokenizer.json").write_text("{}")
    header = {}
    offset = 0
    for name, dims in shapes.items():
        end = offset + math.prod(dims) * 2
        header[name + ".weight"] = {
            "dtype": "BF16",
            "shape": dims,
            "data_offsets": [offset, end],
        }
        offset = end
    assert offset == 3_457_603_072
    raw = json.dumps(header, separators=(",", ":")).encode()
    with (source / "model.safetensors").open("xb") as file:
        file.write(struct.pack("<Q", len(raw)))
        file.write(raw)
        file.truncate(file.tell() + offset)
    return source


def check(executable: Path) -> None:
    with tempfile.TemporaryDirectory(prefix="trellis-quant-") as temp:
        root = Path(temp).resolve()
        source = fixture(root)

        def run(request: dict[str, Any], success: bool = False) -> dict[str, Any]:
            result = subprocess.run(
                [str(executable.resolve()), "quantize"],
                check=False,
                input=json.dumps(request) + "\n",
                capture_output=True,
                text=True,
                env={"HOME": str(root), "PATH": "/usr/bin:/bin", "TMPDIR": temp},
                timeout=15,
                cwd=root,
            )
            assert result.returncode == (0 if success else 1), result
            event: dict[str, Any] = json.loads(result.stdout)
            assert event["type"] == ("result" if success else "error"), event
            return event

        probe = {"operation": "probe", "source": str(source)}
        info = run(probe, True)["result"]
        assert info["header_checked"] and info["conversion_supported"]
        assert info["parameters"] == 1_728_801_536 and info["matrix_count"] == 142
        assert info["tied_head"] and info["revision"] == "local"
        assert info["source_bytes"] == (source / "model.safetensors").stat().st_size
        assert len(info["fingerprint"]) == 64
        settings = {"rows": 32, "sequence": 32, "bits": 5}
        request = {
            "operation": "convert",
            "source": info,
            "output": str(root / "output"),
            "jobs": str(root / "jobs"),
            "settings": settings,
        }
        for key, bad in (
            ("bits", 1.99),
            ("bits", 8.01),
            ("rows", 31),
            ("sequence", 4097),
        ):
            error = run({**request, "settings": {**settings, key: bad}})
            assert "expected 2" in error["text"]
        for output in (source, root, source / "inside"):
            assert "output" in run({**request, "output": str(output)})["text"]
        (source / "tokenizer.json").write_text('{"changed":true}')
        assert "source changed" in run(request)["text"]
        assert not (root / "output").exists() and not (root / "jobs").exists()
        weights = source / "model.safetensors"
        with weights.open("r+b") as file:
            file.truncate(128)
        run(probe)
        run({"operation": "publish"})
        run({"operation": "probe", "source": "repo/name"})
        assert weights.stat().st_size == 128
        print(f"Native conversion contract OK ({executable.name})")


if __name__ == "__main__":
    if len(sys.argv) < 2:
        raise SystemExit("usage: test_quantize_cli.py ENGINE [DESKTOP]")
    for binary in sys.argv[1:]:
        check(Path(binary))
