#!/usr/bin/env python3
"""Integration test for the native Blood LFM3 CLI (`runtime-info`, `list --json`, Rune bridge v1).

Usage: check_bridge.py <binary> <model_dir> <gpu_lock_file>
"""

from __future__ import annotations

import fcntl
import json
import math
import os
import resource
import select
import signal
import subprocess
import sys
import tempfile
import time
from collections import deque
from contextlib import suppress
from pathlib import Path
from typing import TypeGuard

CONTEXT_LENGTH = 2048
RSS_LIMIT = 8 * 1024 ** 3
MAX_LINE = 4 * 1024 * 1024
CMD_TIMEOUT = 60.0
LOCK_TIMEOUT = 300.0
LOAD_TIMEOUT = 240.0
GEN_TIMEOUT = 120.0
CANCEL_TIMEOUT = 30.0

PORTUGAL = "Réponds en français en une phrase : quelle est la capitale du Portugal ?"
FRANCE = "Et celle de la France ?"
ISOLATED = "Combien font deux plus deux ? Réponds avec le chiffre uniquement."
LONG_PROMPT = "Écris un très long texte en français sur l'histoire du Portugal, sans t'arrêter."


class CheckError(RuntimeError):
    pass


def _limit_rss():
    if hasattr(resource, "RLIMIT_RSS"):
        with suppress(OSError, ValueError):
            resource.setrlimit(resource.RLIMIT_RSS, (RSS_LIMIT, RSS_LIMIT))


def _is_int(value: object) -> TypeGuard[int]:
    return type(value) is int


def _brief(event):
    text = json.dumps(event, ensure_ascii=False, separators=(",", ":"))
    return text if len(text) <= 300 else text[:297] + "..."


def _tree_rss(pid):
    try:
        out = subprocess.check_output(
            ["ps", "-axo", "pid=,ppid=,rss="],
            stderr=subprocess.DEVNULL,
            text=True,
            timeout=2,
        )
    except (OSError, subprocess.SubprocessError):
        return None
    children: dict[int, list[int]] = {}
    rss = {}
    for line in out.splitlines():
        parts = line.split()
        if len(parts) != 3:
            continue
        try:
            p, pp, kb = int(parts[0]), int(parts[1]), int(parts[2])
        except ValueError:
            continue
        children.setdefault(pp, []).append(p)
        rss[p] = kb * 1024
    if pid not in rss:
        return None
    total, stack, seen = 0, [pid], set()
    while stack:
        p = stack.pop()
        if p in seen:
            continue
        seen.add(p)
        total += rss.get(p, 0)
        stack.extend(children.get(p, ()))
    return total


def _kill_process(proc, grace=3.0):
    if proc.poll() is not None:
        return
    try:
        proc.wait(timeout=grace)
        return
    except subprocess.TimeoutExpired:
        pass
    with suppress(OSError):
        os.killpg(proc.pid, signal.SIGTERM)
    with suppress(OSError):
        proc.terminate()
    try:
        proc.wait(timeout=2.0)
        return
    except subprocess.TimeoutExpired:
        pass
    with suppress(OSError):
        os.killpg(proc.pid, signal.SIGKILL)
    with suppress(OSError):
        proc.kill()
    with suppress(subprocess.TimeoutExpired, OSError):
        proc.wait(timeout=5.0)


def _run_simple(argv, env, timeout, label):
    try:
        proc = subprocess.Popen(
            argv,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            env=env,
            start_new_session=True,
            preexec_fn=_limit_rss,
        )
    except OSError as exc:
        raise CheckError(f"{label}: cannot execute {argv[0]}: {exc}") from exc
    try:
        out, err = proc.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        _kill_process(proc)
        with suppress(OSError, subprocess.SubprocessError):
            proc.communicate()
        raise CheckError(f"{label}: timed out after {timeout:.0f}s") from None
    if proc.returncode != 0:
        detail = err.decode("utf-8", "replace").strip()[-2000:]
        raise CheckError(f"{label}: exit status {proc.returncode}" + (f": {detail}" if detail else ""))
    return out.decode("utf-8", "replace"), err.decode("utf-8", "replace")


def parse_json_output(text, label):
    stripped = text.strip()
    if not stripped:
        raise CheckError(f"{label}: empty stdout")
    try:
        return json.loads(stripped)
    except json.JSONDecodeError as exc:
        raise CheckError(f"{label}: invalid JSON: {exc}") from exc


