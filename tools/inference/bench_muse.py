"""One resident Muse bridge at a time. JSONL contains metrics and hashes, never model text.

Examples: --arms all --pairs 2 --case fr --case weather
          --arms blood-dflash --case doc127 --tokens 128
          --arms blood --temperature 0.7 --draft-width 7 --case cancel --cancel-prefill
Provide --model, --draft for speculation, --output and --blood/--blood-rev
or --rust/--rust-rev for each selected engine. The GPU lock covers every arm.
"""

from __future__ import annotations

import argparse
import ast
import json
import math
import re
import signal
import sys
import tempfile
import time
from pathlib import Path
from typing import Any, TextIO

import bench_media
import bench_trellis as bt
import qualify_stock as stock
from models import qualify_bridge as qb

Row = dict[str, Any]
RUN_ERRORS = (
    KeyboardInterrupt,
    RuntimeError,
    OSError,
    ArithmeticError,
    LookupError,
    TypeError,
    ValueError,
    AttributeError,
)
CONTEXT = 1_048_576
CASES = ("hello-low", "hello-xhigh", "code", "fr", "doc127", "weather", "cancel")
ARMS = ("rust-ar", "blood-ar", "rust-dflash", "blood-dflash")
WEATHER = {
    "type": "function",
    "function": {
        "name": "weather",
        "description": "Retrieve the weather for a city.",
        "parameters": {
            "type": "object",
            "properties": {"city": {"type": "string"}},
            "required": ["city"],
            "additionalProperties": False,
        },
    },
}


def document() -> str:
    cities = ("Lyon", "Paris", "Nice", "Rouen", "Grenoble", "Tours")
    tasks = ("chauffage", "peinture", "éclairage", "ventilation", "isolation")
    lines = [
        "Fiche de suivi des travaux du réseau régional. Chaque ligne représente une opération distincte, classée par numéro de dossier."
    ]
    for i in range(127):
        code = "CEDRE-724" if i == 31 else f"ATLAS-{(19 * i + 18) % 1000:03d}"
        lines.append(
            f"Dossier {1200 + i}, site de {cities[i % 6]}. Travaux de {tasks[i % 5]} "
            f"prévus le {i % 27 + 1:02d}/05. Référence du bon de livraison : {code}."
        )
    lines.append(
        "Quelle est la référence exacte du bon de livraison pour le dossier 1231 ? Réponds uniquement par la référence, sans commentaire."
    )
    return "\n".join(lines)


PROMPTS = {
    "hello-low": ("Hello",),
    "hello-xhigh": ("Hello",),
    "code": (
        "Write only a Python function available(stock, reserved) returning max(0, stock - reserved). Use that exact expression, no imports, comments or type annotations.",
    ),
    "fr": (
        "Je prépare la livraison du mardi à Dijon. Le numéro de commande est MIEL-482. Confirme seulement par « Bien noté ».",
        "Quel est le numéro de commande pour Dijon ? Réponds uniquement par la référence.",
    ),
    "doc127": (document(),),
    "weather": (
        "Call weather exactly once for Paris. Use only the city argument. Do not invent a forecast.",
    ),
    "cancel": (
        "Write an extensive guide to planning a cycling trip across Europe, with 30 detailed stages.",
        "Réponds uniquement par REPRIS-29.",
    ),
}


def variants(mode: str) -> list[str]:
    return [
        arm for arm in ARMS if mode == "all" or mode == arm or mode in arm.split("-")
    ]


def command(
    arm: bt.Arm, model: Path, draft: Path | None, root: Path
) -> tuple[list[str], dict[str, str]]:
    env = qb.isolated_environment(root, stock=arm.rust)
    # A conversation asks both engines to reuse its prefix. Never force Rust cold.
    env.pop("MLXL3_PROMPT_CACHE_MIB", None)
    (root / "Models").mkdir()
    env.update(
        CFFIXED_USER_HOME=env["HOME"],
        MLXL3_MODELS_DIR=str(root / "Models"),
        HF_HUB_OFFLINE="1",
        MLXL3_LFM3_BACKEND="rust",
    )
    argv = [str(arm.binary)]
    if arm.rust:
        registry = root / "reg.json"
        registry.write_text('{"version":1,"models":{}}', encoding="utf-8")
        argv.extend(("--registry", str(registry)))
    argv.extend(("bridge", str(model), "--context-length", str(CONTEXT)))
    if arm.width and not arm.rust:
        argv.extend(("--dflash2", str(draft), "--draft-width", str(arm.width)))
    return argv, env


