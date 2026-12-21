"""Small CPU-only numerical and causality checks. No external weights."""

import json

import numpy as np
import pytest

mx = pytest.importorskip("mlx.core")
from benchmarks import photon_mlx as lab


@pytest.fixture
def model():
    with mx.stream(mx.cpu):
        mx.random.seed(124)
        yield lab.Photon()


def test_keys_and_bounds():
    with mx.stream(mx.cpu):
        train, test = lab.data(2)
        assert np.unique(
            np.concatenate([train.reshape(-1, 16), np.asarray(test)]), axis=0
        ).shape == (256, 16)
        for t in range(129):
            assert lab.meta_count(t) == (t // 16 if t % 16 == 0 else 0)


@pytest.mark.parametrize("shape", [(1, 0), (0, 16), (2, 15), (1, 17), (16,)])
def test_bad_prompt(model, shape):
    with pytest.raises(ValueError):
        model.generate(mx.zeros(shape, mx.int32), 1, recursive=True)


def test_incremental_top_matches_full(model):
    x = mx.random.normal((2, 12, lab.D))
    whole, reference = model.top(x)
    first, kv = model.top(x[:, :8])
    last, kv = model.top(x[:, 8:], kv)
    assert kv[0].shape == kv[1].shape == (2, 4, 3, 24)
    for a, b in [(mx.concatenate([first, last], axis=1), whole), *zip(kv, reference, strict=True)]:
        assert np.isfinite(np.asarray(a)).all()
        np.testing.assert_allclose(np.asarray(a), np.asarray(b), rtol=2e-5, atol=2e-5)
    with pytest.raises(ValueError):
        model.top(x, kv)


def test_no_future_token_leak(model):
    ids = mx.array([list(range(4)) * 12])
    low, top, _ = model.encode(ids)
    changed = mx.concatenate([ids[:, :16], (ids[:, 16:] + 1) % 4], axis=1)
    lo2, hi2, _ = model.encode(changed)
    np.testing.assert_allclose(np.asarray(low[:, :4]), np.asarray(lo2[:, :4]), atol=1e-6)
    np.testing.assert_allclose(np.asarray(top[:, :1]), np.asarray(hi2[:, :1]), atol=1e-6)

    def logits(t):
        return np.asarray(model.decode(top[:, 0], low[:, 3:4], t)[0])

    y = ids[:, :16]
    base = logits(y)
    assert base.shape == (1, 16, 4) and np.isfinite(base).all()
    for pos in range(16):
        altered = mx.where(mx.arange(16) >= pos, (y + 1) % 4, y)
        np.testing.assert_allclose(base[:, : pos + 1], logits(altered)[:, : pos + 1], atol=1e-6)
    assert not np.array_equal(base, logits((y + 1) % 4))


def test_generation_and_top_only_cache(model, monkeypatch):
    x = mx.array([list(range(4)) * 4])
    initial = model.generate(x, 3, recursive=False)
    calls = []
    original = lab.Photon.encode

    def track(self, ids):
        calls.append(ids.shape[1])
        return original(self, ids)

    monkeypatch.setattr(lab.Photon, "encode", track)
    rec = model.generate(x, 3, recursive=True)
    assert calls == [16] and rec.shape == initial.shape == (1, 3, 16)
    np.testing.assert_array_equal(np.asarray(initial[:, 0]), np.asarray(rec[:, 0]))
    assert np.asarray(rec).max() < 4


def test_gradients(model):
    v, g = lab.nn.value_and_grad(model, lab.loss)(model, mx.array([list(range(4)) * 4]))
    assert np.isfinite(v.item())
    grads = {name: np.asarray(t) for name, t in dict(lab.tree_flatten(g)).items()}
    assert grads and all(np.isfinite(t).all() for t in grads.values())
    for path in ["bottom.chunk", "top.chunk", "fine.convert", "coarse.convert", "head"]:
        assert np.linalg.norm(grads[path + ".weight"]) > 0


def test_training_failure(tmp_path, monkeypatch):
    def fail(_):
        raise KeyboardInterrupt

    monkeypatch.setattr(lab, "data", fail)
    out = tmp_path / "run"
    with mx.stream(mx.cpu), pytest.raises(KeyboardInterrupt):
        lab.train(out, 2)
    assert json.loads((out / "result.json").read_text())["status"] == "failed"
    with pytest.raises(FileExistsError):
        lab.train(out, 2)


def test_rollout_trains_recursive_decoder(model):
    model.embedding.freeze()
    original = np.asarray(model.embedding.weight).copy()
    batch = mx.array([[0, 1, 1, 2] * 4, [3, 1, 0, 2] * 4])
    v, g = lab.nn.value_and_grad(model, lab.rollout_loss)(model, batch)
    assert np.isfinite(v.item()) and np.linalg.norm(np.asarray(g["top"]["chunk"]["weight"])) > 0
    lab.optim.AdamW(learning_rate=0.00015).update(model, g)
    np.testing.assert_array_equal(np.asarray(model.embedding.weight), original)


def test_resume_must_preserve_split_and_hash(model, tmp_path):
    path = tmp_path / "model.safetensors"
    path.write_bytes(b"bad")
    (tmp_path / "result.json").write_text(
        json.dumps({"status": "complete", "steps": 5, "seed": 73})
    )
    for n in (1, 5):
        with pytest.raises(ValueError, match="split mismatch"):
            lab.train(tmp_path / f"run-{n}", n, path)


def test_train_save_reload_and_recursive_stage(tmp_path):
    with mx.stream(mx.cpu):
        first = tmp_path / "base"
        second = tmp_path / "recursive"
        lab.train(first, 1)
        lab.train(second, 1, first / "model.safetensors")
        a, b = [json.loads((d / "result.json").read_text()) for d in (first, second)]
        assert a["status"] == b["status"] == "complete"
        assert a["sha256"] == b["resume_sha256"] != b["sha256"]
        assert a["final"] == b["initial"]
        assert len(b["final"]["recgen"]["blocks"]) == 3


@pytest.mark.parametrize("value", [-1, 4, 0.5])
def test_bad_symbol(model, value):
    with pytest.raises(ValueError, match="symbols"):
        model.generate(mx.full((1, 16), value), 1, recursive=True)


def test_refresh_policy(model, monkeypatch):
    x = mx.array([list(range(4)) * 4])
    baseline = np.asarray(model.generate(x, 5, recursive=False))
    for options, events in [
        ({"period": 1}, [1, 2, 3, 4]),
        ({"confidence": 1}, [1, 2, 3, 4]),
        ({"period": 2}, [2, 4]),
        ({"period": 3, "recent_only": True}, [3]),
    ]:
        seen: list[np.ndarray] = []
        original = lab.Photon.encode

        def track(self, ids, seen=seen, original=original):
            seen.append(np.asarray(ids))
            return original(self, ids)

        trace: list[int] = []
        with monkeypatch.context() as patch:
            patch.setattr(lab.Photon, "encode", track)
            result = np.asarray(model.generate(x, 5, recursive=True, refreshes=trace, **options))
        assert trace == events and len(seen) == 1 + len(events)
        if len(events) == 4:
            np.testing.assert_array_equal(result, baseline)
        np.testing.assert_array_equal(result[:, 0], baseline[:, 0])
        for step, actual in zip(events, seen[1:], strict=True):
            history = np.concatenate((np.asarray(x), result[:, :step].reshape(1, -1)), axis=1)
            np.testing.assert_array_equal(
                actual, history[:, -16:] if options.get("recent_only") else history
            )


@pytest.mark.parametrize(
    "options",
    [
        {"period": -1},
        {"period": 1.5},
        {"confidence": float("nan")},
        {"confidence": 1.1},
        {"recent_only": True},
        {"period": 2, "confidence": 0.5},
    ],
)
def test_bad_refresh(model, options):
    with pytest.raises(ValueError):
        model.generate(mx.zeros((1, 16), mx.int32), 2, recursive=True, **options)