class Bridge:
    def __init__(self, argv, env):
        self.stderr_file = tempfile.TemporaryFile()
        try:
            self.proc = subprocess.Popen(
                argv,
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=self.stderr_file,
                bufsize=0,
                env=env,
                start_new_session=True,
                preexec_fn=_limit_rss,
            )
        except OSError as exc:
            self.stderr_file.close()
            raise CheckError(f"bridge: cannot execute {argv[0]}: {exc}") from exc
        assert self.proc.stdout is not None  # Popen(stdout=PIPE)
        self.fd = self.proc.stdout.fileno()
        os.set_blocking(self.fd, False)
        self.buf = bytearray()
        self.eof = False
        self.peak_rss = 0
        self.next_rss_check = 0.0
        self.recent: deque[dict] = deque(maxlen=20)

    def stderr_tail(self, limit=4000):
        try:
            fd = self.stderr_file.fileno()
            size = os.fstat(fd).st_size
            start = max(0, size - limit)
            return os.pread(fd, size - start, start).decode("utf-8", "replace").strip()
        except (OSError, ValueError):
            return ""

    def send_raw(self, data):
        assert self.proc.stdin is not None  # Popen(stdin=PIPE)
        if isinstance(data, str):
            data = data.encode("utf-8")
        view = memoryview(data)
        while view:
            try:
                n = self.proc.stdin.write(view)
            except (BrokenPipeError, OSError, ValueError) as exc:
                raise CheckError(f"bridge: cannot write stdin: {exc}") from exc
            if not isinstance(n, int) or n <= 0:
                raise CheckError("bridge: stdin write made no progress")
            view = view[n:]
        with suppress(OSError, ValueError):
            self.proc.stdin.flush()

    def send_json(self, obj):
        self.send_raw(json.dumps(obj, ensure_ascii=False, separators=(",", ":")) + "\n")

    def _parse_line(self, raw):
        if len(raw) > MAX_LINE:
            raise CheckError(f"bridge: event line exceeds {MAX_LINE} bytes")
        try:
            text = raw.decode("utf-8")
        except UnicodeDecodeError as exc:
            raise CheckError(f"bridge: invalid UTF-8 on stdout: {exc}") from exc
        if not text.strip():
            return None
        try:
            event = json.loads(text)
        except json.JSONDecodeError as exc:
            raise CheckError(f"bridge: non-JSON stdout line: {text[:200]!r}") from exc
        if not isinstance(event, dict) or not isinstance(event.get("type"), str):
            raise CheckError(f"bridge: malformed event: {text[:200]!r}")
        self.recent.append(event)
        return event

    def _check_rss(self, now):
        if now < self.next_rss_check:
            return
        self.next_rss_check = now + 0.5
        rss = _tree_rss(self.proc.pid)
        if rss is not None:
            self.peak_rss = max(self.peak_rss, rss)
            if self.peak_rss > RSS_LIMIT:
                raise CheckError(
                    f"bridge: RSS {self.peak_rss / 1024 ** 3:.2f} GiB exceeds 8 GiB cap"
                )

    def next_event(self, deadline, label):
        while True:
            now = time.monotonic()
            if deadline is not None and now >= deadline:
                raise CheckError(f"bridge: timed out waiting for {label}")
            nl = self.buf.find(b"\n")
            if nl >= 0:
                raw = bytes(self.buf[:nl])
                del self.buf[: nl + 1]
                event = self._parse_line(raw)
                if event is not None:
                    return event
                continue
            if len(self.buf) > MAX_LINE:
                raise CheckError(f"bridge: unterminated line exceeds {MAX_LINE} bytes")
            self._check_rss(now)
            if self.eof:
                if self.buf.strip():
                    raw = bytes(self.buf)
                    self.buf.clear()
                    event = self._parse_line(raw)
                    if event is not None:
                        return event
                    continue
                rc = self.proc.poll()
                raise CheckError(
                    f"bridge: stdout closed while waiting for {label}"
                    + (f" (exit {rc})" if rc is not None else "")
                )
            timeout = 0.25 if deadline is None else max(0.0, min(0.25, deadline - time.monotonic()))
            try:
                readable, _, _ = select.select([self.fd], [], [], timeout)
            except InterruptedError:
                continue
            if not readable:
                if self.proc.poll() is not None:
                    try:
                        chunk = os.read(self.fd, 65536)
                    except BlockingIOError:
                        chunk = b""
                    if chunk:
                        self.buf.extend(chunk)
                        continue
                    raise CheckError(
                        f"bridge: exited with status {self.proc.returncode} while waiting for {label}"
                    )
                continue
            try:
                chunk = os.read(self.fd, 65536)
            except BlockingIOError:
                continue
            if chunk:
                self.buf.extend(chunk)
                if len(self.buf) > MAX_LINE and b"\n" not in self.buf:
                    raise CheckError(f"bridge: unterminated line exceeds {MAX_LINE} bytes")
            else:
                self.eof = True

    def wait_until(self, label, timeout, handler):
        deadline = time.monotonic() + timeout
        while True:
            event = self.next_event(deadline, label)
            result = handler(event)
            if result is not None and result is not False:
                return result

    def close(self):
        proc = self.proc
        if proc.stdin is not None:
            with suppress(OSError, ValueError):
                proc.stdin.close()
        _kill_process(proc, grace=3.0)
        if proc.stdout is not None:
            with suppress(OSError):
                proc.stdout.close()
        with suppress(OSError):
            self.stderr_file.close()


