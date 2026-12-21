"""Independent checks for the adapter repack without model downloads."""

import json
import math
import struct

import numpy as np
import pytest

from benchmarks import import_photon_hfp as hfp


def test_byte_layout():
    spec = list(hfp.layout())
    assert len(spec) == len({name for name, _, _ in spec}) == 207
    assert (
        sum(math.prod(shape) * np.dtype(dtype).itemsize for _, dtype, shape in spec) + 44
        == 117909628
    )
    assert hfp.HEADER[:8] == b"HFP5\x02\0\0\0"
    assert spec[17] == ("gdn.0.decay_mult", "<f4", (32,))
    assert spec[-1] == ("qsa.9.out", "<f2", (1152, 1536))


def test_extent():
    for start in range(-1, 13):
        for count in range(-1, 8):
            for width in range(-1, 6):
                end = hfp.extent(start, count, width, 12)
                if width in (2, 4) and start >= 0 and 1 <= count <= (12 - start) // width:
                    assert end == start + width * count
                else:
                    assert end == -1


def test_invalid_import(tmp_path):
    src = tmp_path / "short.hfp"
    src.write_bytes(hfp.HEADER)
    with pytest.raises(ValueError, match="length"):
        hfp.read(src)
    dst = tmp_path / "new.safetensors"
    (tmp_path / "config.json").write_text(json.dumps({"text_config": {"hc_count": 2}}))
    with pytest.raises(ValueError, match="geometry"):
        hfp.convert(tmp_path, src, dst)
    assert not dst.exists()
    dst.write_bytes(b"keep")
    with pytest.raises(FileExistsError):
        hfp.convert(tmp_path, src, dst)
    assert dst.read_bytes() == b"keep"


def test_repack_with_tiny_fixture(tmp_path, monkeypatch):
    from safetensors.numpy import load_file

    src = tmp_path / "weights.hfp"
    out = tmp_path / "weights.safetensors"
    contents = hfp.HEADER + struct.pack("<2fe", 1.25, -0.75, 2.0)
    src.write_bytes(contents)
    monkeypatch.setattr(hfp, "SHA256", hfp.hashlib.sha256(contents).hexdigest())
    monkeypatch.setattr(hfp, "SIZE", len(contents))
    monkeypatch.setattr(hfp, "layout", lambda: [("z", "<f4", (2,)), ("a", "<f2", (1,))])
    monkeypatch.setattr(hfp, "check_model", lambda model: "fixture")
    hfp.convert(tmp_path, src, out)
    tensors = load_file(out)
    assert tensors["z"].tolist() == [1.25, -0.75] and tensors["a"].tolist() == [2.0]
    src.write_bytes(contents[:-1] + b"\x00")
    with pytest.raises(ValueError, match="verified"):
        hfp.read(src)
