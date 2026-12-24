"""Local protocol and speed gate tests; never starts an inference engine."""

import copy
import sys
import tempfile
import unittest
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))
from unittest.mock import patch

import qualify_bridge as qb
import qualify_stock as stock


class Gates(unittest.TestCase):
    def setUp(self):
        self.rows = [
            {
                "round": i,
                "label": label,
                "load": 2.0,
                "wall": 6.0,
                "first_delta": 1.0,
                "stats": {"decode_tps": 20.0, "ttft_seconds": 1.0, "prefill_tps": 25.0},
            }
            for i in range(6)
            for label in ("before", "candidate", "after")
        ]

    def test_equal_is_accepted(self):
        self.assertTrue(stock.verdict(self.rows)["at_least_as_fast"])

    def test_both_cases_must_pass(self):
        other = copy.deepcopy(self.rows)
        for row in other:
            row["case"] = "code"
            if row["label"] == "candidate" and row["round"] < 4:
                row["stats"]["decode_tps"] = 1.0
        combined = [{**r, "case": "text"} for r in self.rows] + other
        self.assertFalse(stock.verdict(combined)["at_least_as_fast"])

    def test_reject_each_regression_against_either_control(self):
        for label in ("before", "after"):
            for key in ("first_delta", "decode_tps", "wall", "ttft_seconds"):
                rows = copy.deepcopy(self.rows)
                for row in rows:
                    if row["label"] == label:
                        entry = row if key in row else row["stats"]
                        entry[key] *= 1.01 if key == "decode_tps" else 0.99
                self.assertFalse(stock.verdict(rows)["at_least_as_fast"])

    def test_missing_round(self):
        with self.assertRaises(ValueError):
            stock.verdict(self.rows[:-1])

    def test_busy_before_launch(self):
        cfg = qb.BenchmarkConfig(None, None, None, None, None)
        for percent in (10, 11):
            state = {
                "power": {"source": "AC", "lowpowermode": 0},
                "gpu": {"utilization_percent": percent},
                "compilers": [],
            }
            with patch.object(qb, "capture_isolation", return_value=state):
                if percent == 10:
                    stock.check_state(None, cfg, False)
                else:
                    with self.assertRaises(qb.InvalidRunError):
                        stock.check_state(None, cfg, False)

    def test_wrong_active_mode(self):
        client = stock.LegacyClient.__new__(stock.LegacyClient)
        client.draft = True
        client.current_rid = "compare"
        for wrong in (
            {"mtp_active": True},
            {"dflash_proposals": 2},
            {"dflash_active": False},
            {"request_id": "other"},
        ):
            event = {
                "type": "generation_mode",
                "request_id": "compare",
                "dflash_active": True,
                "mtp_active": False,
                "dflash_proposals": 3,
                **wrong,
            }
            with (
                patch.object(qb.BridgeClient, "next_event", return_value=event),
                self.assertRaises(ValueError),
            ):
                client.next_event(10, "test")

    def test_legacy_statuses_and_null_counters_are_normalized(self):
        client = stock.LegacyClient.__new__(stock.LegacyClient)
        client.draft = False
        client.mode = None
        client.current_rid = "compare"
        events = [
            {
                "type": "generation_status",
                "request_id": "compare",
                "phase": "prefill",
                "text": "Preparing context",
            },
            {
                "type": "generation_mode",
                "request_id": "compare",
                "dflash_active": False,
                "mtp_active": False,
            },
            {
                "type": "generation_status",
                "request_id": "compare",
                "phase": "prefill",
                "text": "Reading context",
                "completed": 1,
                "total": 2,
            },
            {
                "type": "complete",
                "request_id": "compare",
                "stats": {"dflash_blocks": None},
            },
        ]
        with patch.object(qb.BridgeClient, "next_event", side_effect=events):
            event = client.next_event(10, "test")
        self.assertEqual(event["type"], "complete")
        self.assertNotIn("dflash_blocks", event["stats"])
        self.assertFalse(client.mode["dflash_active"])

    def test_legacy_nonzero_disabled_counter_rejected(self):
        client = stock.LegacyClient.__new__(stock.LegacyClient)
        client.draft = False
        client.mode = None
        events = [
            {
                "type": "generation_mode",
                "request_id": "compare",
                "dflash_active": False,
                "mtp_active": False,
            },
            {
                "type": "complete",
                "request_id": "compare",
                "stats": {"dflash_blocks": 1},
            },
        ]
        with (
            patch.object(qb.BridgeClient, "next_event", side_effect=events),
            self.assertRaisesRegex(ValueError, "nonzero disabled DFlash"),
        ):
            client.next_event(10, "test")

    def test_legacy_draft_requires_complete_counters(self):
        client = stock.LegacyClient.__new__(stock.LegacyClient)
        client.draft = True
        client.mode = None
        client.current_rid = "compare"
        events = [
            {
                "type": "generation_mode",
                "request_id": "compare",
                "dflash_active": True,
                "mtp_active": False,
                "dflash_proposals": 3,
            },
            {
                "type": "complete",
                "request_id": "compare",
                "stats": {"dflash_blocks": 2},
            },
        ]
        with (
            patch.object(qb.BridgeClient, "next_event", side_effect=events),
            self.assertRaisesRegex(ValueError, "partial DFlash"),
        ):
            client.next_event(10, "test")

    def test_owned_child_excluded_but_other_compiler_kept(self):
        probes = stock.OwnedProbes()
        probes.bridge_pid = 100
        tree = " 100 1\n 101 100\n 102 101\n 200 1\n"
        with (
            patch("subprocess.check_output", return_value=tree),
            patch.object(
                qb.SystemProbes,
                "compilers",
                return_value=["101 /x/lfm3_blood", "200 /x/blood"],
            ),
        ):
            self.assertEqual(probes.compilers(), ["200 /x/blood"])

    def test_warm_cache_is_invalid(self):
        with self.assertRaisesRegex(qb.ProtocolError, "cold request"):
            qb.validate_stats(
                {
                    "prompt_tokens": 64,
                    "generated_tokens": 8,
                    "cached_prompt_tokens": 1,
                    "evaluated_prompt_tokens": 63,
                    "context_used": 72,
                    "context_limit": 2048,
                },
                8,
                2048,
                "legacy",
                dflash_active=False,
                allow_missing_dflash=True,
            )


