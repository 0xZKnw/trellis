#!/usr/bin/env python3
"""Deterministic reference for the tiny dense decoder fixture.

Uses only the Python standard library. Generates:
  engine/reference/fixtures/tiny.safetensors  (raw little-endian F32 safetensors weights)
  engine/reference/fixtures/reference.json    (prompt, generated, prompt logits)
  engine/reference/fixtures/reference.blood.txt (plain Blood constants for integration)

Architecture (one pre-norm Llama-like block):
  vocab=32, dim=16, head_dim=4, q_heads=4, kv_heads=2, ffn=24,
  rms_eps=1e-5, rope interleaved adjacent pairs, theta=10000,
  absolute zero-based positions, GQA q heads [0,1]->kv 0, [2,3]->kv 1,
  causal scaled dot-product 1/sqrt(4), residual + RMSNorm + SwiGLU +
  residual + RMSNorm + untied lm_head, no biases.

Weights are seeded and rounded to float32; arithmetic is performed in
Python double precision from those float32 values.
"""

import json
import math
import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FIXTURES = ROOT / "engine/reference/fixtures"

VOCAB = 32
DIM = 16
HEAD_DIM = 4
Q_HEADS = 4
KV_HEADS = 2
FFN = 24
RMS_EPS = 1e-5
ROPE_THETA = 10000.0
PROMPT = [1, 5, 9, 2, 7]
N_GENERATE = 8
SEED = 0xB100D_5EF3  # 64-bit deterministic seed


class SplitMix64:
    """Tiny version-independent deterministic PRNG."""

    def __init__(self, seed):
        self.state = seed & 0xFFFFFFFFFFFFFFFF

    def next_u64(self):
        self.state = (self.state + 0x9E3779B97F4A7C15) & 0xFFFFFFFFFFFFFFFF
        z = self.state
        z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & 0xFFFFFFFFFFFFFFFF
        z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & 0xFFFFFFFFFFFFFFFF
        return z ^ (z >> 31)

    def uniform(self, lo, hi):
        # 53 random bits -> [0, 1)
        u = (self.next_u64() >> 11) / float(1 << 53)
        return lo + (hi - lo) * u


def f32(x):
    """Round a Python float to IEEE-754 binary32 and return as float."""
    return struct.unpack("<f", struct.pack("<f", x))[0]


