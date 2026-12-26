"""Exercise trellis-server over loopback on macOS, with a CPU fixture by default.

python3 -B tools/inference/stress_api.py --server server/build/trellis-server --requests 60 --output api.jsonl

For a bounded soak add --seconds 1800. Only --metal MODEL opts into real
inference and the shared GPU lock. Add --cache-check to require a cache hit on
a follow-up and a miss when switching owners. The crash probe is fixture-only.
The main request count excludes startup, cache, cancellation and health probes.
Timed runs satisfy both minima and complete the final 12-request replay block.
RSS and physical memory are bytes. Sampled peaks can miss short-lived spikes.
"""

from __future__ import annotations

import argparse
import ctypes as ct
import json
import os
import secrets
import select
import signal
import socket
import subprocess
import sys
import tempfile
import time
from collections.abc import Iterator
from concurrent.futures import ThreadPoolExecutor, wait
from contextlib import ExitStack, closing, contextmanager
from http.client import HTTPConnection, HTTPResponse
from pathlib import Path
from statistics import median
from typing import Any, TextIO

import bench_pairs
import bench_trellis as bench
from api import stress_api_fixture as fixture
from api.check_local_api import SERVER
from models import qualify_bridge as qb

HOST = "127.0.0.1"
CHAT, MESSAGES, OLLAMA = "/v1/chat/completions", "/v1/messages", "/api/chat"
ROUTES = CHAT, MESSAGES, OLLAMA
JSON = dict[str, Any]
CYCLE = 48  # Both clients, three routes, four prompt lengths and both stream modes.
FIRST_SAMPLE = 0.01
SAMPLE_INTERVAL = 0.25
METRICS = ("rss", "phys", "fds")
PROCESSES = ("server", "bridge")


def require(ok: bool, label: str) -> None:
    if not ok:
        raise ValueError(label)


def ms(start: float) -> float:
    return round(1000 * (time.monotonic() - start), 3)


def children(pid: int) -> list[int]:
    buf = (ct.c_int * 8)()
    n = ct.CDLL(None).proc_listchildpids(pid, buf, ct.sizeof(buf))
    require(0 <= n < len(buf), "unexpected child process count")
    return list(buf[:n])


