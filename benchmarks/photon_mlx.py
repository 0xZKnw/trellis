"""Small conditional PHOTON experiment in MLX, independent of the Qwen bridge.

Two levels of four, one causal layer per stage. Prompts must end on a full
meta-context. Four-symbol copy task only. No tokenizer or pretrained weights.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import signal
from pathlib import Path
from typing import cast

import mlx.core as mx
import mlx.optimizers as optim
import numpy as np
from mlx import nn
from mlx.utils import tree_flatten

C, D, VOCAB = 4, 96, 4
BLOCK = C * C
KV = tuple[mx.array, mx.array]


def meta_count(length: int) -> int:
    """Return zero for unsupported prompts, never silently truncate.

    post: __return__ >= 0
    post: (__return__ > 0) == (length > 0 and length % 16 == 0)
    post: __return__ == 0 or __return__ * 16 == length
    """
    return length // BLOCK if length > 0 and length % BLOCK == 0 else 0


def refresh_due(emitted: int, total: int, period: int) -> bool:
    """Only refresh when another block will use the new cache.

    pre: 1 <= emitted <= total and period >= 0
    post: not __return__ or (emitted < total and period > 0 and emitted % period == 0)
    post: period != 1 or __return__ == (emitted < total)
    """
    return emitted < total and period > 0 and emitted % period == 0


class Encoder(nn.Module):
    """Learned concatenation chunker and causal Transformer with explicit KV."""

    def __init__(self):
        super().__init__()
        self.chunk = nn.Linear(C * D, D)
        self.norm = nn.RMSNorm(D)
        self.qkv = nn.Linear(D, 3 * D, bias=False)
        self.out = nn.Linear(D, D, bias=False)
        self.ff = nn.Sequential(nn.RMSNorm(D), nn.Linear(D, 2 * D), nn.GELU(), nn.Linear(2 * D, D))
        self.final = nn.RMSNorm(D)
        self.rope = nn.RoPE(D // 4)

    def __call__(self, x: mx.array, cache: KV | None = None) -> tuple[mx.array, KV]:
        b, n, _ = x.shape
        if n == 0 or n % C or (cache is not None and n != C):
            raise ValueError("Expected complete chunks and one chunk per streaming update")
        x = self.chunk(x.reshape(b, n // C, C * D))
        q, k, v = mx.split(self.qkv(self.norm(x)), 3, axis=-1)
        offset = 0 if cache is None else cache[0].shape[2]
        q, k, v = (a.reshape(b, n // C, 4, D // 4).transpose(0, 2, 1, 3) for a in (q, k, v))
        q, k = self.rope(q, offset=offset), self.rope(k, offset=offset)
        if cache is not None:
            k = mx.concatenate([cache[0], k], axis=2)
            v = mx.concatenate([cache[1], v], axis=2)
        y = mx.fast.scaled_dot_product_attention(
            q, k, v, scale=(D // 4) ** -0.5, mask="causal" if cache is None else None
        )
        x = x + self.out(y.transpose(0, 2, 1, 3).reshape(b, n // C, D))
        return self.final(x + self.ff(x)), (k, v)


class Local(nn.Module):
    """One conditioning prefix and at most C-1 earlier children, never future inputs."""

    def __init__(self):
        super().__init__()
        self.convert = nn.Linear(D, C * D)
        self.position = mx.random.normal((1, 2 * C - 1, D)) * 0.1
        self.layer = nn.TransformerEncoderLayer(D, 4, 2 * D, activation=nn.gelu)
        self.norm = nn.RMSNorm(D)

    def __call__(self, parent: mx.array, past: mx.array | None = None) -> mx.array:
        x = self.convert(parent).reshape(-1, C, D)
        if past is not None:
            if past.shape[1] >= C:
                raise ValueError("Chunk-local window exceeded")
            x = mx.concatenate([x, past], axis=1)
        x = x + self.position[:, : x.shape[1]]
        return self.norm(self.layer(x, mask="causal")[:, C - 1 :])


def distance(a: mx.array, b: mx.array) -> mx.array:
    def unit(x):
        return x * mx.rsqrt(mx.sum(x * x, axis=-1, keepdims=True) + 1e-8)

    return 1 - mx.mean(mx.sum(unit(a) * unit(b), axis=-1))


class Photon(nn.Module):
    def __init__(self):
        super().__init__()
        self.embedding = nn.Embedding(VOCAB, D)
        self.bottom = Encoder()
        self.top = Encoder()
        self.coarse = Local()
        self.fine = Local()
        self.head = nn.Linear(D, VOCAB)

    def encode(self, ids: mx.array):
        if ids.ndim != 2 or ids.shape[0] == 0 or not meta_count(ids.shape[1]):
            raise ValueError("Expected a non-empty batch of complete 16-token blocks")
        lower, _ = self.bottom(self.embedding(ids))
        upper, cache = self.top(lower)
        return lower, upper, cache

    def decode(self, upper: mx.array, boundary: mx.array, teacher: mx.array | None = None):
        # The previous top state predicts the next four intermediate states.
        reconstructed = self.coarse(upper)[:, -1:]
        for _ in range(1, C):
            step = self.coarse(upper, reconstructed)[:, -1:]
            reconstructed = mx.concatenate([reconstructed, step], axis=1)
        # Each token chunk uses the PREVIOUS intermediate latent (paper eq. 6).
        parents = mx.concatenate([boundary, reconstructed[:, :-1]], axis=1).reshape(-1, D)
        if teacher is not None:
            past = self.embedding(teacher.reshape(-1, C)[:, :-1])
            fine = self.fine(parents, past)
        else:
            past = None
            for i in range(C):
                fine = self.fine(parents, past)
                if i + 1 < C:
                    token = self.embedding(self.head(fine[:, -1:]).argmax(axis=-1))
                    past = token if past is None else mx.concatenate([past, token], axis=1)
        fine = fine.reshape(-1, BLOCK, D)
        return self.head(fine), reconstructed, fine

    def objective(self, keys: mx.array):
        # The entire first block is an observed prompt. Subsequent copies are targets.
        lower, upper, _ = self.encode(mx.tile(keys, (1, 3)))
        target = mx.repeat(keys, 2, axis=0)
        boundary = lower[:, C - 1 : -1 : C].reshape(-1, 1, D)
        logits, coarse, fine = self.decode(upper[:, :-1].reshape(-1, D), boundary, target)
        rec = distance(coarse, mx.stop_gradient(lower[:, C:].reshape(-1, C, D))) + distance(
            fine, mx.stop_gradient(self.embedding(target))
        )
        ce = nn.losses.cross_entropy(logits, target, reduction="mean")
        return ce, rec

    def generate(
        self,
        prompt: mx.array,
        blocks: int,
        *,
        recursive: bool,
        period: int = 0,
        recent_only: bool = False,
        confidence: float = 0.0,
        refreshes: list[int] | None = None,
    ):
        """Refresh from emitted symbols only. Confidence decisions are per sequence."""
        if (
            type(period) is not int
            or period < 0
            or not 0 <= confidence <= 1
            or (recent_only and not period)
            or (confidence and period)
            or ((period or confidence) and not recursive)
            or (confidence and (prompt.ndim != 2 or prompt.shape[0] != 1))
        ):
            raise ValueError("Invalid refresh policy")
        if blocks < 1:
            raise ValueError("At least one block is required")
        if prompt.dtype not in (mx.int32, mx.uint32) or (
            prompt.size and mx.any((prompt < 0) | (prompt >= VOCAB)).item()
        ):
            raise ValueError("Expected 32-bit integer symbols in 0..3")
        lower, upper, cache = self.encode(prompt)
        boundary, context = lower[:, -1:], upper[:, -1]
        del lower, upper
        outputs = []
        for i in range(blocks):
            logits, coarse, _ = self.decode(context, boundary)
            if (
                confidence
                and i
                and cast(float, mx.softmax(logits, axis=-1).max(axis=-1).min().item()) < confidence
            ):
                # Retry the uncertain block once before committing its symbols.
                encoded, top, cache = self.encode(prompt)
                logits, coarse, _ = self.decode(top[:, -1], encoded[:, -1:])
                if refreshes is not None:
                    refreshes.append(i)
            if not mx.isfinite(logits).all().item():
                raise ValueError("Non-finite logits")
            ids = logits.argmax(axis=-1)
            outputs.append(ids)
            if i + 1 == blocks:
                break
            if not recursive or period or confidence:
                prompt = ids if recent_only else mx.concatenate([prompt, ids], axis=1)
            if recursive and not refresh_due(i + 1, blocks, period):
                # RecGen (eq. 13). Only the top KV grows, plus one boundary vector.
                top, cache = self.top(coarse, cache)
                boundary = coarse[:, -1:]
            else:
                if refreshes is not None:
                    refreshes.append(i + 1)
                encoded, top, cache = self.encode(prompt)
                boundary = encoded[:, -1:]
            context = top[:, -1]
            mx.eval(context, boundary, cache, ids)
        return mx.stack(outputs, axis=1)


def loss(model: Photon, keys: mx.array):
    ce, rec = model.objective(keys)
    return ce + 0.1 * rec


def rollout_loss(model: Photon, keys: mx.array):
    """Supervise both paths without feeding future tokens into the recursive state."""
    lower, upper, _ = model.encode(mx.tile(keys, (1, 4)))
    # Only the observed prompt contributes to this KV. Unroll two real RecGen updates.
    context, cache = model.top(lower[:, :C])
    boundary = lower[:, C - 1 : C]
    predictions = []
    for i in range(3):
        logits, coarse, fine = model.decode(context[:, -1], boundary, keys)
        predictions.append((logits, coarse, fine))
        if i < 2:
            context, cache = model.top(coarse, cache)
            boundary = coarse[:, -1:]
    # Include the two subsequent teacher-forced HierGen steps in the same loss.
    doubled = mx.repeat(keys, 2, axis=0)
    predictions.append(
        model.decode(
            upper[:, 1:3].reshape(-1, D), lower[:, 2 * C - 1 : -1 : C].reshape(-1, 1, D), doubled
        )
    )
    logits, coarse, fine = [
        mx.concatenate(list(parts), axis=0) for parts in zip(*predictions, strict=True)
    ]
    target = mx.concatenate([keys, keys, keys, doubled], axis=0)
    chunks = mx.split(lower[:, C:], 3, axis=1)
    reference = mx.concatenate([*chunks, lower[:, 2 * C :].reshape(-1, C, D)], axis=0)
    rec = distance(coarse, mx.stop_gradient(reference)) + distance(
        fine, mx.stop_gradient(model.embedding(target))
    )
    return nn.losses.cross_entropy(logits, target, reduction="mean") + 0.1 * rec


def data(steps: int):
    # Unique base-4 keys sampled without replacement, disjoint test suffix.
    rng = np.random.default_rng(73)
    words = rng.choice(1 << 32, size=steps * 64 + 128, replace=False)
    symbols = ((words[:, None] >> np.arange(0, 32, 2)) & 3).astype(np.int32)
    return symbols[:-128].reshape(steps, 64, BLOCK), mx.array(symbols[-128:])


def evaluate(model: Photon, keys: mx.array):
    ce, rec = model.objective(keys)
    result = {"ce": ce.item(), "cosine_loss_sum": rec.item()}
    for mode in ("hiergen", "recgen"):
        out = model.generate(keys, 3, recursive=mode == "recgen")
        if out.shape != (128, 3, BLOCK) or mx.any(out >= VOCAB).item():
            raise ValueError("Invalid generated shape or vocabulary")
        hits = np.asarray(out) == np.asarray(keys)[:, None, :]
        result[mode] = {
            "symbols": hits.sum(axis=(0, 2)).tolist(),
            "blocks": hits.all(axis=2).sum(axis=0).tolist(),
        }
    return result


def train(folder: Path, steps: int, resume: Path | None = None):
    if not 1 <= steps <= 10000:
        raise ValueError("Expected 1..10000 steps")
    folder.mkdir(parents=True, exist_ok=False)
    report: dict = {"status": "running", "steps": steps, "seed": 73, "training": []}
    try:
        mx.random.seed(73)
        train_keys, test = data(steps)
        model = Photon()
        report["parameters"] = sum(v.size for v in dict(tree_flatten(model.parameters())).values())
        if resume is not None:
            provenance = json.loads(resume.with_name("result.json").read_text())
            digest = hashlib.sha256(resume.read_bytes()).hexdigest()
            if (
                provenance.get("status") != "complete"
                or provenance.get("steps") != steps
                or provenance.get("seed") != 73
                or provenance.get("sha256") != digest
            ):
                raise ValueError("Checkpoint or training split mismatch")
            model.load_weights(str(resume))
            report["resume_sha256"] = digest
        report["initial"] = evaluate(model, test)
        model.embedding.freeze()
        optimizer = optim.AdamW(learning_rate=0.0005 if resume is None else 0.00015)
        grad = nn.value_and_grad(model, loss if resume is None else rollout_loss)
        if resume is not None:
            train_keys = train_keys[:1000]
        report["updates"] = len(train_keys)
        for i, batch in enumerate(train_keys, 1):
            value, g = grad(model, mx.array(batch))
            optimizer.update(model, g)
            mx.eval(model.parameters(), optimizer.state, value)
            score = value.item()
            if not math.isfinite(score):
                raise ValueError(f"Nonfinite loss at step {i}")
            if i == 1 or i % 250 == 0 or i == len(train_keys):
                report["training"].append([i, score])
                print(i, score, flush=True)
        path = folder / "model.safetensors"
        model.save_weights(str(path))
        restored = Photon()
        restored.load_weights(str(path))
        report["sha256"] = hashlib.sha256(path.read_bytes()).hexdigest()
        report["final"] = evaluate(restored, test)
        json.dumps(report, allow_nan=False)
        report["status"] = "complete"
        print(report["final"])
    except BaseException as exc:
        report.update(status="failed", error=repr(exc))
        raise
    finally:
        (folder / "result.json").write_text(json.dumps(report, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--steps", type=int, default=1500)
    parser.add_argument(
        "--resume",
        type=Path,
        help="Start recursive training from first-stage weights on the same split",
    )
    args = parser.parse_args()
    signal.signal(signal.SIGTERM, signal.default_int_handler)
    train(args.folder, args.steps, args.resume)