def request(
    arm: bt.Arm,
    draft: Path | None,
    case: str,
    step: int,
    tokens: int,
    history: list[Row],
    *,
    temperature: float = 0.0,
    presence: float = 0.0,
    cancel_prefill: bool = False,
) -> Row:
    prefill = cancel_prefill and case == "cancel" and step == 0
    prompt = PROMPTS["doc127"][0] if prefill else PROMPTS[case][step]
    cap = 64 if case.startswith("hello-") else tokens
    body = stock.request(
        prompt,
        bool(arm.width),
        max_tokens=cap,
        temperature=temperature,
        top_k=40,
        repetition_penalty=1.0,
        seed=42,
        request_id=f"{case}-{step}",
    )
    body.update(
        messages=[*history, {"role": "user", "content": prompt}],
        conversation_id=f"muse-{case}",
        reuse_prompt_cache=case in ("fr", "cancel"),
        presence_penalty=presence,
        reasoning_effort="xhigh" if case == "hello-xhigh" else "low",
    )
    if prefill:
        body["prefill_progress"] = True
    if arm.rust and arm.width:
        body.update(dflash_draft_path=str(draft), dflash_mode=15)
    else:
        body.pop("dflash_mode")
        if arm.width:
            body["draft_width"] = arm.width
    if case == "weather":
        body["client_tools" if arm.rust else "tools"] = [WEATHER]
    return body


def weather_ok(calls: Any) -> bool:
    if not isinstance(calls, list) or len(calls) != 1 or not isinstance(calls[0], dict):
        return False
    fn = calls[0].get("function", calls[0])
    if not isinstance(fn, dict) or fn.get("name") != "weather":
        return False
    args = fn.get("arguments")
    if isinstance(args, str):
        try:
            args = json.loads(args)
        except (ValueError, RecursionError):
            return False
    return args == {"city": "Paris"}


def code_ok(answer: str) -> bool:
    """Compare syntax trees without evaluating any generated code."""
    code = answer.strip()
    if len(code) > 2048:
        return False
    if code.startswith(("```python\n", "```\n")) and code.endswith("```"):
        code = code.partition("\n")[2][:-3].strip()
    try:
        tree = ast.parse(code)
    except (ValueError, SyntaxError, RecursionError):
        return False
    expected = ast.parse(
        "def available(stock, reserved): return max(0, stock-reserved)"
    )
    return ast.dump(tree) == ast.dump(expected)


def outcome(case: str, step: int, answer: str, calls: Any, visible: bool) -> str:
    if case == "weather":
        return "ok" if weather_ok(calls) else "wrong_tool"
    text = answer.strip().rstrip(".!")
    if not text:
        return "no_answer"
    if not visible:
        return "not_streamed"
    if case == "code":
        return "ok" if code_ok(answer) else "wrong_code"
    if case == "fr" and not step:
        return "ok" if text.lower() == "bien noté" else "wrong_ack"
    expected = {"fr": "MIEL-482", "doc127": "CEDRE-724", "cancel": "REPRIS-29"}.get(
        case
    )
    return "ok" if expected is None or text == expected else "wrong_answer"


def elapsed_ms(start: float, end: float | None) -> float | None:
    return None if end is None else round((end - start) * 1000, 3)


