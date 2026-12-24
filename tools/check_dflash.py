"""Integration checks for greedy and sampled LFM3 Blood DFlash2 speculation.

Usage: check_dflash.py <binary> <model_dir> <gpu_lock> <draft_dir>

Uses only the standard library plus the sibling check_bridge helpers.  All
native runs are serialized by the shared GPU lock; the 262144-context bridge is
also guarded by a 12 GiB RSS cap.
"""

from __future__ import annotations

import argparse
import fcntl
import math
import os
import re
import signal
import struct
import subprocess
import sys
import tempfile
from contextlib import suppress
from pathlib import Path

import check_bridge as cb
from check_bridge import CheckError

VOCAB = 128000
LOGITS_BYTES = VOCAB * 4
LOGITS_FMT = f"<{VOCAB}f"
BRIDGE_CONTEXT = 262144
RSS_LIMIT = 12 * 1024 ** 3
CLI_TIMEOUT = 180.0
LOAD_TIMEOUT = 480.0
GEN_TIMEOUT = 180.0

# check_bridge's helpers read these module globals at call time.
cb.CONTEXT_LENGTH = BRIDGE_CONTEXT
cb.RSS_LIMIT = RSS_LIMIT
cb.LOAD_TIMEOUT = LOAD_TIMEOUT
cb.GEN_TIMEOUT = GEN_TIMEOUT

FR_PROMPT = "Réponds en français en une phrase : quelle est la capitale du Portugal ?"
EN_PROMPT = "Answer in one short English sentence: what is the capital of Portugal?"
BUDGETS = (1, 2, 5, 32)
RING_TOKENS = [124894] + [1 + (i * 7919 + 103) % 120000 for i in range(253)]
DFLASH_RE = re.compile(
    r"^DFLASH blocks=(\d+) proposed=(\d+) accepted=(\d+)\s*$", re.MULTILINE
)


class CappedBridge(cb.Bridge):
    """check_bridge.Bridge with a 12 GiB tree-RSS watchdog."""

    def _check_rss(self, now):
        if now < self.next_rss_check:
            return
        self.next_rss_check = now + 0.5
        rss = cb._tree_rss(self.proc.pid)
        if rss is not None:
            self.peak_rss = max(self.peak_rss, rss)
            if self.peak_rss > RSS_LIMIT:
                raise CheckError(
                    f"bridge: RSS {self.peak_rss / 1024 ** 3:.2f} GiB "
                    "exceeds 12 GiB cap"
                )


def parse_csv_ids(text, label):
    if not text:
        raise CheckError(f"{label}: empty token id list")
    ids = []
    for part in text.split(","):
        if not part or not part.isdigit():
            raise CheckError(f"{label}: invalid token id {part!r}")
        value = int(part)
        if not 0 <= value < VOCAB:
            raise CheckError(f"{label}: token id {value} outside vocabulary")
        ids.append(value)
    return ids


