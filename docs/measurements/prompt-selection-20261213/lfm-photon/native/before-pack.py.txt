"""Experimental, standalone two-level LFM2.5 language model for MLX."""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import random
import shutil
import time
from pathlib import Path
from typing import Any

import mlx.core as mx
import mlx.optimizers as optim
from mlx import nn
from mlx.utils import tree_flatten

WIDTH = 1024
LIMIT = 128000
VOCAB = 65536
FILES = (
    "model.safetensors",
    "tokenizer/tokenizer.json",
    "tokenizer/tokenizer_config.json",
    "tokenizer/chat_template.jinja",
)
CONFIG = {
    "model_type": "mlxl3_lfm_hierarchical_v1",
    "architectures": ["HierarchicalLFM"],
    "hidden_size": WIDTH,
    "vocab_size": VOCAB,
    "max_position_embeddings": LIMIT,
    "block_sizes": [2, 2],
    "stem_layers": 12,
    "quantization": {"bits": 4, "group_size": 64, "mode": "affine"},
    "eos_token_id": 7,
}


def weights(tree) -> list[tuple[str, mx.array]]:
    values = tree_flatten(tree)
    if not isinstance(values, list):
        raise TypeError("Expected flattened parameter pairs")
    return values


def digest(path: Path) -> str:
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def pairs(length: int, pending: bool) -> int:
    """Completed parent rows when a child from the previous call may be waiting.

    pre: 1 <= length <= 128000
    post: 0 <= __return__ <= length
    post: 0 <= length + int(pending) - 2 * __return__ <= 1
    post: (__return__ == 0) == (length == 1 and not pending)
    """
    return (length + int(pending)) // 2


class Carry:
    def __init__(self):
        self.child = None
        self.context = None

    @property
    def state(self):
        return [v for v in (self.child, self.context) if v is not None]


class State:
    def __init__(self):
        from mlx_lm.models.cache import ArraysCache, KVCache

        self.length = 0
        self.levels = [Carry(), Carry()]
        self.layers: list[Any] = [
            KVCache() if i in (2, 5, 8, 10, 12, 14) else ArraysCache(size=1) for i in range(16)
        ]

    def tensors(self):
        from mlx_lm.models.cache import KVCache

        return [c.state for c in self.layers if not isinstance(c, KVCache) or c.offset] + [
            level.state for level in self.levels
        ]

    @property
    def nbytes(self):
        from mlx_lm.models.cache import KVCache

        return sum(c.nbytes for c in self.layers if not isinstance(c, KVCache) or c.offset) + sum(
            v.nbytes for level in self.levels for v in level.state
        )


class Scale(nn.Module):
    """Chunk projection and causal, phase-specific context conversion."""

    def __init__(self, width: int):
        super().__init__()
        eye = mx.eye(width)
        self.chunk = mx.concatenate([0.05 * eye, 0.95 * eye], axis=1)
        self.expand = mx.concatenate([0.25 * eye, eye], axis=0)

    def __call__(self, x, encode, carry: Carry):
        n = x.shape[1]
        previous = carry.child is not None
        count = pairs(n, previous)
        joined = mx.concatenate([carry.child, x], axis=1) if carry.child is not None else x
        carry.child = joined[:, -1:] if joined.shape[1] % 2 else None
        before = carry.context
        if before is None:
            before = mx.zeros_like(x[:, :1])
        if count:
            z = joined[:, : 2 * count].reshape(1, count, -1) @ self.chunk.T
            changes = encode(z) - z
            carry.context = changes[:, -1:]
            contexts = mx.concatenate([before, changes], axis=1)
        else:
            contexts = before
        # The first child of a pair can only see the preceding completed parent.
        first, second = mx.split(self.expand, 2, axis=0)
        left = contexts @ first.T
        right = mx.concatenate([contexts[:, 1:], before], axis=1) @ second.T
        rows = mx.stack([left, right], axis=2).reshape(1, -1, x.shape[-1])
        start = int(previous)
        return x + rows[:, start : start + n]


BLOCK = 128
LOCAL = {**CONFIG, "model_type": "mlxl3_lfm_hierarchical_local_v1", "local_block": BLOCK}


def memory_rows(n: int, factor: int) -> int:
    """Compressed past plus an unfinished, exact local block.

    pre: 0 <= n <= 128000
    pre: factor == 2 or factor == 4
    post: 0 <= __return__ <= n
    post: (__return__ == n) == (n < 128)
    post: (__return__ - n % 128) * factor == n - n % 128
    """
    return n // BLOCK * (BLOCK // factor) + n % BLOCK