def measure(
    client: bt.Meter, body: Row, case: str, step: int, timeout: float
) -> tuple[Row, str]:
    client.request_peak_rss = 0
    before = bt.usage(client.proc.pid)
    first, thinking, visible, sent = None, None, None, None
    chunks: list[str] = []
    hidden = unknown = 0
    interrupt = case == "cancel" and step == 0
    during_prefill = interrupt and body.get("prefill_progress") is True
    cancel_position = None
    start = time.monotonic()
    deadline = start + timeout
    client.send_json(body, deadline)
    while True:
        event = client.next_event(deadline, "Muse")
        now = time.monotonic()
        if event.get("request_id") != body["request_id"]:
            raise qb.ProtocolError("request id")
        kind = event["type"]
        if kind == "error":
            raise qb.EngineError("generation")
        if kind in ("complete", "cancelled"):
            break
        if during_prefill and sent is None:
            if kind == "generation_status" and event.get("phase") == "prefill":
                done, total = event.get("completed"), event.get("total")
                if (
                    type(done) is not int
                    or type(total) is not int
                    or not 0 < done < total <= CONTEXT
                ):
                    raise qb.ProtocolError("invalid prefill status")
                cancel_position = done
                sent = time.monotonic()
                client.proc.send_signal(signal.SIGUSR1)
            elif kind in ("delta", "thinking_delta"):
                raise qb.ProtocolError("decode before requested prefill cancellation")
            continue
        if kind not in ("delta", "thinking_delta") or not event.get("text"):
            continue
        if first is None:
            first = now
        phase = event.get("phase")
        if kind == "thinking_delta" or phase in ("thinking", "reasoning"):
            hidden += 1
            if thinking is None:
                thinking = now
        elif phase == "answer":
            chunks.append(event["text"])
            if visible is None and event["text"].strip():
                visible = now
        else:
            unknown += 1
        if interrupt and sent is None:
            sent = time.monotonic()
            client.proc.send_signal(signal.SIGUSR1)
    after = bt.usage(client.proc.pid)
    client._sample_rss(True)
    wall = now - start
    row: Row = {
        "phase": "turn",
        "case": case,
        "step": step + 1,
        "budget": body["max_tokens"],
        "temperature": body["temperature"],
        "presence_penalty": body["presence_penalty"],
        "effort": body["reasoning_effort"],
        "cache": body["reuse_prompt_cache"],
        "prompt_sha": bt.digest(
            json.dumps(body["messages"], sort_keys=True, ensure_ascii=False)
        ),
        "wall_ms": elapsed_ms(start, now),
        "first_ms": elapsed_ms(start, first),
        "first_thinking_ms": elapsed_ms(start, thinking),
        "first_visible_ms": elapsed_ms(start, visible),
        "thinking_deltas": hidden,
        "answer_deltas": len(chunks),
        "unknown_deltas": unknown,
        "rss_peak_mib": round(client.request_peak_rss / bt.MIB, 2),
        "phys_mib": round(after["phys"] / bt.MIB, 2),
        "process_peak_mib": round(after["peak_phys"] / bt.MIB, 2),
        "read_mib": round((after["read"] - before["read"]) / bt.MIB, 3),
        "pageins": after["pageins"] - before["pageins"],
        "pressure_max": client.max_level,
        "swap_peak_mib": client.high_swap,
        "swap_delta_mib": round(client.swap - client.start_swap, 2),
    }
    if interrupt:
        confirmed = kind == "cancelled" and sent is not None
        row.update(
            status="cancelled" if confirmed else "missed_cancel",
            cancel_after_prefill=cancel_position,
            cancel_ms=elapsed_ms(sent, now) if confirmed and sent is not None else None,
        )
        return row, ""
    if kind != "complete":
        raise qb.ProtocolError("unexpected cancellation")
    stats = event["stats"]
    metrics = bt.metrics(stats, body["max_tokens"])
    if "draft_width" in body:
        bt.check_muse_draft(stats, body["draft_width"])
    if metrics["in"] + metrics["out"] > CONTEXT:
        raise qb.ProtocolError("context accounting")
    # Keep only numeric observations, never arbitrary strings from the child.
    row.update(
        {k: v for k, v in metrics.items() if v is None or type(v) in (int, float)}
    )
    if metrics.get("mode") and (not body["dflash2"] or metrics["mode"] != "dflash"):
        raise qb.ProtocolError("unexpected speculation")
    answer = event.get("assistant_context")
    if not isinstance(answer, str):
        raise qb.ProtocolError("missing answer")
    token = event.get("token_hash")
    if token is not None and (
        not isinstance(token, str) or not re.fullmatch(r"[a-fA-F0-9]{16,64}", token)
    ):
        raise qb.ProtocolError("invalid token hash")
    stop = event.get("stop_reason")
    calls = event.get("tool_calls") or []
    stream = "".join(chunks)
    row.update(
        status=outcome(case, step, answer, calls, visible is not None),
        token_hash=token,
        answer_sha=bt.digest(answer),
        stream_sha=bt.digest(stream),
        stream_matches=answer == stream,
        answer_bytes=len(answer.encode()),
        tool_sha=bt.digest(json.dumps(calls, sort_keys=True)),
        tool_count=len(calls),
        tool_semantic_match=weather_ok(calls) if case == "weather" else None,
        stop=stop
        if stop in ("eos", "max_tokens", "context_full", "tool_calls", "stop", "length")
        else "other",
        draft_used=metrics.get("mode") == "dflash",
        total_tps=round(metrics["out"] / wall, 3),
    )
    if "prefill_ms" in row and "decode_ms" in row:
        row["generation_ms"] = round(row["prefill_ms"] + row["decode_ms"], 3)
    for key in ("elapsed", "draft_load", "dflash_block"):
        seconds = stats.get(key + "_seconds")
        if type(seconds) in (float, int) and math.isfinite(seconds) and seconds >= 0:
            row[key + "_ms"] = round(seconds * 1000, 3)
    return row, answer