def parse_cli_result(stdout, stderr, budget, label):
    prompt_lines = [line for line in stdout.splitlines() if line.startswith("PROMPT ")]
    generated_lines = [
        line for line in stdout.splitlines() if line.startswith("GENERATED ")
    ]
    if len(prompt_lines) != 1:
        raise CheckError(f"{label}: expected one PROMPT line, got {len(prompt_lines)}")
    if len(generated_lines) != 1:
        raise CheckError(
            f"{label}: expected one GENERATED line, got {len(generated_lines)}"
        )
    prompt = parse_csv_ids(prompt_lines[0][len("PROMPT "):], f"{label} PROMPT")
    generated = parse_csv_ids(
        generated_lines[0][len("GENERATED "):], f"{label} GENERATED"
    )
    if (not generated or len(generated) > budget or 124900 in generated[:-1]
            or (len(generated) < budget and generated[-1] != 124900)):
        raise CheckError(
            f"{label}: expected {budget} tokens or a final EOS, got {len(generated)}"
        )

    timing_lines = [
        line for line in stderr.splitlines() if line.startswith("TIMING ")
    ]
    if len(timing_lines) != 1:
        raise CheckError(f"{label}: expected one TIMING line, got {len(timing_lines)}")
    fields = {}
    for item in timing_lines[0].split()[1:]:
        if "=" not in item:
            raise CheckError(f"{label}: malformed TIMING field {item!r}")
        key, value = item.split("=", 1)
        if not key or key in fields or not value.isdigit():
            raise CheckError(f"{label}: invalid TIMING field {item!r}")
        fields[key] = int(value)
    for key in ("prompt", "generated", "decoded"):
        if key not in fields:
            raise CheckError(f"{label}: TIMING missing {key}")
    if fields["prompt"] != len(prompt):
        raise CheckError(f"{label}: TIMING prompt={fields['prompt']} != {len(prompt)}")
    if fields["generated"] != len(generated):
        raise CheckError(
            f"{label}: TIMING generated={fields['generated']} != {len(generated)}"
        )
    if fields["decoded"] != max(0, len(generated) - 1):
        raise CheckError(
            f"{label}: TIMING decoded={fields['decoded']} != {max(0, len(generated) - 1)}"
        )

    dflash_matches = DFLASH_RE.findall(stderr)
    dflash = None
    if dflash_matches:
        if len(dflash_matches) != 1:
            raise CheckError(
                f"{label}: expected one DFLASH line, got {len(dflash_matches)}"
            )
        dflash = tuple(int(value) for value in dflash_matches[0])
    elif any(line.startswith("DFLASH") for line in stderr.splitlines()):
        raise CheckError(f"{label}: malformed DFLASH stderr line")
    return prompt, generated, dflash, fields


def read_logits(path, label):
    if not path.is_file() or path.is_symlink():
        raise CheckError(f"{label}: --logits did not create a regular file")
    raw = path.read_bytes()
    if len(raw) != LOGITS_BYTES:
        raise CheckError(
            f"{label}: logits file is {len(raw)} bytes, expected {LOGITS_BYTES}"
        )
    values = struct.unpack(LOGITS_FMT, raw)
    for index, value in enumerate(values):
        if not math.isfinite(value):
            raise CheckError(f"{label}: non-finite logit at index {index}")
    top = max(range(VOCAB), key=values.__getitem__)
    return raw, top


def check_logits_equal(reference, candidate, label):
    ref_raw, ref_top = reference
    got_raw, got_top = candidate
    if ref_raw == got_raw:
        return
    ref_values = struct.unpack(LOGITS_FMT, ref_raw)
    got_values = struct.unpack(LOGITS_FMT, got_raw)
    max_diff = max(abs(a - b) for a, b in zip(ref_values, got_values))
    raise CheckError(
        f"{label}: logits differ from non-DFlash baseline "
        f"(top {ref_top} vs {got_top}, max_abs_diff={max_diff:.6g})"
    )


