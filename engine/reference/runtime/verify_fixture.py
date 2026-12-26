#!/usr/bin/env python3
"""Run the Blood decoder executable and compare its output to the fixture reference."""

import json
import math
import os
import struct
import subprocess
import sys
import tempfile


def fail(message):
    print(f"FAIL: {message}", file=sys.stderr)
    raise SystemExit(1)


def parse_output(text):
    prompt = None
    logits_rows = {}
    generated = None
    for raw in text.splitlines():
        line = raw.strip()
        if not line:
            continue
        parts = line.split()
        kind = parts[0]
        try:
            if kind == "PROMPT":
                count = int(parts[1])
                ids = [int(v) for v in parts[2:]]
                if len(ids) != count:
                    fail(f"PROMPT count {count} does not match {len(ids)} ids")
                prompt = ids
            elif kind == "LOGITS":
                pos = int(parts[1])
                count = int(parts[2])
                values = [float(v) for v in parts[3:]]
                if len(values) != count:
                    fail(f"LOGITS position {pos} count {count} does not match {len(values)} values")
                if pos in logits_rows:
                    fail(f"duplicate LOGITS row {pos}")
                logits_rows[pos] = values
            elif kind == "GENERATED":
                count = int(parts[1])
                ids = [int(v) for v in parts[2:]]
                if len(ids) != count:
                    fail(f"GENERATED count {count} does not match {len(ids)} ids")
                generated = ids
            else:
                fail(f"unexpected output line: {line!r}")
        except (IndexError, ValueError) as exc:
            fail(f"malformed output line {line!r}: {exc}")
    if prompt is None or generated is None or not logits_rows:
        fail("missing PROMPT, LOGITS, or GENERATED lines in decoder output")
    positions = sorted(logits_rows)
    if positions != list(range(len(positions))):
        fail(f"LOGITS positions are not contiguous from 0: {positions}")
    logits = [logits_rows[pos] for pos in positions]
    return prompt, logits, generated


def run_expect_clean_error(cmd, label, expected_text):
    try:
        proc = subprocess.run(cmd, capture_output=True, text=True, timeout=30)
    except subprocess.TimeoutExpired:
        fail(f"{label}: decoder did not reject input promptly")
    if proc.returncode < 0:
        fail(f"{label}: decoder terminated by signal {-proc.returncode}")
    if proc.returncode == 0:
        fail(f"{label}: expected nonzero exit, got 0")
    if proc.returncode != 1:
        fail(
            f"{label}: expected clean error exit 1, got {proc.returncode}\n"
            f"stdout:\n{proc.stdout}\nstderr:\n{proc.stderr}"
        )
    combined = (proc.stdout + proc.stderr).lower()
    for marker in ("blood trap", "panic", "abort", "trap"):
        if marker in combined:
            fail(f"{label}: decoder reported {marker!r} instead of a clean error: {combined!r}")
    if expected_text.lower() not in combined:
        fail(f"{label}: expected {expected_text!r} in error output, got:\n{proc.stderr}")

    print(f"PASS: CLI regression {label}: exit={proc.returncode} ({proc.stderr.strip()})")


def check_cli_regressions(decoder, model, prompt_arg):
    run_expect_clean_error(
        [decoder, model, "--prompt", prompt_arg, "--generate", str(2**64 - 1)],
        "--generate u64::MAX",
        "exceeds maximum",
    )

    with open(model, "rb") as f:
        blob = bytearray(f.read())
    if len(blob) < 8:
        fail("fixture model is too short to corrupt")
    (header_len,) = struct.unpack("<Q", blob[:8])
    header = json.loads(bytes(blob[8 : 8 + header_len]).decode("utf-8"))
    data_start = 8 + header_len
    embedding = header["embedding"]
    offset, end = embedding["data_offsets"]
    if end - offset < 4 or data_start + offset + 4 > len(blob):
        fail("fixture embedding offset is invalid")
    blob[data_start + offset : data_start + offset + 4] = struct.pack("<I", 0x7F800000)

    fd, bad_path = tempfile.mkstemp(prefix="trellis-nonfinite-", suffix=".safetensors")
    try:
        with os.fdopen(fd, "wb") as f:
            f.write(blob)
        run_expect_clean_error(
            [decoder, bad_path, "--prompt", prompt_arg, "--generate", "1"],
            "non-finite weight",
            "non-finite",
        )
    finally:
        try:
            os.unlink(bad_path)
        except OSError:
            pass