class Memory:
    """RoPE uses the original clock. K/V storage uses completed block lengths."""

    def __init__(self):
        self.offset = 0
        self.local = None
        self.kv = None

    @property
    def state(self):
        return ([] if self.kv is None else list(self.kv)) + (
            [] if self.local is None else [self.local]
        )

    @property
    def nbytes(self):
        return sum(x.nbytes for x in self.state)

    def update_and_fetch(self, k, v):
        if self.kv is not None:
            k = mx.concatenate([self.kv[0], k], axis=2)
            v = mx.concatenate([self.kv[1], v], axis=2)
        self.kv = (k, v)
        return self.kv


class History(nn.Module):
    """Learned concatenation chunkers. Decode each block from the compressed prefix."""

    def __init__(self, depth):
        super().__init__()
        self.projections = [mx.concatenate([mx.eye(WIDTH) * 0.5] * 2, axis=1) for _ in range(depth)]

    def __call__(self, x, attention, memory):
        rows = []
        start = 0
        while start < x.shape[1]:
            end = min(start + BLOCK - memory.offset % BLOCK, x.shape[1])
            block = x[:, start:end]
            mask: Any = "causal" if end - start > 1 else None
            rows.append(attention(block, mask, cache=memory))
            memory.local = (
                block if memory.local is None else mx.concatenate([memory.local, block], axis=1)
            )
            memory.offset += end - start
            if memory.offset % BLOCK == 0:
                z = memory.local
                for weight in self.projections:
                    z = z.reshape(1, -1, 2 * WIDTH) @ weight.T
                factor = 2 ** len(self.projections)
                k = attention.k_proj(z).reshape(1, -1, 8, 64)
                k = attention.k_layernorm(k).transpose(0, 2, 1, 3)
                # A summary lives at the last original position of its group.
                k = attention.rope(mx.repeat(k, factor, axis=2), offset=memory.offset - BLOCK)[
                    :, :, factor - 1 :: factor
                ]
                v = attention.v_proj(z).reshape(1, -1, 8, 64).transpose(0, 2, 1, 3)
                memory.kv = tuple(
                    mx.concatenate([old[:, :, :-BLOCK], new], axis=2)
                    for old, new in zip(memory.kv, (k, v), strict=True)
                )
                memory.local = None
            start = end
        return mx.concatenate(rows, axis=1) if len(rows) > 1 else rows[0]