class Checker:
    def __init__(self, binary, model_dir, draft_dir, env, work_dir):
        self.binary = binary
        self.model_dir = model_dir
        self.draft_dir = draft_dir
        self.env = env
        self.work_dir = work_dir
        self.counter = 0
        self.blocks = 0
        self.proposed = 0
        self.accepted = 0

    def add_counters(self, counters, label):
        blocks, proposed, accepted = counters
        if proposed > 0 and accepted > proposed:
            raise CheckError(
                f"{label}: accepted={accepted} exceeds proposed={proposed}"
            )
        self.blocks += blocks
        self.proposed += proposed
        self.accepted += accepted

    def run_cli(self, label, budget, *, prompt=None, tokens=None,
                dflash=False, width=None):
        self.counter += 1
        logits_path = self.work_dir / f"logits-{self.counter:03d}.f32"
        argv = [str(self.binary), str(self.model_dir)]
        if tokens is not None:
            argv += ["--tokens", ",".join(str(token) for token in tokens)]
        else:
            argv += ["--prompt", prompt]
        if dflash:
            argv += ["--dflash2", str(self.draft_dir)]
            if width is not None:
                argv += ["--draft-width", str(width)]
        argv += [
            "--generate", str(budget),
            "--logits", str(logits_path),
            "--timings",
        ]
        out, err = cb._run_simple(argv, self.env, CLI_TIMEOUT, label)
        prompt_ids, generated, dflash_counts, timing = parse_cli_result(
            out, err, budget, label
        )
        try:
            logits = read_logits(logits_path, label)
        finally:
            with suppress(OSError):
                logits_path.unlink()
        if generated[0] != logits[1]:
            raise CheckError(
                f"{label}: first generated token {generated[0]} != logits argmax {logits[1]}"
            )
        if tokens is not None and prompt_ids != tokens:
            raise CheckError(f"{label}: PROMPT ids differ from --tokens input")
        if not prompt_ids:
            raise CheckError(f"{label}: empty prompt ids")

        if not dflash:
            if dflash_counts is not None:
                raise CheckError(f"{label}: baseline unexpectedly reported DFLASH counters")
        else:
            if dflash_counts is None:
                raise CheckError(f"{label}: --timings missing DFLASH counters")
            blocks, proposed, accepted = dflash_counts
            if budget <= 2:
                if (blocks, proposed, accepted) != (0, 0, 0):
                    raise CheckError(
                        f"{label}: budget {budget} must not speculate, got "
                        f"blocks={blocks} proposed={proposed} accepted={accepted}"
                    )
            else:
                max_width = width if width is not None else 6
                if blocks <= 0 or proposed <= 0:
                    raise CheckError(
                        f"{label}: DFlash did not run at budget {budget}: "
                        f"blocks={blocks} proposed={proposed} accepted={accepted}"
                    )
                if accepted > proposed:
                    raise CheckError(
                        f"{label}: accepted={accepted} > proposed={proposed}"
                    )
                if proposed < blocks or proposed > blocks * max_width:
                    raise CheckError(
                        f"{label}: impossible proposed={proposed} for blocks={blocks} "
                        f"and width<={max_width}"
                    )
            self.add_counters(dflash_counts, label)

        return {
            "label": label,
            "prompt": prompt_ids,
            "generated": generated,
            "logits": logits,
            "dflash": dflash_counts,
            "timing": timing,
        }

    def compare_cli(self, reference, candidate, label):
        if reference["prompt"] != candidate["prompt"]:
            raise CheckError(f"{label}: PROMPT ids changed with DFlash")
        if reference["generated"] != candidate["generated"]:
            raise CheckError(
                f"{label}: GENERATED ids changed with DFlash\n"
                f"  baseline={reference['generated']}\n"
                f"  dflash  ={candidate['generated']}"
            )
        check_logits_equal(reference["logits"], candidate["logits"], label)


def validate_dflash_stats(stats, label):
    if not isinstance(stats, dict):
        raise CheckError(f"{label}: complete.stats is not an object")
    values = []
    for key in ("dflash_blocks", "dflash_proposed", "dflash_accepted"):
        value = stats.get(key)
        if type(value) is not int or value < 0:
            raise CheckError(f"{label}: stats.{key} must be a non-negative integer")
        values.append(value)
    if values[2] > values[1]:
        raise CheckError(
            f"{label}: dflash_accepted={values[2]} > dflash_proposed={values[1]}"
        )
    return tuple(values)


class CompleteCapture:
    """Expose wait_until while retaining the complete event collect_generation reads."""

    def __init__(self, bridge):
        self.bridge = bridge
        self.complete = None

    def wait_until(self, label, timeout, handler):
        def capture(event):
            result = handler(event)
            if result is not None and result is not False and event.get("type") == "complete":
                self.complete = event
            return result

        return self.bridge.wait_until(label, timeout, capture)


