#!/usr/bin/env python3
"""CPU model for the desktop → Pi → trellis-server test. No filesystem access."""

import json
import os
import signal
import sys
import threading


def emit(**event):
    print(json.dumps(event), flush=True)


def call(name, path, key):
    function = {"name": name, "arguments": json.dumps({"path": path})}
    return {"id": f"call_{key}", "type": "function", "function": function}


def batch_answer(messages, tools):
    batch_size = 18
    # Only inspect this user's exchange. Pi also sends the previous project read.
    start = max(i for i, msg in enumerate(messages) if msg["role"] == "user")
    turns = messages[start + 1 :]
    if not turns:
        if not {"read", "list"} <= tools:
            raise ValueError("missing batch tools")
        return [call("list", "fix.txt", "list")] + [
            call("read", f"entry-{i}.txt", i) for i in range(1, batch_size)
        ]

    # The first response gets individual results, including the ten
    # refusals. Check IDs so a dropped/duplicated item cannot mask another.
    calls = turns[0].get("tool_calls", [])
    results = turns[1 : batch_size + 1]
    if (
        len(calls) != batch_size
        or len(results) != batch_size
        or len({c["id"] for c in calls}) != batch_size
    ):
        raise ValueError("incomplete tool batch")
    for i, (item, result) in enumerate(zip(calls, results)):
        if result["role"] != "tool" or result["tool_call_id"] != item["id"]:
            raise ValueError("mismatched batch result")
        text = result["content"].strip()
        if i == 0 and "directory" not in text:
            raise ValueError("list on file did not report a directory error")
        if 1 <= i <= 7 and text != f"1| entry-{i}":
            raise ValueError("allowed batch read failed")
        if i >= 8 and (not text or "1| " in text):
            raise ValueError("excess read was not refused")

    if len(turns) == batch_size + 1:
        if "read" not in tools:
            raise ValueError("one batch consumed more than one tool round")
        return [call("read", "fix.txt", "corrected")]
    if len(turns) != batch_size + 3 or turns[-1]["role"] != "tool":
        raise ValueError("unexpected recovery history")
    if tools:
        raise ValueError("final generation still advertised tools")
    return turns[-1]["content"].splitlines()[0]


def answer(request):
    messages = request["messages"]
    tools = {item["function"]["name"] for item in request.get("tools", [])}
    users = [m["content"] for m in messages if m["role"] == "user"]
    replies = [m["content"] for m in messages if m["role"] == "assistant"]
    last = messages[-1]
    if users[-1] in ("Plan a read", "Forbidden read"):
        if tools:
            raise ValueError("Plan received tools")
        if users == ["Plan a read"]:
            return "Plan ready"
        # A misbehaving model asks for a real tool even with no tools offered.
        if last["role"] == "user":
            return [call("read", "note.txt", "note")]
        if last["role"] != "tool" or "1| " in last["content"]:
            raise ValueError("Plan unexpectedly ran a read")
        return "Read refused"
    if users[-1] == "Recover batch":
        return batch_answer(messages, tools)
    if "read" not in tools or "bash" in tools:
        raise ValueError("unexpected Agent tool set")
    if users == ["Plan a read", "Read the file"]:
        if not replies or replies[0] != "Plan ready":
            raise ValueError("lost assistant history across Plan to Agent")
    elif users == ["Read the project file", "Recover batch", "Read again"]:
        if request.get("max_tokens") != 8192:
            raise ValueError(
                f"expected full context, got max_tokens={request.get('max_tokens')}"
            )
        if last["role"] == "user":
            return [call("read", "fix.txt", "again")]
    elif users == ["Read the project file", "Recover batch", "Read again", "Stop here"]:
        return "Partial"
    elif users != ["Read the project file"]:
        raise ValueError("unexpected or cross-task user history")
    if last["role"] == "user":
        return [call("read", "note.txt", "note")]
    if (
        last["role"] != "tool"
        or last["tool_call_id"] != messages[-2]["tool_calls"][0]["id"]
    ):
        raise ValueError("missing or mismatched tool result")
    # Only the real desktop tool knows the value written by the test.
    return last["content"].strip()


def main():
    if sys.argv[1] != "bridge" or "TRELLIS_BLOOD_SERVER_TOKEN" in os.environ:
        sys.exit(1)
    cancelled = threading.Event()
    signal.signal(signal.SIGUSR1, lambda *_: cancelled.set())
    emit(
        type="ready",
        bridge_protocol=1,
        backend="metal",
        mlx_enabled=False,
        context_limit=8192,
        tool_calls_supported=True,
    )
    for line in sys.stdin:
        cancelled.clear()
        request = json.loads(line)
        rid = request["request_id"]
        if request["type"] == "set_mtp":
            emit(
                type="mtp_status",
                request_id=rid,
                mtp_active=request["enabled"],
                mtp_supported=True,
                mtp_depth=request.get("depth", 1),
            )
            continue
        try:
            text = answer(request)
        except ValueError as exc:
            emit(type="error", request_id=rid, message=str(exc))
            continue
        stats = {"prompt_tokens": 64, "generated_tokens": 8, "decode_tps": 11.5}
        if isinstance(text, list):
            emit(
                type="complete",
                request_id=rid,
                stats=stats,
                stop_reason="tool_calls",
                assistant_context="",
                visible_content="",
                tool_calls=text,
            )
        elif text == "Partial":
            emit(type="delta", request_id=rid, phase="answer", text=text)
            cancelled.wait(timeout=3)
            emit(type="cancelled", request_id=rid)
        else:
            for part in (text[:2], text[2:]):
                emit(type="delta", request_id=rid, phase="answer", text=part)
            emit(
                type="complete",
                request_id=rid,
                stats=stats,
                stop_reason="stop",
                assistant_context=text,
                visible_content=text,
            )


if __name__ == "__main__":
    main()
