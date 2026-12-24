#!/usr/bin/env python3
"""Crosscheck a compiled Trellis decoder against the tiny reference model.

Usage:
    python3 tools/crosscheck.py <path-to-decoder-binary>

The script uses only the Python standard library and reuses reference.py. It
does not modify any fixture. It runs the binary on the fixture model and on a
deterministically perturbed synthetic model created in a temporary directory.
"""

import json
import math
import re
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import reference as ref  # noqa: E402

TOLERANCE = 1e-4
MIN_GREEDY_MARGIN = 5e-4
PROCESS_TIMEOUT_S = 60

INT_RE = re.compile(r"^[0-9]+$")
FLOAT_RE = re.compile(r"^[+-]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][+-]?[0-9]+)?$")

# Prompts cover single-token 0, single-token 31, repeated IDs, a 10+ token
# sequence, and the fixture prompt. Generate counts cover 0, 5, 7 (and 8).
PROMPT_CASES = [
    ([1, 5, 9, 2, 7], 0),
    ([0], 0),
    ([31], 5),
    ([7, 7, 7, 7, 7], 5),
    ([3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5], 7),
    ([0, 31, 0, 31, 0, 31], 7),
    ([1, 5, 9, 2, 7], 5),
    ([1, 5, 9, 2, 7], 8),
]


def fail(message):
    print(f"FAIL: {message}", file=sys.stderr)
    raise SystemExit(1)


def parse_uint(token, context):
    if not INT_RE.match(token):
        fail(f"{context}: expected non-negative integer, got {token!r}")
    return int(token)


def parse_float(token, context):
    if not FLOAT_RE.match(token):
        fail(f"{context}: malformed float {token!r}")
    value = float(token)
    if not math.isfinite(value):
        fail(f"{context}: non-finite float {token!r}")
    return value


def parse_output(text, prompt_len, generate_count):
    """Strictly parse PROMPT/LOGITS/GENERATED output lines."""
    prompt_ids = None
    generated_ids = None
    logits_rows = {}

    lines = text.splitlines()
    if not lines:
        fail("decoder produced empty stdout")

    for line_no, line in enumerate(lines, 1):
        if line == "" or line.strip() == "":
            fail(f"line {line_no}: blank output line is not allowed")
        parts = line.split()
        kind = parts[0]
        context = f"line {line_no} ({kind})"

        if kind == "PROMPT":
            if prompt_ids is not None:
                fail(f"{context}: duplicate PROMPT line")
            if len(parts) < 2:
                fail(f"{context}: missing token count")
            count = parse_uint(parts[1], f"{context} count")
            ids = [parse_uint(tok, f"{context} id") for tok in parts[2:]]
            if count != len(ids):
                fail(f"{context}: declared count {count} but got {len(ids)} ids")
            if count != prompt_len:
                fail(f"{context}: expected {prompt_len} prompt ids, got {count}")
            for idx, tok in enumerate(ids):
                if tok >= ref.VOCAB:
                    fail(f"{context}: prompt id {tok} at index {idx} outside [0, {ref.VOCAB})")
            prompt_ids = ids

        elif kind == "LOGITS":
            if len(parts) < 3:
                fail(f"{context}: expected position and value count")
            pos = parse_uint(parts[1], f"{context} position")
            count = parse_uint(parts[2], f"{context} count")
            if pos >= prompt_len:
                fail(f"{context}: position {pos} outside prompt length {prompt_len}")
            if pos in logits_rows:
                fail(f"{context}: duplicate LOGITS row for position {pos}")
            if count != ref.VOCAB:
                fail(f"{context}: expected {ref.VOCAB} logits, got declared count {count}")
            tokens = parts[3:]
            if len(tokens) != count:
                fail(f"{context}: declared count {count} but got {len(tokens)} values")
            values = [parse_float(tok, f"{context} value {i}") for i, tok in enumerate(tokens)]
            if len(values) != ref.VOCAB:
                fail(f"{context}: expected {ref.VOCAB} logits, got {len(values)}")
            logits_rows[pos] = values

        elif kind == "GENERATED":
            if generated_ids is not None:
                fail(f"{context}: duplicate GENERATED line")
            if len(parts) < 2:
                fail(f"{context}: missing token count")
            count = parse_uint(parts[1], f"{context} count")
            ids = [parse_uint(tok, f"{context} id") for tok in parts[2:]]
            if count != len(ids):
                fail(f"{context}: declared count {count} but got {len(ids)} ids")
            if count != generate_count:
                fail(f"{context}: expected {generate_count} generated ids, got {count}")
            for idx, tok in enumerate(ids):
                if tok >= ref.VOCAB:
                    fail(f"{context}: generated id {tok} at index {idx} outside [0, {ref.VOCAB})")
            generated_ids = ids

        else:
            fail(f"line {line_no}: unexpected output line {line!r}")

    if prompt_ids is None:
        fail("missing PROMPT line in decoder output")
    if generated_ids is None:
        fail("missing GENERATED line in decoder output")
    if len(logits_rows) != prompt_len:
        missing = [p for p in range(prompt_len) if p not in logits_rows]
        fail(f"missing LOGITS rows for positions {missing} (expected {prompt_len} rows)")
    if sorted(logits_rows) != list(range(prompt_len)):
        fail(f"LOGITS positions are not contiguous from 0: {sorted(logits_rows)}")

    logits = [logits_rows[pos] for pos in range(prompt_len)]
    return prompt_ids, logits, generated_ids