def resources(pid: int) -> JSON:
    stats = bench.usage(pid)
    # Darwin PROC_PIDLISTFDS returns an array of 8-byte proc_fdinfo records.
    fds = (ct.c_uint64 * 4096)()
    n = ct.CDLL(None).proc_pidinfo(pid, 1, 0, fds, ct.sizeof(fds))
    require(0 < n < ct.sizeof(fds) and n % 8 == 0, "cannot count descriptors")
    return {"rss": stats["rss"], "phys": stats["phys"], "fds": n // 8}


def window_size(n: int) -> int:
    """Compare disjoint complete schedule cycles after one cycle of warm-up.

    pre: n >= 0
    post: 0 <= __return__ <= 480 and __return__ % 48 == 0
    post: (__return__ == 0) == (n < 144)
    post: __return__ == 0 or 48 + 2 * __return__ <= n - n % 48
    """
    cycles = n // CYCLE
    return CYCLE * min(10, max(0, (cycles - 1) // 2))


def latency_windows(samples: list[float]) -> JSON | None:
    width = window_size(len(samples))
    if not width:
        return None
    end = len(samples) // CYCLE * CYCLE

    def window(offset: int) -> JSON:
        values = samples[offset : offset + width]
        return {
            "index": offset,
            "p50_ms": round(median(values), 3),
            "p95_ms": bench_pairs.p95(values),
        }

    first, last = window(CYCLE), window(end - width)
    return {
        "requests_per_window": width,
        "first": first,
        "last": last,
        "p95_delta_ms": round(last["p95_ms"] - first["p95_ms"], 3),
    }


def growth(start: JSON, end: JSON, peak: JSON) -> JSON:
    """Compare two idle snapshots, with separate observed maxima under load."""
    result = {}
    for name in PROCESSES:
        result[name] = {
            "start": start[name],
            "end": end[name],
            "delta": {k: end[name][k] - start[name][k] for k in METRICS},
            "sampled_peak": {k: max(peak[name][k], end[name][k]) for k in METRICS},
        }
    return result


def chat(prompt: Any, **settings: Any) -> JSON:
    return {"messages": [{"role": "user", "content": prompt}], **settings}


def schedule(i: int) -> tuple[int, bool, int]:
    """Within a 12-request block replay each prompt in the opposite mode.

    pre: i >= 0
    post: 0 <= __return__[0] < 3 and 0 <= __return__[2] < 4
    post: __return__[0] == ((i % 6) // 2)
    post: __return__[1] == (i % 2 == (i % 12) // 6)
    post: __return__[2] == ((i % 6) // 2 + i // 12 + i % 2) % 4
    """
    pair = i // 2
    return pair % 3, (i + pair // 3) % 2 == 0, (pair % 3 + pair // 6 + i % 2) % 4


def workload(i: int, tokens: int) -> tuple[str, JSON, str]:
    route, stream, pad = schedule(i)
    path = ROUTES[route]
    user = "AB"[i % 2]
    case = bench.Case(("short", "code", "text")[route], (0, 37, 241, 5)[pad], tokens, 0)
    prompt = case.prompt()
    body = chat(prompt, stream=stream, temperature=0, max_tokens=tokens)
    if path == CHAT:
        body.update(seed=42, user=user, prompt_cache_key="shared")
        if stream:
            body["stream_options"] = {"include_usage": True}
    elif path == MESSAGES:
        body.update(metadata={"user_id": user})
    else:
        body = chat(
            prompt, stream=stream, options={"temperature": 0, "seed": 42, "num_predict": tokens}
        )
    return path, body, prompt


def events(res: HTTPResponse, path: str, secret: bytes) -> Iterator[JSON]:
    """Decode complete UTF-8 lines even if a scalar spans socket reads."""
    sse = path != OLLAMA
    mime = "text/event-stream" if sse else "application/x-ndjson"
    require(res.getheader("Content-Type", "").startswith(mime), "wrong stream content type")
    done = False
    for raw in res:
        require(secret not in raw, "credential in stream")
        line = raw.decode("utf-8").strip()
        if not line or (sse and line.startswith(("event:", ":"))):
            continue
        require(not done, "data after stream terminator")
        if sse:
            require(line.startswith("data: "), "bad SSE framing")
            line = line[6:]
        if path == CHAT and line == "[DONE]":
            done = True
            continue
        obj = json.loads(line)
        require("error" not in obj, "stream error")
        if path == MESSAGES:
            done = obj.get("type") == "message_stop"
        elif path == OLLAMA:
            done = obj.get("done") is True
        yield obj
    require(done, "truncated stream")


def text(row: JSON, path: str) -> str:
    if path == CHAT:
        if not row["choices"]:
            return ""
        choice = row["choices"][0]
        msg = choice.get("delta") or choice.get("message") or {}
        return msg.get("content") or msg.get("reasoning_content") or ""
    if path == MESSAGES:
        if row.get("type") == "message":
            return "".join(b.get("text") or b.get("thinking", "") for b in row["content"])
        delta = row.get("delta", {})
        return delta.get("text") or delta.get("thinking", "")
    return row["message"].get("content") or row["message"].get("thinking", "")


def accounting(
    rows: list[JSON], path: str, limit: int, *, tool: bool = False
) -> tuple[int, int, str, int | None]:
    cached: int | None = None
    if path == OLLAMA:
        end = rows[-1]
        require(end["done"] is True, "missing Ollama terminator")
        inp, out, stop = end["prompt_eval_count"], end["eval_count"], end["done_reason"]
    elif path == CHAT:
        usage = rows[-1]["usage"]
        inp, out = usage["prompt_tokens"], usage["completion_tokens"]
        details = usage.get("prompt_tokens_details")
        require(isinstance(details, dict), "missing prompt token details")
        cached = details.get("cached_tokens")
        require(type(cached) is int and 0 <= cached <= inp, "invalid cached prompt count")
        require(inp + out == usage["total_tokens"], "invalid total token count")
        stops = [
            c["finish_reason"] for row in rows for c in row["choices"] if c.get("finish_reason")
        ]
        (stop,) = stops
    else:
        (end,) = (r for r in rows if r["type"] in ("message_delta", "message"))
        usage = end["usage"]
        fresh, cached = usage["input_tokens"], usage.get("cache_read_input_tokens")
        created = usage.get("cache_creation_input_tokens")
        require(type(fresh) is int and fresh >= 0, "invalid uncached input count")
        require(type(created) is int and created == 0, "invalid cache creation count")
        if type(cached) is not int or cached < 0:
            raise ValueError("invalid cached input count")
        inp, out = fresh + cached, usage["output_tokens"]
        stop = end.get("delta", end)["stop_reason"]
    require(type(inp) is int and inp > 0 and type(out) is int and 0 < out <= limit, "invalid usage")
    if tool:
        require(
            stop == {CHAT: "tool_calls", MESSAGES: "tool_use", OLLAMA: "stop"}[path],
            "invalid tool finish reason",
        )
    else:
        require(stop in ("stop", "length", "end_turn", "max_tokens"), "invalid finish reason")
    return inp, out, stop, cached


class Run:
    child: int

    def __init__(self, cfg: argparse.Namespace, out: TextIO, home: Path):
        self.cfg, self.out, self.home = cfg, out, home
        self.secret = secrets.token_hex(32)
        self.live = cfg.metal is not None
        self.timeout = 120 if self.live else 5
        self.start = time.monotonic()
        self.statuses: dict[int, int] = {}
        self.swap = bench.system_memory()[1]
        self.measured: list[float] = []
        self.matched = 0
        self.restarts = 0
        self.seen: set[int] = set()
        self.bridge_change: str | None = None
        self.active_samples = 0
        self.peak = {name: dict.fromkeys(METRICS, 0) for name in PROCESSES}
        self.load: JSON = {}

    def record(self, kind: str, **fields: Any) -> None:
        row = dict(kind=kind, t_ms=ms(self.start), **fields)
        print(json.dumps(row, allow_nan=False, separators=(",", ":")), file=self.out, flush=True)

    def pressure(self) -> tuple[int, float]:
        level, swap = bench.system_memory()
        require(level < 4 and swap - self.swap < 3072, "critical memory pressure or swap growth")
        return level, swap

    def check_children(self) -> None:
        observed = children(self.pid)
        self.seen.update(observed)
        if hasattr(self, "child") and observed != [self.child] and not self.bridge_change:
            if not observed:
                self.bridge_change = "exited"
            elif self.child not in observed:
                self.bridge_change = "replaced"
            else:
                self.bridge_change = "extra_child"
            self.record(
                "bridge_change",
                reason=self.bridge_change,
                children=len(observed),
                completed=len(self.measured),
            )
            raise RuntimeError("unexpected bridge exit, restart or extra child")

    def sample(self, *, detailed: bool = True) -> JSON:
        level, swap = self.pressure()
        self.check_children()
        snapshot = {
            "pressure": level,
            "swap_mib": swap,
            "server": resources(self.pid),
            "bridge": resources(self.child),
        }
        if self.live and detailed:
            probes = qb.SystemProbes()
            power = probes.power()
            bench.check_power(power, self.cfg.power_source)
            snapshot.update(
                power_source=power["source"],
                battery=power["battery_percent"],
                metal_mib=probes.gpu()["in_use_mib"],
            )
        return snapshot

    def observe(self, completed: int, *, active: bool = False) -> JSON:
        # Avoid spawning pmset and ioreg while requests are in progress.
        snapshot = self.sample(detailed=not active)
        for name in PROCESSES:
            for key, peak in self.peak[name].items():
                self.peak[name][key] = max(peak, snapshot[name][key])
        if active:
            self.active_samples += 1
        self.record("inflight" if active else "sample", completed=completed, **snapshot)
        return snapshot

    def submit(
        self, path: str, body: JSON | bytes | None = None, auth: bool = True
    ) -> HTTPConnection:
        conn = HTTPConnection(HOST, self.port, timeout=self.timeout)
        headers = {"Connection": "close", "Content-Type": "application/json"}
        if auth:
            if path == MESSAGES:
                headers["x-api-key"] = self.secret
            else:
                headers["Authorization"] = "Bearer " + self.secret
        payload = json.dumps(body, ensure_ascii=False).encode() if isinstance(body, dict) else body
        try:
            conn.request("GET" if body is None else "POST", path, payload, headers)
        except BaseException:
            conn.close()
            raise
        return conn

    def decode(self, r: HTTPResponse, status: int = 200) -> JSON:
        data = r.read()
        require(self.secret.encode() not in data, "credential in response")
        require(r.status == status, f"HTTP {r.status} instead of {status}")
        doc = json.loads(data.decode())
        require(bool(doc.get("error")) == (status >= 400), "invalid error envelope")
        return doc

    def probe(
        self, path: str, body: JSON | bytes | None = None, status: int = 200, auth: bool = True
    ) -> JSON:
        with closing(self.submit(path, body, auth)) as c, c.getresponse() as r:
            doc = self.decode(r, status)
            self.statuses[status] = self.statuses.get(status, 0) + 1
            return doc

    def wait(self, **expected: Any) -> None:
        start = time.monotonic()
        while True:
            state = self.probe("/health")
            if all(state[k] == v for k, v in expected.items()):
                return
            if time.monotonic() - start > self.timeout:
                raise TimeoutError(f"health never reached {expected}, last {state}")
            time.sleep(0.01)

    def turn(self, i: int) -> JSON:
        path, body, prompt = workload(i, self.cfg.tokens)
        start = time.monotonic()
        first = None
        rows = []
        with closing(self.submit(path, body)) as c, c.getresponse() as r:
            headers = ms(start)
            if body["stream"]:
                require(r.status == 200, f"stream HTTP {r.status}")
                for row in events(r, path, self.secret.encode()):
                    if first is None and text(row, path):
                        first = ms(start)
                    rows.append(row)
                require(first is not None, "no visible stream delta")
            else:
                rows.append(self.decode(r))
        elapsed = ms(start)
        inp, out, stop, cached = accounting(rows, path, self.cfg.tokens)
        answer = "".join(text(row, path) for row in rows)
        require(bool(answer), "empty answer")
        if not self.live:
            require(
                answer == fixture.reply(prompt) and (inp, out) == (5, 2), "mixed client responses"
            )
        return {
            "index": i,
            "client": i % 2,
            "route": path,
            "stream": body["stream"],
            "status": 200,
            "prompt_sha": bench.digest(prompt),
            "answer_sha": bench.digest(answer),
            "prompt_tokens": inp,
            "cached_prompt_tokens": cached,
            "evaluated_prompt_tokens": inp - cached if cached is not None else None,
            "completion_tokens": out,
            "stop": stop,
            "headers_ms": headers,
            "first_delta_ms": first,
            "wall_ms": elapsed,
        }

    def exchange(self, path: str, body: JSON) -> list[JSON]:
        if not body["stream"]:
            return [self.probe(path, body)]
        with closing(self.submit(path, body)) as c, c.getresponse() as r:
            require(r.status == 200, f"stream HTTP {r.status}")
            return list(events(r, path, self.secret.encode()))

    def cache_check(self) -> None:
        """Only change the owner on a strict extension of the last response."""
        for path in (CHAT, MESSAGES):
            messages = []
            for phase in ("prime", "follow", "switch"):
                owner = "probe-B" if phase == "switch" else "probe-A"
                stream = phase == "follow"
                messages.append({"role": "user", "content": "Reply with only the word blue."})
                body: JSON = {
                    "messages": messages,
                    "temperature": 0,
                    "max_tokens": 24,
                    "stream": stream,
                }
                if path == CHAT:
                    body.update(user=owner, prompt_cache_key="cache-check", enable_thinking=False)
                    if stream:
                        body["stream_options"] = {"include_usage": True}
                else:
                    body.update(metadata={"user_id": owner}, thinking={"type": "disabled"})
                rows = self.exchange(path, body)
                inp, generated, stop, cached = accounting(rows, path, 24)
                answer = "".join(text(row, path) for row in rows)
                require(bool(answer), "empty cache probe reply")
                messages.append({"role": "assistant", "content": answer})
                self.record(
                    "cache",
                    phase=phase,
                    route=path,
                    stream=stream,
                    prompt_tokens=inp,
                    cached_prompt_tokens=cached,
                    completion_tokens=generated,
                    stop=stop,
                )
                if phase == "follow":
                    require(bool(cached), f"no cache hit on {path} follow-up")
                else:
                    require(cached == 0, f"unexpected cache hit on {path} {phase}")

    def fixture_tool_turn(self, path: str, stream: bool) -> str | None:
        """Replay a native tool response, including IDs and typed arguments, over HTTP."""
        schema, expected = fixture.tool_payload(stream)
        tool = {"type": "function", "function": {"name": "weather", "parameters": schema}}
        body = chat("tools-deep" if stream else "tools", tools=[tool], stream=stream)
        if path == MESSAGES:
            body.update(max_tokens=32, tools=[{"name": "weather", "input_schema": schema}])
        if path == CHAT:
            body["tool_choice"] = "required"
            if stream:
                body["stream_options"] = {"include_usage": True}

        rows = self.exchange(path, body)
        require(accounting(rows, path, 32, tool=True)[:2] == (5, 2), "tool counts")
        result = "23 °C"
        if path == MESSAGES:
            if stream:
                (block,) = [
                    row["content_block"] for row in rows if row["type"] == "content_block_start"
                ]
                chunks = [
                    row["delta"]["partial_json"]
                    for row in rows
                    if row["type"] == "content_block_delta"
                ]
                block["input"] = json.loads("".join(chunks))
            else:
                (block,) = rows[0]["content"]
            cid = block["id"]
            require(
                block["type"] == "tool_use" and cid.startswith("toolu_"),
                "Anthropic tool ID",
            )
            name, args = block["name"], block["input"]
            assistant = {"role": "assistant", "content": [block]}
            reply = {
                "role": "user",
                "content": [{"type": "tool_result", "tool_use_id": cid, "content": result}],
            }
        else:
            if path == CHAT:
                messages = [
                    c["delta" if stream else "message"] for row in rows for c in row["choices"]
                ]
            else:
                messages = [row["message"] for row in rows]
            (call,) = [t for msg in messages for t in msg.get("tool_calls", [])]
            cid = call.get("id")
            name, args = call["function"]["name"], call["function"]["arguments"]
            reply = {"role": "tool", "content": result}
            if path == CHAT:
                require(cid.startswith("call_"), "OpenAI tool ID")
                if stream:
                    require(call.pop("index") == 0, "OpenAI tool index")
                args = json.loads(args)
                reply["tool_call_id"] = cid
                body.pop("tool_choice")
            else:
                require(cid is None, "Ollama should not require an ID")
                reply["tool_name"] = name
            assistant = {"role": "assistant", "content": "", "tool_calls": [call]}
        require(name == "weather" and args == expected, "tool payload")
        body["messages"].extend([assistant, reply])
        answer = self.exchange(path, body)
        inp, out, _, cached = accounting(answer, path, 32)
        require((inp, out) == (5, 2), "reply counts")
        require(cached == (None if path == OLLAMA else 3), "reply cache count")
        require(
            "".join(text(row, path) for row in answer) == "Très doux 🍀",
            "bad tool reply",
        )
        return cid

    def fixture_roundtrips(self) -> None:
        def owner(**extra: Any) -> str:
            result = self.probe(CHAT, chat("cache", prompt_cache_key="shared", **extra))
            return result["choices"][0]["message"]["content"]

        a = owner(user="A")
        require(
            a == owner(user="A") and len({a, owner(user="B"), owner(user="anon"), owner()}) == 4,
            "cache owner mismatch",
        )
        ids = set()
        for path in ROUTES:
            for stream in (False, True):
                cid = self.fixture_tool_turn(path, stream)
                if cid is not None:
                    require(cid not in ids, "tool call ID reused across generations")
                    ids.add(cid)
        parts = [
            {"type": "text", "text": "Été "},
            {"type": "image_url", "image_url": {"url": "data:image/png;base64,AA=="}},
            {"type": "text", "text": "hiver"},
        ]
        require(text(self.probe(CHAT, chat(parts)), CHAT) == "Été hiver", "multimodal order")
        fmt = {
            "type": "json_schema",
            "json_schema": {"name": "example", "schema": {"type": "object"}},
        }
        self.probe(CHAT, chat("incomplete", response_format=fmt), 502)
        require(
            json.loads(text(self.probe(CHAT, chat("valid", response_format=fmt)), CHAT))
            == {"ok": True},
            "schema recovery",
        )
        self.record(
            "fixture",
            cache_owners=4,
            tool_roundtrip=True,
            tool_turns=6,
            image_order=True,
            schema_recovery=True,
        )

    def blocked(self, label: str) -> HTTPConnection:
        conn = self.submit(CHAT, chat(label))
        start = time.monotonic()
        while not (self.home / label).exists():
            if time.monotonic() - start > 5:
                conn.close()
                raise TimeoutError("fixture not blocked")
            time.sleep(0.005)
        return conn

    def queue_and_restart(self) -> None:
        with closing(self.blocked("prefill")) as active:
            depth = self.probe("/v1/capabilities")["api"]["queue_depth"]
            require(depth == 16, "unexpected queue depth")
            with ExitStack() as pending:
                for i in range(depth):
                    pending.enter_context(
                        closing(self.submit(CHAT, chat("discarded", stream=bool(i % 2))))
                    )
                self.wait(busy=True, waiting=depth)
                self.probe(CHAT, chat("overflow"), 429)
                start = time.monotonic()
            self.wait(busy=True, waiting=0)
            queued_cancel = ms(start)
            with closing(self.submit(CHAT, chat("after queue", stream=True))) as next_client:
                self.wait(waiting=1)
                start = time.monotonic()
                active.close()
                with next_client.getresponse() as r:
                    admission = ms(start)
                    require(r.status == 200, "queued client rejected")
                    answer = "".join(
                        text(row, CHAT) for row in events(r, CHAT, self.secret.encode())
                    )
                    require(answer == fixture.reply("after queue"), "queued response mismatch")
            require((self.home / "prefill.cancelled").exists(), "no SIGUSR1 during prefill")
            self.record(
                "queue",
                depth=depth,
                overflow=429,
                queued_disconnect_ms=queued_cancel,
                cancel_to_admit_ms=admission,
            )
        with (
            closing(self.blocked("restart")) as active,
            closing(self.submit(CHAT, chat("waiting"))) as waiting,
        ):
            self.wait(waiting=1)
            old = self.child
            require(not self.live and children(self.pid) == [old], "expected disposable child")
            start = time.monotonic()
            os.kill(old, signal.SIGTERM)
            with active.getresponse() as r:
                self.decode(r, 502)
            with waiting.getresponse() as r:
                self.decode(r, 503)
            self.wait(ready=True)
            (self.child,) = children(self.pid)
            require(self.child != old, "bridge not replaced")
            require(not alive(old) and not alive(old, group=True), "old bridge still alive")
            self.seen.discard(old)
            self.restarts += 1
            result = self.probe(CHAT, chat("recovered"))
            require(text(result, CHAT) == fixture.reply("recovered"), "restart did not recover")
            self.record("restart", active=502, waiting=503, recovery_ms=ms(start), **self.sample())

    def disconnect(self) -> None:
        # A long answer leaves time for client B to queue behind client A.
        prompt = bench.PROMPTS["count"] if self.live else "decode"
        body = chat(prompt, stream=True, max_tokens=128, temperature=0, seed=42)
        with closing(self.submit(CHAT, body)) as c, c.getresponse() as r:
            require(r.status == 200, "cancel probe failed")
            for row in events(r, CHAT, self.secret.encode()):
                if text(row, CHAT):
                    break
            else:
                raise ValueError("no content to disconnect from")
            with closing(
                self.submit(CHAT, chat(bench.PROMPTS["short"], max_tokens=16, temperature=0))
            ) as b:
                self.wait(busy=True, waiting=1)
                start = time.monotonic()
                r.close()
                with b.getresponse() as following:
                    result = self.decode(following)
                require(bool(text(result, CHAT)), "empty response after disconnect")
        self.wait(ready=True)
        if not self.live:
            require((self.home / "decode.cancelled").exists(), "no SIGUSR1 during decode")
        self.record(
            "disconnect_after_delta",
            recovery_ms=ms(start),
            signal_observed=None if self.live else True,
            **self.sample(),
        )

    def exercise(self, pool: ThreadPoolExecutor) -> None:
        self.probe("/v1/models", auth=False, status=401)
        self.probe(CHAT, b'{"messages":', 400)
        self.probe(CHAT, chat("x", temperature=-1), 400)
        self.probe(CHAT, chat("x", stream=True, n=2), 400)
        self.probe(CHAT, chat("x", tool_choice="unknown"), 400)
        self.probe(CHAT, chat("x", response_format={"type": "json_schema"}), 400)
        self.wait(ready=True)
        if not self.live:
            self.fixture_roundtrips()
            self.queue_and_restart()
        if self.cfg.cache_check:
            self.cache_check()
        self.disconnect()
        initial = self.observe(0)
        warm = None
        start = time.monotonic()
        n = 0
        pairs: dict[int, tuple[Any, ...]] = {}
        # Do not stop a timed run until all stream/nonstream replays are checked.
        while (
            n < self.cfg.requests
            or time.monotonic() - start < self.cfg.seconds
            or (self.cfg.seconds > 0 and n % 12 != 0)
        ):
            count = 1 if n + 1 == self.cfg.requests and not self.cfg.seconds else 2
            futures = [pool.submit(self.turn, i) for i in range(n, n + count)]
            deadline = time.monotonic() + self.timeout
            interval = FIRST_SAMPLE if self.cfg.seconds else 0.5
            while wait(futures, timeout=interval).not_done:
                if self.cfg.seconds:
                    self.observe(n, active=True)
                    interval = SAMPLE_INTERVAL
                else:
                    self.pressure()
                if time.monotonic() > deadline:
                    raise TimeoutError("request pair deadline")
            for f in futures:
                row = f.result()
                self.record("request", **row)
                self.measured.append(row["wall_ms"])
                i = row["index"]
                result = tuple(
                    row[k]
                    for k in (
                        "prompt_sha",
                        "answer_sha",
                        "prompt_tokens",
                        "completion_tokens",
                        "stop",
                    )
                )
                if i % 12 < 6:
                    pairs[i] = result
                else:
                    require(pairs.pop(i - 6) == result, f"stream/nonstream divergence at {i}")
                    self.matched += 1
            n += count
            snapshot = self.observe(n)
            if n == CYCLE:
                warm = snapshot
        self.wait(ready=True)
        end = self.sample()
        elapsed = ms(start)
        self.record("healthy", requests=n, workload_ms=elapsed, **end)
        baseline = 0
        if warm is not None and n >= 2 * CYCLE:
            baseline, initial = CYCLE, warm
        self.load = {
            "workload_ms": elapsed,
            "timed_seconds": self.cfg.seconds,
            "inflight_samples": self.active_samples,
            "baseline_completed": baseline,
            "resources": growth(initial, end, self.peak),
            "latency_windows": latency_windows(self.measured),
            "unpaired_requests": len(pairs),
        }

    @contextmanager
    def server(self) -> Iterator[None]:
        home = self.home
        env = {
            "PATH": os.defpath,
            "LANG": "en_US.UTF-8",
            "HOME": str(home),
            "TMPDIR": str(home),
            "TRELLIS_BLOOD_SERVER_TOKEN": self.secret,
        }
        if self.live:
            bench.check_power(qb.SystemProbes().power(), self.cfg.power_source)
            engine = self.cfg.engine or self.cfg.server.with_name("lfm3_blood")
            model = self.cfg.metal.resolve(strict=True)
            if self.cfg.draft:
                env["TRELLIS_BLOOD_DFLASH2"] = str(self.cfg.draft.resolve(strict=True))
        else:
            engine, model = home / "bridge", home / "fixture"
            engine.write_bytes(
                f"#!{sys.executable}\n".encode() + Path(fixture.__file__).read_bytes()
            )
            engine.chmod(0o700)
        with socket.socket() as probe:
            probe.bind((HOST, 0))
            self.port = probe.getsockname()[1]
        args = [
            self.cfg.server,
            "--host",
            HOST,
            "--port",
            str(self.port),
            "--engine",
            engine.resolve(strict=True),
            "--model",
            model,
            "--context-length",
            "2048",
        ]
        require(bench.system_memory()[0] < 4, "critical memory pressure")
        start = time.monotonic()
        with (
            tempfile.TemporaryFile() as log,
            subprocess.Popen(
                args,
                cwd=home,
                stdout=subprocess.PIPE,
                stderr=log,
                env=env,
                stdin=subprocess.DEVNULL,
                start_new_session=True,
            ) as proc,
        ):
            self.pid = proc.pid
            try:
                if proc.stdout is None:
                    raise RuntimeError("no startup pipe")
                if not select.select([proc.stdout], [], [], 65 if self.live else 5)[0]:
                    raise TimeoutError("no ready event")
                require(
                    os.read(proc.stdout.fileno(), 4096) == b'{"type":"ready"}\n', "startup failed"
                )
                (self.child,) = children(proc.pid)
                self.seen.add(self.child)
                self.record(
                    "ready",
                    backend="metal" if self.live else "fixture",
                    startup_ms=ms(start),
                    context=2048,
                    limit=self.cfg.tokens,
                    draft=bool(self.cfg.draft),
                    **self.sample(),
                )
                yield
            finally:
                try:
                    if proc.poll() is None:
                        self.check_children()
                finally:
                    self.shutdown(proc)
                log.seek(0)
                require(not any(self.secret.encode() in line for line in log), "credential in log")
            require(proc.returncode == 0, "server did not stop cleanly")
            require(self.live or (home / "eof").exists(), "no bridge EOF")

    def shutdown(self, proc: subprocess.Popen[bytes]) -> None:
        start = time.monotonic()
        if proc.poll() is None:
            proc.terminate()
        try:
            proc.wait(5)
        except subprocess.TimeoutExpired:
            for child in children(proc.pid):
                os.kill(child, signal.SIGKILL)
            proc.kill()
            proc.wait(5)
            raise
        finally:
            # The bridge is in its own group, distinct from the server session leader.
            survivors = sum(alive(pid) for pid in self.seen)
            groups = sum(alive(pid, group=True) for pid in self.seen | {proc.pid})
            self.record(
                "shutdown",
                elapsed_ms=ms(start),
                children=survivors,
                orphan_groups=groups,
                exit_code=proc.returncode,
            )
        require(not survivors and not groups, "server or bridge process still alive")


def alive(pid: int, *, group: bool = False) -> bool:
    try:
        (os.killpg if group else os.kill)(pid, 0)
    except ProcessLookupError:
        return False
    return True


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", type=Path, default=SERVER)
    parser.add_argument("--metal", type=Path, metavar="MODEL")
    parser.add_argument("--engine", type=Path)
    parser.add_argument("--draft", type=Path)
    parser.add_argument(
        "--cache-check", action="store_true", help="probe multi-turn cache isolation"
    )
    parser.add_argument("--power-source", choices=("AC", "Battery"), default="AC")
    parser.add_argument("--requests", type=int, default=60)
    parser.add_argument("--seconds", type=float, default=0)
    parser.add_argument("--tokens", type=int, default=32)
    parser.add_argument("--output", type=Path, required=True)
    cfg = parser.parse_args()
    if not cfg.metal and (cfg.engine or cfg.draft):
        parser.error("--engine and --draft require --metal MODEL")
    if not (1 <= cfg.requests <= 100000 and 0 <= cfg.seconds <= 7200 and 2 <= cfg.tokens <= 512):
        parser.error("requests must be 1..100000, seconds 0..7200 and tokens 2..512")
    cfg.server = cfg.server.resolve(strict=True)
    with cfg.output.open("x") as out, tempfile.TemporaryDirectory(prefix="api-") as tmp:
        lock = qb.acquire_shared_lock(qb.default_gpu_lock_path(), timeout=10) if cfg.metal else None
        run = None
        try:
            run = Run(cfg, out, Path(tmp))
            with ThreadPoolExecutor(max_workers=2) as pool, run.server():
                run.exercise(pool)
            sample = run.measured
            report = {
                "requests": len(sample),
                "matched_pairs": run.matched,
                "p50_ms": round(median(sample), 3),
                "p95_ms": bench_pairs.p95(sample),
                "probes": run.statuses,
                "failures": 0,
                "fixture_restarts": run.restarts,
                "unexpected_bridge_change": run.bridge_change,
                **run.load,
            }
            run.record("summary", **report)
            print(json.dumps(report))
        except BaseException as exc:
            # Never include exceptions, bodies or credentials in the persisted result.
            failure: JSON = {"kind": "failure", "failures": 1, "error": type(exc).__name__}
            if run is not None:
                failure.update(
                    requests=len(run.measured),
                    matched_pairs=run.matched,
                    fixture_restarts=run.restarts,
                    unexpected_bridge_change=run.bridge_change,
                )
            print(json.dumps(failure), file=out)
            raise
        finally:
            qb.release_lock(lock)


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, signal.default_int_handler)
    main()
