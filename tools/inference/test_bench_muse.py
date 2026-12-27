"""Private temporary Muse protocol fixtures. No model, network or GPU."""

from __future__ import annotations

import io
import json
import os
import signal
import sys
import tempfile
import unittest
from contextlib import redirect_stderr
from pathlib import Path
from unittest.mock import patch

import bench_muse as m

BRIDGE = r"""
import json, os, signal, sys, time
args = sys.argv[1:]
rust = args[0] == "--registry"
assert args[args.index("--context-length")+1] == "1048576"
assert "HF_TOKEN" not in os.environ and "MLXL3_PROMPT_CACHE_MIB" not in os.environ
assert os.environ["CFFIXED_USER_HOME"] == os.environ["HOME"]
if rust:
    assert "--dflash2" not in args and os.path.isfile(args[1])
else:
    if "--dflash2" in args:
        assert args[-2] == "--draft-width" and args[-1] in ("15", "7")
def emit(**kw):
    print(json.dumps(kw), flush=True)
cancelled = False
def stop(sig, frame):
    global cancelled
    cancelled = True
signal.signal(signal.SIGUSR1,stop)
emit(type="ready",context_limit=1048576,dflash_sampling_supported=not rust)
for line in sys.stdin:
    r=json.loads(line)
    rid=r["request_id"]
    assert r["temperature"] in (0, 0.7) and not r["mcp_enabled"]
    if r["temperature"]:
        assert not rust and r["presence_penalty"] == 0.25
    assert (rid=="hello-xhigh-0") == (r["reasoning_effort"]=="xhigh")
    if rid.startswith("hello-"):
        assert r["max_tokens"]==64
    if r["dflash2"]:
        if rust:
            assert r["dflash_mode"]==15 and r["dflash_draft_path"]
        else:
            assert "--dflash2" in args and r["draft_width"] == int(args[-1])
    if rid.startswith("fr-"):
        assert r["reuse_prompt_cache"] and r["conversation_id"]=="muse-fr"
        if rid=="fr-1":
            assert len(r["messages"])==3 and r["messages"][1]["content"]=="Bien noté"
    if rid=="weather-0":
        assert r["client_tools" if rust else "tools"][0]["function"]["name"]=="weather"
    if r.get("prefill_progress"):
        assert rid=="cancel-0" and len(r["messages"][0]["content"])>1000
        emit(type="generation_status",phase="prefill",completed=128,total=2100,request_id=rid)
    else:
        emit(type="delta",phase="thinking",text="HIDDEN_CANARY",request_id=rid)
    if rid=="cancel-0":
        deadline=time.monotonic()+1
        while not cancelled and time.monotonic()<deadline:
            time.sleep(.002)
        assert cancelled
        emit(type="cancelled",request_id=rid)
        continue
    if rid=="cancel-1":
        assert cancelled and len(r["messages"])==1
    answer={"fr-0":"Bien noté","fr-1":"MIEL-482","doc127-0":"CEDRE-724","weather-0":"",
            "cancel-1":"REPRIS-29","code-0":"def available(stock,reserved): return max(0,stock-reserved)"}.get(rid,"VISIBLE_CANARY")
    stats=dict(prompt_tokens=21, generated_tokens=7, prefill_tps=350.0,decode_tps=11,
               cached_prompt_tokens=10 if rid=="fr-1" else 0,ttft_seconds=.01)
    if r["dflash2"]:
        if rust:
            stats.update(dflash_blocks=1,dflash_proposed_tokens=6,dflash_accepted_tokens=4)
        else:
            stats.update(dflash_blocks=1,dflash_proposed=6,dflash_accepted=5,
                         dflash_active=True,dflash_mode=int(args[-1]))
    if answer:
        time.sleep(.002)
        emit(type="delta",text=answer,phase="answer",request_id=rid)
    calls=[dict(name="weather",arguments={"city":"Paris"})] if rid=="weather-0" else []
    emit(type="complete",request_id=rid,assistant_context=answer,stats=stats,
         tool_calls=calls,token_hash="1234567890abcdef",stop_reason="eos")
"""


class Probes:
    def power(self):
        return {"source": "AC", "battery_percent": 98, "lowpowermode": 0}

    def compilers(self):
        return []

    def gpu(self):
        return {"utilization_percent": 1, "in_use_mib": 1024}


def private_config(root: Path, *extra: str):
    runner = root / "fixture"
    runner.write_text(f"#!{sys.executable}\n" + BRIDGE, encoding="utf-8")
    runner.chmod(0o700)
    for name in ("model", "draft"):
        d = root / name
        d.mkdir()
        (d / "config.json").write_text("{}", encoding="utf-8")
    return m.options(
        [
            "--blood",
            str(runner),
            "--rust",
            str(runner),
            "--blood-rev",
            "6bbe46c",
            "--rust-rev",
            "ed21c13e",
            "--model",
            str(root / "model"),
            "--draft",
            str(root / "draft"),
            "--output",
            str(root / "out.jsonl"),
            "--lock",
            str(root / "gpu.lock"),
            "--timeout",
            "5",
            *extra,
        ]
    )