def acquire_lock(path):
    if not path.parent.is_dir():
        raise CheckError(f"GPU lock directory does not exist: {path.parent}")
    try:
        fd = os.open(path, os.O_CREAT | os.O_RDWR, 0o644)
    except OSError as exc:
        raise CheckError(f"cannot open GPU lock {path}: {exc}") from exc
    deadline = time.monotonic() + LOCK_TIMEOUT
    announced = False
    try:
        while True:
            try:
                fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
                return fd
            except BlockingIOError:
                if not announced:
                    print(f"waiting for GPU lock {path} ...", file=sys.stderr, flush=True)
                    announced = True
                if time.monotonic() >= deadline:
                    raise CheckError(f"timed out waiting for GPU lock {path}") from None
                time.sleep(0.1)
    except BaseException:
        with suppress(OSError):
            os.close(fd)
        raise


def generate_request(request_id, conversation_id, messages, max_tokens, *, reuse_prompt_cache=False):
    return {
        "type": "generate",
        "request_id": request_id,
        "conversation_id": conversation_id,
        "reuse_prompt_cache": reuse_prompt_cache,
        "messages": [{"role": role, "content": content} for role, content in messages],
        "max_tokens": max_tokens,
        "temperature": 0.0,
        "top_k": 80,
        "repetition_penalty": 1.0,
        "top_p": 1.0,
        "presence_penalty": 0.0,
        "mcp_enabled": False,
        "dflash2": False,
        "dflash_draft_path": "",
        "dflash_mode": 1,
        "mtp": False,
        "mtp_head_path": "",
        "mtp_depth": 1,
        "memory_saver": False,
        "dspark": True,
    }


def agent_request(request_id, conversation_id, rendered_prompt, max_tokens=96):
    """Agent-mode request: the desktop renders the full prompt (system, tools,
    transcript) and sends it as rendered_prompt; no messages/tools are sent."""
    request = generate_request(request_id, conversation_id, [("user", "placeholder")], max_tokens)
    request.pop("messages", None)
    request["rendered_prompt"] = rendered_prompt
    return request


def lfm3_agent_prompt(task, tool_transcript=""):
    tools = (
        '<tools>\n'
        '{"name": "read", "description": "Read a text file as numbered lines.", '
        '"parameters": {"type": "object", "properties": {"path": {"type": "string"}}, "required": ["path"]}}\n'
        '</tools>'
    )
    return (
        "<|startoftext|><|im_start|>system\n"
        "You are a local coding agent. Use the read tool to read a file. "
        "When asked to call read, answer only the tool call.\n"
        + tools
        + "<|im_end|>\n"
        + "<|im_start|>user\n"
        + task
        + "<|im_end|>\n"
        + tool_transcript
        + "<|im_start|>assistant\n"
    )


def require_rid(event, request_id, label):
    if event.get("request_id") != request_id:
        raise CheckError(
            f"{label}: expected request_id {request_id!r}, got {event.get('request_id')!r} ({_brief(event)})"
        )


def validate_stats(stats, label):
    if not isinstance(stats, dict):
        raise CheckError(f"{label}: complete.stats is not an object")
    values = {}
    for key in ("prompt_tokens", "generated_tokens", "cached_prompt_tokens", "evaluated_prompt_tokens"):
        value = stats.get(key)
        if not _is_int(value) or value < 0:
            raise CheckError(f"{label}: stats.{key} must be a non-negative integer, got {value!r}")
        values[key] = value
    if values["prompt_tokens"] <= 0:
        raise CheckError(f"{label}: stats.prompt_tokens must be positive")
    if values["generated_tokens"] <= 0:
        raise CheckError(f"{label}: stats.generated_tokens must be positive")
    if values["cached_prompt_tokens"] > values["prompt_tokens"]:
        raise CheckError(f"{label}: cached_prompt_tokens exceeds prompt_tokens")
    expected = values["prompt_tokens"] - values["cached_prompt_tokens"]
    if values["evaluated_prompt_tokens"] != expected:
        raise CheckError(
            f"{label}: evaluated_prompt_tokens {values['evaluated_prompt_tokens']} != {expected}"
        )
    limit = stats.get("context_limit")
    if not _is_int(limit) or limit != CONTEXT_LENGTH:
        raise CheckError(f"{label}: stats.context_limit must be {CONTEXT_LENGTH}, got {limit!r}")
    used = stats.get("context_used")
    if (not _is_int(used) or used != values["prompt_tokens"] + values["generated_tokens"]
            or used > limit):
        raise CheckError(f"{label}: inconsistent context_used={used!r} for {values}")
    for key in (
        "ttft_seconds",
        "elapsed_seconds",
        "prefill_tps",
        "decode_tps",
        "prefill_seconds",
        "decode_seconds",
    ):
        if key in stats:
            value = stats[key]
            if isinstance(value, bool) or not isinstance(value, (int, float)) or not math.isfinite(value) or value < 0:
                raise CheckError(f"{label}: stats.{key} must be finite and non-negative, got {value!r}")
    return values