def bridge_request(bridge, request, label):
    # check_bridge.collect_generation returns only the normalized core stats;
    # validate the DFlash counters on the raw complete event it consumed.
    capture = CompleteCapture(bridge)
    bridge.send_json(request)
    answer, stats = cb.collect_generation(
        capture, request["request_id"], GEN_TIMEOUT, label
    )
    complete = capture.complete
    if complete is None:
        raise CheckError(f"{label}: collect_generation did not observe a complete event")
    cb.require_rid(complete, request["request_id"], label)
    counters = validate_dflash_stats(complete.get("stats"), label)
    return answer, stats, counters


def pick_stop(answer):
    for index in range(1, len(answer)):
        if answer[index - 1].isspace() and not answer[index].isspace():
            end = index
            while end < len(answer) and not answer[end].isspace() and end - index < 12:
                end += 1
            word = answer[index:end]
            if word and answer.split(word, 1)[0]:
                return word
    for index in range(1, len(answer) - 1):
        piece = answer[index:index + min(4, len(answer) - index)]
        if piece and answer.split(piece, 1)[0]:
            return piece
    if len(answer) >= 2:
        return answer[-1]
    raise CheckError(f"cannot derive a stop string from answer {answer!r}")


def expect_cli_error(argv, env, label):
    try:
        proc = subprocess.Popen(
            argv,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            env=env,
            start_new_session=True,
            preexec_fn=cb._limit_rss,  # noqa: PLW1509 - single-threaded CLI before bridge startup
        )
    except OSError as exc:
        raise CheckError(f"{label}: cannot run rejection check: {exc}") from exc
    try:
        out, err = proc.communicate(timeout=30)
    except subprocess.TimeoutExpired:
        cb._kill_process(proc)
        with suppress(OSError):
            proc.communicate()
        raise CheckError(f"{label}: timeout during rejection check")
    if proc.returncode == 0:
        raise CheckError(f"{label}: invalid option was accepted")
    text = (out + err).decode("utf-8", "replace")
    if "draft-width" not in text:
        raise CheckError(f"{label}: rejection did not mention draft-width: {text[-300:]!r}")


def check_seeded_runs(runs):
    """Require actual speculative work and reproducible target decisions."""
    if len(runs) != 3:
        raise CheckError("incomplete seeded comparison")
    answer, generated, counters = runs[0]
    if not answer or generated < 1 or counters != (0, 0, 0):
        raise CheckError("invalid seeded target control")
    for text, count, (blocks, proposed, accepted) in runs[1:]:
        if blocks <= 0 or proposed < blocks or not 0 <= accepted <= proposed:
            raise CheckError("missing or inconsistent seeded DFlash work")
        if text != answer or count != generated:
            raise CheckError("seeded DFlash answer or token count differs from target")


