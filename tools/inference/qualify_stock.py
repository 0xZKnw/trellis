"""Cold-chat A/B/A against an external copy of the historical Trellis bridge.

Each block starts one process per variant, runs the same warm-up requests, then
measures every prompt. Startup is separate from the time to the first streamed
answer. Functional mode is an 8-token smoke test without speed conclusions.
"""

import argparse
import json
import statistics
import subprocess
import tempfile
import time
from pathlib import Path

from models import check_moe
from models import qualify_bridge as qb


class OwnedProbes(qb.SystemProbes):
    """Count only processes outside the bridge's own process tree."""

    def _descendants(self):
        if self.bridge_pid is None:
            return set()
        try:
            output = subprocess.check_output(
                ["ps", "-axo", "pid=,ppid="], text=True, timeout=5
            )
        except (OSError, subprocess.SubprocessError) as exc:
            raise qb.ProbeError(f"cannot inspect bridge process tree: {exc}") from exc
        children = {}
        for line in output.splitlines():
            parts = line.split()
            if len(parts) != 2:
                continue
            children.setdefault(int(parts[1]), []).append(int(parts[0]))
        found = set()
        stack = [self.bridge_pid]
        while stack:
            pid = stack.pop()
            for child in children.get(pid, []):
                if child not in found:
                    found.add(child)
                    stack.append(child)
        return found

    def compilers(self):
        found = super().compilers()
        owned = self._descendants()
        return [entry for entry in found if int(entry.split(None, 1)[0]) not in owned]


def _legacy_counter(stats, aliases):
    """Normalize one logical legacy counter across the two stock field names."""
    values = []
    for key in aliases:
        if key in stats and stats[key] is not None:
            value = stats[key]
            if not isinstance(value, int) or isinstance(value, bool) or value < 0:
                raise ValueError(f"malformed DFlash counter {key}={value!r}")
            values.append((key, value))
    if not values:
        return None, False
    first_key, first_value = values[0]
    for key, value in values[1:]:
        if value != first_value:
            raise ValueError(
                f"inconsistent DFlash counter aliases: {first_key}={first_value} != {key}={value}"
            )
    return first_value, True