def delta_text(event, request_id, label):
    require_rid(event, request_id, label)
    phase, text = event.get("phase"), event.get("text")
    if phase not in ("answer", "thinking") or not isinstance(text, str):
        raise CheckError(f"{label}: malformed delta ({_brief(event)})")
    return text


def require_read_call(complete, label):
    calls = complete.get("tool_calls")
    if (
        complete.get("stop_reason") != "tool_calls"
        or not isinstance(calls, list)
        or len(calls) != 1
    ):
        raise CheckError(f"{label}: expected exactly one tool call")
    call = calls[0]
    if not isinstance(call, dict) or call.get("type") != "function":
        raise CheckError(f"{label}: expected a function call")
    if not isinstance(call.get("id"), str) or not call["id"].strip():
        raise CheckError(f"{label}: missing tool call id")
    fn = call.get("function")
    if (
        not isinstance(fn, dict)
        or fn.get("name") != "read"
        or not isinstance(fn.get("arguments"), str)
    ):
        raise CheckError(f"{label}: expected read with JSON arguments")
    try:
        arguments = json.loads(fn["arguments"])
    except (ValueError, RecursionError) as exc:
        raise CheckError(f"{label}: invalid tool arguments") from exc
    if arguments != {"path": "a.txt"}:
        raise CheckError(f"{label}: unexpected read arguments")


def collect_generation(bridge, request_id, timeout, label, *, expect_read=False):
    deltas = []

    def handle(event):
        kind = event.get("type")
        if kind == "delta":
            text = delta_text(event, request_id, label)
            if event["phase"] == "answer":
                deltas.append(text)
        elif kind == "context_usage":
            require_rid(event, request_id, label)
            used, limit = event.get("used_tokens"), event.get("context_limit")
            if not _is_int(used) or used <= 0 or not _is_int(limit) or limit <= 0:
                raise CheckError(f"{label}: malformed context_usage ({_brief(event)})")
        elif kind == "complete":
            require_rid(event, request_id, label)
            return event
        elif kind == "cancelled":
            require_rid(event, request_id, label)
            raise CheckError(f"{label}: generation was cancelled unexpectedly")
        elif kind == "error":
            raise CheckError(f"{label}: engine error: {event.get('message')!r}")
        else:
            other = event.get("request_id")
            if other is not None and other not in ("", request_id):
                raise CheckError(f"{label}: unexpected {kind} event for request_id {other!r}")
        return None

    complete = bridge.wait_until(label, timeout, handle)
    streamed = "".join(deltas)
    if expect_read:
        require_read_call(complete, label)
    elif complete.get("tool_calls") or complete.get("stop_reason") == "tool_calls":
        raise CheckError(f"{label}: unexpected structured tool call")
    elif not streamed:
        raise CheckError(f"{label}: no answer delta text was streamed")
    if "assistant_context" in complete:
        answer = complete["assistant_context"]
        if not isinstance(answer, str):
            raise CheckError(f"{label}: complete.assistant_context is not a string")
        if answer != streamed:
            raise CheckError(
                f"{label}: streamed answer {streamed!r} != complete.assistant_context {answer!r}"
            )
    else:
        answer = streamed
    stats = validate_stats(complete.get("stats"), label)
    return answer, stats


def require_keyword(answer, keyword, label):
    normalized = " ".join(answer.split()).casefold()
    if keyword.casefold() not in normalized:
        raise CheckError(f"{label}: expected {keyword!r} in answer, got {answer!r}")


def wait_loading_ready(bridge, model_name):
    seen = {"loading": False}

    def handle(event):
        kind = event.get("type")
        if kind == "loading":
            if event.get("model") != model_name:
                raise CheckError(
                    f"loading: expected model {model_name!r}, got {event.get('model')!r}"
                )
            seen["loading"] = True
        elif kind == "ready":
            if not seen["loading"]:
                raise CheckError("ready arrived before loading")
            if event.get("model") != model_name:
                raise CheckError(
                    f"ready: expected model {model_name!r}, got {event.get('model')!r}"
                )
            protocol = event.get("bridge_protocol")
            if not _is_int(protocol) or protocol != 1:
                raise CheckError(f"ready: bridge_protocol must be 1, got {protocol!r}")
            limit = event.get("context_limit")
            if not _is_int(limit) or limit != CONTEXT_LENGTH:
                raise CheckError(f"ready: context_limit must be {CONTEXT_LENGTH}, got {limit!r}")
            model_limit = event.get("model_context_limit")
            if model_limit is not None and (not _is_int(model_limit) or model_limit < CONTEXT_LENGTH):
                raise CheckError(f"ready: invalid model_context_limit {model_limit!r}")
            return event
        elif kind == "error":
            raise CheckError(f"bridge startup error: {event.get('message')!r}")
        return None

    return bridge.wait_until("loading/ready", LOAD_TIMEOUT, handle)


