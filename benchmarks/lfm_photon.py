"""Experimental two-level PHOTON-style prefill for one frozen MLX LFM2.5 checkpoint.

The source is required at inference. The output is a learned sidecar, not
Fujitsu's converter. Standard autoregressive decoding follows hierarchical prefill.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import random
import time
from pathlib import Path

import mlx.core as mx
import mlx.optimizers as optim
from mlx import nn

SOURCE = "f17b51362f7aa11a8dffafa6f44c625d5d695b2f76122eed11525104810ae809"
CONFIG = "9a8d76fffac255e7aeba7f154fd493e5b42c55b8bf150cc3478484adec6a98ed"
TOKENIZER = "df1d8d5ec5d091b460562ffd545e4a5e91d17d4a0db7ebe733be34ed374377bd"
FORMAT = "lfm25-350m-mlx4-hierarchy-v2"
HEAD, TAIL, WIDTH = 32, 64, 1024


def digest(path: Path) -> str:
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def base(path: Path):
    from mlx_lm import load

    for name, value in [
        ("model.safetensors", SOURCE),
        ("config.json", CONFIG),
        ("tokenizer.json", TOKENIZER),
    ]:
        if digest(path / name) != value:
            raise ValueError(f"Unexpected LFM2.5-350M MLX 4-bit checkpoint: {name}")
    model, tok = load(str(path))[:2]
    if len(model.layers) != 16 or model.model.embed_tokens.bits != 4:
        raise ValueError("Unexpected LFM2.5 layout")
    model.freeze()
    return model, tok


def middle(n: int) -> int:
    """Number of original rows entering the first learned block projection.

    post: __return__ >= 0 and __return__ % 4 == 0
    post: (__return__ > 0) == (256 <= n <= 128000)
    post: not __return__ or 96 <= n - __return__ <= 547
    post: not (1024 <= n <= 128000) or 544 <= n - __return__ <= 547
    post: not (256 <= n <= 512) or 96 <= n - __return__ <= 99
    """
    if not 256 <= n <= 128000:
        return 0
    # Keep the calibration layout for short windows. Give most additional
    # rows to the exact suffix until it reaches 512 tokens.
    tail = TAIL + min(512, max(0, n - 512)) * 7 // 8
    return (n - HEAD - tail) // 4 * 4


class Pair(nn.Module):
    """Two diagonal projections, one per phase. Parent residuals are causal."""

    def __init__(self):
        super().__init__()
        self.mix = mx.full((WIDTH,), 0.15)
        self.gain = mx.full((2, WIDTH), 0.75)
        self.skip = mx.ones((2, WIDTH))

    def down(self, x, n):
        if n <= 0 or n % 2 or x.shape[-1] != WIDTH or x.shape[1] < HEAD + n + TAIL:
            raise ValueError("Incomplete block")
        part = x[:, HEAD : HEAD + n]
        first, last = part[:, ::2], part[:, 1::2]
        pooled = last + (first - last) * self.mix.astype(x.dtype)
        return mx.concatenate([x[:, :HEAD], pooled, x[:, HEAD + n :]], axis=1)

    def up(self, x, z, parent, n):
        # z is the input to the coarse stage. Its output parent contains the
        # accumulated change. An even child can see only the preceding pair.
        end = HEAD + n // 2
        delta = parent - z
        correction = mx.stack([delta[:, HEAD - 1 : end - 1], delta[:, HEAD:end]], axis=2)
        children = x[:, HEAD : HEAD + n].reshape(x.shape[0], n // 2, 2, WIDTH)
        out = children * self.skip.astype(x.dtype) + correction * self.gain.astype(x.dtype)
        return mx.concatenate(
            [parent[:, :HEAD], out.reshape(x.shape[0], n, WIDTH), parent[:, end:]], axis=1
        )


class Hierarchy(nn.Module):
    def __init__(self):
        super().__init__()
        self.fine = Pair()
        self.coarse = Pair()

    def __call__(self, model, ids, cache=None, *, exact=False):
        if ids.ndim != 2 or ids.shape[0] != 1 or not 1 <= ids.shape[1] <= 128000:
            raise ValueError("Expected one nonempty LFM prompt within context")
        n = 0 if exact else middle(ids.shape[1])
        if cache is not None and (len(cache) != 16 or any(getattr(c, "offset", 0) for c in cache)):
            raise ValueError("Prefill needs a fresh cache")

        def stage(h, start, end):
            for i in range(start, end):
                layer = model.layers[i]
                mask = "causal" if layer.is_attention_layer and h.shape[1] > 1 else None
                h = layer(h, mask, cache=None if cache is None else cache[i])
            return h

        x = stage(model.model.embed_tokens(ids), 0, 3)
        z = self.fine.down(x, n) if n else x
        y = stage(z, 3, 6)
        w = self.coarse.down(y, n // 2) if n else y
        top = stage(w, 6, 13)
        mid = self.coarse.up(y, w, top, n // 2) if n else top
        mid = stage(mid, 13, 14)
        fine = self.fine.up(x, z, mid, n) if n else mid
        return model.model.embedding_norm(stage(fine, 14, 16))


def logits(model, h):
    return model.model.embed_tokens.as_linear(h[:, -1:]).astype(mx.float32)


def checked(x, shape):
    if x.shape != shape or not mx.all(mx.isfinite(x)).item() or not mx.any(x != 0).item():
        raise ValueError(f"Invalid activation {x.shape}, expected {shape}")
    return x


def prefill(model, adapter, ids):
    cache = model.make_cache()
    h = model.model(ids, cache=cache) if adapter is None else adapter(model, ids, cache)
    scores = logits(model, h)
    mx.eval(scores, [c.state for c in cache])
    return scores, cache


def verify(model, adapter, ids):
    # Compare against the actual MLX-LM entry point, including one continuation.
    n = ids.shape[1]
    ref = model.make_cache()
    gold = checked(model(ids, cache=ref)[:, -1:].astype(mx.float32), (1, 1, 65536))
    exact = model.make_cache()
    h = adapter(model, ids, exact, exact=True)
    direct = model.model.embed_tokens.as_linear(h)[:, -1:].astype(mx.float32)
    last = checked(logits(model, h), (1, 1, 65536))
    projection_rms = mx.sqrt(mx.mean((gold - last) ** 2)).item()
    if (
        not isinstance(projection_rms, float)
        or projection_rms > 0.01
        or mx.argmax(gold).item() != mx.argmax(last).item()
    ):
        raise ValueError(f"Single-row projection drift {projection_rms}")
    if not mx.array_equal(gold, direct).item():
        raise ValueError("Uncompressed logits diverged")
    token = mx.argmax(gold, axis=-1)
    left = checked(model(token, cache=ref), (1, 1, 65536))
    right = checked(model(token, cache=exact), (1, 1, 65536))
    if not mx.array_equal(left, right).item():
        raise ValueError("Uncompressed continuation diverged")
    actual, c = prefill(model, adapter, ids)
    checked(actual, (1, 1, 65536))
    m = middle(n)
    expected = [n, n - m // 2] + [n - 3 * m // 4] * 3 + [n]
    if [v.offset for v in c if hasattr(v, "offset")] != expected:
        raise ValueError("Attention offset mismatch")
    # Cross-check decode versus recomputation with unchanged hierarchy boundaries.
    if middle(n + 1) != m:
        raise ValueError("Verification needs a stable block boundary")
    nxt = mx.argmax(actual, axis=-1)
    cached = checked(model(nxt, cache=c), (1, 1, 65536)).astype(mx.float32)
    replay = checked(
        logits(model, adapter(model, mx.concatenate([ids, nxt], axis=1))), (1, 1, 65536)
    )
    rms = mx.sqrt(mx.mean((cached - replay) ** 2)).item()
    if (
        not isinstance(rms, float)
        or rms > 0.15
        or mx.argmax(cached).item() != mx.argmax(replay).item()
    ):
        raise ValueError(f"Mixed-resolution continuation drift, RMS {rms}")
    return {"offsets": expected, "projection_rms": projection_rms, "continuation_rms": rms}


def loss(adapter, model, ids, teacher):
    h = adapter(model, ids)
    # Match normalized hidden states, plus the teacher distribution in the exact tail.
    a, b = h.astype(mx.float32), teacher.astype(mx.float32)

    def unit(v):
        return v * mx.rsqrt(mx.mean(v * v, axis=-1, keepdims=True) + 1e-6)

    err = mx.mean((unit(a) - unit(b)) ** 2)

    def logp(x):
        scores = model.model.embed_tokens.as_linear(x[:, -64::8]).astype(mx.float32)
        return scores - mx.logsumexp(scores, axis=-1, keepdims=True)

    target = logp(teacher)
    kl = mx.mean(mx.sum(mx.exp(target) * (target - logp(h)), axis=-1))
    return err + kl


def restore(folder: Path) -> Hierarchy:
    info = json.loads((folder / "result.json").read_text())
    path = folder / "hierarchy.safetensors"
    if (
        info["status"] != "complete"
        or info["source"] != SOURCE
        or info["format"] != FORMAT
        or digest(path) != info["sha256"]
    ):
        raise ValueError("Incomplete or incompatible LFM adapter")
    return load_adapter(path)


def load_adapter(path: Path) -> Hierarchy:
    net = Hierarchy()
    net.load_weights(str(path), strict=True)
    for pair in (net.fine, net.coarse):
        for v in (pair.mix, pair.skip, pair.gain):
            if v.dtype != mx.float32 or not mx.all(mx.isfinite(v)).item():
                raise ValueError("Invalid learned projection")
    return net


def convert(source: Path, folder: Path, texts: list[Path], steps: int = 384):
    if len(texts) != 6 or not 1 <= steps <= 4096:
        raise ValueError("Provide four training and two held-out files and 1..4096 steps")
    hashes = [digest(path) for path in texts]
    if len(set(hashes)) != 6:
        raise ValueError("Repeated input text")
    folder.mkdir(exist_ok=False, parents=True)
    report: dict = {
        "format": FORMAT,
        "status": "running",
        "source": SOURCE,
        "texts": hashes,
        "steps": steps,
        "seed": 731,
        "loss": [],
    }

    def save():
        tmp = folder / "result.tmp"
        tmp.write_text(json.dumps(report, indent=2, allow_nan=False))
        tmp.replace(folder / "result.json")

    save()
    try:
        model, tok = base(source)
        mx.random.seed(731)
        rng = random.Random(731)
        corpus = [tok.encode(p.read_text()[:100000], add_special_tokens=False) for p in texts]
        if min(map(len, corpus)) < 512:
            raise ValueError("Need at least 512 tokens per text")

        def window(i):
            tokens = corpus[i]
            offset = rng.randrange(len(tokens) - 511)
            return mx.array([tokens[offset : offset + 512]])

        tests = [window(4 + i % 2) for i in range(8)]
        net = Hierarchy()
        report["oracle"] = verify(model, net, tests[0])

        def evaluate(candidate):
            values = [loss(candidate, model, ids, model.model(ids)).item() for ids in tests]
            if not all(map(math.isfinite, values)):
                raise ValueError("Nonfinite validation")
            return sum(values) / len(values)

        report["initial"] = evaluate(net)
        opt = optim.Adam(learning_rate=0.005)
        # Only the six small tensors belong to net. Never differentiate the base.
        grad = nn.value_and_grad(net, loss)
        started = time.perf_counter()
        for step in range(steps):
            ids = window(step % 4)
            teacher = model.model(ids)
            mx.eval(teacher)
            value, g = grad(net, model, ids, teacher)
            opt.update(net, g)
            mx.eval(value, net.parameters(), opt.state)
            score = value.item()
            if not math.isfinite(score):
                raise ValueError("Nonfinite training loss")
            report["loss"].append(score)
            if step % 16 == 0:
                save()
                print(step, score, flush=True)
        report["train_s"] = time.perf_counter() - started
        path = folder / "hierarchy.safetensors"
        net.save_weights(str(path))
        restored = load_adapter(path)
        report["final"] = evaluate(restored)
        report["reloaded"] = verify(model, restored, tests[0])
        for ids in tests:
            x, y = [checked(prefill(model, obj, ids)[0], (1, 1, 65536)) for obj in [net, restored]]
            if not mx.array_equal(x, y).item():
                raise ValueError("Reload mismatch")
        if digest(source / "model.safetensors") != SOURCE:
            raise ValueError("Source changed")
        report.update(
            status="complete",
            sha256=digest(path),
            sidecar_bytes=path.stat().st_size,
            peak_mlx_bytes=mx.get_peak_memory(),
        )
    except BaseException as e:
        report.update(status="failed", error=repr(e))
        raise
    finally:
        save()
    return report


def answer(source: Path, folder: Path, prompt: str, limit: int = 32):
    if not prompt.strip() or not 1 <= limit <= 2048:
        raise ValueError("Empty prompt or invalid output limit")
    model, tok = base(source)
    adapter = restore(folder)
    tokens = tok.apply_chat_template(
        [{"role": "user", "content": prompt}], tokenize=True, add_generation_prompt=True
    )
    if len(tokens) + limit > 128000:
        raise ValueError("Context exceeded")
    scores, cache = prefill(model, adapter, mx.array([tokens]))
    result = []
    for i in range(limit):
        checked(scores, (1, 1, 65536))
        token = mx.argmax(scores).item()
        if token == tok.eos_token_id:
            break
        result.append(token)
        if i + 1 < limit:
            scores = model(mx.array([[token]]), cache=cache)
    return tok.decode(result)


if __name__ == "__main__":
    mx.set_cache_limit(384 * 1024**2)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("folder", type=Path)
    task = parser.add_mutually_exclusive_group(required=True)
    task.add_argument("--calibrate", nargs=6, type=Path)
    task.add_argument("--ask", type=Path)
    args = parser.parse_args()
    if args.calibrate:
        print(convert(args.source, args.folder, args.calibrate))
    else:
        print(answer(args.source, args.folder, args.ask.read_text()))