def emit(out: TextIO, row: Row) -> None:
    print(json.dumps(row, allow_nan=False, separators=(",", ":")), file=out, flush=True)


def run_arm(cfg: argparse.Namespace, arm: bt.Arm, base: Row, out: TextIO) -> None:
    with tempfile.TemporaryDirectory(prefix="tb-muse-") as work:
        argv, env = command(arm, cfg.model, cfg.draft, Path(work))
        probes = stock.OwnedProbes()
        limits = qb.BenchmarkConfig(
            arm.binary,
            arm.binary,
            cfg.model,
            cfg.output,
            cfg.lock,
            power_source=cfg.power_source,
            stabilization_timeout=12.0,
        )
        before, issue, initial = qb.capture_stabilized_isolation(probes, limits)
        if issue:
            raise qb.InvalidRunError(issue)
        start = time.monotonic()
        client = bt.Meter(argv, env, arm.label, CONTEXT)
        try:
            probes.bridge_pid = client.proc.pid
            ready = client.ready(cfg.timeout)
            emit(
                out,
                {
                    **base,
                    "phase": "ready",
                    "load_ms": elapsed_ms(start, time.monotonic()),
                    "load_phys_mib": round(
                        bt.usage(client.proc.pid)["phys"] / bt.MIB, 2
                    ),
                    "gpu_before": before["gpu"]["utilization_percent"],
                    "stabilization_seconds": initial["stabilization_seconds"],
                    "metal_before_mib": before["gpu"]["in_use_mib"],
                    "battery_start": before["power"]["battery_percent"],
                    "dflash_ready": ready.get("dflash_active") is True,
                    "dflash_sampling_supported": ready.get("dflash_sampling_supported")
                    is True,
                },
            )
            cases = (["hello-xhigh"] if cfg.warmup else []) + cfg.case
            for index, case in enumerate(cases):
                history: list[Row] = []
                for step in range(len(PROMPTS[case])):
                    body = request(
                        arm,
                        cfg.draft,
                        case,
                        step,
                        cfg.tokens,
                        history,
                        temperature=cfg.temperature,
                        presence=cfg.presence_penalty,
                        cancel_prefill=cfg.cancel_prefill,
                    )
                    row, answer = measure(client, body, case, step, cfg.timeout)
                    power = probes.power()
                    bt.check_power(power, cfg.power_source)
                    if probes.compilers():
                        raise qb.ContaminationError("concurrent job")
                    if cfg.warmup and index == 0:
                        row["phase"] = "warmup"
                    emit(out, {**base, **row, "battery": power["battery_percent"]})
                    if case == "fr":
                        history = [
                            *body["messages"],
                            {"role": "assistant", "content": answer},
                        ]
        finally:
            client.close()
            probes.bridge_pid = None
        after, settled = stock.check_state(probes, limits, previous=before)
        emit(
            out,
            {
                **base,
                "phase": "closed",
                "pressure_max": client.max_level,
                "metal_after_mib": after["gpu"]["in_use_mib"],
                "stabilization_seconds": settled["stabilization_seconds"],
            },
        )


def run(cfg: argparse.Namespace, out: TextIO) -> None:
    arms = []
    binaries: dict[Path, str] = {}
    for label in variants(cfg.arms):
        rust = label.startswith("rust")
        binary = cfg.rust if rust else cfg.blood
        if binary not in binaries:
            binaries[binary] = qb.sha256_file(binary)
        width = cfg.draft_width if label.endswith("-dflash") else 0
        arms.append(bt.Arm(label, width, binary, rust))
    common = {
        "context": CONTEXT,
        "power_source": cfg.power_source,
        "seed": 42,
        "model_stat_sha": bench_media.metadata(cfg.model),
        "model_config_sha": qb.sha256_file(cfg.model / "config.json"),
        "harness_sha": qb.sha256_file(Path(__file__)),
    }
    if cfg.draft:
        common.update(
            draft_stat_sha=bench_media.metadata(cfg.draft),
            draft_config_sha=qb.sha256_file(cfg.draft / "config.json"),
        )
    for pair in range(cfg.pairs):
        for pos, arm in enumerate(bt.order(arms, pair)):
            base = {
                **common,
                "pair": pair,
                "order": pos,
                "label": arm.label,
                "width": arm.width,
                "binary_sha": binaries[arm.binary],
                "revision": cfg.rust_rev if arm.rust else cfg.blood_rev,
            }
            try:
                run_arm(cfg, arm, base, out)
            except RUN_ERRORS as exc:
                error = {**base, "phase": "failed", "error": type(exc).__name__}
                if isinstance(exc, qb.InvalidRunError):
                    for prefix, kind in (
                        ("GPU busy:", "gpu_busy"),
                        ("power must", "power"),
                        ("compiler/", "concurrent_job"),
                        ("concurrent GPU", "gpu_memory"),
                    ):
                        if str(exc).startswith(prefix):
                            error["error_kind"] = kind
                            break
                emit(out, error)
                raise
    emit(out, {"phase": "finished", "pairs": cfg.pairs, "arms": len(arms)})