def wait_malformed_error(bridge):
    def handle(event):
        kind = event.get("type")
        if kind == "error":
            message = event.get("message")
            if not isinstance(message, str) or not message.strip():
                raise CheckError(f"malformed line: error has no message ({_brief(event)})")
            if event.get("request_id") not in (None, ""):
                raise CheckError(
                    f"malformed line: unexpected request_id {event.get('request_id')!r}"
                )
            return event
        if kind in ("delta", "complete", "context_usage", "cancelled"):
            raise CheckError(f"malformed line: expected error first, got {_brief(event)}")
        return None

    return bridge.wait_until("malformed-line error", GEN_TIMEOUT, handle)


def wait_first_delta(bridge, request_id, label):
    def handle(event):
        kind = event.get("type")
        if kind == "delta":
            if delta_text(event, request_id, label):
                return True
        elif kind == "context_usage":
            require_rid(event, request_id, label)
        elif kind == "complete":
            require_rid(event, request_id, label)
            raise CheckError(f"{label}: generation completed before SIGUSR1")
        elif kind == "cancelled":
            raise CheckError(f"{label}: cancelled before SIGUSR1")
        elif kind == "error":
            raise CheckError(f"{label}: engine error: {event.get('message')!r}")
        return None

    bridge.wait_until(label, GEN_TIMEOUT, handle)


def wait_cancelled(bridge, request_id, label, *, allow_delta=True):
    def handle(event):
        kind = event.get("type")
        if kind == "delta":
            delta_text(event, request_id, label)
            if not allow_delta:
                raise CheckError(f"{label}: emitted text after cancelling prefill")
        elif kind == "context_usage":
            require_rid(event, request_id, label)
        elif kind == "cancelled":
            require_rid(event, request_id, label)
            return event
        elif kind == "complete":
            require_rid(event, request_id, label)
            raise CheckError(f"{label}: generation completed instead of cancelling")
        elif kind == "error":
            raise CheckError(f"{label}: engine error: {event.get('message')!r}")
        return None

    return bridge.wait_until(label, CANCEL_TIMEOUT, handle)


def require_no_engine_agent(caps, label):
    """The Blood engine runs no agent loop: the desktop owns tools and rounds."""
    for key in ("agent_loop_supported", "tool_rounds_supported", "workspace_features"):
        if caps.get(key) is not False:
            raise CheckError(f"{label}: {key} must be false, got {caps.get(key)!r}")


def validate_runtime_info(info):
    if not isinstance(info, dict):
        raise CheckError("runtime-info: expected a JSON object")
    protocol = info.get("bridge_protocol")
    if not _is_int(protocol) or protocol != 1:
        raise CheckError(f"runtime-info: bridge_protocol must be 1, got {protocol!r}")
    for key in ("version", "runtime_version", "backend", "architecture"):
        if not isinstance(info.get(key), str) or not info[key].strip():
            raise CheckError(f"runtime-info: {key} must be a non-empty string")
    if (info["backend"] != "metal" or info.get("metal_enabled") is not True
            or info.get("mlx_enabled") is not False or info.get("chat_enabled") is not True):
        raise CheckError("runtime-info: expected native Metal chat with MLX disabled")
    if info.get("rendered_prompt_supported") is not True:
        raise CheckError("runtime-info: rendered_prompt_supported must be true")
    require_no_engine_agent(info, "runtime-info")
    return info


def validate_model_list(models, basename, model_dir):
    if not isinstance(models, list):
        raise CheckError("list --json: expected a JSON array")
    for item in models:
        if not isinstance(item, dict):
            raise CheckError("list --json: every model entry must be an object")
    entry = next(
        (
            item
            for item in models
            if item.get("name") == basename
            or (
                isinstance(item.get("path"), str)
                and os.path.realpath(os.path.expanduser(item["path"])) == str(model_dir)
            )
        ),
        None,
    )
    if entry is None:
        raise CheckError(f"list --json: model {basename!r} at {model_dir} is not listed")
    if entry.get("name") != basename:
        raise CheckError(f"list --json: expected name {basename!r}, got {entry.get('name')!r}")
    path = entry.get("path")
    if not isinstance(path, str) or os.path.realpath(os.path.expanduser(path)) != str(model_dir):
        raise CheckError(f"list --json: expected path {str(model_dir)!r}, got {path!r}")
    if "size_bytes" in entry and (not _is_int(entry["size_bytes"]) or entry["size_bytes"] <= 0):
        raise CheckError(f"list --json: invalid size_bytes {entry['size_bytes']!r}")
    if "modules" in entry and (not _is_int(entry["modules"]) or entry["modules"] <= 0):
        raise CheckError(f"list --json: invalid modules {entry['modules']!r}")
    return entry