def compute_expected(weights, prompt, generate_count):
    """Compute prompt logits and greedy generations from a weight dict."""
    seq = list(prompt)
    logits = ref.forward(seq, weights)
    prompt_logits = [list(row) for row in logits]
    generated = []
    margins = []
    for _ in range(generate_count):
        next_id, margin = ref.argmax_with_margin(logits[-1])
        if not math.isfinite(margin) or margin < MIN_GREEDY_MARGIN:
            fail(f"internal reference greedy margin too small: {margin!r}")
        margins.append(margin)
        generated.append(next_id)
        seq.append(next_id)
        logits = ref.forward(seq, weights)
    for t, row in enumerate(prompt_logits):
        for j, value in enumerate(row):
            if not math.isfinite(value):
                fail(f"internal reference non-finite logit at position {t}, token {j}")
    return prompt_logits, generated, margins


def run_decoder(binary, model_path, prompt, generate_count):
    prompt_arg = ",".join(str(v) for v in prompt)
    cmd = [str(binary), str(model_path), "--prompt", prompt_arg, "--generate", str(generate_count)]
    try:
        proc = subprocess.run(
            cmd,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            timeout=PROCESS_TIMEOUT_S,
        )
    except OSError as exc:
        fail(f"could not run decoder {binary!r}: {exc}")
    except subprocess.TimeoutExpired:
        fail(f"decoder timed out after {PROCESS_TIMEOUT_S}s for prompt {prompt_arg}")

    try:
        stdout = proc.stdout.decode("utf-8")
    except UnicodeDecodeError as exc:
        fail(f"decoder stdout is not valid UTF-8: {exc}")
    stderr = proc.stderr.decode("utf-8", errors="replace")

    if proc.returncode != 0:
        fail(
            f"decoder exited {proc.returncode} for model={model_path} "
            f"prompt={prompt_arg} generate={generate_count}; stderr: {stderr.strip()!r}"
        )
    return stdout


def check_case(binary, model_path, weights, prompt, generate_count, tag):
    expected_logits, expected_generated, _ = compute_expected(
        weights, prompt, generate_count
    )
    stdout = run_decoder(binary, model_path, prompt, generate_count)
    got_prompt, got_logits, got_generated = parse_output(
        stdout, len(prompt), generate_count
    )

    if got_prompt != list(prompt):
        fail(f"{tag}: prompt echo mismatch: got {got_prompt}, expected {list(prompt)}")
    if len(got_logits) != len(prompt):
        fail(f"{tag}: expected {len(prompt)} LOGITS rows, got {len(got_logits)}")

    max_diff = 0.0
    worst = None
    for t, (row, exp_row) in enumerate(zip(got_logits, expected_logits)):
        if len(row) != ref.VOCAB or len(exp_row) != ref.VOCAB:
            fail(f"{tag}: LOGITS row {t} has wrong dimension")
        for j, (value, expected) in enumerate(zip(row, exp_row)):
            if not math.isfinite(value):
                fail(f"{tag}: non-finite logit at position {t}, token {j}: {value!r}")
            diff = abs(value - expected)
            if diff > max_diff:
                max_diff = diff
                worst = (t, j, value, expected)
    if max_diff > TOLERANCE:
        t, j, value, expected = worst
        fail(
            f"{tag}: logits exceed tolerance at position {t}, token {j}: "
            f"got {value!r}, expected {expected!r}, diff {max_diff:.9g} > {TOLERANCE}"
        )

    if got_generated != expected_generated:
        fail(
            f"{tag}: generated IDs mismatch: got {got_generated}, "
            f"expected {expected_generated}"
        )
    return max_diff


def make_alternate_weights(base_weights):
    """Deterministically perturb several important weights to a new model."""
    alt = {name: list(vals) for name, vals in base_weights.items()}
    scales = [
        ("wq", 1.15),
        ("wk", 0.85),
        ("wv", 1.20),
        ("wo", 0.90),
        ("gate", 1.25),
        ("up", 0.80),
        ("down", 1.15),
        ("lm_head", 0.92),
    ]
    for name, scale in scales:
        alt[name] = [ref.f32(value * scale) for value in alt[name]]

    for row in (0, 1, 7, 16, 31):
        delta = 0.12 if row in (0, 31) else -0.08
        for j in range(ref.DIM):
            idx = row * ref.DIM + j
            alt["embedding"][idx] = ref.f32(alt["embedding"][idx] + delta)

    for name in ("attn_norm", "ffn_norm", "final_norm"):
        alt[name] = [
            ref.f32(value + (0.03 if i % 2 == 0 else -0.015))
            for i, value in enumerate(alt[name])
        ]
    return alt