class MuseTests(unittest.TestCase):
    def test_exact_document(self):
        text = m.document()
        self.assertEqual(len(text.splitlines()), 129)
        self.assertEqual(text.count("CEDRE-724"), 1)
        self.assertEqual(
            m.bt.digest(text),
            "cb82ec7d41e30544e4bceb9024b38d067dff3e1c8b93551b58471b30917a0ef3",
        )

    def test_checks_never_execute_code_or_tools(self):
        self.assertTrue(
            m.code_ok("def available(stock, reserved):\n return max(0, stock-reserved)")
        )
        for raw in (
            "pass",
            "raise AssertionError",
            "def available(a,b): return b-a",
            "(",
            "",
        ):
            self.assertFalse(m.code_ok(raw))
        good = {"name": "weather", "arguments": '{"city":"Paris"}'}
        self.assertTrue(m.weather_ok([{"function": good}]))
        wrong: object
        for wrong in (
            [good, good],
            [],
            [{"name": "weather", "arguments": "{"}],
            [{"function": {}}],
            ["weather"],
        ):
            self.assertFalse(m.weather_ok(wrong))
        self.assertEqual(m.outcome("doc127", 0, "", [], False), "no_answer")
        self.assertEqual(m.outcome("doc127", 0, "not it", [], True), "wrong_answer")
        self.assertEqual(m.outcome("doc127", 0, "CEDRE-724", [], False), "not_streamed")

    def test_arms_and_reversal(self):
        for name, count in (
            ("all", 4),
            ("ar", 2),
            ("dflash", 2),
            ("blood", 2),
            ("rust", 2),
            *((label, 1) for label in m.ARMS),
        ):
            labels = m.variants(name)
            arms = [m.bt.Arm(label, 0, Path("x")) for label in labels]
            self.assertEqual(len(arms), count)
            self.assertEqual(m.bt.order(arms, 0), m.bt.order(arms, 1)[::-1])

    @patch.object(m.stock, "OwnedProbes", Probes)
    @patch.object(
        m.bt,
        "usage",
        return_value={"read": 0, "rss": 32, "phys": 16, "peak_phys": 28, "pageins": 0},
    )
    @patch.object(m.bt, "system_memory", return_value=(1, 0.0))
    @patch.dict(os.environ, {"HF_TOKEN": "TOKEN_CANARY"})
    def test_isolated_bridge_matrix_signal_and_output(self, _pressure, _usage):
        with tempfile.TemporaryDirectory() as work:
            cfg = private_config(Path(work), "--warmup")
            out = io.StringIO()
            m.run(cfg, out)
            data = out.getvalue()
            for secret in (
                "TOKEN_CANARY",
                "HIDDEN_CANARY",
                "VISIBLE_CANARY",
                "REPRIS-29",
                "MIEL-482",
                "CEDRE-724",
                work,
            ):
                self.assertNotIn(secret, data)
            rows = [json.loads(line) for line in data.splitlines()]
            self.assertEqual(rows[-1]["phase"], "finished")
            self.assertEqual(
                [r["label"] for r in rows if r["phase"] == "closed"], list(m.ARMS)
            )
            turns = [row for row in rows if row["phase"] == "turn"]
            self.assertEqual(len(turns), 36)
            self.assertEqual(
                [r["label"] for r in rows if r["phase"] == "warmup"], list(m.ARMS)
            )
            for row in rows:
                if row["phase"] in ("closed", "ready"):
                    self.assertGreaterEqual(row["stabilization_seconds"], 0)
                if row.get("case") == "weather":
                    self.assertTrue(row["tool_semantic_match"])
            for row in turns:
                self.assertEqual(row["thinking_deltas"], 1)
                if row["case"] == "cancel" and row["step"] == 1:
                    self.assertEqual(row["status"], "cancelled")
                    self.assertIsNotNone(row["cancel_ms"])
                    continue
                self.assertEqual(row["status"], "ok")
                self.assertEqual(row["draft_used"], row["width"] == 15)
                if row["case"] == "weather":
                    self.assertIsNone(row["first_visible_ms"])
                else:
                    self.assertLessEqual(
                        row["first_thinking_ms"], row["first_visible_ms"]
                    )
                    self.assertLessEqual(row["first_visible_ms"], row["wall_ms"])
                if row["case"] == "fr" and row["step"] == 2:
                    self.assertEqual(row["cached"], 10)

    def test_lock_released_and_private_failure(self):
        with tempfile.TemporaryDirectory() as work:
            cfg = private_config(Path(work), "--arms", "blood-ar")
            err = io.StringIO()
            with (
                patch.object(m, "options", return_value=cfg),
                patch.object(signal, "signal"),
                patch.object(
                    m, "run_arm", side_effect=m.qb.EngineError("PRIVATE_CANARY " + work)
                ),
                patch.object(m.qb, "acquire_shared_lock", return_value=45),
                patch.object(m.qb, "release_lock") as release,
                redirect_stderr(err),
            ):
                self.assertEqual(m.main(), 1)
                release.assert_called_once_with(45)
            data = cfg.output.read_text()
            self.assertIn("failed", data)
            self.assertNotIn("PRIVATE_CANARY", data + err.getvalue())
            self.assertNotIn(work, data + err.getvalue())

    @patch.object(m.stock, "OwnedProbes", Probes)
    @patch.object(
        m.bt,
        "usage",
        return_value={"read": 0, "rss": 32, "phys": 16, "peak_phys": 28, "pageins": 0},
    )
    @patch.object(m.bt, "system_memory", return_value=(1, 0.0))
    def test_sampled_draft_and_prefill_recovery(self, _pressure, _usage):
        with tempfile.TemporaryDirectory() as work:
            cfg = private_config(
                Path(work),
                "--arms",
                "blood",
                "--temperature",
                "0.7",
                "--presence-penalty",
                "0.25",
                "--draft-width",
                "7",
                "--case",
                "cancel",
                "--cancel-prefill",
            )
            out = io.StringIO()
            m.run(cfg, out)
            rows = [json.loads(line) for line in out.getvalue().splitlines()]
            self.assertEqual(rows[-1], {"phase": "finished", "pairs": 1, "arms": 2})
            self.assertEqual(
                [r["dflash_sampling_supported"] for r in rows if r["phase"] == "ready"],
                [True, True],
            )
            turns = [r for r in rows if r["phase"] == "turn"]
            self.assertEqual(len(turns), 4)
            for i, width in ((0, 0), (2, 7)):
                a, b = turns[i : i + 2]
                self.assertEqual(a["status"], "cancelled")
                self.assertEqual(a["cancel_after_prefill"], 128)
                self.assertIsNone(a["first_ms"])
                self.assertEqual(b["status"], "ok")
                self.assertEqual(b["width"], width)
                self.assertEqual(b["draft_used"], bool(width))
                self.assertEqual(b["temperature"], 0.7)
                self.assertEqual(b["presence_penalty"], 0.25)

            for script in (
                BRIDGE.replace("completed=128", "completed=2100"),
                BRIDGE.replace("completed=128", "completed=False"),
                BRIDGE.replace("completed=128", "completed=-2"),
                BRIDGE.replace('type="generation_status"', 'type="delta",text="late"'),
            ):
                runner = cfg.blood
                runner.write_text(f"#!{sys.executable}\n" + script, encoding="utf-8")
                out = io.StringIO()
                with self.assertRaises(m.qb.ProtocolError):
                    m.run(cfg, out)
                self.assertEqual(
                    json.loads(out.getvalue().splitlines()[-1])["phase"], "failed"
                )

    def test_invalid_isolation_and_explicit_cache(self):
        with tempfile.TemporaryDirectory() as work:
            cfg = private_config(Path(work), "--arms", "rust-dflash")
            arm = m.bt.Arm("rust-dflash", 15, cfg.rust, True)
            with (
                patch.object(m.stock, "OwnedProbes", Probes),
                patch.object(m.bt, "Meter") as meter,
            ):
                cfg.power_source = "Battery"
                with self.assertRaises(m.qb.InvalidRunError):
                    m.run_arm(cfg, arm, {}, io.StringIO())
                meter.assert_not_called()
                out = io.StringIO()
                with self.assertRaises(m.qb.InvalidRunError):
                    m.run(cfg, out)
                self.assertEqual(json.loads(out.getvalue())["error_kind"], "power")
                self.assertNotIn(work, out.getvalue())
            for case in m.CASES:
                req = m.request(arm, cfg.draft, case, 0, 96, [])
                self.assertEqual(req["reuse_prompt_cache"], case in ("fr", "cancel"))
                self.assertEqual(
                    req["max_tokens"], 64 if case.startswith("hello-") else 96
                )
                self.assertEqual(req["repetition_penalty"], 1.0)
                self.assertEqual(req["presence_penalty"], 0.0)

    def test_bad_arguments(self):
        with tempfile.TemporaryDirectory() as work:
            for i, bad in enumerate(
                (
                    ("--tokens", "0"),
                    ("--pairs", "0"),
                    ("--timeout", "nan"),
                    ("--arms", "blood", "--draft-width", "16"),
                    ("--arms", "blood", "--draft-width", "0"),
                    ("--arms", "blood", "--temperature", "nan"),
                    ("--arms", "blood", "--presence-penalty", "2.1"),
                    ("--arms", "blood", "--case", "fr", "--cancel-prefill"),
                    ("--arms", "rust-dflash", "--temperature", "0.7"),
                    ("--case", "fr", "--case", "fr"),
                    ("--blood-rev", "/personal"),
                )
            ):
                d = Path(work) / str(i)
                d.mkdir()
                with self.assertRaises(SystemExit), redirect_stderr(io.StringIO()):
                    private_config(d, *bad)


if __name__ == "__main__":
    unittest.main()