def _on_sigterm(signum, frame):
    raise KeyboardInterrupt


def main(argv=None):
    args = sys.argv[1:] if argv is None else argv
    if len(args) != 3:
        print("usage: check_bridge.py <binary> <model_dir> <gpu_lock_file>", file=sys.stderr)
        return 2
    with suppress(ValueError):
        signal.signal(signal.SIGTERM, _on_sigterm)

    lock_fd = None
    bridge = None
    try:
        binary = Path(args[0]).expanduser().resolve()
        model_dir = Path(args[1]).expanduser().resolve()
        lock_path = Path(args[2]).expanduser()
        if not binary.is_file() or not os.access(str(binary), os.X_OK):
            raise CheckError(f"binary is not executable: {binary}")
        if not model_dir.is_dir():
            raise CheckError(f"model directory does not exist: {model_dir}")
        for name in ("model.safetensors", "tokenizer.json"):
            if not (model_dir / name).is_file():
                raise CheckError(f"missing {name} in model directory {model_dir}")
        basename = model_dir.name
        if not basename:
            raise CheckError(f"invalid model directory: {model_dir}")
        env = os.environ.copy()
        env["TRELLIS_BLOOD_MODEL"] = str(model_dir)
        if not os.path.isabs(env["TRELLIS_BLOOD_MODEL"]):
            raise CheckError("TRELLIS_BLOOD_MODEL must be an absolute directory")

        lock_fd = acquire_lock(lock_path)

        out, _ = _run_simple([str(binary), "runtime-info"], env, CMD_TIMEOUT, "runtime-info")
        info = validate_runtime_info(parse_json_output(out, "runtime-info"))
        print(
            f"PASS runtime-info: version={info.get('version', info.get('runtime_version', '?'))} "
            "bridge_protocol=1",
            flush=True,
        )

        out, _ = _run_simple([str(binary), "list", "--json"], env, CMD_TIMEOUT, "list --json")
        validate_model_list(parse_json_output(out, "list --json"), basename, model_dir)
        print(f"PASS list --json: {basename}", flush=True)

        bridge = Bridge(
            [str(binary), "bridge", basename, "--context-length", str(CONTEXT_LENGTH)],
            env,
        )
        ready = wait_loading_ready(bridge, basename)
        if ready.get("rendered_prompt_supported") is not True:
            raise CheckError("bridge ready: rendered_prompt_supported must be true")
        require_no_engine_agent(ready, "bridge ready")
        print(
            "PASS bridge loading/ready; rendered_prompt_supported=true "
            "agent_loop_supported=false tool_rounds_supported=false "
            "workspace_features=false",
            flush=True,
        )

        first_request = generate_request(
            "chat-1", "conv-portugal", [("user", PORTUGAL)], max_tokens=96, reuse_prompt_cache=True
        )
        first_line = json.dumps(first_request, ensure_ascii=False, separators=(",", ":")) + "\n"
        bridge.send_raw("{not json\n" + first_line)
        wait_malformed_error(bridge)
        answer1, stats1 = collect_generation(bridge, "chat-1", GEN_TIMEOUT, "chat turn 1")
        require_keyword(answer1, "Lisbonne", "chat turn 1")
        if stats1["cached_prompt_tokens"] != 0:
            raise CheckError(
                f"chat turn 1: expected cached_prompt_tokens=0, got {stats1['cached_prompt_tokens']}"
            )
        print(
            f"PASS malformed error + recovery; chat turn 1: prompt={stats1['prompt_tokens']} "
            f"generated={stats1['generated_tokens']} cached=0 answer={answer1!r}",
            flush=True,
        )

        second_request = generate_request(
            "chat-2",
            "conv-portugal",
            [("user", PORTUGAL), ("assistant", answer1), ("user", FRANCE)],
            max_tokens=96,
            reuse_prompt_cache=True,
        )
        bridge.send_json(second_request)
        answer2, stats2 = collect_generation(bridge, "chat-2", GEN_TIMEOUT, "chat turn 2")
        require_keyword(answer2, "Paris", "chat turn 2")
        if stats2["cached_prompt_tokens"] <= 0:
            raise CheckError(
                "chat turn 2: expected prefix reuse (cached_prompt_tokens > 0), "
                f"got {stats2['cached_prompt_tokens']}"
            )
        print(
            f"PASS chat turn 2: prompt={stats2['prompt_tokens']} "
            f"cached={stats2['cached_prompt_tokens']} answer={answer2!r}",
            flush=True,
        )

        isolated_request = generate_request(
            "isolated-1", "conv-isolated", [("user", ISOLATED)], max_tokens=32, reuse_prompt_cache=True
        )
        bridge.send_json(isolated_request)
        answer_iso, stats_iso = collect_generation(
            bridge, "isolated-1", GEN_TIMEOUT, "isolated request"
        )
        require_keyword(answer_iso, "4", "isolated request")
        if stats_iso["cached_prompt_tokens"] != 0:
            raise CheckError(
                "isolated request: expected cached_prompt_tokens=0, "
                f"got {stats_iso['cached_prompt_tokens']}"
            )
        print(
            f"PASS isolated request: prompt={stats_iso['prompt_tokens']} cached=0 "
            f"answer={answer_iso!r}",
            flush=True,
        )
        # Restore the exact reusable prefix before varying just one condition.
        for rid, override in (
            ("other-owner", {"conversation_id": "conv-other"}),
            ("no-prefix", {"reuse_prompt_cache": False}),
        ):
            warm_id = f"warm-{rid}"
            bridge.send_json(dict(first_request, request_id=warm_id))
            warm, _ = collect_generation(bridge, warm_id, GEN_TIMEOUT, warm_id)
            if warm != answer1:
                raise CheckError(f"{rid}: could not recreate the first turn")
            bridge.send_json(dict(second_request, request_id=rid, **override))
            cold, cold_stats = collect_generation(bridge, rid, GEN_TIMEOUT, rid)
            if cold != answer2 or cold_stats["cached_prompt_tokens"] != 0:
                raise CheckError(f"{rid}: expected the same answer and zero reused tokens")
            print(f"PASS {rid}: identical answer without prefix reuse", flush=True)

        for field, invalid in (("temperature", -1.0), ("messages", []), ("stop", [""])):
            rid = f"invalid-{field}"
            bridge.send_json(dict(first_request, request_id=rid, **{field: invalid}))
            event = bridge.next_event(time.monotonic() + 10, rid)
            require_rid(event, rid, rid)
            if event["type"] != "error" or not event.get("message"):
                raise CheckError(f"{rid}: malformed request was accepted")
        print("PASS invalid options, roles and stop validation before inference", flush=True)

        # Context usage is emitted after tokenization and before the first
        # prefill submission. Cancellation here must discard all partial state.
        partial = generate_request("cancel-prefill", "long", [("user", " Paris" * 1300)], 8)
        bridge.send_json(partial)
        event = bridge.next_event(time.monotonic() + 10, "cancel-prefill")
        require_rid(event, "cancel-prefill", "cancel-prefill")
        if event["type"] != "context_usage" or event.get("used_tokens", 0) < 1000:
            raise CheckError(f"expected a long prompt before cancellation: {_brief(event)}")
        os.kill(bridge.proc.pid, signal.SIGUSR1)
        wait_cancelled(bridge, "cancel-prefill", "prefill cancellation", allow_delta=False)
        bridge.send_json(dict(first_request, request_id="after-prefill"))
        recovered, stats = collect_generation(bridge, "after-prefill", GEN_TIMEOUT, "after-prefill")
        if recovered != answer1 or stats["cached_prompt_tokens"] != 0:
            raise CheckError("incomplete prefill state leaked into subsequent request")
        print("PASS prefill cancellation and cold recovery", flush=True)

        cancel_request = generate_request(
            "cancel-1", "conv-cancel", [("user", LONG_PROMPT)], max_tokens=512
        )
        bridge.send_json(cancel_request)
        wait_first_delta(bridge, "cancel-1", "cancel generation start")
        try:
            os.kill(bridge.proc.pid, signal.SIGUSR1)
        except OSError as exc:
            raise CheckError(f"could not send SIGUSR1: {exc}") from exc
        wait_cancelled(bridge, "cancel-1", "SIGUSR1 cancellation")
        print("PASS SIGUSR1 mid-generation cancellation", flush=True)

        post_request = generate_request(
            "post-cancel", "conv-post", [("user", PORTUGAL)], max_tokens=96
        )
        bridge.send_json(post_request)
        answer3, stats3 = collect_generation(bridge, "post-cancel", GEN_TIMEOUT, "post-cancel request")
        require_keyword(answer3, "Lisbonne", "post-cancel request")
        print(
            f"PASS request after cancellation: prompt={stats3['prompt_tokens']} "
            f"cached={stats3['cached_prompt_tokens']} answer={answer3!r}",
            flush=True,
        )
        if answer3 != answer1 or stats3["cached_prompt_tokens"] != 0:
            raise CheckError("cancellation did not restore a clean session")

        # Replay an existing prompt with a stop that straddles token boundaries.
        stop = dict(first_request, request_id="stop", stop=["Lisbonne"])
        bridge.send_json(stop)
        prefix, _ = collect_generation(bridge, "stop", GEN_TIMEOUT, "text stop")
        if prefix != answer1.split("Lisbonne", 1)[0]:
            raise CheckError("stop text leaked or truncated the visible prefix")
        print("PASS text stop across streamed tokens", flush=True)

        # Agent desktop-side loop: the bridge renders rendered_prompt verbatim,
        # the model answers with a tool call, then the desktop replays the tool
        # result in a second rendered_prompt (multi-turn tool call/result).
        agent_task = (
            "Appelle l'outil read pour lire a.txt. Réponds uniquement par ce texte exact, "
            "sans phrase autour :\n"
            "<tool_call>\n<function=read>\n<parameter=path>\na.txt\n</parameter>\n</function>\n</tool_call>"
        )
        # Match the checkpoint's non-reasoning template for both rendered turns.
        no_thinking = "<think></think>"
        agent_call = agent_request(
            "agent-call", "conv-agent", lfm3_agent_prompt(agent_task) + no_thinking, max_tokens=128
        )
        bridge.send_json(agent_call)
        call_answer, call_stats = collect_generation(
            bridge, "agent-call", GEN_TIMEOUT, "agent tool call"
        )
        if "<tool_call>" not in call_answer or "function=read" not in call_answer:
            raise CheckError(f"agent turn 1: no LFM3 tool call in answer: {call_answer!r}")
        print(
            f"PASS agent tool call: prompt={call_stats['prompt_tokens']} "
            f"generated={call_stats['generated_tokens']}",
            flush=True,
        )
        transcript = (
            "<|im_start|>assistant\n" + no_thinking
            + call_answer
            + "<|im_end|>\n<|im_start|>tool\n<tool_response>\n1| alpha-42\n</tool_response><|im_end|>\n"
        )
        agent_result_task = (
            "Le résultat de l'outil read est 1| alpha-42. Recopie uniquement la valeur alpha-42."
        )
        agent_result = agent_request(
            "agent-result",
            "conv-agent",
            lfm3_agent_prompt(agent_result_task, transcript) + no_thinking,
            max_tokens=64,
        )
        bridge.send_json(agent_result)
        result_answer, result_stats = collect_generation(
            bridge, "agent-result", GEN_TIMEOUT, "agent tool result"
        )
        if "alpha-42" not in result_answer:
            raise CheckError(f"agent turn 2: tool result not used: {result_answer!r}")
        print(
            f"PASS agent tool result: prompt={result_stats['prompt_tokens']} "
            f"generated={result_stats['generated_tokens']}",
            flush=True,
        )
        # A structured call is returned to the client. Never execute it here.
        top_tools = generate_request(
            "agent-top-tools",
            "conv-agent",
            [
                (
                    "user",
                    "Use the read tool to read a.txt. Make one call with path a.txt.",
                )
            ],
            max_tokens=128,
        )
        read = {
            "name": "read",
            "description": "Read a file.",
            "parameters": {
                "type": "object",
                "properties": {"path": {"type": "string"}},
                "required": ["path"],
            },
        }
        top_tools.update(
            tools=[{"type": "function", "function": read}], tool_choice="required"
        )
        bridge.send_json(top_tools)
        collect_generation(
            bridge, "agent-top-tools", GEN_TIMEOUT, "structured read", expect_read=True
        )
        bridge.send_json(
            dict(top_tools, request_id="bad-choice", tool_choice="invalid")
        )
        event = bridge.next_event(time.monotonic() + 10, "bad-choice")
        require_rid(event, "bad-choice", "bad-choice")
        message = event.get("message")
        if (
            event.get("type") != "error"
            or not isinstance(message, str)
            or "unsupported tool_choice" not in message
        ):
            raise CheckError(
                f"bad-choice: expected explicit policy rejection, got {_brief(event)}"
            )
        print("PASS structured read(a.txt) and invalid tool choice rejection", flush=True)

        # Exercise the actual default settings sent by Rune. Both top-k and
        # the full-logit fallback should give repeatable draws for a fixed seed.
        for top_k in (80, 0):
            responses = []
            for attempt in range(2):
                rid = f"sample-{top_k}-{attempt}"
                sample = dict(first_request, request_id=rid, top_k=top_k, temperature=0.2,
                              repetition_penalty=1.05, max_tokens=16, seed=1729)
                bridge.send_json(sample)
                text, _ = collect_generation(bridge, rid, GEN_TIMEOUT, rid)
                responses.append(text)
            if responses[0] != responses[1]:
                raise CheckError(f"non-repeatable sampling for top_k={top_k}")
            print(f"PASS seeded sampling, top_k={top_k}: {responses[0]!r}", flush=True)
        print("PASS: LFM3 Blood bridge integration checks passed", flush=True)
        return 0
    except CheckError as exc:
        print(f"FAIL: {exc}", file=sys.stderr)
        if bridge is not None:
            tail = bridge.stderr_tail()
            if tail:
                print(f"--- engine stderr ---\n{tail}", file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        print("FAIL: interrupted", file=sys.stderr)
        return 130
    finally:
        try:
            if bridge is not None:
                bridge.close()
        finally:
            if lock_fd is not None:
                with suppress(OSError):
                    fcntl.flock(lock_fd, fcntl.LOCK_UN)
                with suppress(OSError):
                    os.close(lock_fd)


if __name__ == "__main__":
    sys.exit(main())