def run_bridge_tests(checker, binary, model_name):
    bridge = CappedBridge(
        [
            str(binary), "bridge", model_name,
            "--context-length", str(BRIDGE_CONTEXT),
            "--dflash2", str(checker.draft_dir),
        ],
        checker.env,
    )
    try:
        ready = cb.wait_loading_ready(bridge, model_name)
        if ready.get("dflash_sampling_supported") is not True:
            raise CheckError("bridge does not advertise sampled DFlash2")
        if ready.get("dflash_active") is not True:
            raise CheckError(
                f"bridge ready: dflash_active must be true, got {ready.get('dflash_active')!r}"
            )
        if ready.get("rendered_prompt_supported") is not True:
            raise CheckError("bridge does not advertise rendered_prompt_supported")
        cb.require_no_engine_agent(ready, "bridge ready")
        print(
            f"PASS bridge ready: context_limit={BRIDGE_CONTEXT} dflash_active=true "
            "rendered_prompt_supported=true agent_loop_supported=false",
            flush=True,
        )

        base_request = cb.generate_request(
            "greedy-off", "dflash-greedy", [("user", FR_PROMPT)], max_tokens=32
        )
        answer_off, stats_off, counters_off = bridge_request(
            bridge, base_request, "bridge greedy dflash2=false"
        )
        if counters_off != (0, 0, 0):
            raise CheckError(
                f"bridge greedy dflash2=false reported counters {counters_off}"
            )
        if stats_off["cached_prompt_tokens"] != 0:
            raise CheckError("bridge greedy dflash2=false was not a cold request")

        on_request = dict(base_request, request_id="greedy-on", dflash2=True)
        answer_on, stats_on, counters_on = bridge_request(
            bridge, on_request, "bridge greedy dflash2=true"
        )
        if answer_on != answer_off:
            raise CheckError(
                "bridge greedy answer changed with DFlash\n"
                f"  off={answer_off!r}\n  on ={answer_on!r}"
            )
        if stats_on["generated_tokens"] != stats_off["generated_tokens"]:
            raise CheckError("bridge greedy generated_tokens changed with DFlash")
        if stats_on["cached_prompt_tokens"] != 0:
            raise CheckError("bridge greedy dflash2=true was not a cold request")
        blocks, proposed, accepted = counters_on
        if blocks <= 0 or proposed <= 0:
            raise CheckError(
                f"bridge greedy did not use DFlash: blocks={blocks} "
                f"proposed={proposed} accepted={accepted}"
            )
        checker.add_counters(counters_on, "bridge greedy dflash2=true")
        print(
            f"PASS bridge greedy parity: generated={stats_on['generated_tokens']} "
            f"blocks={blocks} proposed={proposed} accepted={accepted}",
            flush=True,
        )

        # Agent desktop-side scenario with DFlash: rendered_prompt carrying the
        # read tool, a tool call answer, then a tool-result continuation. Greedy
        # DFlash on/off must be identical and DFlash must run on the Agent prompt.
        agent_task = (
            "Appelle l'outil read pour lire a.txt. Réponds uniquement par :\n"
            "<tool_call>\n<function=read>\n<parameter=path>\na.txt\n</parameter>\n</function>\n</tool_call>"
        )
        agent_off = cb.agent_request(
            "agent-greedy-off", "agent-greedy", cb.lfm3_agent_prompt(agent_task), max_tokens=96
        )
        agent_off["dflash2"] = False
        agent_off_answer, agent_off_stats, _ = bridge_request(
            bridge, agent_off, "bridge agent tool call dflash2=false"
        )
        agent_on = dict(agent_off, request_id="agent-greedy-on", dflash2=True)
        agent_on_answer, agent_on_stats, agent_on_counters = bridge_request(
            bridge, agent_on, "bridge agent tool call dflash2=true"
        )
        if agent_on_answer != agent_off_answer:
            raise CheckError(
                "Agent tool-call answer changed with DFlash\n"
                f"  off={agent_off_answer!r}\n  on ={agent_on_answer!r}"
            )
        if "<tool_call>" not in agent_on_answer or "function=read" not in agent_on_answer:
            raise CheckError(f"Agent prompt did not produce a read call: {agent_on_answer!r}")
        if agent_on_counters[0] <= 0 or agent_on_counters[1] <= 0:
            raise CheckError(f"Agent prompt did not use DFlash: counters={agent_on_counters}")
        if agent_on_stats["generated_tokens"] != agent_off_stats["generated_tokens"]:
            raise CheckError("Agent tool-call generated_tokens changed with DFlash")
        checker.add_counters(agent_on_counters, "bridge agent tool call dflash2=true")
        transcript = (
            "<|im_start|>assistant\n"
            + agent_on_answer
            + "<|im_end|>\n<|im_start|>tool\n<tool_response>\n1| alpha-42\n</tool_response><|im_end|>\n"
        )
        agent_result_task = (
            "Le résultat de l'outil read est 1| alpha-42. Recopie uniquement la valeur alpha-42."
        )
        agent_result = cb.agent_request(
            "agent-result",
            "agent-greedy",
            cb.lfm3_agent_prompt(agent_result_task, transcript),
            max_tokens=64,
        )
        agent_result["dflash2"] = True
        result_answer, result_stats, result_counters = bridge_request(
            bridge, agent_result, "bridge agent tool result dflash2=true"
        )
        if "alpha-42" not in result_answer:
            raise CheckError(f"Agent tool result was not used: {result_answer!r}")
        checker.add_counters(result_counters, "bridge agent tool result dflash2=true")
        print(
            f"PASS Agent tool call/result with DFlash: call_blocks={agent_on_counters[0]} "
            f"result_blocks={result_counters[0]} answer={result_answer!r}",
            flush=True,
        )

        # Compare two speculative streams against the seeded target-only path.
        seeded_off = dict(
            base_request,
            request_id="seeded-off",
            max_tokens=16,
            temperature=0.2,
            top_k=80,
            repetition_penalty=1.05,
            seed=1729,
            dflash2=False,
        )
        seeded_on = dict(seeded_off, request_id="seeded-on", dflash2=True)
        seeded_on2 = dict(seeded_off, request_id="seeded-on-2", dflash2=True)
        seeded_runs = []
        for request, label in (
            (seeded_off, "bridge seeded dflash2=false"),
            (seeded_on, "bridge seeded dflash2=true"),
            (seeded_on2, "bridge seeded dflash2=true repeat"),
        ):
            answer, stats, counters = bridge_request(bridge, request, label)
            seeded_runs.append((answer, stats["generated_tokens"], counters))
        check_seeded_runs(seeded_runs)
        print(
            f"PASS bridge seeded DFlash parity: generated={seeded_runs[0][1]} "
            f"counters={seeded_runs[1][2]}, {seeded_runs[2][2]}",
            flush=True,
        )

        stop = pick_stop(answer_on)
        expected_prefix = answer_on.split(stop, 1)[0]
        if not expected_prefix:
            raise CheckError(f"bridge stop test picked an initial stop {stop!r}")
        stop_off = dict(
            base_request,
            request_id="stop-off",
            max_tokens=64,
            stop=[stop],
            dflash2=False,
        )
        stop_on = dict(stop_off, request_id="stop-on", dflash2=True)
        stop_answer_off, stop_stats_off, _ = bridge_request(
            bridge, stop_off, "bridge stop dflash2=false"
        )
        stop_answer_on, stop_stats_on, stop_counters = bridge_request(
            bridge, stop_on, "bridge stop dflash2=true"
        )
        if stop_answer_on != stop_answer_off or stop_answer_on != expected_prefix:
            raise CheckError(
                f"bridge stop answer mismatch for stop={stop!r}: "
                f"off={stop_answer_off!r} on={stop_answer_on!r} "
                f"expected={expected_prefix!r}"
            )
        if stop_stats_on["generated_tokens"] != stop_stats_off["generated_tokens"]:
            raise CheckError("bridge stop token count changed with DFlash")
        if stop_stats_on["generated_tokens"] >= 64:
            raise CheckError("bridge stop string did not stop generation early")
        checker.add_counters(stop_counters, "bridge stop dflash2=true")
        print(
            f"PASS bridge stop string: stop={stop!r} "
            f"generated={stop_stats_on['generated_tokens']}",
            flush=True,
        )

        # Cancel a long DFlash generation, then verify the next request starts
        # from a clean, correctly reset session identical to the baseline.
        cancel_request = cb.generate_request(
            "cancel-dflash",
            "dflash-cancel",
            [("user", cb.LONG_PROMPT)],
            max_tokens=512,
        )
        cancel_request["dflash2"] = True
        bridge.send_json(cancel_request)
        cb.wait_first_delta(bridge, "cancel-dflash", "bridge cancellation start")
        try:
            os.kill(bridge.proc.pid, signal.SIGUSR1)
        except OSError as exc:
            raise CheckError(f"could not send SIGUSR1: {exc}") from exc
        cb.wait_cancelled(bridge, "cancel-dflash", "bridge cancellation")
        print("PASS bridge SIGUSR1 cancellation during DFlash", flush=True)

        after_request = dict(
            base_request, request_id="after-cancel", dflash2=True
        )
        after_answer, after_stats, after_counters = bridge_request(
            bridge, after_request, "bridge reset after cancellation"
        )
        if after_answer != answer_off:
            raise CheckError(
                "bridge answer after cancellation differs from baseline\n"
                f"  baseline={answer_off!r}\n  after   ={after_answer!r}"
            )
        if after_stats["cached_prompt_tokens"] != 0:
            raise CheckError(
                "bridge did not reset cleanly after cancellation: "
                f"cached_prompt_tokens={after_stats['cached_prompt_tokens']}"
            )
        if after_counters[0] <= 0:
            raise CheckError("bridge after cancellation did not re-enable DFlash")
        checker.add_counters(after_counters, "bridge reset after cancellation")
        print(
            f"PASS bridge reset after cancellation: generated="
            f"{after_stats['generated_tokens']} blocks={after_counters[0]}",
            flush=True,
        )

        if bridge.peak_rss <= 0:
            raise CheckError("memory guard did not observe bridge RSS")
        if bridge.peak_rss > RSS_LIMIT:
            raise CheckError(
                f"bridge RSS {bridge.peak_rss / 1024 ** 3:.2f} GiB exceeds 12 GiB cap"
            )
        print(
            f"PASS bridge RSS guard: peak_rss={bridge.peak_rss / 1024 ** 2:.1f} MiB "
            f"cap={RSS_LIMIT / 1024 ** 2:.0f} MiB",
            flush=True,
        )
    finally:
        bridge.close()


