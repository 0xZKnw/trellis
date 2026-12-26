"""Measure retrieval, owner isolation, branch edits and cancellation on the Blood bridge.

One process per requested capacity. Start at 4096 and increase only if the
previous run fits. --retrieval-only skips replay comparisons on costly models.
The bridge itself sizes the document, so no external tokenizer is needed.
"""

from __future__ import annotations

import argparse
import json
import random
import re
import signal
import tempfile
import time
from pathlib import Path
from typing import Any, TextIO

import bench_media
import bench_trellis as bench
import qualify_stock as stock
from bridge import check_context as corpus
from models import qualify_bridge as qb

Row = dict[str, Any]
Messages = list[dict[str, str]]
POSITIONS = ("start", "middle", "end")
EN: Row = corpus.EN_CONFIG


def window(capacity: int) -> tuple[int, int]:
    """Leave room for the previous assistant reply and a follow-up question.

    pre: 4096 <= capacity <= 65536
    post: 90 * capacity <= 100 * __return__[0]
    post: __return__[0] < __return__[1] <= capacity - 160
    post: __return__[0] >= capacity - 384
    """
    return capacity - 384, capacity - 160


class Document:
    def __init__(self, seed: int):
        self.seed = seed
        self.rng = random.Random(corpus.derive_seed(seed, "context"))
        self.lines: list[str] = []
        keys: set[str] = set()
        words: set[str] = set()
        spec = [
            corpus.pick_case_spec(seed, label, EN, keys, words)
            for label in (*POSITIONS, "replacement", "foil")
        ]
        self.keys = [s["key"] for s in spec[:3]]
        self.codes = [s["value"] for s in spec[:3]]
        self.replacement = spec[3]["value"]
        self.follow = (
            f"A colleague claims {self.keys[1]} has code {spec[4]['value']}. "
            "Check the registry note. Reply with only the actual code for this reference."
        )

    def prompt(self, count: int, branch: bool = False) -> str:
        """Only the middle code changes on the second branch."""
        while len(self.lines) < count:
            self.lines.append(corpus._make_sentence(self.rng, EN, len(self.lines)))
        lines = self.lines[:count]
        offsets = (count // 20, count // 2, count - count // 20)
        for i in (2, 1, 0):
            value = self.replacement if branch and i == 1 else self.codes[i]
            lines.insert(offsets[i], EN["needle"].format(key=self.keys[i], value=value))
        question = (
            "Give the three retrieval codes for the following archive references, "
            "in order: "
            + ", ".join(self.keys)
            + ". Reply with exactly three lowercase "
            "words separated by spaces. No other words."
        )
        return "\n".join([EN["intro"], *lines, question])

    def single(self, count: int, index: int) -> str:
        body = self.prompt(count).rsplit("\n", 1)[0]
        question = (
            f"What is the retrieval code for {self.keys[index]}? "
            "Reply with only the lowercase code, one word."
        )
        return body + "\n" + question


def score(answer: str, expected: dict[str, str]) -> Row:
    # Count exact codes by requested position. Listing all codes in no particular
    # order or repeating a candidate bank must not receive full credit.
    visible = answer.rsplit("</think>", 1)[-1].strip()
    words = re.findall(r"\w+", visible.casefold())
    return {
        "mentioned": {name: code in words for name, code in expected.items()},
        "recall": {
            name: len(words) == len(expected) and words[i] == code
            for i, (name, code) in enumerate(expected.items())
        },
        "strict": visible == " ".join(expected.values()),
    }


def request(rid: str, seed: int, messages: Messages, owner: str, reuse: bool) -> Row:
    body = stock.request(
        "",
        False,
        max_tokens=24,
        temperature=0,
        top_k=40,
        repetition_penalty=1,
        seed=seed,
        request_id=rid,
    )
    body.update(messages=messages, conversation_id=owner, reuse_prompt_cache=reuse)
    return body


class ContextMeter(bench.Meter):
    """Reuse the normal benchmark clock and memory guard, retaining only this turn."""

    current: str = ""
    used: int = 0
    reply: str = ""

    def next_event(self, deadline: float, label: str) -> Row:
        event = super().next_event(deadline, label)
        if not self.current:
            return event
        if event.get("request_id") != self.current:
            raise qb.ProtocolError("mismatched request ID")
        kind = event["type"]
        if kind == "context_usage":
            n = event["used_tokens"]
            if (
                self.used
                or type(n) is not int
                or not 0 < n < self.context_length
                or event["context_limit"] != self.context_length
            ):
                raise qb.ProtocolError("invalid or duplicate context usage")
            self.used = n
        elif kind == "complete":
            self.reply = event["assistant_context"]
            if not self.used or not self.reply:
                raise qb.ProtocolError("missing usage or empty completion")
        return event

    def measure(self, body: Row, timeout: float) -> Row:
        self.current, self.used, self.reply = body["request_id"], 0, ""
        row = self.turn(body, timeout)
        if (
            row["in"] != self.used
            or row["in"] + row["out"] > self.context_length
            or row["cached"] is None
            or row["evaluated"] is None
            or not row["token_hash"]
            or row["stream_sha"] != row["answer_sha"]
            or not row["stop"]
        ):
            raise qb.ProtocolError("invalid token accounting or mismatched deltas")
        return row

    def interrupt(self, body: Row, timeout: float, on_delta: bool = False) -> Row:
        self.current, self.used, self.reply = body["request_id"], 0, ""
        body["max_tokens"] = 128
        start = time.monotonic()
        sent = None
        self.send_json(body, start + timeout)
        while True:
            event = self.next_event(start + timeout, "cancellation")
            kind = event["type"]
            if kind == "error":
                if (
                    not on_delta
                    and not self.used
                    and "prompt fills the available context" in event["message"]
                ):
                    return {"overflow": True}
                raise qb.EngineError(event["message"])
            if kind == "cancelled" and sent is not None:
                return {
                    "in": self.used,
                    "cancel_ms": round(1000 * (time.monotonic() - sent), 3),
                }
            if kind in ("cancelled", "complete"):
                raise qb.ProtocolError("unexpected terminal event during cancellation")
            if (
                sent is None
                and self.used
                and (not on_delta or (kind == "delta" and event["text"]))
            ):
                sent = time.monotonic()
                self.proc.send_signal(signal.SIGUSR1)


def user(prompt: str) -> Messages:
    return [{"role": "user", "content": prompt}]


def continuation(start: Messages, reply: str, question: str) -> Messages:
    return [*start, {"role": "assistant", "content": reply}, *user(question)]


def identical(left: Row, right: Row) -> bool:
    return all(
        left[k] == right[k]
        for k in (
            "prompt_sha",
            "in",
            "out",
            "token_hash",
            "stop",
            "answer_sha",
            "stream_sha",
        )
    )


class Campaign:
    def __init__(
        self, client: ContextMeter, cfg: argparse.Namespace, out: TextIO
    ) -> None:
        self.client, self.cfg, self.out = client, cfg, out
        self.probes = qb.SystemProbes()
        self.divergences = 0
        self.hits = 0
        self.correct = dict.fromkeys(POSITIONS, 0)
        self.individual = dict.fromkeys(POSITIONS, 0)

    def record(self, phase: str, **fields: Any) -> None:
        power = self.probes.power()
        row = dict(
            phase=phase,
            context=self.cfg.context_length,
            power_source=power["source"],
            battery=power["battery_percent"],
            **fields,
        )
        print(
            json.dumps(row, allow_nan=False, separators=(",", ":")),
            file=self.out,
            flush=True,
        )
        bench.check_power(power, self.cfg.power_source)

    def calibrate(self, doc: Document) -> tuple[int, int]:
        # Ask the running tokenizer via context_usage and cancel immediately.
        # A rendering above capacity is explicitly recorded and retried smaller.
        lo, hi = window(self.cfg.context_length)
        n = self.cfg.context_length // 40
        for attempt in range(6):
            rid = f"size-{doc.seed}-{attempt}"
            body = request(rid, doc.seed, user(doc.prompt(n)), "size", False)
            probe = self.client.interrupt(body, self.cfg.timeout)
            self.record("calibration", seed=doc.seed, sentences=n, **probe)
            if probe.get("overflow"):
                n = n * 9 // 10
            else:
                used = probe["in"]
                if lo <= used <= hi:
                    return n, used
                n = n * (lo + hi) // (2 * used)
            if not 1 <= n <= self.cfg.context_length // 4:
                break
        raise qb.ProtocolError("failed to fit the retrieval document")

    def run(self, seed: int) -> None:
        doc = Document(seed)
        count, used = self.calibrate(doc)
        base = doc.prompt(count)
        branch = doc.prompt(count, True)
        positions = [round(base.index(k) / len(base), 4) for k in doc.keys]
        self.record(
            "document", seed=seed, sentences=count, marker_char_fractions=positions
        )
        codes = dict(zip(POSITIONS, doc.codes))
        changed = {**codes, "middle": doc.replacement}
        checks: dict[str, Row] = {}

        def measure(
            phase: str,
            messages: Messages,
            expected: dict[str, str],
            owner: str = "A",
            reuse: bool = False,
            compare: str = "",
            allow_hit: bool = False,
        ) -> str:
            body = request(f"{phase}-{seed}", seed, messages, owner, reuse)
            row = self.client.measure(body, self.cfg.timeout)
            answer = self.client.reply
            row.update(
                seed=seed,
                owner=owner,
                reuse=reuse,
                prompt_sha=bench.digest(json.dumps(messages)),
                **score(answer, expected),
            )
            if compare:
                row.update(
                    compared_to=compare, identical=identical(checks[compare], row)
                )
                if not row["identical"]:
                    self.divergences += 1
                elif not reuse and checks[compare]["cached"]:
                    row["ttft_saved_ms"] = round(
                        row["ttft_ms"] - checks[compare]["ttft_ms"], 3
                    )
            self.record(phase, **row)
            if row["cached"] and not allow_hit:
                raise qb.ProtocolError(f"unexpected prefix reuse at {phase}")
            if row["cached"]:
                self.hits += 1
            checks[phase] = row
            return answer

        measure("cold", user(base), codes)
        if checks["cold"]["in"] != used:
            raise qb.ProtocolError("token count changed after calibration")
        for key in POSITIONS:
            self.correct[key] += int(checks["cold"]["recall"][key])
        if self.cfg.single_probes:
            for i, key in enumerate(POSITIONS):
                tag = "single_" + key
                measure(tag, user(doc.single(count, i)), {key: codes[key]})
                self.individual[key] += int(checks[tag]["recall"][key])
        if self.cfg.retrieval_only:
            return
        answer = measure("prime", user(base), codes, reuse=True, compare="cold")
        follow = continuation(user(base), answer, doc.follow)
        middle = {"middle": doc.codes[1]}
        measure("follow", follow, middle, reuse=True, allow_hit=True)
        # A recurrent state which only supports strict extension cannot be
        # reused across the edit. Snapshot-based models may restore a prefix.
        edited = measure(
            "branch",
            user(branch),
            changed,
            reuse=True,
            allow_hit=self.cfg.family in ("nemochonk", "muse_glimmer"),
        )
        # Reproduce a strict extension under a different owner. Replaying a
        # shorter prompt would miss leaks in append-only recurrent models.
        switch = continuation(user(branch), edited, doc.follow)
        edited_middle = {"middle": doc.replacement}
        measure("switch", switch, edited_middle, owner="B", reuse=True)
        measure("switch_uncached", switch, edited_middle, owner="B", compare="switch")
        measure("branch_uncached", user(branch), changed, compare="branch")
        measure("follow_uncached", follow, middle, compare="follow")
        cancel = continuation(user(base), answer, EN["cancel_question"])
        result = self.client.interrupt(
            request(f"cancel-{seed}", seed, cancel, "A", True),
            self.cfg.timeout,
            on_delta=True,
        )
        self.record("cancel_after_delta", seed=seed, **result)
        measure("resume", user(base), codes, reuse=True, compare="cold")


def execute(cfg: argparse.Namespace, out: TextIO) -> None:
    with tempfile.TemporaryDirectory(prefix="tb-ctx-") as work:
        argv, env = bench.launch(cfg, bench.Arm("context", 0, cfg.binary), Path(work))
        bench.check_power(qb.SystemProbes().power(), cfg.power_source)
        binary = qb.sha256_file(cfg.binary)
        identity = bench_media.metadata(cfg.model)
        start = time.monotonic()
        client = ContextMeter(argv, env, "context", cfg.context_length)
        try:
            ready = client.ready(cfg.timeout)
            run = Campaign(client, cfg, out)
            run.record(
                "ready",
                family=cfg.family,
                model=cfg.model.name,
                binary=binary,
                model_stat_sha=identity,
                backend=ready.get("backend"),
                max_tokens=24,
                temperature=0,
                mtp=False,
                dflash2=False,
                load_ms=round(1000 * (time.monotonic() - start), 3),
                load_phys_mib=round(
                    bench.usage(client.proc.pid)["phys"] / bench.MIB, 2
                ),
            )
            for seed in cfg.seed:
                run.run(seed)
        finally:
            client.close()
        if client.proc.returncode != 0:
            raise qb.ProtocolError("bridge did not exit cleanly")
        if (
            bench_media.metadata(cfg.model) != identity
            or qb.sha256_file(cfg.binary) != binary
        ):
            raise qb.ContaminationError(
                "model metadata or engine changed during the campaign"
            )
        run.record(
            "summary",
            divergences=run.divergences,
            cache_hits=run.hits,
            cold_correct=run.correct,
            single_correct=run.individual if cfg.single_probes else None,
            cold_trials=len(cfg.seed),
        )
        if run.divergences:
            raise qb.ProtocolError(
                f"{run.divergences} cached versus uncached divergences"
            )


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--binary", required=True, type=Path)
    p.add_argument("--model", required=True, type=Path)
    p.add_argument(
        "--context-length", type=int, default=4096, choices=[4096, 8192, 32768, 65536]
    )
    p.add_argument("--seed", action="append", type=int)
    p.add_argument("--retrieval-only", action="store_true")
    p.add_argument(
        "--single-probes",
        action="store_true",
        help="also ask for each code individually on the same uncached document",
    )
    p.add_argument("--timeout", type=float, default=600)
    p.add_argument("--power-source", choices=("AC", "Battery"), default="AC")
    p.add_argument("--output", type=Path, required=True)
    p.add_argument("--lock", type=Path, default=qb.default_gpu_lock_path())
    cfg = p.parse_args()
    cfg.seed = cfg.seed or [42]
    if (
        not 0 < cfg.timeout <= 3600
        or any(not 0 <= s < 2**64 for s in cfg.seed)
        or len(set(cfg.seed)) != len(cfg.seed)
    ):
        p.error("expected a bounded timeout and distinct unsigned 64-bit seeds")
    cfg.model = cfg.model.resolve(strict=True)
    cfg.binary = cfg.binary.resolve(strict=True)
    cfg.family = stock.model_type(cfg.model)
    if cfg.family not in ("lfm3", "qwen4_moe", "nemochonk", "muse_glimmer"):
        p.error("expected a supported text model")
    lock = qb.acquire_shared_lock(cfg.lock, timeout=30)
    try:
        with cfg.output.open("x", encoding="utf-8") as out:
            execute(cfg, out)
    finally:
        qb.release_lock(lock)


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, signal.default_int_handler)
    main()
