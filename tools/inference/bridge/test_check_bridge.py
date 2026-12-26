import json
import unittest

import check_bridge as cb


class Stream:
    def __init__(self, *events):
        self.events = events

    def wait_until(self, label, timeout, handle):
        for event in self.events:
            result = handle(dict({"request_id": "id"}, **event))
            if result is not None:
                return result
        raise cb.CheckError("stream ended before completion")


def delta(phase, text):
    return {"type": "delta", "phase": phase, "text": text}


def complete(answer, **fields):
    return {
        "type": "complete",
        "assistant_context": answer,
        "stats": {
            "prompt_tokens": 2,
            "cached_prompt_tokens": 1,
            "evaluated_prompt_tokens": 1,
            "generated_tokens": 5,
            "context_used": 7,
            "context_limit": cb.CONTEXT_LENGTH,
        },
        **fields,
    }


def read_call():
    return {
        "id": "call_1",
        "type": "function",
        "function": {"name": "read", "arguments": json.dumps({"path": "a.txt"})},
    }


class BridgeProtocol(unittest.TestCase):
    def test_cache_opt_in_is_per_request(self):
        for reuse in (True, False):
            req = cb.generate_request(
                "id", "chat", [("user", "Hi")], 12, reuse_prompt_cache=reuse
            )
            self.assertIs(req["reuse_prompt_cache"], reuse)
            self.assertEqual(req["conversation_id"], "chat")
        self.assertFalse(
            cb.generate_request("id", "chat", [("user", "Hi")], 12).get(
                "reuse_prompt_cache"
            )
        )

    def test_reasoning_does_not_count_as_answer(self):
        answer = delta("answer", "ok")
        thought = delta("thinking", "private")
        stream = Stream(thought, answer, complete("ok"))
        self.assertEqual(cb.collect_generation(stream, "id", 1, "chat")[0], "ok")
        for events in (
            (thought, complete("private")),
            (thought, answer, complete("privateok")),
            (delta("unknown", "bad"), answer, complete("ok")),
            (delta("thinking", 0), answer, complete("ok")),
            (dict(thought, request_id="other"), answer, complete("ok")),
            (answer,),
            (thought, {"type": "cancelled"}),
        ):
            with self.subTest(events=events), self.assertRaises(cb.CheckError):
                cb.collect_generation(Stream(*events), "id", 1, "chat")

    def test_cancellation_validates_both_phases(self):
        thought = delta("thinking", "x")
        cb.wait_first_delta(Stream(thought), "id", "start")
        cb.wait_cancelled(Stream(thought, {"type": "cancelled"}), "id", "stop")
        with self.assertRaises(cb.CheckError):
            cb.wait_cancelled(
                Stream(thought, {"type": "cancelled"}), "id", "stop", allow_delta=False
            )

    def test_read_requires_a_single_valid_structured_call(self):
        call = read_call()
        end = complete("", stop_reason="tool_calls", tool_calls=[call])
        cb.collect_generation(Stream(end), "id", 1, "call", expect_read=True)
        with self.assertRaises(cb.CheckError):
            cb.collect_generation(Stream(end), "id", 1, "plain")
        bad: dict[str, object]
        for bad in (
            dict(end, stop_reason="length"),
            dict(end, stats={}),
            dict(end, assistant_context="missing delta"),
            *(
                dict(end, tool_calls=calls)
                for calls in (None, [], [None], [call, call], [dict(call, id="")])
            ),
            *(
                dict(end, tool_calls=[dict(call, function=fn)])
                for fn in (
                    None,
                    {"name": "other", "arguments": '{"path":"a.txt"}'},
                    {"name": "read", "arguments": '{"path":"other"}'},
                    {"name": "read", "arguments": '{"path":'},
                    {"name": "read", "arguments": {}},
                )
            ),
        ):
            with self.subTest(bad=bad), self.assertRaises(cb.CheckError):
                cb.collect_generation(Stream(bad), "id", 1, "call", expect_read=True)