class HierarchicalLFM(nn.Module):
    def __init__(self, local=False):
        from mlx_lm.models.lfm2 import Lfm2DecoderLayer, ModelArgs

        super().__init__()
        args = ModelArgs(
            model_type=str(CONFIG["model_type"]),
            vocab_size=VOCAB,
            hidden_size=WIDTH,
            num_hidden_layers=16,
            num_attention_heads=16,
            num_key_value_heads=8,
            max_position_embeddings=LIMIT,
            norm_eps=1e-5,
            conv_bias=False,
            conv_L_cache=3,
            block_dim=WIDTH,
            block_multiple_of=256,
            block_ffn_dim_multiplier=1.0,
            block_auto_adjust_ff_dim=True,
            block_ff_dim=6656,
            full_attn_idxs=[2, 5, 8, 10, 12, 14],
        )
        self.tokens = nn.Embedding(VOCAB, WIDTH)
        self.stem = [Lfm2DecoderLayer(args, i) for i in range(12)]
        self.encoder = [Lfm2DecoderLayer(args, i) for i in (12, 13)]
        split = Lfm2DecoderLayer(args, 14)
        self.global_norm = split.operator_norm
        self.global_attention = split.self_attn
        self.local_norm = split.ffn_norm
        self.local_ff = split.feed_forward
        self.decoder = Lfm2DecoderLayer(args, 15)
        self.norm = nn.RMSNorm(WIDTH, eps=1e-5)
        nn.quantize(self, group_size=64, bits=4)
        self.freeze()
        for part in (
            self.encoder[0].operator_norm,
            self.encoder[1].conv.conv,
            self.global_norm,
            self.local_norm,
            self.decoder.conv.conv,
            self.norm,
        ):
            part.unfreeze()
        self.local = local
        self.lower = History(1) if local else Scale(WIDTH)
        self.upper = History(2) if local else Scale(WIDTH)

    def front(self, ids, layers):
        x = self.tokens(ids)
        for i, block in enumerate(self.stem):
            mask: Any = "causal" if block.is_attention_layer and x.shape[1] > 1 else None
            x = block(x, mask, cache=layers[i])
        return x

    def back(self, x, state=None):
        layers: list[Any] = [None] * 16 if state is None else state.layers
        if self.local:
            if state is None or state.length == 0:
                layers[12], layers[14] = Memory(), Memory()
            a, b = self.encoder
            x = x + self.lower(a.operator_norm(x), a.self_attn, layers[12])
            x = b(x + a.feed_forward(a.ffn_norm(x)), cache=layers[13])
            x = x + self.upper(self.global_norm(x), self.global_attention, layers[14])
            x = x + self.local_ff(self.local_norm(x))
            return self.norm(self.decoder(x, cache=layers[15]))
        lower, upper = [Carry(), Carry()] if state is None else state.levels

        def coarse(z):
            mask: Any = "causal" if z.shape[1] > 1 else None
            return z + self.global_attention(self.global_norm(z), mask, cache=layers[14])

        def middle(z):
            mask: Any = "causal" if z.shape[1] > 1 else None
            z = self.encoder[0](z, mask, cache=layers[12])
            z = self.encoder[1](z, cache=layers[13])
            return self.upper(z, coarse, upper)

        x = self.lower(x, middle, lower)
        x = x + self.local_ff(self.local_norm(x))
        return self.norm(self.decoder(x, cache=layers[15]))

    def __call__(self, ids, state: State):
        if (
            ids.ndim != 2
            or ids.shape[0] != 1
            or ids.dtype not in (mx.int32, mx.uint32)
            or not 1 <= ids.shape[1] <= LIMIT - state.length
        ):
            raise ValueError("Expected one nonempty sequence within context")
        h = self.back(self.front(ids, state.layers), state)
        state.length += ids.shape[1]
        return h

    def project(self, h):
        return self.tokens.as_linear(h).astype(mx.float32)


def transplant(teacher, local=False):
    net = HierarchicalLFM(local)
    src = teacher.model
    last = src.layers[14]
    parts = {
        "tokens": src.embed_tokens,
        "stem": src.layers[:12],
        "encoder": src.layers[12:14],
        "global_norm": last.operator_norm,
        "global_attention": last.self_attn,
        "local_norm": last.ffn_norm,
        "local_ff": last.feed_forward,
        "decoder": src.layers[15],
        "norm": src.embedding_norm,
        "lower": net.lower,
        "upper": net.upper,
    }
    net.load_weights(weights(parts), strict=True)
    return net


def load(folder: Path):
    from mlx_lm.tokenizer_utils import load as load_tokenizer

    if (folder / "tokenizer").is_symlink() or (folder / "config.json").is_symlink():
        raise ValueError("Expected local config and tokenizer")
    info = json.loads((folder / "config.json").read_text())
    hashes = info.pop("sha256", None) if isinstance(info, dict) else None
    if info not in (CONFIG, LOCAL) or not isinstance(hashes, dict) or set(hashes) != set(FILES):
        raise ValueError("Unsupported architecture or incomplete model")
    for name in FILES:
        path = folder / name
        if path.is_symlink() or digest(path) != hashes[name]:
            raise ValueError(f"Invalid local file {name}")
    net = HierarchicalLFM(info == LOCAL)
    net.load_weights(str(folder / FILES[0]), strict=True)
    mx.eval(net.parameters())
    return net, load_tokenizer(folder / "tokenizer", {"local_files_only": True}, eos_token_ids=7)


def scores(net, ids, state):
    result = net.project(net(ids, state)[:, -1:])
    mx.eval(result, state.tensors())
    return result


def generate(folder: Path, prompt: str, limit: int):
    if not prompt.strip() or not 1 <= limit <= 2048:
        raise ValueError("Invalid prompt or token budget")
    model, tok = load(folder)
    tokens = tok.apply_chat_template(
        [{"role": "user", "content": prompt}], tokenize=True, add_generation_prompt=True
    )
    if not tokens or len(tokens) + limit > LIMIT or not all(0 <= t < VOCAB for t in tokens):
        raise ValueError("Invalid token sequence")
    state = State()
    output = []
    for _ in range(limit):
        result = scores(model, mx.array([tokens]), state)
        check(result)
        token = mx.argmax(result).item()
        if token == tok.eos_token_id:
            break
        output.append(token)
        tokens = [token]
    return tok.decode(output)


