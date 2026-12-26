"""Checks for the loopback stress runner. No model or GPU required."""

import io
import itertools
import json
import tempfile
import unittest
from argparse import Namespace
from concurrent.futures import ThreadPoolExecutor
from contextlib import nullcontext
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

    def test_latency_windows_skip_warmup_and_incomplete_cycles(self):
        for size in (0, 48, 96, 143):
            self.assertIsNone(api.latency_windows([1.0] * size))
        samples = [90.0] * 48 + [1.0] * 45 + [2.0] * 3 + [3.0] * 45 + [7.0] * 3
        self.assertEqual(
            api.latency_windows(samples + [99.0] * 47),
            {
                "requests_per_window": 48,
                "first": {"index": 48, "p50_ms": 1.0, "p95_ms": 2.0},
                "last": {"index": 96, "p50_ms": 3.0, "p95_ms": 7.0},
                "p95_delta_ms": 5.0,
            },
        )
        self.assertEqual(api.window_size(100000), 480)
        # Repetition of the complete schedule makes the windows comparable.
        for i in range(48):
            self.assertEqual(api.workload(i, 32), api.workload(i + 48, 32))

    def test_duration_closes_pairs_and_samples_outstanding_requests(self):
        def turn(i):
            path, body, prompt = api.workload(i, 8)
            return {
                "index": i,
                "route": path,
                "stream": body["stream"],
                "prompt_sha": prompt,
                "answer_sha": prompt,
                "prompt_tokens": 4,
                "completion_tokens": 2,
                "stop": "length",
                "wall_ms": 2.0,
            }

        def snapshot(*, detailed=True):
            state = {"rss": 20, "phys": 30, "fds": 2 if detailed else 5}
            return {"server": state, "bridge": state}

        real_wait = api.wait
        for timed, count, unmatched in [(0.0, 13, 1), (1e-9, 24, 0)]:
            config = Namespace(metal=True, requests=13, seconds=timed, cache_check=False)
            with patch.object(api.bench, "system_memory", return_value=(1, 200)):
                run = api.Run(config, io.StringIO(), Path("."))

            def wait_once(futures, timeout):
                if timeout == api.FIRST_SAMPLE:
                    return Mock(not_done=futures)
                return real_wait(futures, timeout=timeout)

            with (
                ThreadPoolExecutor(max_workers=2) as pool,
                patch.object(run, "probe"),
                patch.object(run, "wait"),
                patch.object(run, "disconnect"),
                patch.object(run, "turn", side_effect=turn),
                patch.object(run, "sample", side_effect=snapshot),
                patch.object(api, "wait", side_effect=wait_once),
            ):
                run.exercise(pool)
            self.assertEqual(len(run.measured), count)
            self.assertEqual(2 * run.matched + unmatched, count)
            self.assertEqual(run.load["unpaired_requests"], unmatched)
            self.assertEqual(run.load["inflight_samples"], 12 if timed else 0)
            for name in ("server", "bridge"):
                report = run.load["resources"][name]
                self.assertEqual(report["sampled_peak"]["fds"], 5 if timed else 2)
                self.assertEqual(report["delta"]["fds"], 0)

    def test_growth_separates_signed_idle_deltas_from_transient_peaks(self):
        def both(rss, phys, fds):
            return {name: {"rss": rss, "phys": phys, "fds": fds} for name in api.PROCESSES}

        report = api.growth(both(100, 200, 3), both(90, 215, 4), both(125, 210, 8))
        for name in api.PROCESSES:
            self.assertEqual(report[name]["delta"], {"rss": -10, "phys": 15, "fds": 1})
            self.assertEqual(report[name]["sampled_peak"], {"rss": 125, "phys": 215, "fds": 8})

    def test_unexpected_children_and_orphan_groups_fail_closed(self):
        for observed, reason in [([], "exited"), ([3], "replaced"), ([2, 3], "extra_child")]:
            log = io.StringIO()
            with patch.object(api.bench, "system_memory", return_value=(1, 200)):
                run = api.Run(Namespace(metal=None), log, Path("."))
            run.pid, run.child = 1, 2
            run.seen.add(2)
            with (
                patch.object(api, "children", return_value=observed),
                self.assertRaises(RuntimeError),
            ):
                run.check_children()
            self.assertEqual(json.loads(log.getvalue())["reason"], reason)
            self.assertEqual(run.seen, set(observed) | {2})

            # The original bridge exited, but its process group still has a member.
            proc = Mock(pid=run.pid, returncode=0)
            with (
                patch.object(api, "alive", side_effect=lambda pid, group=False: pid == 2 and group),
                self.assertRaisesRegex(ValueError, "still alive"),
            ):
                run.shutdown(proc)
            shutdown = json.loads(log.getvalue().splitlines()[-1])
            self.assertEqual((shutdown["children"], shutdown["orphan_groups"]), (0, 1))

    def test_failure_records_progress_without_exception_text(self):
        with tempfile.TemporaryDirectory() as work:
            dest = Path(work) / "failure.jsonl"
            argv = ["stress_api", "--server", __file__, "--output", str(dest)]
            with (
                patch.object(api.sys, "argv", argv),
                patch.object(api.bench, "system_memory", return_value=(1, 200)),
                patch.object(api.Run, "server", return_value=nullcontext()),
                patch.object(api.Run, "exercise", side_effect=ValueError("private response")),
                self.assertRaises(ValueError),
            ):
                api.main()
            contents = dest.read_text()
            self.assertNotIn("private response", contents)
            result = json.loads(contents)
            self.assertEqual(
                (result["kind"], result["failures"], result["requests"]), ("failure", 1, 0)
            )

    def test_reject_inconsistent_counts_finish_reasons_and_too_many_tokens(self):
        row: api.JSON = {
            "usage": {
                "prompt_tokens": 2,
                "completion_tokens": 3,
                "total_tokens": 5,
                "prompt_tokens_details": {"cached_tokens": 1},
            },
            "choices": [{"finish_reason": "stop"}],
        }
        self.assertEqual(api.accounting([row], api.CHAT, 3), (2, 3, "stop", 1))
        invalid_usage: list[api.JSON] = [
            {"total_tokens": 6},
            {"completion_tokens": 0, "total_tokens": 2},
            {"completion_tokens": 4, "total_tokens": 6},
            {"prompt_tokens": True, "total_tokens": 4},
            {"prompt_tokens_details": {"cached_tokens": 3}},
            {"prompt_tokens_details": {"cached_tokens": True}},
            {"prompt_tokens_details": {}},
        ]
        for bad in invalid_usage:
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
        anthropic: api.JSON = {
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
        invalid_usage: list[api.JSON] = [
            {"input_tokens": -1},
            {"cache_read_input_tokens": True},
            {"cache_creation_input_tokens": 2},
        ]
        for bad in invalid_usage:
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