def model_type(path):
    """Read model_type from config.json when available (for Nano counter policy)."""
    try:
        data = json.loads((Path(path) / "config.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return None
    return data.get("model_type") if isinstance(data, dict) else None


def is_nanocache_model(path):
    return model_type(path) == "nemochonk" or Path(path).name.startswith("NemoChonk")


class LegacyClient(qb.BridgeClient):
    """Check stock-specific events without relaxing the Blood protocol."""

    mode = None
    draft = False
    stock_counters = None
    current_rid = "compare"

    def request(self, request, timeout, rss_limit_mib, **kwargs):
        self.mode = None
        self.stock_counters = None
        self.current_rid = request["request_id"]
        self.current_request_max_tokens = request.get("max_tokens")
        self.current_allow_short = bool(kwargs.get("allow_short", False))
        return super().request(request, timeout, rss_limit_mib, **kwargs)

    def legacy_ready(self, model, limit):
        deadline = time.monotonic() + 180
        loading = super().next_event(deadline, "loading")
        if loading.get("type") != "loading" or loading.get("model") != str(model):
            raise ValueError(f"unexpected loading event: {loading!r}")
        ready = super().next_event(deadline, "ready")
        if (
            ready.get("type") != "ready"
            or ready.get("model") != str(model)
            or ready.get("bridge_protocol") != 1
            or ready.get("context_limit") != limit
        ):
            raise ValueError(f"unexpected ready event: {ready!r}")
        return ready

    def next_event(self, deadline, label):
        while True:
            event = super().next_event(deadline, label)
            if event.get("type") != "generation_status":
                break
            if (
                event.get("request_id") != self.current_rid
                or event.get("phase") != "prefill"
                or not isinstance(event.get("text"), str)
                or not event["text"]
            ):
                raise ValueError(f"unexpected status event: {event!r}")
            if ("completed" in event or "total" in event) and (
                not isinstance(event.get("completed"), int)
                or not isinstance(event.get("total"), int)
                or event["total"] <= 0
                or not 0 <= event["completed"] <= event["total"]
            ):
                raise ValueError(f"unexpected status progress: {event!r}")
        if event.get("type") in (
            "progress",
            "flash_memory",
            "flash_memory_plan",
            "flash_memory_end",
            "mcp_status",
            "mtp_status",
            "dflash_status",
        ):
            # Informational events from stock builds; they never replace the
            # mandatory generation_mode/complete validation below.
            rid = event.get("request_id")
            if rid is not None and rid != self.current_rid:
                raise ValueError(f"unexpected informational event: {event!r}")
            return self.next_event(deadline, label)
        if event.get("type") == "generation_mode":
            proposals = event.get("dflash_proposals")
            requested = event.get("dflash_requested", self.draft)
            if (
                self.mode is not None
                or event.get("request_id") != self.current_rid
                or event.get("dflash_active") is not self.draft
                or event.get("mtp_active") is not False
                or event.get("mtp_requested") is True
                or (self.draft and proposals != 3)
                or (not self.draft and proposals not in (None, 0))
                or requested is not self.draft
            ):
                raise ValueError(f"mode mismatch: {event}")
            self.mode = event
            return self.next_event(deadline, label)
        if event.get("type") == "complete":
            if self.mode is None:
                raise ValueError("unconfirmed legacy mode")
            stats = event.get("stats")
            if isinstance(stats, dict):
                names = (
                    "dflash_blocks",
                    "dflash_proposed",
                    "dflash_proposed_tokens",
                    "dflash_accepted",
                    "dflash_accepted_tokens",
                )
                if self.draft:
                    blocks, has_blocks = _legacy_counter(stats, ("dflash_blocks",))
                    proposed, has_proposed = _legacy_counter(
                        stats, ("dflash_proposed", "dflash_proposed_tokens")
                    )
                    accepted, has_accepted = _legacy_counter(
                        stats, ("dflash_accepted", "dflash_accepted_tokens")
                    )
                    if not (has_blocks and has_proposed and has_accepted):
                        present = [
                            name
                            for name, ok in (
                                ("dflash_blocks", has_blocks),
                                ("dflash_proposed", has_proposed),
                                ("dflash_accepted", has_accepted),
                            )
                            if ok
                        ]
                        raise ValueError(f"partial DFlash counters: {present}")
                    normalized = {
                        k: v for k, v in stats.items() if k not in names
                    }
                    normalized.update(
                        {
                            "dflash_blocks": blocks,
                            "dflash_proposed": proposed,
                            "dflash_accepted": accepted,
                        }
                    )
                    expected = (
                        self.current_request_max_tokens
                        if getattr(self, "current_request_max_tokens", None) is not None
                        else normalized.get("generated_tokens")
                    )
                    qb.validate_stats(
                        normalized,
                        expected,
                        self.context_length,
                        getattr(self, "current_rid", label),
                        dflash_active=True,
                        allow_missing_dflash=False,
                        allow_short=getattr(self, "current_allow_short", False),
                        stop_reason=event.get("stop_reason"),
                        require_nano_reused=getattr(self, "require_nano_reused", False),
                    )
                    self.stock_counters = {
                        "dflash_blocks": blocks,
                        "dflash_proposed": proposed,
                        "dflash_accepted": accepted,
                    }
                    for k in names:
                        stats.pop(k, None)
                else:
                    # The stock native bridge emits nullable or zero DFlash
                    # counters when speculation is disabled (with two naming
                    # conventions across backends). Reject nonzero values and
                    # normalize before the common validator.
                    for k in names:
                        if k not in stats:
                            continue
                        value = stats[k]
                        if value is None or (
                            isinstance(value, int)
                            and not isinstance(value, bool)
                            and value == 0
                        ):
                            stats.pop(k)
                        else:
                            raise ValueError(
                                f"nonzero disabled DFlash counters: {k}={value!r}"
                            )
        return event


def request(
    prompt,
    draft,
    *,
    max_tokens,
    temperature,
    top_k,
    repetition_penalty,
    seed,
    request_id="compare",
):
    """Build the canonical request body from stock-protocol/plan.json."""
    return {
        "type": "generate",
        "request_id": request_id,
        "conversation_id": f"conv-{request_id}",
        "messages": [{"role": "user", "content": prompt}],
        "max_tokens": max_tokens,
        "temperature": temperature,
        "top_k": top_k,
        "top_p": 1.0,
        "min_p": 0.0,
        "repetition_penalty": repetition_penalty,
        "presence_penalty": 0.0,
        "frequency_penalty": 0.0,
        "seed": seed,
        "reasoning_effort": "none",
        "reuse_prompt_cache": False,
        "memory_saver": False,
        "mtp": False,
        "mtp_depth": 1,
        "mtp_head_path": "",
        "dflash2": draft,
        "dflash_mode": 3 if draft else 1,
        "mcp_enabled": False,
        "tools": [],
        "stop": [],
    }


def process_setup(cfg, label, root, draft):
    """Create isolated env/argv/registry for one (block, label) process.

    Stock labels get the full cache-disable environment and draft discovery
    (Models/Drafts symlink, Q5_DFLASH2/width for 5 bpw).  The Blood candidate
    gets only the clean isolated environment plus its CLI draft arguments.
    """
    root = Path(root)
    root.mkdir(parents=True, exist_ok=True)
    legacy = label != "candidate"
    env = qb.isolated_environment(root, stock=legacy)
    path = cfg.control if legacy else cfg.candidate
    args = [str(path)]
    if legacy:
        registry = root / "registry.json"
        registry.write_text('{"version":1,"models":{}}\n', encoding="utf-8")
        args += ["--registry", str(registry)]
        if draft:
            models = root / "Models"
            models.mkdir()
            drafts = root / "Drafts"
            drafts.mkdir()
            (drafts / cfg.candidate_draft.name).symlink_to(
                cfg.candidate_draft, target_is_directory=True
            )
            env["MLXL3_MODELS_DIR"] = str(models)
            if "5bpw" in cfg.model.name:
                env["MLXL3_LFM3_Q5_DFLASH2"] = "1"
                env["MLXL3_LFM3_WIDTH"] = "3"
    args += ["bridge", str(cfg.model), "--context-length", str(cfg.context_length)]
    if draft and not legacy:
        args += ["--dflash2", str(cfg.candidate_draft), "--draft-width", "3"]
    return args, env


def check_state(probes, cfg, functional=False, previous=None):
    """Always enforce the same power/GPU/compiler isolation gates.

    The previous functional-only shortcut ignored battery/GPU-busy checks and
    skipped the differential GPU-memory check when a previous sample existed.
    """
    del functional  # kept for API compatibility with existing callers/tests
    if previous is None:
        state = qb.capture_isolation(probes)
        raw = {}
        issue = qb.isolation_problem(state, cfg)
    else:
        state, issue, raw = qb.capture_stabilized_isolation(probes, cfg, previous)
    if issue:
        raise qb.InvalidRunError(f"{issue}: {state!r}")
    return state, raw


def _cold_fields(data):
    stats = data["stats"]
    return {
        "cached_prompt_tokens": stats.get("cached_prompt_tokens"),
        "evaluated_prompt_tokens": stats.get("evaluated_prompt_tokens"),
        "nano_reused_tokens": stats.get("nano_reused_tokens"),
        "dflash_blocks": stats.get("dflash_blocks"),
        "dflash_proposed": stats.get("dflash_proposed"),
        "dflash_accepted": stats.get("dflash_accepted"),
        "mtp_proposed": stats.get("mtp_proposed"),
        "mtp_accepted": stats.get("mtp_accepted"),
        "stop_reason": data.get("stop_reason"),
        "answer_sha256": qb._sha256_text(data["answer"]),
    }


def _row_mode(client, legacy, data, ready):
    if legacy:
        return client.mode
    return data.get("generation_mode") or {
        "dflash_active": ready.get("dflash_active"),
        "mtp_active": False,
        "reported": False,
    }


def sample(cfg, probes, label, payload, functional, root):
    """Run one functional smoke request in a fresh isolated process."""
    legacy = label != "candidate"
    draft = cfg.candidate_draft is not None
    args, env = process_setup(cfg, label, root, draft)
    initial, _ = check_state(probes, cfg, functional)
    start = time.perf_counter()
    cls = LegacyClient if legacy else qb.BridgeClient
    client = cls(args, env, label, cfg.rss_limit_mib, cfg.context_length)
    probes.bridge_pid = client.proc.pid
    try:
        client.require_nano_reused = legacy and is_nanocache_model(cfg.model)
        if legacy:
            client.draft = draft
            ready = client.legacy_ready(cfg.model, cfg.context_length)
        else:
            ready = client.wait_ready(cfg.model.name, cfg.context_length, draft, 180)
        load = time.perf_counter() - start
        client._sample_rss(force=True)
        loaded, load_trace = check_state(probes, cfg, functional, initial)
        # Legacy builds report active speculation via generation_mode; older
        # versions do not export block counters. Require explicit mode above.
        data = client.request(
            payload,
            240,
            cfg.rss_limit_mib,
            dflash_active=draft,
            allow_missing_dflash=legacy,
            allow_short=False,
        )
        done, trace = check_state(probes, cfg, functional, loaded)
        if not data["first_delta_wall_seconds"] or not data["answer"].strip():
            raise ValueError("empty response")
        row = {
            "label": label,
            "answer": data["answer"],
            "prompt": data["stats"]["prompt_tokens"],
            "generated": data["stats"]["generated_tokens"],
            "source": ready.get("runtime_commit"),
            "version": ready.get("runtime_version"),
            "before": initial,
            "loaded": loaded,
            "done": done,
            "peak_rss": client.peak_rss,
            "peak_rss_mib": round(client.peak_rss / qb.MIB, 3)
            if client.peak_rss
            else None,
            "legacy_counters": getattr(client, "stock_counters", None),
            "mode": _row_mode(client, legacy, data, ready),
            **_cold_fields(data),
        }
        if not functional:
            row.update(
                load=load,
                load_trace=load_trace,
                trace=trace,
                wall=data["wall_seconds"],
                first_delta=data["first_delta_wall_seconds"],
                stats=data["stats"],
                process_peak_rss_mib=(
                    round((data.get("process_peak_rss_bytes") or 0) / qb.MIB, 3)
                    if data.get("process_peak_rss_bytes") is not None
                    else None
                ),
            )
        return row
    except Exception as exc:
        raise RuntimeError(f"{label}: {exc}; {client.stderr_tail()[-512:]}") from exc
    finally:
        client.close()
        probes.bridge_pid = None


def run_block(cfg, probes, label, functional, root, plan, block_index, order_index):
    """Run one short warm-up and measured requests in a fresh process."""
    legacy = label != "candidate"
    draft = cfg.candidate_draft is not None
    args, env = process_setup(cfg, label, root, draft)
    initial, _ = check_state(probes, cfg, functional)
    started = time.perf_counter()
    cls = LegacyClient if legacy else qb.BridgeClient
    client = cls(args, env, label, cfg.rss_limit_mib, cfg.context_length)
    probes.bridge_pid = client.proc.pid
    rows = []
    try:
        client.require_nano_reused = legacy and is_nanocache_model(cfg.model)
        if legacy:
            client.draft = draft
            ready = client.legacy_ready(cfg.model, cfg.context_length)
        else:
            ready = client.wait_ready(cfg.model.name, cfg.context_length, draft, 180)
        load = time.perf_counter() - started
        rss_after_load = client._sample_rss(force=True)
        loaded, load_trace = check_state(probes, cfg, functional, initial)
        load_row = {
            "kind": "load",
            "label": label,
            "block_index": block_index,
            "order_index": order_index,
            "load": load,
            "peak_rss": client.peak_rss,
            "peak_rss_mib": round(client.peak_rss / qb.MIB, 3)
            if client.peak_rss
            else None,
            "rss_after_load_mib": (
                round(rss_after_load / qb.MIB, 3)
                if rss_after_load is not None
                else None
            ),
            "before": initial,
            "loaded": loaded,
            "load_trace": load_trace,
            "source": ready.get("runtime_commit"),
            "version": ready.get("runtime_version"),
        }
        for step in plan:
            payload = step["payload"]
            kind = step["kind"]
            data = client.request(
                payload,
                240,
                cfg.rss_limit_mib,
                dflash_active=draft,
                allow_missing_dflash=legacy,
                allow_short=kind == "warmup",
            )
            done, trace = check_state(probes, cfg, functional, loaded)
            if not data["first_delta_wall_seconds"] or not data["answer"].strip():
                raise ValueError("empty response")
            row = {
                "label": label,
                "kind": kind,
                "case": step["case"],
                "round": block_index,
                "request": payload,
                "answer": data["answer"],
                "prompt": data["stats"]["prompt_tokens"],
                "generated": data["stats"]["generated_tokens"],
                "source": ready.get("runtime_commit"),
                "version": ready.get("runtime_version"),
                "before": initial,
                "loaded": loaded,
                "done": done,
                "peak_rss": client.peak_rss,
                "peak_rss_mib": round(client.peak_rss / qb.MIB, 3)
                if client.peak_rss
                else None,
                "legacy_counters": getattr(client, "stock_counters", None),
                "mode": _row_mode(client, legacy, data, ready),
                "load": load,
            }
            row.update(
                load_trace=load_trace,
                trace=trace,
                wall=data["wall_seconds"],
                first_delta=data["first_delta_wall_seconds"],
                stats=data["stats"],
                **_cold_fields(data),
            )
            rows.append(row)
        return rows, load_row
    except Exception as exc:
        raise RuntimeError(f"{label}: {exc}; {client.stderr_tail()[-512:]}") from exc
    finally:
        client.close()
        probes.bridge_pid = None


HIGHER_IS_BETTER = ("decode_tps", "decode_tps_normalized", "prefill_tps")
LOWER_IS_BETTER = ("load", "first_delta", "wall", "ttft_seconds")
CRITERIA_KEYS = LOWER_IS_BETTER + HIGHER_IS_BETTER


def _could_be_equal_zero(value):
    return value is None or value == 0


def _metric(row, key):
    stats = row.get("stats") or {}
    if key == "decode_tps_normalized":
        generated = row.get("generated", stats.get("generated_tokens"))
        wall = row.get("wall")
        first = row.get("first_delta")
        if (
            isinstance(generated, (int, float))
            and not isinstance(generated, bool)
            and generated > 1
            and wall is not None
            and first is not None
            and wall > first
        ):
            return (generated - 1) / (wall - first)
        return _metric(row, "decode_tps")
    if key in ("load", "wall", "first_delta"):
        return row.get(key)
    value = row.get(key)
    if value is not None:
        return value
    return stats.get(key)


def verdict(rows):
    cases = sorted({r.get("case", "*") for r in rows})
    medians = {}
    invalid = []
    for case in cases:
        medians[case] = {}
        for label in ("before", "candidate", "after"):
            subset = [
                r for r in rows if r.get("case", "*") == case and r["label"] == label
            ]
            if len(subset) != 6 or sorted(r["round"] for r in subset) != list(range(6)):
                raise ValueError(f"missing samples: case={case} label={label}")
            for row in subset:
                if not _could_be_equal_zero(row.get("cached_prompt_tokens")):
                    invalid.append(
                        {"case": case, "label": label, "round": row.get("round"),
                         "cached_prompt_tokens": row.get("cached_prompt_tokens")}
                    )
                if not _could_be_equal_zero(row.get("nano_reused_tokens")):
                    invalid.append(
                        {"case": case, "label": label, "round": row.get("round"),
                         "nano_reused_tokens": row.get("nano_reused_tokens")}
                    )
            medians[case][label] = {
                k: statistics.median(_metric(r, k) for r in subset)
                for k in CRITERIA_KEYS
            }
    passed = not invalid and all(
        all(candidate[k] >= m[k] for k in HIGHER_IS_BETTER)
        and all(candidate[k] <= m[k] for k in LOWER_IS_BETTER)
        for case in cases
        for m in (medians[case]["before"], medians[case]["after"])
        for candidate in (medians[case]["candidate"],)
    )
    return {"cases": medians, "at_least_as_fast": passed, "invalid_samples": invalid}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--control", type=Path, required=True)
    parser.add_argument("--candidate", type=Path, default=check_moe.ENGINE)
    parser.add_argument("--model", type=Path, required=True)
    parser.add_argument("--draft", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--authorize-gpu", required=True, action="store_true")
    parser.add_argument(
        "--functional", action="store_true", help="8 tokens, no speed metrics"
    )
    parser.add_argument("--max-tokens", type=int, default=None)
    parser.add_argument("--temperature", type=float, default=None)
    parser.add_argument("--top-k", type=int, default=None)
    parser.add_argument("--repetition-penalty", type=float, default=None)
    parser.add_argument("--seed", type=int, default=1729)
    parser.add_argument("--context-length", type=int, default=None)
    parser.add_argument(
        "--greedy-parity",
        action="store_true",
        help="greedy parity run only (T=0, top_k=1, rep=1); never a speed control",
    )
    opts = parser.parse_args()
    functional = opts.functional
    settings = {
        "max_tokens": opts.max_tokens
        if opts.max_tokens is not None
        else (8 if functional else 96),
        "temperature": opts.temperature
        if opts.temperature is not None
        else (0.0 if (functional or opts.greedy_parity) else 0.2),
        "top_k": opts.top_k
        if opts.top_k is not None
        else (1 if (functional or opts.greedy_parity) else 80),
        "repetition_penalty": opts.repetition_penalty
        if opts.repetition_penalty is not None
        else (1.0 if (functional or opts.greedy_parity) else 1.05),
        "seed": opts.seed,
    }
    if settings["max_tokens"] < 1 or settings["max_tokens"] > 4096:
        parser.error("--max-tokens must be in 1..4096")
    if (
        not 0.0 <= settings["temperature"] <= 100.0
        or not 0 <= settings["top_k"] <= 128000
    ):
        parser.error("sampling temperature/top-k out of range")
    if not 0.0 <= settings["repetition_penalty"] <= 100.0:
        parser.error("repetition penalty out of range")
    if opts.context_length is not None and not 1 <= opts.context_length <= 262144:
        parser.error("--context-length out of range")
    model = opts.model.resolve(strict=True)
    draft = opts.draft.resolve(strict=True) if opts.draft else None
    cfg = qb.BenchmarkConfig(
        opts.control.resolve(strict=True),
        opts.candidate.resolve(strict=True),
        model,
        opts.output,
        qb.default_gpu_lock_path(),
        control_draft=draft,
        candidate_draft=draft,
        context_length=opts.context_length
        or (8192 if model.name.startswith("LFM3") else 2048),
        driver_limit_mib=12288,
        rss_limit_mib=12288,
    )
    if cfg.control == cfg.candidate or any(
        str(p).startswith("/Applications/") for p in (cfg.control, cfg.candidate)
    ):
        parser.error("two separate external binaries required")
    if draft and draft.name != "LFM3-1.7B-DFlash2-2e542886":
        parser.error("unsupported draft")
    probes = OwnedProbes()
    opts.output.mkdir(parents=True, exist_ok=False)
    report = {
        "status": "invalid",
        "functional": opts.functional,
        "speed": None,
        "harness": qb.fingerprint_file(Path(__file__)),
        "control": qb.fingerprint_file(cfg.control),
        "candidate": qb.fingerprint_file(cfg.candidate),
        "model": str(model),
        "draft": str(draft) if draft else None,
        "sampling": settings,
        "greedy_parity": bool(opts.greedy_parity),
        "h_min": qb.H_MIN,
        "power_source": cfg.power_source,
    }
    lock = None
    try:
        lock = qb.acquire_shared_lock(cfg.lock, 0)
        if not opts.functional:
            report["environment"] = {}
            qb.preflight(probes, cfg, report["environment"])
        artifacts = qb.variants_for(cfg)
        if not opts.functional:
            report["before"] = qb.collect_artifacts(cfg, artifacts)
        summaries = {}
        with (opts.output / "ledger.jsonl").open("x") as ledger:
            if functional:
                case, prompt = "fr", check_moe.FRANCE
                rows = []
                payload = request(prompt, bool(draft), **settings)
                for label in ("before", "candidate"):
                    with tempfile.TemporaryDirectory(prefix="tb-stock-") as tmp:
                        row = sample(cfg, probes, label, payload, True, Path(tmp))
                    row.update(case=case, round=0, request=payload, kind="sample")
                    print(
                        json.dumps(row, ensure_ascii=False, allow_nan=False),
                        file=ledger,
                        flush=True,
                    )
                    print(
                        case,
                        0,
                        label,
                        row["prompt"],
                        row["generated"],
                        repr(row["answer"][:75]),
                        flush=True,
                    )
                    if rows and any(
                        row[k] != rows[0][k] for k in ("prompt", "generated", "answer")
                    ):
                        raise ValueError(f"divergence: {case}/{label}")
                    rows.append(row)
            else:
                references = {}
                divergences = []
                samples = []
                loads = []
                labels = ("before", "candidate", "after")
                for block_index in range(6):
                    shift = (block_index // 2) % len(labels)
                    base_order = labels[shift:] + labels[:shift]
                    order = (
                        base_order
                        if block_index % 2 == 0
                        else list(reversed(base_order))
                    )
                    for order_index, label in enumerate(order):
                        warm_id = f"compare-{block_index}-{label}-warmup"
                        plan = [
                            {
                                "case": "warmup",
                                "kind": "warmup",
                                "payload": request(
                                    qb.WARMUP_PROMPT,
                                    bool(draft),
                                    max_tokens=min(settings["max_tokens"], 8),
                                    temperature=settings["temperature"],
                                    top_k=settings["top_k"],
                                    repetition_penalty=settings["repetition_penalty"],
                                    seed=settings["seed"],
                                    request_id=warm_id,
                                ),
                            }
                        ]
                        for case, prompt in qb.PROMPTS.items():
                            rid = f"compare-{block_index}-{label}-sample-{case}"
                            plan.append(
                                {
                                    "case": case,
                                    "kind": "sample",
                                    "payload": request(
                                        prompt,
                                        bool(draft),
                                        request_id=rid,
                                        **settings,
                                    ),
                                }
                            )
                        with tempfile.TemporaryDirectory(prefix="tb-stock-") as tmp:
                            rows, load_row = run_block(
                                cfg,
                                probes,
                                label,
                                False,
                                Path(tmp),
                                plan,
                                block_index,
                                order_index,
                            )
                        ledger.write(
                            json.dumps(load_row, ensure_ascii=False, allow_nan=False)
                            + "\n"
                        )
                        loads.append(load_row)
                        for row in rows:
                            # Keep every raw measured row, including divergent ones.
                            ledger.write(
                                json.dumps(row, ensure_ascii=False, allow_nan=False)
                                + "\n"
                            )
                            if row["kind"] != "sample":
                                continue
                            row_sha = row.get("answer_sha256") or qb._sha256_text(
                                row["answer"]
                            )
                            ref = references.get(row["case"])
                            if ref is None:
                                references[row["case"]] = {
                                    "prompt": row["prompt"],
                                    "generated": row["generated"],
                                    "answer": row["answer"],
                                    "sha256": row_sha,
                                    "source": f"{label}/block{block_index}",
                                }
                            else:
                                problems = []
                                if row["prompt"] != ref["prompt"]:
                                    problems.append(
                                        "prompt_tokens differ "
                                        f"({row['prompt']} vs {ref['prompt']})"
                                    )
                                if row["generated"] != ref["generated"]:
                                    problems.append(
                                        "generated_tokens differ "
                                        f"({row['generated']} vs {ref['generated']})"
                                    )
                                if row["answer"] != ref["answer"] or row_sha != ref["sha256"]:
                                    problems.append("answer text differs")
                                if problems:
                                    prefix = qb.common_prefix_chars(
                                        row["answer"], ref["answer"]
                                    )
                                    horizon = min(settings["max_tokens"], prefix)
                                    divergences.append(
                                        {
                                            "case": row["case"],
                                            "round": block_index,
                                            "label": label,
                                            "reference_source": ref["source"],
                                            "prompt_tokens": row["prompt"],
                                            "reference_prompt_tokens": ref["prompt"],
                                            "generated_tokens": row["generated"],
                                            "reference_generated_tokens": ref["generated"],
                                            "common_prefix_chars": prefix,
                                            "h_min": qb.H_MIN,
                                            "suggested_horizon_tokens": horizon
                                            if prefix >= qb.H_MIN
                                            else None,
                                            "horizon_rerun_required": prefix >= qb.H_MIN,
                                            "non_conclusive": True,
                                            "problems": problems,
                                        }
                                    )
                            samples.append(row)
                            print(
                                row["case"],
                                block_index,
                                label,
                                row["prompt"],
                                row["generated"],
                                repr(row["answer"][:75]),
                                flush=True,
                            )
                summaries = verdict(samples)
                divergent_cases = sorted({item["case"] for item in divergences})
                summaries["divergent_cases"] = divergent_cases
                summaries["non_conclusive"] = bool(divergent_cases)
                if divergent_cases:
                    # Never conclude speed on a divergent sampled pair; keep raw
                    # measurements in report["samples"]/ledger.jsonl.
                    summaries["provisional_at_least_as_fast"] = summaries["at_least_as_fast"]
                    summaries["at_least_as_fast"] = False
                report["divergences"] = divergences
                report["samples"] = samples
                report["loads"] = loads
        if not opts.functional:
            report["after"] = qb.collect_artifacts(cfg, artifacts)
            if report["before"] != report["after"]:
                raise ValueError("artifact change")
            check_state(probes, cfg, False)
            if opts.greedy_parity:
                # Greedy is deterministic parity evidence only, never a
                # timing control for sampled generation.
                report["parity"] = summaries
                report["speed"] = None
            else:
                report["speed"] = summaries
        report["status"] = "functional" if opts.functional else "measured"
        return 0
    except (RuntimeError, ValueError, OSError, KeyError) as exc:
        report["error"] = str(exc)
        print("REFUSED:", exc, flush=True)
        return 1
    finally:
        qb.release_lock(lock)
        qb._write_json_atomic(opts.output / "report.json", report)


if __name__ == "__main__":
    raise SystemExit(main())
