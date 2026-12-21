"""Small deterministic tests without an external checkpoint."""

import json

import pytest

mx = pytest.importorskip("mlx.core")
from benchmarks import lfm_photon as lab


@pytest.fixture(autouse=True)
def cpu():
    with mx.stream(mx.cpu):
        yield


def test_window():
    for n in [-1, 0, 1, 255, 128001]:
        assert lab.middle(n) == 0
    for n in range(256, 128001):
        m = lab.middle(n)
        assert m % 4 == 0 and 64 <= n - 32 - m <= 515
        if n >= 1024:
            assert 512 <= n - 32 - m <= 515
        if n > 256:
            assert lab.middle(n - 1) <= m <= lab.middle(n - 1) + 4


def test_causal_phases():
    net = lab.Pair()
    x = mx.broadcast_to(mx.arange(112, dtype=mx.float32)[None, :, None], (1, 112, 1024))
    z = net.down(x, 16)
    assert z.shape == (1, 104, 1024)
    assert z[0, 32, 0].item() == pytest.approx(32.85)
    delta = mx.zeros_like(z)
    delta[:, 33] = 8
    restored = net.up(x, z, z + delta, 16)
    assert restored.shape == x.shape
    # Second parent represents input rows 34 and 35. Never influence row 34.
    assert mx.array_equal(restored[:, :35], x[:, :35]).item()
    assert mx.array_equal(restored[:, 35:37], x[:, 35:37] + 6).item()
    assert mx.array_equal(restored[:, 37:], x[:, 37:]).item()
    for bad in [0, -1, 3, 18]:
        with pytest.raises(ValueError):
            net.down(x, bad)


def test_two_level_no_lookahead():
    net = lab.Hierarchy()
    mx.random.seed(124)
    x = mx.random.normal((1, 256, 1024))

    def run(v):
        z = net.fine.down(v, 160)
        w = net.coarse.down(z, 80)
        parent = mx.cumsum(w, axis=1)
        return net.fine.up(v, z, net.coarse.up(z, w, parent, 80), 160)

    old = run(x)
    for i in [31, 32, 33, 34, 35, 36, 191, 192, 255]:
        y = x.at[:, i, :].add(1.0)
        assert mx.array_equal(old[:, :i], run(y)[:, :i]).item()
        assert not mx.array_equal(old, run(y)).item()


def test_archive_refuses_drift(tmp_path):
    net = lab.Hierarchy()
    path = tmp_path / "hierarchy.safetensors"
    net.save_weights(str(path))
    report = {
        "status": "complete",
        "sha256": lab.digest(path),
        "source": lab.SOURCE,
        "format": lab.FORMAT,
    }
    for key in ["sha256", "source", "format", "status", None]:
        (tmp_path / "result.json").write_text(
            json.dumps({**report, **({key: "bad"} if key else {})})
        )
        if key:
            with pytest.raises(ValueError):
                lab.restore(tmp_path)
        else:
            assert mx.array_equal(lab.restore(tmp_path).fine.mix, net.fine.mix).item()
    path.write_bytes(b"truncated")
    with pytest.raises(ValueError):
        lab.restore(tmp_path)


def test_reject_invalid(tmp_path):
    with pytest.raises(ValueError):
        lab.convert(tmp_path, tmp_path, [], 0)
    for x in [mx.zeros((1, 1)), mx.array([[float("inf")]]), mx.array([[float("nan")]])]:
        with pytest.raises(ValueError):
            lab.checked(x, (1, 1))
    with pytest.raises(ValueError):
        lab.checked(mx.ones((1, 2)), (1, 1))
    with pytest.raises(ValueError):
        lab.Hierarchy()(None, mx.array([[]]))


def test_failed_conversion_cannot_be_restored(tmp_path):
    source = tmp_path / "source"
    source.mkdir()
    (source / "model.safetensors").write_bytes(b"wrong checkpoint")
    files = [source / f"sample{i}" for i in range(6)]
    for i, path in enumerate(files):
        path.write_text(str(i))
    target = tmp_path / "output"
    with pytest.raises(ValueError, match="Repeated"):
        lab.convert(source, target, files[:5] + [files[0]])
    assert not target.exists()
    with pytest.raises(ValueError, match="checkpoint"):
        lab.convert(source, target, files)
    report = target / "result.json"
    assert json.loads(report.read_text())["status"] == "failed"
    with pytest.raises(ValueError, match="Incomplete"):
        lab.restore(target)
    with pytest.raises(FileExistsError):
        lab.convert(source, target, files)
    assert json.loads(report.read_text())["status"] == "failed"
