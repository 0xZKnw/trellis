"""Repack the Nefon Qwen4 HFP5 v2 adapter as named MLX-readable tensors.

This converts adapter storage only. Passing geometry checks does not make
a different EXL3 quantization or an unmodified inference runtime compatible.
Format reference: github.com/catonooka/nefon, nefon/include/photon_adapter.cuh
and nefon/csrc/photon/post_l2_chunker.cu (read order, not device layout).
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import struct
import tempfile
from collections.abc import Iterator
from pathlib import Path

import numpy as np
from safetensors import safe_open
from safetensors.numpy import save_file

HEADER = struct.pack("<4s10I", b"HFP5", 2, 2048, 4, 8, 256, 512, 1536, 1152, 30, 10)
SHA256 = "b0f91ecea23b84d13a7dcc63519e43f0f9d56a966d7f0c37b543967aa1b6062f"
SIZE = 117909628


def layout() -> Iterator[tuple[str, str, tuple[int, ...]]]:
    """Tensor order on disk. Block indices enumerate GDN and QSA separately."""
    yield "chunk.collapse", "<f4", (4,)
    yield "chunk.norm", "<f4", (2048,)
    yield "chunk.gate_in", "<f2", (256, 2048)
    yield "chunk.gate_out", "<f2", (4, 256)
    yield "chunk.position", "<f4", (4, 8)
    for i in range(4):
        yield f"refine.{i}.norm", "<f4", (2048,)
        yield f"refine.{i}.down", "<f2", (512, 2048)
        yield f"refine.{i}.up", "<f2", (2048, 512)
    for i in range(30):
        for key in ("decay_mult", "beta_bias", "v_scale", "c_eff"):
            yield f"gdn.{i}.{key}", "<f4", (32,)
    for i in range(10):
        for key, shape in (
            ("norm", (8, 2048)),
            ("position", (8, 2048)),
            ("conv", (4, 2048)),
            ("diff", (2048,)),
            ("coarse_alpha", (8, 3)),
        ):
            yield f"qsa.{i}.{key}", "<f4", shape
        yield f"qsa.{i}.in", "<f2", (1536, 2048)
        yield f"qsa.{i}.out", "<f2", (1152, 1536)


def extent(offset: int, count: int, width: int, size: int) -> int:
    """Reject invalid or incomplete tensors before taking a view.

    post: __return__ == -1 or 0 <= offset < __return__ <= size
    post: __return__ == -1 or __return__ - offset == count * width
    post: (__return__ != -1) == (offset >= 0 and count > 0 and width in (2,4) and offset + count * width <= size)
    """
    if offset < 0 or count <= 0 or width not in (2, 4):
        return -1
    end = offset + count * width
    return end if end <= size else -1


def check_model(model: Path) -> str:
    config = json.loads((model / "config.json").read_text())["text_config"]
    expected = {
        "hidden_size": 2048,
        "hc_count": 4,
        "linear_num_value_heads": 32,
        "indexer_head_dim": 128,
        "num_key_value_heads": 2,
        "head_dim": 256,
        "ple_layer_ids": [2],
        "layer_types": (["linear_attention"] * 3 + ["full_attention"]) * 10,
    }
    if any(config.get(k) != v for k, v in expected.items()):
        raise ValueError("Unexpected Qwen4 geometry")
    raw = (model / "model.safetensors.index.json").read_bytes()
    keys = json.loads(raw)["weight_map"]
    if "lm_head.trellis" not in keys or "model.language_model.embed_tokens.weight" not in keys:
        raise ValueError("Expected indexed EXL3 weights")
    return hashlib.sha256(raw).hexdigest()


def read(path: Path) -> dict[str, np.ndarray]:
    if path.stat().st_size != SIZE:
        raise ValueError("Unexpected HFP5 length")
    buf = path.read_bytes()
    if not buf.startswith(HEADER) or hashlib.sha256(buf).hexdigest() != SHA256:
        raise ValueError("Only the verified Nefon v3 HFP5 adapter is supported")
    offset = len(HEADER)
    weights = {}
    for name, dtype, shape in layout():
        count = math.prod(shape)
        end = extent(offset, count, np.dtype(dtype).itemsize, len(buf))
        if end < 0 or name in weights:
            raise ValueError(f"Bad tensor layout at {name}")
        value = np.frombuffer(buf, dtype, count=count, offset=offset).reshape(shape)
        if not np.isfinite(value).all():
            raise ValueError(f"Nonfinite tensor {name}")
        weights[name] = value
        offset = end
    if offset != len(buf):
        raise ValueError("Trailing bytes")
    return weights


def convert(model: Path, adapter: Path, output: Path) -> None:
    if output.exists():
        raise FileExistsError(output)
    meta = {
        "source_sha256": SHA256,
        "geometry_checked_index": check_model(model),
        "format": "nefon-hfp5-v2",
        "integration": "adapter-only",
    }
    weights = read(adapter)
    with tempfile.TemporaryDirectory(dir=output.parent) as temp:
        path = Path(temp) / "adapter.safetensors"
        save_file(weights, str(path), metadata=meta)
        checksum = hashlib.sha256(HEADER)
        with safe_open(path, framework="numpy") as archive:
            if archive.metadata() != meta or set(archive.keys()) != set(weights):
                raise ValueError("Adapter metadata mismatch")
            for key, original in weights.items():
                value = archive.get_tensor(key)
                if value.dtype != original.dtype or value.shape != original.shape:
                    raise ValueError(f"Tensor changed: {key}")
                checksum.update(value)
        if checksum.hexdigest() != SHA256:
            raise ValueError("Round-trip digest mismatch")
        output.hardlink_to(path)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("model", type=Path)
    parser.add_argument("adapter", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    convert(args.model, args.adapter, args.output)
    print("Adapter verified. No changes to the EXL3 model or runtime.")
