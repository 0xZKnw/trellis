"""Disposable, CPU-only JSONL child of the production HTTP server."""

import hashlib
import json
import os
import signal
import sys
import time
from pathlib import Path
from typing import Any


def reply(prompt: str) -> str:
    return "Voilà 🍀 " + hashlib.sha256(prompt.encode()).hexdigest()[:12]


def tool_payload(deep: bool) -> tuple[dict, dict]:
    """Exercise all 90 levels available to arguments in a replayed tool call."""
    city: Any = "Zürich 🍀"
    schema: dict = {"type": "string"}
    if deep:
        for _ in range(89):
            city = [city]
            schema = {"type": "array", "items": schema}
    return {"type": "object", "properties": {"city": schema}}, {"city": city}


def send(**event) -> None:
    data = (json.dumps(event, ensure_ascii=False) + "\n").encode()
    # Split the UTF-8 scalar across two writes to the actual child pipe.
    i = data.find(b"\xf0")
    if i != -1 and (event["type"] == "delta" or event.get("tool_calls")):
        sys.stdout.buffer.write(data[: i + 2])
        sys.stdout.buffer.flush()
        time.sleep(0.002)
        data = data[i + 2 :]
    sys.stdout.buffer.write(data)
    sys.stdout.buffer.flush()


def main() -> None:
    home = Path(os.environ["HOME"])
    assert "TRELLIS_BLOOD_SERVER_TOKEN" not in os.environ
    assert sys.argv[1:] == ["bridge", str(home / "fixture"), "--context-length", "2048"]
    cancelled = False

    def cancel(*_) -> None:
        nonlocal cancelled
        cancelled = True

    signal.signal(signal.SIGUSR1, cancel)
    owner = ""
    history: list[dict] = []
    send(
        type="ready",
        bridge_protocol=1,
        tool_calls_supported=True,
        images_supported=True,
        json_schema_supported=True,
    )
    for line in sys.stdin:
        body = json.loads(line)
        assert body["type"] == "generate" and body["reuse_prompt_cache"]
        rid = body["request_id"]
        last = body["messages"][-1]
        prompt = last["content"]
        same = owner == body["conversation_id"] and body["messages"][: len(history)] == history
        cached = 3 if same or last["role"] == "tool" else 0
        extra = {}
        if prompt in ("prefill", "decode", "restart"):
            (home / prompt).touch()
            if prompt == "decode":
                send(type="delta", request_id=rid, phase="answer", text="Début 🍀")
            deadline = time.monotonic() + 10
            while not cancelled and time.monotonic() < deadline:
                time.sleep(0.002)
            assert cancelled
            (home / (prompt + ".cancelled")).touch()
            send(type="cancelled", request_id=rid)
            cancelled = False
            continue
        assert not cancelled and prompt != "discarded"
        if prompt == "cache":
            answer = body["conversation_id"]
        elif prompt in ("tools", "tools-deep"):
            deep = prompt == "tools-deep"
            schema, args = tool_payload(deep)
            assert body["tools"][0]["function"] == {"name": "weather", "parameters": schema}
            answer = ""
            extra["tool_calls"] = [
                {
                    "id": "call_0",
                    "type": "function",
                    "function": {
                        "name": "weather",
                        "arguments": args if deep else json.dumps(args, ensure_ascii=False),
                    },
                }
            ]
        elif last["role"] == "tool":
            call = body["messages"][-2]["tool_calls"][0]
            _, expected = tool_payload(body["messages"][0]["content"] == "tools-deep")
            assert prompt == "23 °C" and call["function"]["arguments"] == expected
            assert last["name"] == "weather"
            assert last["tool_call_id"] == call["id"] != "call_0"
            answer = "Très doux 🍀"
        elif "response_format" in body:
            answer = '{"ok":true}' if prompt == "valid" else '{"ok":'
        elif isinstance(prompt, list):
            assert [p["type"] for p in prompt] == ["text", "image_url", "text"]
            answer = prompt[0]["text"] + prompt[2]["text"]
        else:
            answer = reply(prompt)
        owner = body["conversation_id"]
        history = body["messages"] + [{"role": "assistant", "content": answer}]
        if answer:
            for part in (answer[:7], answer[7:]):
                if part:
                    send(type="delta", request_id=rid, phase="answer", text=part)
        send(
            type="complete",
            request_id=rid,
            assistant_context=answer,
            stop_reason="tool_calls" if extra else "stop",
            stats={"prompt_tokens": 5, "generated_tokens": 2, "cached_prompt_tokens": cached},
            **extra,
        )
    (home / "eof").touch()


if __name__ == "__main__":
    main()
