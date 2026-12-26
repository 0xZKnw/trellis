"""Checks for the loopback stress runner. No model or GPU required."""

import io
import itertools
import unittest
from argparse import Namespace
from http.client import HTTPResponse
from pathlib import Path
from unittest.mock import Mock, patch

import stress_api as api


class StressAPI(unittest.TestCase):
    def test_tool_fixture_reaches_the_bridge_replay_depth(self):
        for deep, levels in ((False, 0), (True, 89)):
            schema, args = api.fixture.tool_payload(deep)
            field, value = schema["properties"]["city"], args["city"]
            for _ in range(levels):
                self.assertEqual(field["type"], "array")
                field, (value,) = field["items"], value
            self.assertEqual((field, value), ({"type": "string"}, "Zürich 🍀"))

    def test_schedule_balances_clients_and_replays_every_prompt(self):
        for start in range(0, 48, 12):
            cases = [api.workload(i, 17) for i in range(start, start + 12)]
            coverage = {(i % 2, path, body["stream"]) for i, (path, body, _) in enumerate(cases)}
            self.assertEqual(coverage, set(itertools.product([0, 1], api.ROUTES, [True, False])))
            for (p, body, prompt), (q, other, replay) in zip(cases[:6], cases[6:]):
                self.assertEqual((p, prompt), (q, replay))
                self.assertNotEqual(body.pop("stream"), other.pop("stream"))
                for item in (body, other):
                    item.pop("stream_options", None)
                self.assertEqual(body, other)
                self.assertEqual(body.get("max_tokens") or body["options"]["num_predict"], 17)

    def test_reject_inconsistent_counts_finish_reasons_and_too_many_tokens(self):
        row = {
            "usage": {
                "prompt_tokens": 2,
                "completion_tokens": 3,
                "total_tokens": 5,
                "prompt_tokens_details": {"cached_tokens": 1},
            },
            "choices": [{"finish_reason": "stop"}],
        }
        self.assertEqual(api.accounting([row], api.CHAT, 3), (2, 3, "stop", 1))
        for bad in [
            {"total_tokens": 6},
            {"completion_tokens": 0, "total_tokens": 2},
            {"completion_tokens": 4, "total_tokens": 6},
            {"prompt_tokens": True, "total_tokens": 4},
            {"prompt_tokens_details": {"cached_tokens": 3}},
            {"prompt_tokens_details": {"cached_tokens": True}},
            {"prompt_tokens_details": {}},
        ]:
            with self.assertRaises(ValueError):
                api.accounting([{**row, "usage": {**row["usage"], **bad}}], api.CHAT, 3)
        for reasons in [[], ["stop", "stop"], ["unknown"]]:
            invalid = {**row, "choices": [{"finish_reason": r} for r in reasons]}
            with self.assertRaises(ValueError):
                api.accounting([invalid], api.CHAT, 3)

    def test_tool_finish_reasons_are_specific_to_the_protocol(self):
        openai = {
            "usage": {
                "prompt_tokens": 2,
                "completion_tokens": 3,
                "total_tokens": 5,
                "prompt_tokens_details": {"cached_tokens": 0},
            },
            "choices": [{"finish_reason": "tool_calls"}],
        }
        anthropic = {
            "type": "message_delta",
            "usage": {
                "input_tokens": 0,
                "cache_read_input_tokens": 2,
                "cache_creation_input_tokens": 0,
                "output_tokens": 3,
            },
            "delta": {"stop_reason": "tool_use"},
        }
        for path, row in ((api.CHAT, openai), (api.MESSAGES, anthropic)):
            self.assertEqual(api.accounting([row], path, 3, tool=True)[:2], (2, 3))
            with self.assertRaises(ValueError):
                api.accounting([row], path, 3)
        with self.assertRaises(ValueError):
            api.accounting(
                [{**anthropic, "delta": {"stop_reason": "tool_calls"}}], api.MESSAGES, 3, tool=True
            )
        for bad in [
            {"input_tokens": -1},
            {"cache_read_input_tokens": True},
            {"cache_creation_input_tokens": 2},
        ]:
            with self.assertRaises(ValueError):
                api.accounting(
                    [{**anthropic, "usage": {**anthropic["usage"], **bad}}],
                    api.MESSAGES,
                    3,
                    tool=True,
                )

    def test_cache_check_rejects_missed_followup_and_cross_owner_hits(self):
        def result(cached):
            return [
                {
                    "choices": [{"message": {"content": "blue"}, "finish_reason": "stop"}],
                    "usage": {
                        "prompt_tokens": 10,
                        "completion_tokens": 1,
                        "total_tokens": 11,
                        "prompt_tokens_details": {"cached_tokens": cached},
                    },
                }
            ]

        with patch.object(api.bench, "system_memory", return_value=(1, 200)):
            run = api.Run(Namespace(metal=None), io.StringIO(), Path("."))
        for hits, error in [([1], "prime"), ([0, 0], "follow-up"), ([0, 8, 1], "switch")]:
            with (
                patch.object(run, "exchange", side_effect=[result(n) for n in hits]),
                self.assertRaisesRegex(ValueError, error),
            ):
                run.cache_check()

    def parse(self, body: bytes, route: str = api.CHAT):
        mime = b"application/x-ndjson" if route == api.OLLAMA else b"text/event-stream"
        wire = b"HTTP/1.1 200 OK\r\nContent-Type: " + mime + b"\r\n\r\n" + body
        sock = Mock()
        sock.makefile.return_value = io.BytesIO(wire)
        with HTTPResponse(sock) as res:
            res.begin()
            return list(api.events(res, route, b"private-key"))

    def test_require_the_right_terminator_for_each_protocol(self):
        self.assertEqual(self.parse(b": working\n\ndata: [DONE]\n\n"), [])
        done = b"data: [DONE]\n\n"
        self.assertEqual(self.parse('data: {"text":"🍀"}\n\n'.encode() + done), [{"text": "🍀"}])
        self.assertEqual(self.parse(b'{"done":true}\n', api.OLLAMA), [{"done": True}])
        for wire, path in [
            (b'data: {"done":true}\n', api.CHAT),
            (b'data: {"type":"message_start"}\n', api.MESSAGES),
            (b'{"done":false}\n', api.OLLAMA),
            (done * 2, api.CHAT),
            (b": private-key\n\n" + done, api.CHAT),
            (b': working\n\n{"done":true}\n', api.OLLAMA),
            (b'data: {"text":"private-key"}\n' + done, api.CHAT),
            (b'data: {"error":{}}\n' + done, api.CHAT),
            (b'data: {"text":"\xf0\x9f"}\n' + done, api.CHAT),
        ]:
            with self.assertRaises(ValueError):
                self.parse(wire, path)

    def test_abort_before_start_on_critical_pressure_or_3_gib_swap_growth(self):
        with patch.object(api.bench, "system_memory", return_value=(1, 200)) as memory:
            run = api.Run(Namespace(metal=None), io.StringIO(), Path("."))
            memory.return_value = (2, 3271)
            self.assertEqual(run.pressure(), (2, 3271))
            for state in [(4, 200), (1, 3272)]:
                memory.return_value = state
                with self.assertRaises(ValueError):
                    run.pressure()


if __name__ == "__main__":
    unittest.main()