def run(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path, help="path to lfm3_blood executable")
    parser.add_argument("model_dir", type=Path, help="LFM3 target model directory")
    parser.add_argument("gpu_lock", type=Path, help="shared GPU lock file")
    parser.add_argument("draft_dir", type=Path, help="DFlash2 draft directory")
    args = parser.parse_args(argv)

    binary = args.binary.expanduser().resolve()
    model_dir = args.model_dir.expanduser().resolve()
    draft_dir = args.draft_dir.expanduser().resolve()
    lock_path = args.gpu_lock.expanduser()
    if not binary.is_file() or not os.access(str(binary), os.X_OK):
        raise CheckError(f"binary is not executable: {binary}")
    if not model_dir.is_dir():
        raise CheckError(f"model directory does not exist: {model_dir}")
    for name in ("model.safetensors", "tokenizer.json"):
        if not (model_dir / name).is_file():
            raise CheckError(f"missing {name} in model directory {model_dir}")
    if not draft_dir.is_dir():
        raise CheckError(f"draft directory does not exist: {draft_dir}")
    for name in ("model.safetensors", "config.json"):
        if not (draft_dir / name).is_file():
            raise CheckError(f"missing {name} in draft directory {draft_dir}")
    model_name = model_dir.name
    if not model_name:
        raise CheckError(f"invalid model directory: {model_dir}")

    env = os.environ.copy()
    env["TRELLIS_BLOOD_MODEL"] = str(model_dir)
    env.pop("TRELLIS_BLOOD_DFLASH2", None)

    lock_fd = None
    checker = None
    try:
        lock_fd = cb.acquire_lock(lock_path)
        print(f"PASS GPU lock acquired: {lock_path}", flush=True)

        with tempfile.TemporaryDirectory(prefix="check-dflash-") as temp:
            checker = Checker(binary, model_dir, draft_dir, env, Path(temp))

            baselines = {}
            for language, prompt in (("fr", FR_PROMPT), ("en", EN_PROMPT)):
                for budget in BUDGETS:
                    base_label = f"cli {language} budget={budget} baseline"
                    ref = checker.run_cli(base_label, budget, prompt=prompt, dflash=False)
                    dflash_label = f"cli {language} budget={budget} dflash"
                    got = checker.run_cli(
                        dflash_label, budget, prompt=prompt, dflash=True
                    )
                    checker.compare_cli(ref, got, dflash_label)
                    baselines[(language, budget)] = ref
                    print(
                        f"PASS {dflash_label}: prompt={len(got['prompt'])} "
                        f"generated={len(got['generated'])} logits=identical "
                        f"DFLASH={got['dflash']}",
                        flush=True,
                    )

            # Explicit boundary draft widths reuse the FR baselines.
            for width, budget in ((1, 5), (6, 32)):
                label = f"cli fr budget={budget} draft-width={width}"
                got = checker.run_cli(
                    label, budget, prompt=FR_PROMPT, dflash=True, width=width
                )
                checker.compare_cli(baselines[("fr", budget)], got, label)
                print(
                    f"PASS {label}: generated={len(got['generated'])} "
                    f"DFLASH={got['dflash']}",
                    flush=True,
                )

            # Start verification just before the wrap so a rejected suffix
            # can overwrite the oldest live sliding-window rows.
            label = "cli tokens crossing 256-ring budget=32"
            ref = checker.run_cli(
                label + " baseline",
                32,
                tokens=RING_TOKENS,
                dflash=False,
            )
            got = checker.run_cli(
                label, 32, tokens=RING_TOKENS, dflash=True
            )
            checker.compare_cli(ref, got, label)
            print(
                f"PASS {label}: prompt={len(got['prompt'])} "
                f"generated={len(got['generated'])} logits=identical "
                f"DFLASH={got['dflash']}",
                flush=True,
            )

            # --draft-width boundaries are rejected before inference.
            for bad in ("0", "7"):
                expect_cli_error(
                    [
                        str(binary), str(model_dir),
                        "--tokens", "124894",
                        "--generate", "1",
                        "--draft-width", bad,
                    ],
                    env,
                    f"cli invalid --draft-width {bad}",
                )
            print("PASS cli invalid --draft-width 0/7 rejected", flush=True)

            if checker.blocks <= 0 or checker.proposed <= 0:
                raise CheckError("no DFlash proposals were actually used")
            if checker.accepted <= 0:
                raise CheckError("no DFlash proposal was ever accepted")
            if checker.accepted >= checker.proposed:
                raise CheckError(
                    "expected at least one rejected proposal, got "
                    f"accepted={checker.accepted} proposed={checker.proposed}"
                )
            print(
                f"PASS DFlash counters: blocks={checker.blocks} "
                f"proposed={checker.proposed} accepted={checker.accepted} "
                f"rejected={checker.proposed - checker.accepted}",
                flush=True,
            )

            run_bridge_tests(checker, binary, model_name)

            if checker.accepted <= 0:
                raise CheckError("no DFlash proposal was ever accepted overall")
            if checker.accepted >= checker.proposed:
                raise CheckError(
                    "expected at least one rejected proposal overall, got "
                    f"accepted={checker.accepted} proposed={checker.proposed}"
                )

        print("PASS: LFM3 Blood DFlash2 CLI and bridge checks passed", flush=True)
        return 0
    except CheckError as exc:
        print(f"FAIL: {exc}", file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        print("FAIL: interrupted", file=sys.stderr)
        return 130
    finally:
        if lock_fd is not None:
            with suppress(OSError):
                fcntl.flock(lock_fd, fcntl.LOCK_UN)
            with suppress(OSError):
                os.close(lock_fd)


if __name__ == "__main__":
    sys.exit(run())