def options(argv: list[str] | None = None) -> argparse.Namespace:
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("rust", "blood"):
        p.add_argument("--" + name, type=Path)
        p.add_argument("--" + name + "-rev")
    p.add_argument("--model", type=Path, required=True)
    p.add_argument("--draft", type=Path)
    p.add_argument("--output", type=Path, required=True)
    p.add_argument("--lock", type=Path, default=qb.default_gpu_lock_path())
    p.add_argument("--power-source", choices=("AC", "Battery"), default="AC")
    p.add_argument(
        "--arms", choices=("all", "ar", "dflash", "rust", "blood", *ARMS), default="all"
    )
    p.add_argument("--case", choices=CASES, action="append")
    p.add_argument("--draft-width", type=int, default=15)
    p.add_argument("--temperature", type=float, default=0.0)
    p.add_argument("--presence-penalty", type=float, default=0.0)
    p.add_argument("--cancel-prefill", action="store_true")
    p.add_argument(
        "--warmup",
        action="store_true",
        help="Record a separate 64-token primer per arm",
    )
    p.add_argument("--pairs", type=int, default=1)
    p.add_argument("--tokens", "--max-tokens", type=int, default=256)
    p.add_argument("--timeout", type=float, default=360)
    cfg = p.parse_args(argv)
    cfg.case = cfg.case or list(CASES)
    if len(set(cfg.case)) != len(cfg.case):
        p.error("duplicate case")
    if not (
        1 <= cfg.draft_width <= 15
        and 0 <= cfg.temperature <= 2
        and -2 <= cfg.presence_penalty <= 2
    ):
        p.error("require width 1..15, temperature 0..2 and presence penalty -2..2")
    if cfg.cancel_prefill and "cancel" not in cfg.case:
        p.error("--cancel-prefill requires the cancel case")
    if cfg.draft_width != 15 and cfg.arms != "blood" and cfg.arms != "blood-dflash":
        p.error("a custom width requires Blood DFlash2")
    if not (1 <= cfg.tokens <= 4096 and 1 <= cfg.pairs and 0 < cfg.timeout <= 3600):
        p.error("require positive pairs, 1..4096 tokens and timeout in (0,3600]")
    for label in variants(cfg.arms):
        name = label.split("-")[0]
        if name != "blood" and (
            cfg.temperature or cfg.presence_penalty or cfg.cancel_prefill
        ):
            p.error("sampling or prefill cancellation requires Blood")
        if not re.fullmatch(r"[a-fA-F0-9]{7,64}", getattr(cfg, name + "_rev") or ""):
            p.error(f"provide a hexadecimal --{name}-rev")
        binary = getattr(cfg, name)
        if not binary or not binary.is_file():
            p.error(f"provide --{name}")
        setattr(cfg, name, binary.resolve())
        if label.endswith("-dflash") and not cfg.draft:
            p.error("provide --draft for DFlash")
    if not cfg.model.is_dir() or (cfg.draft and not cfg.draft.is_dir()):
        p.error("invalid checkpoint directory")
    cfg.model = cfg.model.resolve()
    if cfg.draft:
        cfg.draft = cfg.draft.resolve()
    return cfg


def main() -> int:
    cfg = options()
    signal.signal(signal.SIGTERM, signal.default_int_handler)
    try:
        fd = qb.acquire_shared_lock(cfg.lock, timeout=30)
        try:
            with cfg.output.open("x", encoding="utf-8") as out:
                run(cfg, out)
        finally:
            qb.release_lock(fd)
    except RUN_ERRORS as exc:
        # Protocol errors may carry private paths, raw model output or stderr.
        print(f"Muse run stopped ({type(exc).__name__})", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