class ProtocolHardeningStockTests(unittest.TestCase):
    def _cfg(self, tmp, **overrides):
        control = Path(tmp) / "control"
        candidate = Path(tmp) / "candidate"
        control.touch()
        candidate.touch()
        model = Path(tmp) / "NemoChonk-Nano-turboderp-EXL3-2.12bpw"
        model.mkdir(exist_ok=True)
        draft = Path(tmp) / "LFM3-1.7B-DFlash2-2e542886"
        draft.mkdir(exist_ok=True)
        values = dict(
            control=control,
            candidate=candidate,
            model=model,
            output=Path(tmp) / "out",
            lock=Path(tmp) / "lock",
            candidate_draft=draft,
            context_length=2048,
        )
        values.update(overrides)
        return qb.BenchmarkConfig(**values)

    def test_request_has_all_canonical_cold_fields(self):
        body = stock.request("prompt", True, max_tokens=96, temperature=0.2,
                             top_k=80, repetition_penalty=1.05, seed=1729,
                             request_id="rid")
        for key, value in {
            "reuse_prompt_cache": False,
            "memory_saver": False,
            "mtp": False,
            "mtp_depth": 1,
            "mtp_head_path": "",
            "dflash2": True,
            "dflash_mode": 3,
            "min_p": 0.0,
            "presence_penalty": 0.0,
            "frequency_penalty": 0.0,
            "reasoning_effort": "none",
            "mcp_enabled": False,
            "tools": [],
            "stop": [],
        }.items():
            self.assertEqual(body[key], value, key)
        self.assertEqual(body["conversation_id"], "conv-rid")
        self.assertEqual(body["messages"][0]["content"], "prompt")
        ar = stock.request("prompt", False, max_tokens=96, temperature=0.2,
                           top_k=80, repetition_penalty=1.05, seed=1729)
        self.assertIs(ar["dflash2"], False)
        self.assertEqual(ar["dflash_mode"], 1)

    def test_process_setup_isolates_stock_cache_and_candidate_env(self):
        with tempfile.TemporaryDirectory(prefix="stock-env-test-") as tmp:
            root = Path(tmp) / "run"
            cfg = self._cfg(tmp)
            # Stock Nano AR: cold-cache switches, no Q5_DFLASH2, no MLXL3_MODELS_DIR.
            args, env = stock.process_setup(cfg, "before", root, False)
            for key, value in qb.STOCK_COLD_ENV.items():
                self.assertEqual(env[key], value)
            self.assertNotIn("MLXL3_LFM3_Q5_DFLASH2", env)
            self.assertNotIn("MLXL3_MODELS_DIR", env)
            self.assertNotIn("MLXL3_NEMO_MTP_HEAD", env)
            self.assertEqual(env["HOME"], str(root / "home"))
            self.assertEqual(env["TMPDIR"], str(root / "tmp"))
            self.assertIn("--registry", args)
            # Candidate gets only clean env + no stock cache variables.
            cargs, cenv = stock.process_setup(cfg, "candidate", Path(tmp) / "cand", False)
            prefixed = [
                key for key in cenv
                if key.startswith(("MLXL3_", "TRELLIS_", "BLOOD_", "NEMO_"))
            ]
            self.assertEqual(prefixed, ["MLXL3_HOME"])
            self.assertEqual(cargs[0], str(cfg.candidate))
            # LFM3 5bpw DFlash draft: stock discovery env and width 3.
            cfg5 = self._cfg(tmp, model=Path(tmp) / "LFM3-1.7B-EXL3-v2-5bpw-64b0bbd9")
            args5, env5 = stock.process_setup(cfg5, "after", Path(tmp) / "run5", True)
            self.assertEqual(env5["MLXL3_LFM3_Q5_DFLASH2"], "1")
            self.assertEqual(env5["MLXL3_LFM3_WIDTH"], "3")
            self.assertTrue(Path(env5["MLXL3_MODELS_DIR"]).is_dir())
            self.assertTrue((Path(tmp) / "run5" / "Drafts" / cfg5.candidate_draft.name).is_symlink())
            self.assertEqual(env5["MLXL3_QWEN4_PREFIX_STORE"], "0")
            # LFM3 8bpw DFlash: managed draft auto-resolved, no Q5 flag.
            cfg8 = self._cfg(tmp, model=Path(tmp) / "LFM3-1.7B-EXL3-8bpw-818e13a9")
            _, env8 = stock.process_setup(cfg8, "before", Path(tmp) / "run8", True)
            self.assertNotIn("MLXL3_LFM3_Q5_DFLASH2", env8)
            self.assertIn("MLXL3_MODELS_DIR", env8)
            # Candidate draft gets --dflash2 and --draft-width 3.
            cargs_d, cenv_d = stock.process_setup(cfg, "candidate", Path(tmp) / "candd", True)
            self.assertIn("--dflash2", cargs_d)
            self.assertIn("--draft-width", cargs_d)
            self.assertEqual(cargs_d[-1], "3")
            self.assertNotIn("MLXL3_MODELS_DIR", cenv_d)

    def test_legacy_dflash_aliases_are_normalized_and_validated(self):
        client = stock.LegacyClient.__new__(stock.LegacyClient)
        client.draft = True
        client.mode = None
        client.current_rid = "r"
        client.current_request_max_tokens = 96
        client.current_allow_short = False
        client.require_nano_reused = False
        client.context_length = 2048
        events = [
            {"type": "generation_mode", "request_id": "r", "dflash_active": True,
             "mtp_active": False, "dflash_proposals": 3, "dflash_requested": True},
            {"type": "complete", "request_id": "r", "stop_reason": "length",
             "stats": {
                 "prompt_tokens": 40, "generated_tokens": 96, "cached_prompt_tokens": 0,
                 "evaluated_prompt_tokens": 40, "context_used": 136, "context_limit": 2048,
                 "ttft_seconds": 0.5, "elapsed_seconds": 2.0,
                 "prefill_tps": 80.0, "decode_tps": 64.0,
                 "dflash_blocks": 2, "dflash_proposed_tokens": 6,
                 "dflash_accepted_tokens": 4,
             }},
        ]
        with patch.object(qb.BridgeClient, "next_event", side_effect=events):
            event = client.next_event(10, "test")
        self.assertEqual(client.stock_counters,
                         {"dflash_blocks": 2, "dflash_proposed": 6, "dflash_accepted": 4})
        self.assertNotIn("dflash_blocks", event["stats"])
        self.assertNotIn("dflash_proposed_tokens", event["stats"])

    def test_legacy_null_alias_counters_are_normalized_when_disabled(self):
        client = stock.LegacyClient.__new__(stock.LegacyClient)
        client.draft = False
        client.mode = None
        client.current_rid = "r"
        client.current_request_max_tokens = 96
        client.current_allow_short = False
        client.require_nano_reused = False
        client.context_length = 2048
        events = [
            {"type": "generation_mode", "request_id": "r", "dflash_active": False,
             "mtp_active": False, "dflash_proposals": None, "dflash_requested": False},
            {"type": "complete", "request_id": "r", "stop_reason": "length",
             "stats": {
                 "prompt_tokens": 40, "generated_tokens": 96, "cached_prompt_tokens": 0,
                 "evaluated_prompt_tokens": 40, "context_used": 136, "context_limit": 2048,
                 "ttft_seconds": 0.5, "elapsed_seconds": 2.0,
                 "prefill_tps": 80.0, "decode_tps": 64.0,
                 "dflash_blocks": 0, "dflash_proposed_tokens": None,
                 "dflash_accepted_tokens": None,
             }},
        ]
        with patch.object(qb.BridgeClient, "next_event", side_effect=events):
            event = client.next_event(10, "test")
        for key in ("dflash_blocks", "dflash_proposed_tokens", "dflash_accepted_tokens"):
            self.assertNotIn(key, event["stats"])

    def test_nonzero_proposals_when_disabled_and_bad_nano_are_rejected(self):
        client = stock.LegacyClient.__new__(stock.LegacyClient)
        client.draft = False
        client.mode = None
        client.current_rid = "r"
        events = [
            {"type": "generation_mode", "request_id": "r", "dflash_active": False,
             "mtp_active": False, "dflash_proposals": 3, "dflash_requested": False},
        ]
        with patch.object(qb.BridgeClient, "next_event", side_effect=events),                 self.assertRaisesRegex(ValueError, "mode mismatch"):
            client.next_event(10, "test")
        with self.assertRaisesRegex(qb.ProtocolError, "cold request"):
            qb.validate_stats(
                {
                    "prompt_tokens": 64, "generated_tokens": 96, "cached_prompt_tokens": 0,
                    "evaluated_prompt_tokens": 64, "context_used": 160,
                    "context_limit": 2048, "ttft_seconds": 0.5,
                    "elapsed_seconds": 2.0, "prefill_tps": 80.0, "decode_tps": 64.0,
                    "dflash_blocks": 0, "dflash_proposed": 0, "dflash_accepted": 0,
                    "nano_reused_tokens": 4,
                },
                96, 2048, "legacy", dflash_active=False, allow_missing_dflash=True,
            )

    def test_verdict_checks_load_prefill_and_normalized_decode_against_both_controls(self):
        base = [
            {
                "round": i, "label": label, "case": "text",
                "load": 2.0, "wall": 6.0, "first_delta": 1.0, "generated": 96,
                "cached_prompt_tokens": 0, "nano_reused_tokens": 0,
                "stats": {"decode_tps": 20.0, "ttft_seconds": 1.0, "prefill_tps": 25.0},
            }
            for i in range(6)
            for label in ("before", "candidate", "after")
        ]
        self.assertTrue(stock.verdict(base)["at_least_as_fast"])
        for key, where in (
            ("load", "row"), ("prefill_tps", "stats"),
        ):
            rows = copy.deepcopy(base)
            for row in rows:
                if row["label"] == "after":
                    target = row if where == "row" else row["stats"]
                    target[key] = 100.0 if key == "prefill_tps" else 1.9
            self.assertFalse(stock.verdict(rows)["at_least_as_fast"], key)
        rows = copy.deepcopy(base)
        for row in rows:
            if row["label"] == "candidate":
                row["nano_reused_tokens"] = 1
        self.assertFalse(stock.verdict(rows)["at_least_as_fast"])

    def test_functional_check_state_rejects_battery_and_busy_gpu(self):
        cfg = qb.BenchmarkConfig(None, None, None, None, None)
        for state in (
            {"power": {"source": "Battery", "lowpowermode": 0},
             "gpu": {"utilization_percent": 0, "in_use_mib": 128}, "compilers": []},
            {"power": {"source": "AC", "lowpowermode": 0},
             "gpu": {"utilization_percent": 50, "in_use_mib": 128}, "compilers": []},
        ):
            with patch.object(qb, "capture_isolation", return_value=state):
                with self.assertRaises(qb.InvalidRunError):
                    stock.check_state(None, cfg, True)

    def test_is_nanocache_model_reads_config(self):
        with tempfile.TemporaryDirectory(prefix="nano-type-") as tmp:
            model = Path(tmp) / "m"
            model.mkdir()
            (model / "config.json").write_text('{"model_type":"nemochonk"}', encoding="utf-8")
            self.assertTrue(stock.is_nanocache_model(model))
            (model / "config.json").write_text('{"model_type":"lfm3"}', encoding="utf-8")
            self.assertFalse(stock.is_nanocache_model(model))
            self.assertTrue(stock.is_nanocache_model(Path(tmp) / "NemoChonk-x"))



if __name__ == "__main__":
    unittest.main()