def check_seeded_regressions(decoder, model, prompt, prompt_arg, generate):
    def run(seed):
        cmd = [
            decoder,
            model,
            "--prompt",
            prompt_arg,
            "--generate",
            str(generate),
            "--seed",
            str(seed),
        ]
        proc = subprocess.run(cmd, capture_output=True, text=True, timeout=30)
        if proc.returncode != 0:
            fail(
                f"--seed {seed} exited {proc.returncode}\n"
                f"stdout:\n{proc.stdout}\nstderr:\n{proc.stderr}"
            )
        got_prompt, _, got_generated = parse_output(proc.stdout)
        if got_prompt != prompt:
            fail(f"--seed {seed} prompt mismatch: got {got_prompt}, expected {prompt}")
        if len(got_generated) != generate:
            fail(
                f"--seed {seed} generated {len(got_generated)} tokens, expected {generate}"
            )
        for token in got_generated:
            if not 0 <= token < 32:
                fail(f"--seed {seed} generated out-of-vocabulary token {token}")
        return proc.stdout, got_generated

    seed_a = 1
    seed_b = 2
    out_a1, gen_a1 = run(seed_a)
    out_a2, gen_a2 = run(seed_a)
    if gen_a1 != gen_a2 or out_a1 != out_a2:
        fail(
            f"--seed {seed_a} is not repeatable across runs: "
            f"{gen_a1} vs {gen_a2}"
        )
    _, gen_b = run(seed_b)
    if gen_b == gen_a1:
        fail(
            f"different seeds {seed_a} and {seed_b} produced the same "
            f"generated sequence: {gen_a1}"
        )
    print(
        f"PASS: seeded generation repeatable for seed={seed_a} "
        f"({gen_a1}); seed={seed_b} differs ({gen_b})"
    )


def main():
    if len(sys.argv) != 4:
        fail("usage: verify_fixture.py <decoder> <model.safetensors> <reference.json>")
    decoder, model, reference_path = sys.argv[1:4]
    with open(reference_path, "r", encoding="utf-8") as f:
        reference = json.load(f)

    prompt = reference["prompt"]
    expected_generated = reference["generated"]
    expected_logits = reference["logits"]
    prompt_arg = ",".join(str(v) for v in prompt)

    cmd = [
        decoder,
        model,
        "--prompt",
        prompt_arg,
        "--generate",
        str(len(expected_generated)),
    ]
    proc = subprocess.run(cmd, capture_output=True, text=True)
    if proc.returncode != 0:
        fail(
            f"decoder exited {proc.returncode}\nstdout:\n{proc.stdout}\nstderr:\n{proc.stderr}"
        )

    got_prompt, got_logits, got_generated = parse_output(proc.stdout)
    if got_prompt != prompt:
        fail(f"prompt mismatch: got {got_prompt}, expected {prompt}")

    expected_rows = len(expected_logits)
    expected_cols = len(expected_logits[0]) if expected_rows else 0
    if len(got_logits) != expected_rows:
        fail(f"logit rows: got {len(got_logits)}, expected {expected_rows}")
    for t, row in enumerate(got_logits):
        if len(row) != expected_cols:
            fail(f"logit row {t}: got {len(row)} columns, expected {expected_cols}")

    flat_got = [v for row in got_logits for v in row]
    flat_expected = [v for row in expected_logits for v in row]
    if len(flat_got) != len(flat_expected):
        fail(f"logit count: got {len(flat_got)}, expected {len(flat_expected)}")
    for i, value in enumerate(flat_got):
        if not math.isfinite(value):
            fail(f"non-finite logit at flat index {i}: {value}")

    max_diff = 0.0
    worst_index = -1
    for i, (got, expected) in enumerate(zip(flat_got, flat_expected)):
        diff = abs(got - expected)
        if diff > max_diff:
            max_diff = diff
            worst_index = i
    tolerance = 1e-4
    if max_diff > tolerance:
        fail(
            "prompt logits exceed tolerance: max_abs_diff="
            f"{max_diff:.9g} at flat index {worst_index} "
            f"(got {flat_got[worst_index]}, expected {flat_expected[worst_index]}, "
            f"tolerance {tolerance})"
        )

    if got_generated != expected_generated:
        fail(f"generated mismatch: got {got_generated}, expected {expected_generated}")

    print(
        "PASS: prompt logits "
        f"{expected_rows}x{expected_cols} max_abs_diff={max_diff:.3g} "
        f"(tolerance {tolerance}); generated={got_generated}"
    )

    check_cli_regressions(decoder, model, prompt_arg)
    check_seeded_regressions(
        decoder, model, prompt, prompt_arg, len(expected_generated)
    )


if __name__ == "__main__":
    main()
