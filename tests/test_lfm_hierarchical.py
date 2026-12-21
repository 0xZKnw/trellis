"""Structural checks with deterministic tensors and no external model."""

import json

import pytest

mx = pytest.importorskip("mlx.core")
from benchmarks import lfm_hierarchical as n


@pytest.fixture(autouse=True)
def cpu():
    with mx.stream(mx.cpu):
        yield


def test_all_boundaries():
    for length in range(1, 128001):
        assert n.pairs(length, False) == length // 2
        assert n.pairs(length, True) == (length + 1) // 2
        for factor in (2, 4):
            assert n.memory_rows(length, factor) == length - (length // 128) * (128 - 128 // factor)


def test_parent_delay_and_partial_pairs():
    layer = n.Scale(1)
    x = mx.array([[[1.0], [2.0], [3.0], [4.0], [5.0]]])

    def plus_ten(z):
        return z + 10.0

    result = layer(x, plus_ten, n.Carry())
    assert result.flatten().tolist() == [1.0, 12.0, 5.5, 14.0, 7.5]
    for cut in [1, 2, 3, 4]:
        carry = n.Carry()
        y = mx.concatenate(
            [layer(x[:, :cut], plus_ten, carry), layer(x[:, cut:], plus_ten, carry)], axis=1
        )
        assert mx.array_equal(y, result).item()
        assert carry.child is not None and carry.child.item() == 5.0


def test_two_scales_causal_and_streaming():
    mx.random.seed(213)
    x = mx.random.normal((1, 33, 8))
    a, b = n.Scale(8), n.Scale(8)

    def run(v, parts):
        ca, cb = n.Carry(), n.Carry()

        def encode(z):
            return b(z, lambda u: u * 2, cb)

        return mx.concatenate(
            [a(piece, encode, ca) for piece in mx.split(v, parts, axis=1)], axis=1
        )

    expected = run(x, [])
    for split in ([1, 2, 3, 4, 31, 32], [8, 16, 24], list(range(1, 33))):
        assert mx.allclose(run(x, split), expected, atol=1e-5).item()
    for pos in [1, 2, 3, 4, 17, 31, 32]:
        other = run(x.at[:, pos].add(10), [])
        assert mx.array_equal(other[:, :pos], expected[:, :pos]).item()
        assert not mx.array_equal(other, expected).item()


def test_memory_positions_and_reset():
    class Attention:
        @staticmethod
        def k_proj(x):
            return x[:, :, :512]

        v_proj = k_proj

        @staticmethod
        def k_layernorm(x):
            return x

        @staticmethod
        def rope(x, offset):
            return x + mx.arange(offset, offset + x.shape[2])[None, None, :, None]

        def __call__(self, x, mask, cache):
            v = self.v_proj(x).reshape(1, -1, 8, 64).transpose(0, 2, 1, 3)
            cache.update_and_fetch(self.rope(v, cache.offset), v)
            return x

    x = mx.broadcast_to(mx.arange(257, dtype=mx.float32)[None, :, None], (1, 257, 1024))
    for depth in (1, 2):
        history = n.History(depth)
        c = n.Memory()
        for start, end in [(0, 127), (127, 128), (128, 257)]:
            out = history(x[:, start:end], Attention(), c)
            assert mx.array_equal(out, x[:, start:end]).item()
            assert c.offset == end
            assert c.kv is not None and c.kv[0].shape[2] == n.memory_rows(end, 2**depth)
        assert c.kv is not None
        k, v = c.kv
        size = 2**depth
        expected = [sum(range(i, i + size)) / size for i in range(0, 256, size)]
        assert v[0, 0, :, 0].tolist() == expected + [256.0]
        assert k[0, 0, :, 0].tolist() == [
            val + (i + 1) * size - 1 for i, val in enumerate(expected)
        ] + [512.0]
        assert c.local is not None and c.local.shape == (1, 1, 1024)


def test_no_source_fallback(tmp_path):
    with pytest.raises(ValueError):
        n.convert(tmp_path, tmp_path, [])
    (tmp_path / "config.json").write_text(json.dumps({**n.CONFIG, "sha256": {}}))
    with pytest.raises(ValueError, match="incomplete"):
        n.load(tmp_path)
    (tmp_path / "tokenizer").symlink_to(tmp_path)
    with pytest.raises(ValueError, match="local"):
        n.load(tmp_path)
    with pytest.raises(ValueError, match="budget"):
        n.generate(tmp_path, "", 2)
    for x in [mx.zeros((1, 1, 65536)), mx.full((1, 1, 65536), float("nan")), mx.ones((1, 1, 1))]:
        with pytest.raises(ValueError):
            n.check(x)


def test_bad_input_never_advances_state():
    state = n.State()
    for ids in [mx.array([[]]), mx.array([1]), mx.ones((2, 1), mx.int32), mx.ones((1, 1))]:
        with pytest.raises(ValueError):
            n.HierarchicalLFM.__call__(None, ids, state)
        assert state.length == 0
    state.length = 127999
    with pytest.raises(ValueError):
        n.HierarchicalLFM.__call__(None, mx.array([[1, 2]]), state)
    assert state.length == 127999


def test_conversion_failure_is_preserved(tmp_path):
    src = tmp_path / "source"
    src.mkdir()
    (src / "model.safetensors").write_bytes(b"not the LiquidAI checkpoint")
    files = []
    for i in range(6):
        path = src / str(i)
        path.write_text(str(i))
        files.append(path)
    out = tmp_path / "out"
    with pytest.raises(ValueError, match="Repeated"):
        n.convert(src, out, files[:5] + [files[0]])
    assert not out.exists()
    with pytest.raises(ValueError, match="Unexpected source"):
        n.convert(src, out, files, local=True)
    assert json.loads((out / "report.json").read_text())["status"] == "failed"
    assert not (out / "config.json").exists()
    with pytest.raises(FileExistsError):
        n.convert(src, out, files)
