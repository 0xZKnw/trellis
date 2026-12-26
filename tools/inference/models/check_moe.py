"""Functional (non-benchmark) check of sharded text models and supported Agent modes on the bundled engine."""

import argparse
import hashlib
import json
import os
import signal
import sys
import time
from pathlib import Path

if __package__:
    from . import qualify_bridge as qb
else:
    import qualify_bridge as qb

ROOT = Path(__file__).resolve().parents[3]
ENGINE = ROOT / "desktop/dist/Trellis Blood.app/Contents/MacOS/lfm3_blood"
LOCK = ROOT.parent / "mix-stq1_0/build/lfm3-dflash2/gpu.lock"
FRANCE = "Quelle est la capitale de la France ?"
PORTUGAL = "Quelle est la capitale du Portugal ?"


def turn(client, rid, prompt, expected, *, cancel=False):
    request = {
        "type": "generate",
        "request_id": rid,
        "messages": [{"role": "user", "content": prompt}],
        "max_tokens": 32,
        "temperature": 0.0,
        "seed": 1729,
    }
    deadline = time.monotonic() + 180
    print(json.dumps(request, ensure_ascii=False), flush=True)
    client.send_json(request, deadline)
    text = ""
    used = None
    while True:
        event = client.next_event(deadline, rid)
        print(json.dumps(event, ensure_ascii=False), flush=True)
        if event.get("request_id") != rid:
            raise ValueError("wrong request id")
        kind = event["type"]
        if kind == "context_usage" and used is None:
            used = event["used_tokens"]
            if not 0 < used < 2048 or event["context_limit"] != 2048:
                raise ValueError("invalid context usage")
            if cancel:
                client.proc.send_signal(signal.SIGUSR1)
        elif kind == "delta" and used and event.get("phase") == "answer":
            text += event["text"]
        elif kind == "cancelled" and used and cancel:
            return
        elif kind == "complete" and used and not cancel:
            if expected not in text or event.get("assistant_context") != text:
                raise ValueError(f"unexpected answer: {text!r}")
            stats = event["stats"]
            if (
                stats["prompt_tokens"] != used
                or not 1 <= stats["generated_tokens"] <= 32
            ):
                raise ValueError("inconsistent usage")
            return
        else:
            raise ValueError(f"unexpected event: {event!r}")



def moe_agent_tools(arch):
    tool = {
        "type": "function",
        "function": {
            "name": "read",
            "description": "Read a text file as numbered lines.",
            "parameters": {
                "type": "object",
                "properties": {"path": {"type": "string"}},
                "required": ["path"],
            },
        },
    }
    return json.dumps(tool, ensure_ascii=False)


def moe_agent_prompt(arch, task, transcript=""):
    tool = moe_agent_tools(arch)
    if arch == "nemochonk":
        return (
            "<s>[SYSTEM_PROMPT]Tu es un agent local. Utilise l'outil read pour lire un fichier. "
            "Quand on demande un appel d'outil, réponds seulement par l'appel.[/SYSTEM_PROMPT]"
            "[AVAILABLE_TOOLS][" + tool + "][/AVAILABLE_TOOLS]"
            "[MODEL_SETTINGS]{\"reasoning_effort\": \"low\"}[/MODEL_SETTINGS]"
            "[INST]" + task + "[/INST]" + transcript + "[THINK][/THINK]"
        )
    return (
        "<|im_start|>system\nReasoning effort is set to off.\n\n"
        "Tu es un agent local. Utilise l'outil read pour lire un fichier. "
        "Quand on demande un appel d'outil, réponds seulement par l'appel.\n\n"
        "# Tools\n\nYou may call one or more functions to assist with the user query.\n\n"
        "You are provided with function signatures within <tools></tools> XML tags:\n<tools>\n"
        + tool
        + "\n</tools>\n\nIf you choose to call a function, use exactly this format:\n"
        "<tool_call>\n<function={function-name}>\n<parameter={parameter-name}>\n"
        "{parameter-value}\n</parameter>\n</function>\n</tool_call><|im_end|>\n"
        "<|im_start|>user\n" + task + "<|im_end|>\n" + transcript
        + "<|im_start|>assistant\n<think></think>"
    )


def moe_agent_transcript(arch, answer):
    if arch == "nemochonk":
        return answer + "</s>[TOOL_RESULTS]1| alpha-42[/TOOL_RESULTS]"
    return (
        "<|im_start|>assistant\n<think></think>" + answer + "<|im_end|>\n"
        "<|im_start|>tool\n1| alpha-42\n<|im_end|>\n"
    )