def check_fixture_reference(specs, base_weights):
    """Sanity-check reference outputs without touching fixture files."""
    fixture_path = ref.FIXTURES / "tiny.safetensors"
    json_path = ref.FIXTURES / "reference.json"
    if not fixture_path.is_file():
        fail(f"missing fixture model: {fixture_path}")
    if not json_path.is_file():
        fail(f"missing reference JSON: {json_path}")

    disk_bytes = fixture_path.read_bytes()
    expected_bytes = ref.pack_safetensors(specs, base_weights)
    if disk_bytes != expected_bytes:
        fail(f"{fixture_path} does not match deterministic reference weights")
    _, parsed = ref.parse_safetensors(disk_bytes)
    if parsed != base_weights:
        fail(f"{fixture_path} weights do not match reference.make_weights()")

    reference_json = json.loads(json_path.read_text(encoding="utf-8"))
    expected_logits, expected_generated, _ = compute_expected(
        base_weights, ref.PROMPT, ref.N_GENERATE
    )
    if reference_json.get("prompt") != list(ref.PROMPT):
        fail(f"{json_path}: prompt does not match reference.PROMPT")
    if reference_json.get("generated") != expected_generated:
        fail(f"{json_path}: generated does not match reference computation")
    if reference_json.get("logits") != expected_logits:
        fail(f"{json_path}: logits do not match reference computation")


def check_alternate_diff(base_weights, alt_weights):
    """Confirm the perturbed model's expected outputs actually changed."""
    base_logits, base_gen, _ = compute_expected(
        base_weights, ref.PROMPT, ref.N_GENERATE
    )
    alt_logits, alt_gen, _ = compute_expected(
        alt_weights, ref.PROMPT, ref.N_GENERATE
    )
    max_diff = max(
        abs(a - b)
        for base_row, alt_row in zip(base_logits, alt_logits)
        for a, b in zip(base_row, alt_row)
    )
    if max_diff < 1e-2:
        fail(
            f"alternate model produced nearly identical expected logits "
            f"(max diff {max_diff:.9g}); perturbation ineffective"
        )
    if alt_gen == base_gen:
        fail("alternate model did not change expected greedy output for fixture prompt")
    return max_diff


def main():
    if len(sys.argv) != 2:
        fail("usage: crosscheck.py <path-to-decoder-binary>")
    binary = sys.argv[1]

    specs, base_weights = ref.make_weights()
    check_fixture_reference(specs, base_weights)

    fixture_model = ref.FIXTURES / "tiny.safetensors"
    alt_weights = make_alternate_weights(base_weights)
    alt_blob = ref.pack_safetensors(specs, alt_weights)
    if alt_blob == ref.pack_safetensors(specs, base_weights):
        fail("alternate model bytes are identical to base model")
    _, parsed_alt = ref.parse_safetensors(alt_blob)
    if parsed_alt != alt_weights:
        fail("alternate model failed safetensors round-trip")
    alt_diff = check_alternate_diff(base_weights, parsed_alt)

    passed = 0
    with tempfile.TemporaryDirectory(prefix="trellis-crosscheck-") as tmp:
        tmp_dir = Path(tmp)
        alt_model = tmp_dir / "alternate.safetensors"
        alt_model.write_bytes(alt_blob)

        # Base model against every prompt/generate combination.
        for prompt, generate_count in PROMPT_CASES:
            tag = f"base prompt={prompt} generate={generate_count}"
            max_diff = check_case(
                binary, fixture_model, base_weights, prompt, generate_count, tag
            )
            passed += 1
            print(f"PASS {tag} max_abs_diff={max_diff:.3e}")

        # Perturbed model against the same combinations.
        for prompt, generate_count in PROMPT_CASES:
            tag = f"alternate prompt={prompt} generate={generate_count}"
            max_diff = check_case(
                binary, alt_model, parsed_alt, prompt, generate_count, tag
            )
            passed += 1
            print(f"PASS {tag} max_abs_diff={max_diff:.3e}")

        # Missing model path must cause a nonzero exit, not silent success.
        missing_model = tmp_dir / "does-not-exist.safetensors"
        cmd = [
            str(binary),
            str(missing_model),
            "--prompt",
            "0",
            "--generate",
            "0",
        ]
        try:
            proc = subprocess.run(
                cmd,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                timeout=PROCESS_TIMEOUT_S,
            )
        except OSError as exc:
            fail(f"could not run decoder for missing-model check: {exc}")
        except subprocess.TimeoutExpired:
            fail("decoder timed out on missing-model error-path check")
        if proc.returncode == 0:
            fail("decoder exited 0 for a missing model path; expected nonzero exit")
        print(f"PASS missing-model error path exited {proc.returncode}")

    print(
        f"PASS: {passed} decoder runs matched reference within {TOLERANCE} "
        f"(plus alternate model diff max={alt_diff:.3f} and nonzero error path)"
    )


if __name__ == "__main__":
    main()