def check(x):
    if x.shape != (1, 1, VOCAB) or not mx.all(mx.isfinite(x)).item() or not mx.any(x != 0).item():
        raise ValueError("Invalid final logits")


def teacher_batch(teacher, ids):
    h = teacher.model.embed_tokens(ids)
    for i, layer in enumerate(teacher.layers):
        h = layer(h, "causal" if layer.is_attention_layer else None)
        if i == 11:
            stem = h
    target = teacher.model.embedding_norm(h)
    mx.eval(stem, target)
    return stem, target


def objective(net, stem, target):
    out = net.back(stem)

    def logp(x):
        # Four samples of each phase per 512-token window.
        raw = net.project(x.reshape(1, 4, 128, WIDTH)[:, :, 60:64].reshape(1, 16, WIDTH))
        return raw - mx.logsumexp(raw, axis=-1, keepdims=True)

    def normalized(x):
        return x * mx.rsqrt(mx.mean(x * x, axis=-1, keepdims=True) + 1e-6)

    p = logp(target)
    kl = mx.mean(mx.sum(mx.exp(p) * (p - logp(out)), axis=-1))
    return kl + mx.mean((normalized(out) - normalized(target)) ** 2)


def calibrate(net, teacher, tok, texts, report, steps):
    data = [tok.encode(p.read_text()[:100000], add_special_tokens=False) for p in texts]
    if min(map(len, data)) < 512 or len({tuple(seq) for seq in data}) != 6:
        raise ValueError("Need six distinct texts with at least 512 tokens each")
    rng = random.Random(731)

    def window(i):
        start = rng.randrange(len(data[i]) - 511)
        return mx.array([data[i][start : start + 512]])

    tests = [teacher_batch(teacher, window(4 + i % 2)) for i in range(8)]
    grad = nn.value_and_grad(net, objective)
    opt = optim.Adam(learning_rate=3e-6)
    best = math.inf
    saved: list[tuple[str, mx.array]] = []
    start = time.perf_counter()
    for i in range(steps + 1):
        if i % 64 == 0 or i == steps:
            validation = sum(objective(net, *test).item() for test in tests) / len(tests)
            if not math.isfinite(validation):
                raise ValueError("Nonfinite validation")
            report["validation"].append([i, validation])
            print(i, validation, flush=True)
            if validation < best:
                saved = weights(net.trainable_parameters())
                best = validation
                report["selected"] = i
        if i == steps:
            break
        value, g = grad(net, *teacher_batch(teacher, window(i % 4)))
        opt.update(net, g)
        mx.eval(value, net.trainable_parameters(), opt.state)
        if not math.isfinite(value.item()):
            raise ValueError("Nonfinite training")
    net.load_weights(saved, strict=False)
    report["training_seconds"] = time.perf_counter() - start
    if report["selected"] == 0:
        raise ValueError("No validation improvement")