def agent_turn(client, rid, arch, rendered, expected_marker):
    request = {
        "type": "generate",
        "request_id": rid,
        "rendered_prompt": rendered,
        "max_tokens": 64,
        "temperature": 0.0,
        "seed": 1729,
    }
    deadline = time.monotonic() + 180
    print(json.dumps({"type": "generate", "request_id": rid, "rendered_prompt": rendered[:160] + "..."}, ensure_ascii=False), flush=True)
    client.send_json(request, deadline)
    text = ""
    used = None
    while True:
        event = client.next_event(deadline, rid)
        print(json.dumps(event, ensure_ascii=False), flush=True)
        if event.get("request_id") != rid:
            raise ValueError("wrong request id")
        kind = event["type"]
        if kind == "context_usage" and used is None:
            used = event["used_tokens"]
            if not 0 < used < 2048 or event["context_limit"] != 2048:
                raise ValueError("invalid context usage")
        elif kind == "delta" and used and event.get("phase") == "answer":
            text += event["text"]
        elif kind == "complete" and used:
            if event.get("assistant_context") != text:
                raise ValueError("assistant_context differs from streamed text")
            stats = event["stats"]
            if stats["prompt_tokens"] != used or not 1 <= stats["generated_tokens"] <= 64:
                raise ValueError("inconsistent usage")
            if expected_marker is not None and expected_marker not in text:
                raise ValueError(
                    f"expected {expected_marker!r} in the Agent answer, got {text!r}"
                )
            return text
        elif kind == "error":
            raise ValueError(event.get("message", "engine error"))
        else:
            raise ValueError(f"unexpected event: {event!r}")


def run(engine, directory, full, allow_battery):
    arch = json.loads((directory / "config.json").read_bytes())["model_type"]
    if arch not in {"nemochonk", "qwen4_moe", "muse_glimmer"}:
        raise ValueError(arch)
    env = {
        k: os.environ[k] for k in ("PATH", "HOME", "USER", "TMPDIR") if k in os.environ
    }
    state = qb.capture_isolation(qb.SystemProbes())
    print(directory.name, arch, state, flush=True)
    if state["power"]["lowpowermode"] or (
        state["power"]["source"] != "AC"
        and not (allow_battery and state["power"]["source"] == "Battery")
    ):
        raise RuntimeError(
            "functional check requires AC or --allow-battery, and low power mode off"
        )
    if state["compilers"]:
        raise RuntimeError("other compiler or engine active")
    argv = [str(engine), "bridge", str(directory), "--context-length", "2048"]
    client = qb.BridgeClient(argv, env, arch, 12288, 2048)
    try:
        ready = client.wait_ready(directory.name, 2048, False, 120)
        print(ready, flush=True)
        if (
            ready.get("model_arch") != arch
            or ready.get("dflash2_supported") is not False
        ):
            raise ValueError("architecture or draft mismatch")
        if ready.get("rendered_prompt_supported") is not True:
            raise ValueError("bridge does not advertise rendered_prompt_supported")
        for key in ("agent_loop_supported", "tool_rounds_supported", "workspace_features"):
            if ready.get(key) is not False:
                raise ValueError(f"Blood bridge: {key} must be false, got {ready.get(key)!r}")
        turn(client, "fr", FRANCE, "Paris")
        if full and arch != "muse_glimmer":
            # Real Agent scenario, desktop-side loop: tool call, tool result,
            # multi-turn rendered prompt in this architecture's own dialect.
            if arch == "nemochonk":
                call_task = (
                    "Appelle l'outil read pour lire a.txt. Réponds uniquement par : "
                    "[TOOL_CALLS]read[ARGS]{\"path\":\"a.txt\"}"
                )
                marker = "[TOOL_CALLS]"
            else:
                call_task = (
                    "Appelle l'outil read pour lire a.txt. Réponds uniquement par :\n"
                    "<tool_call>\n<function=read>\n<parameter=path>\na.txt\n</parameter>\n</function>\n</tool_call>"
                )
                marker = "<tool_call>"
            call_answer = agent_turn(
                client, "agent-call", arch, moe_agent_prompt(arch, call_task), marker
            )
            result_task = (
                "Le résultat de l'outil read est 1| alpha-42. Recopie uniquement la valeur alpha-42."
            )
            result_answer = agent_turn(
                client,
                "agent-result",
                arch,
                moe_agent_prompt(arch, result_task, moe_agent_transcript(arch, call_answer)),
                "alpha-42",
            )
            print(f"PASS Agent tool call/result: {marker} -> {result_answer!r}", flush=True)
        if full:
            turn(client, "interrupt", FRANCE, "", cancel=True)
            turn(client, "pt", PORTUGAL, "Lisbonne")
    finally:
        if detail := client.stderr_tail():
            print(detail, file=sys.stderr)
        print("sampled_peak_rss_bytes", client.peak_rss or None, flush=True)
        client.close()
    print("PASS", directory.name, flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--allow-battery", action="store_true", help="functional checks only"
    )
    parser.add_argument("--engine", type=Path, default=ENGINE)
    parser.add_argument(
        "--full", action="store_true", help="cancel and restart with a second question"
    )
    parser.add_argument("models", type=Path, nargs="+")
    args = parser.parse_args()
    lock = qb.acquire_shared_lock(LOCK, 0)
    try:
        digest = hashlib.sha256(args.engine.read_bytes()).hexdigest()
        print("Functional test only. Engine:", digest, flush=True)
        for directory in args.models:
            if hashlib.sha256(args.engine.read_bytes()).hexdigest() != digest:
                raise RuntimeError("engine changed")
            run(
                args.engine.resolve(),
                directory.resolve(),
                args.full,
                args.allow_battery,
            )
    finally:
        qb.release_lock(lock)


if __name__ == "__main__":
    main()
