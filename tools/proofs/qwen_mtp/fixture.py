import json
import math
import struct
from pathlib import Path


def write_fixture(root: Path) -> None:
    """Create just enough sparse EXL3 tensors to exercise both MTP cache layouts."""
    root.mkdir()
    tensors: dict[str, dict[str, object]] = {}
    cursor = 0

    def tensor(name: str, dtype: str, *dims: int) -> None:
        nonlocal cursor
        size = math.prod(dims) * (4 if dtype == "I32" else 2)
        tensors[name] = {
            "dtype": dtype,
            "shape": dims,
            "data_offsets": [cursor, cursor + size],
        }
        cursor += size

    def linear(name: str, rows: int, cols: int) -> None:
        tensor(name + ".mul1", "I32")
        tensor(name + ".suh", "F16", rows)
        tensor(name + ".svh", "F16", cols)
        tensor(name + ".trellis", "I16", rows // 16, cols // 16, 64)

    def hc(name: str, combine: bool = True) -> None:
        tensor(name + ".hc_norm.weight", "F16", 8192)
        tensor(name + ".input_mix_weight_down.weight", "F16", 256, 8192)
        tensor(name + ".input_mix_weight_up.weight", "F16", 8192, 256)
        if combine:
            tensor(name + ".block_inject_weight.weight", "F16", 4, 8192)

    tensor("mtp.pre_fc_norm_embedding.weight", "BF16", 2048)
    tensor("mtp.pre_fc_norm_hidden.weight", "F16", 8192)
    for key in ["embedding", "hidden"]:
        linear("mtp.fc_" + key, 2048, 2048)
    hc("mtp.hyper_connection_mixer", False)
    for key in ("attn", "mlp"):
        hc(f"mtp.layers.0.{key}_hyper_connection")
    a = "mtp.layers.0.self_attn"
    for key, n in [("q", 8192), ("k", 512), ("v", 512)]:
        linear(f"{a}.{key}_proj", 2048, n)
    linear(f"{a}.o_proj", 4096, 2048)
    linear(f"{a}.indexer.index_qk_proj", 2048, 640)
    for key in ("q", "k"):
        tensor(f"{a}.{key}_norm.weight", "BF16", 256)
        tensor(f"{a}.indexer.{key}_layernorm.weight", "BF16", 128)
    m = "mtp.layers.0.mlp"
    tensor(m + ".gate.weight", "F16", 256, 2048)
    tensor(m + ".shared_expert_gate.weight", "F16", 1, 2048)
    for key in ("shared_expert", "experts.0"):
        for proj in ("gate", "up"):
            linear(f"{m}.{key}.{proj}_proj", 2048, 512)
        linear(f"{m}.{key}.down_proj", 512, 2048)
    (root / "config.json").write_text(
        json.dumps(
            {
                "text_config": {
                    "mtp_num_hidden_layers": 1,
                    "mtp": {"layer_types": ["full_attention"]},
                }
            }
        )
    )
    (root / "model.safetensors.index.json").write_text(
        json.dumps({"weight_map": {name: "model.safetensors" for name in tensors}})
    )
    with (root / "model.safetensors").open("wb") as file:
        hdr = json.dumps(tensors).encode()
        file.write(struct.pack("<Q", len(hdr)))
        file.write(hdr)
        file.truncate(8 + len(hdr) + cursor)
    print(f"fixture {len(tensors)} tensors, {cursor} sparse bytes")