def verify(net, reloaded, ids):
    from mlx_lm.models.cache import KVCache

    state = State()
    before = scores(net, ids, State())
    after = scores(reloaded, ids, state)
    check(before)
    check(after)
    if not mx.array_equal(before, after).item():
        raise ValueError("Saved logits changed")
    n = ids.shape[1]
    offsets = [c.offset for c in state.layers if isinstance(c, KVCache)]
    expected = [n] * 4
    if net.local:
        offsets.extend(state.layers[i].kv[0].shape[2] for i in [12, 14])
        expected.extend(memory_rows(n, factor) for factor in [2, 4])
    else:
        expected.extend([n // 2, n // 4])
    if offsets != expected:
        raise ValueError("Wrong hierarchical cache length")
    errors = []
    for _ in range(4):
        token = mx.argmax(after, axis=-1).astype(ids.dtype)
        ids = mx.concatenate([ids, token], axis=1)
        after = scores(reloaded, token, state)
        full = scores(reloaded, ids, State())
        check(full)
        check(after)
        rms = mx.sqrt(mx.mean((full - after) ** 2)).item()
        if (
            not isinstance(rms, float)
            or rms > 0.15
            or mx.argmax(full).item() != mx.argmax(after).item()
        ):
            raise ValueError(
                f"Continuation drift {rms}, {mx.argmax(full).item()} vs {mx.argmax(after).item()}"
            )
        errors.append(rms)
    return {"offsets": offsets, "replay_rms": errors}


def convert(source: Path, folder: Path, texts: list[Path], steps: int = 256, *, local=False):
    from mlx_lm import load as load_lfm

    if len(texts) != 6 or not 1 <= steps <= 4096:
        raise ValueError("Expected 4 training and 2 validation texts and 1..4096 steps")
    hashes = [digest(p) for p in texts]
    if len(set(hashes)) != 6:
        raise ValueError("Repeated calibration text")
    folder.mkdir(parents=True, exist_ok=False)
    report = {"status": "running", "steps": steps, "texts": hashes, "validation": [], "seed": 731}
    staging = folder / "pending"
    staging.mkdir()

    def save():
        tmp = folder / "report.tmp"
        tmp.write_text(json.dumps(report, indent=2, allow_nan=False))
        tmp.replace(folder / "report.json")

    save()
    try:
        # Only the conversion path uses the source LFM model class.
        SOURCE = "f17b51362f7aa11a8dffafa6f44c625d5d695b2f76122eed11525104810ae809"
        ORIGINAL = "9a8d76fffac255e7aeba7f154fd493e5b42c55b8bf150cc3478484adec6a98ed"
        TOKENIZER = "df1d8d5ec5d091b460562ffd545e4a5e91d17d4a0db7ebe733be34ed374377bd"
        for filename, sha in [
            ("model.safetensors", SOURCE),
            ("config.json", ORIGINAL),
            ("tokenizer.json", TOKENIZER),
        ]:
            if digest(source / filename) != sha:
                raise ValueError(f"Unexpected source {filename}")
        report["source"] = SOURCE
        mx.random.seed(731)
        teacher, tok = load_lfm(str(source))[:2]
        teacher.freeze()
        net = transplant(teacher, local)
        original = dict(weights(net.trainable_parameters()))
        calibrate(net, teacher, tok, texts, report, steps)
        changed = [
            k
            for k, v in weights(net.trainable_parameters())
            if not mx.array_equal(original[k], v).item()
        ]
        if set(changed) != set(original):
            raise ValueError("Unchanged trained tensor")
        report["changed"] = changed
        net.save_weights(str(staging / FILES[0]))
        (staging / "tokenizer").mkdir()
        for name in FILES[1:]:
            shutil.copyfile(source / Path(name).name, staging / name)
        manifest = dict(
            LOCAL if local else CONFIG, sha256={name: digest(staging / name) for name in FILES}
        )
        (staging / "config.json").write_text(json.dumps(manifest, indent=2))
        restored, rtok = load(staging)
        text = texts[-1].read_text()[:5000]
        if rtok.encode(text) != tok.encode(text):
            raise ValueError("Tokenizer mismatch")
        report["oracle"] = verify(net, restored, mx.array([tok.encode(text)[:509]]))
        if digest(source / FILES[0]) != SOURCE:
            raise ValueError("Source changed")
        for name in (FILES[0], "tokenizer"):
            (staging / name).rename(folder / name)
        (staging / "config.json").rename(folder / "config.json")
        staging.rmdir()
        report.update(
            status="complete", sha256=manifest["sha256"], peak_mlx_bytes=mx.get_peak_memory()
        )
    except BaseException as e:
        report.update(status="failed", error=repr(e))
        raise
    finally:
        save()
    return report


if __name__ == "__main__":
    mx.set_cache_limit(384 * 1024**2)
    cli = argparse.ArgumentParser(description=__doc__)
    commands = cli.add_subparsers(dest="command", required=True)
    conversion = commands.add_parser("convert")
    conversion.add_argument(
        "--local",
        action="store_true",
        help="Keep a detailed causal decoder inside 128-token blocks",
    )
    conversion.add_argument("source", type=Path)
    conversion.add_argument("output", type=Path)
    conversion.add_argument("texts", type=Path, nargs=6)
    ask = commands.add_parser("ask")
    ask.add_argument("model", type=Path)
    ask.add_argument("prompt", type=Path)
    ask.add_argument("--limit", type=int, default=32)
    args = cli.parse_args()
    if args.command == "convert":
        convert(args.source, args.output, args.texts, local=args.local)
    else:
        print(generate(args.model, args.prompt.read_text(), args.limit))