def make_weights():
    rng = SplitMix64(SEED)
    specs = [
        ("embedding", (VOCAB, DIM), False),
        ("attn_norm", (DIM,), True),
        ("wq", (DIM, DIM), False),
        ("wk", (DIM, DIM // 2), False),
        ("wv", (DIM, DIM // 2), False),
        ("wo", (DIM, DIM), False),
        ("ffn_norm", (DIM,), True),
        ("gate", (DIM, FFN), False),
        ("up", (DIM, FFN), False),
        ("down", (FFN, DIM), False),
        ("final_norm", (DIM,), True),
        ("lm_head", (DIM, VOCAB), False),
    ]
    weights = {}
    for name, shape, is_norm in specs:
        count = 1
        for d in shape:
            count *= d
        if is_norm:
            vals = [f32(1.0 + rng.uniform(-0.05, 0.05)) for _ in range(count)]
        else:
            vals = [f32(rng.uniform(-0.25, 0.25)) for _ in range(count)]
        weights[name] = vals
    return specs, weights


def pack_safetensors(specs, weights):
    header = {}
    chunks = []
    offset = 0
    for name, shape, _ in specs:
        vals = weights[name]
        data = struct.pack("<%df" % len(vals), *vals)
        header[name] = {
            "dtype": "F32",
            "shape": list(shape),
            "data_offsets": [offset, offset + len(data)],
        }
        chunks.append(data)
        offset += len(data)
    header["__metadata__"] = {
        "format": "blood-trellis-tiny-decoder-reference",
        "seed": str(SEED),
    }
    header_bytes = json.dumps(header, separators=(",", ":"), sort_keys=True).encode("utf-8")
    # safetensors header should be 8-byte aligned; pad with spaces (valid JSON).
    pad = (-len(header_bytes)) % 8
    header_bytes += b" " * pad
    return struct.pack("<Q", len(header_bytes)) + header_bytes + b"".join(chunks)


def parse_safetensors(blob):
    if len(blob) < 8:
        raise ValueError("safetensors too short")
    (header_len,) = struct.unpack("<Q", blob[:8])
    header = json.loads(blob[8:8 + header_len].decode("utf-8"))
    data = blob[8 + header_len:]
    tensors = {}
    for name, info in header.items():
        if name == "__metadata__":
            continue
        start, end = info["data_offsets"]
        if info["dtype"] != "F32":
            raise ValueError("unexpected dtype")
        if not (0 <= start <= end <= len(data)) or (end - start) != 4 * _prod(info["shape"]):
            raise ValueError("bad tensor offsets for %s" % name)
        vals = list(struct.unpack("<%df" % ((end - start) // 4), data[start:end]))
        tensors[name] = vals
    return header, tensors


def _prod(shape):
    n = 1
    for d in shape:
        n *= d
    return n


def _ordered_sum(values):
    # The fixture records left-to-right binary64 additions. Python 3.12+
    # uses compensated summation for floats in sum(), changing some logits.
    total = 0.0
    for value in values:
        total += value
    return total


def rms_norm(x, w):
    ms = _ordered_sum(v * v for v in x) / len(x)
    inv = 1.0 / math.sqrt(ms + RMS_EPS)
    return [v * inv * w[i] for i, v in enumerate(x)]


def linear(x, w, in_dim, out_dim):
    # Linear = x @ W, W row-major [in_dim, out_dim].
    out = [0.0] * out_dim
    for i in range(in_dim):
        xi = x[i]
        if xi == 0.0:
            continue
        row = i * out_dim
        for o in range(out_dim):
            out[o] += xi * w[row + o]
    return out


def rope_inplace(vec, n_heads, pos):
    # Interleaved adjacent pairs per head: (0,1), (2,3), ...
    half = HEAD_DIM // 2
    for h in range(n_heads):
        base = h * HEAD_DIM
        for j in range(half):
            freq = 1.0 / (ROPE_THETA ** ((2.0 * j) / HEAD_DIM))
            angle = pos * freq
            c = math.cos(angle)
            s = math.sin(angle)
            a = vec[base + 2 * j]
            b = vec[base + 2 * j + 1]
            vec[base + 2 * j] = a * c - b * s
            vec[base + 2 * j + 1] = a * s + b * c


def forward(token_ids, W):
    T = len(token_ids)
    x = [W["embedding"][tok * DIM:(tok + 1) * DIM] for tok in token_ids]

    # Pre-attention RMSNorm
    normed = [rms_norm(x[t], W["attn_norm"]) for t in range(T)]

    qs = []
    ks = []
    vs = []
    for t in range(T):
        q = linear(normed[t], W["wq"], DIM, Q_HEADS * HEAD_DIM)
        k = linear(normed[t], W["wk"], DIM, KV_HEADS * HEAD_DIM)
        v = linear(normed[t], W["wv"], DIM, KV_HEADS * HEAD_DIM)
        rope_inplace(q, Q_HEADS, t)
        rope_inplace(k, KV_HEADS, t)
        qs.append(q)
        ks.append(k)
        vs.append(v)

    attn_out = [[0.0] * DIM for _ in range(T)]
    scale = 1.0 / math.sqrt(HEAD_DIM)
    for t in range(T):
        for h in range(Q_HEADS):
            kvh = h // 2  # q heads 0,1 -> kv 0; q heads 2,3 -> kv 1
            qoff = h * HEAD_DIM
            koff = kvh * HEAD_DIM
            scores = []
            for s in range(t + 1):  # causal
                dot = 0.0
                for d in range(HEAD_DIM):
                    dot += qs[t][qoff + d] * ks[s][koff + d]
                scores.append(dot * scale)
            m = max(scores)
            exps = [math.exp(v - m) for v in scores]
            denom = _ordered_sum(exps)
            probs = [e / denom for e in exps]
            for s in range(t + 1):
                p = probs[s]
                for d in range(HEAD_DIM):
                    attn_out[t][qoff + d] += p * vs[s][koff + d]

    # Residual + post-attention RMSNorm + SwiGLU FFN + residual + final norm + lm_head
    logits_all = []
    for t in range(T):
        proj = linear(attn_out[t], W["wo"], DIM, DIM)
        h1 = [x[t][i] + proj[i] for i in range(DIM)]
        ffn_in = rms_norm(h1, W["ffn_norm"])
        gate = linear(ffn_in, W["gate"], DIM, FFN)
        up = linear(ffn_in, W["up"], DIM, FFN)
        act = [gate[i] / (1.0 + math.exp(-gate[i])) * up[i] for i in range(FFN)]
        down = linear(act, W["down"], FFN, DIM)
        h2 = [h1[i] + down[i] for i in range(DIM)]
        final = rms_norm(h2, W["final_norm"])
        logits_all.append(linear(final, W["lm_head"], DIM, VOCAB))
    return logits_all


def argmax_with_margin(row):
    best_i = 0
    best = row[0]
    for i in range(1, len(row)):
        if row[i] > best:
            best = row[i]
            best_i = i
    second = max(row[i] for i in range(len(row)) if i != best_i)
    return best_i, best - second


def compute_reference(W):
    prompt_logits = forward(PROMPT, W)
    seq = list(PROMPT)
    generated = []
    greedy_margins = []
    for _ in range(N_GENERATE):
        logits = forward(seq, W)
        next_id, margin = argmax_with_margin(logits[-1])
        greedy_margins.append(margin)
        generated.append(next_id)
        seq.append(next_id)
    return prompt_logits, generated, greedy_margins


def check_reference(W, prompt_logits, generated, greedy_margins):
    # Basic shape / finiteness checks.
    assert len(prompt_logits) == len(PROMPT)
    assert all(len(row) == VOCAB for row in prompt_logits)
    assert len(generated) == N_GENERATE
    assert all(isinstance(t, int) and 0 <= t < VOCAB for t in generated)
    flat = [v for row in prompt_logits for v in row]
    assert all(math.isfinite(v) for v in flat), "non-finite prompt logits"
    assert all(math.isfinite(m) for m in greedy_margins), "non-finite margin"

    # Weights are finite and nondegenerate.
    for name, vals in W.items():
        assert all(math.isfinite(v) for v in vals), "non-finite weight %s" % name

    # Nontrivial output margins.
    assert max(abs(v) for v in flat) > 0.5, "logits too small"
    mean = sum(flat) / len(flat)
    std = math.sqrt(sum((v - mean) ** 2 for v in flat) / len(flat))
    assert std > 0.1, "logit spread too small: %r" % std
    # Prompt positions should not all collapse to identical rows.
    for t in range(1, len(PROMPT)):
        diff = max(abs(prompt_logits[t][i] - prompt_logits[0][i]) for i in range(VOCAB))
        assert diff > 1e-2, "logit rows collapsed at position %d" % t
    # Greedy decisions should not be numeric ties.
    assert all(m > 1e-3 for m in greedy_margins), "greedy margin too small: %r" % greedy_margins
    # Generated tokens should not be a constant run.
    assert len(set(generated)) >= 2, "degenerate generated sequence: %r" % generated
    # Sanity bounds to catch accidental blow-ups.
    assert max(abs(v) for v in flat) < 100.0, "logits exploded"


def format_f32_array(name, values, per_line=8):
    lines = ["const %s: [f32; %d] = [" % (name, len(values))]
    for i in range(0, len(values), per_line):
        chunk = ", ".join("%.9g" % v for v in values[i:i + per_line])
        comma = "," if i + per_line < len(values) else ""
        lines.append("    %s%s" % (chunk, comma))
    lines.append("]")
    return "\n".join(lines)


def format_u32_array(name, values, per_line=8):
    lines = ["const %s: [u32; %d] = [" % (name, len(values))]
    for i in range(0, len(values), per_line):
        chunk = ", ".join(str(v) for v in values[i:i + per_line])
        comma = "," if i + per_line < len(values) else ""
        lines.append("    %s%s" % (chunk, comma))
    lines.append("]")
    return "\n".join(lines)


def main():
    FIXTURES.mkdir(parents=True, exist_ok=True)
    specs, weights = make_weights()

    # --- weights fixture ---
    st_blob = pack_safetensors(specs, weights)
    st_path = FIXTURES / "tiny.safetensors"
    st_path.write_bytes(st_blob)

    # Round-trip parse to verify the written safetensors file.
    header, parsed = parse_safetensors(st_path.read_bytes())
    assert set(parsed) == {name for name, _, _ in specs}
    for name, shape, _ in specs:
        assert header[name]["dtype"] == "F32"
        assert header[name]["shape"] == list(shape)
        assert len(parsed[name]) == _prod(shape)
        assert parsed[name] == weights[name]

    # --- reference computation ---
    prompt_logits, generated, greedy_margins = compute_reference(parsed)
    check_reference(parsed, prompt_logits, generated, greedy_margins)

    ref = {
        "prompt": list(PROMPT),
        "generated": generated,
        "logits": prompt_logits,
    }
    json_path = FIXTURES / "reference.json"
    json_path.write_text(json.dumps(ref, indent=2, allow_nan=False) + "\n", encoding="utf-8")

    # Verify JSON round-trip determinism.
    reloaded = json.loads(json_path.read_text(encoding="utf-8"))
    assert reloaded == ref

    # --- plain Blood constants fixture ---
    flat_logits = [v for row in prompt_logits for v in row]
    blood_lines = [
        "// Generated by tools/reference/reference.py -- do not edit by hand.",
        "// Vocab=32, dim=16, head_dim=4, q_heads=4, kv_heads=2, ffn=24.",
        "// EXPECTED is prompt logits [5][32] flattened row-major (position t * 32 + vocab id).",
        format_f32_array("EXPECTED", flat_logits, per_line=8),
        "",
        format_u32_array("GENERATED", generated, per_line=8),
        "",
        format_u32_array("PROMPT", PROMPT, per_line=8),
        "",
    ]
    (FIXTURES / "reference.blood.txt").write_text("\n".join(blood_lines), encoding="utf-8")

    print("wrote %s (%d bytes)" % (st_path, len(st_blob)))
    print("wrote %s" % json_path)
    print("wrote %s" % (FIXTURES / "reference.blood.txt"))
    print("prompt:", PROMPT)
    print("generated:", generated)
    print("greedy margins:", ["%.6f" % m for m in greedy_margins])
    flat = flat_logits
    print(
        "logits max_abs=%.6f std=%.6f"
        % (
            max(abs(v) for v in flat),
            math.sqrt(sum((v - sum(flat) / len(flat)) ** 2 for v in flat) / len(flat)),
        )
    )


if __name__ == "__main__":
    main()
