#!/usr/bin/env python3
"""CPU-only tests for qualify_bridge.py using fake JSONL bridge children.

No real engine, inference, GPU kernel or window is started here.  The fake
children are small Python scripts speaking the documented bridge protocol;
the production runner is exercised directly with injected system probes.
Run: python3 tools/test_qualify_bridge.py
"""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

TOOLS = Path(__file__).resolve().parent
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

import qualify_bridge as qb

FAKE_TEMPLATE = r'''#!__PYTHON__
import hashlib
import json
import os
import sys
import time

MODE = __MODE__
TEXT = __TEXT__
LOG = __LOG__
SIGNAL_FILE = __SIGNAL__


def log(obj):
    if not LOG:
        return
    data = json.dumps(obj, ensure_ascii=False, separators=(",", ":")) + "\n"
    fd = os.open(LOG, os.O_WRONLY | os.O_CREAT | os.O_APPEND, 0o644)
    try:
        os.write(fd, data.encode("utf-8"))
    finally:
        os.close(fd)


def send(obj):
    sys.stdout.write(json.dumps(obj, ensure_ascii=False, separators=(",", ":")) + "\n")
    sys.stdout.flush()


argv = sys.argv
model = argv[2] if len(argv) > 2 else "model"
model_name = os.path.basename(model.rstrip("/"))
draft_active = "--dflash2" in argv
context = 2048
for index, arg in enumerate(argv):
    if arg == "--context-length" and index + 1 < len(argv):
        context = int(argv[index + 1])
log({
    "event": "launch",
    "pid": os.getpid(),
    "argv": argv,
    "env_model": os.environ.get("TRELLIS_BLOOD_MODEL"),
    "env_draft": os.environ.get("TRELLIS_BLOOD_DFLASH2"),
})

if MODE == "startup_timeout":
    time.sleep(30)

if MODE != "no_loading":
    send({"type": "loading", "model": model_name})
if MODE == "no_ready":
    sys.exit(0)
send({
    "type": "ready",
    "model": model_name,
    "bridge_protocol": 0 if MODE == "bad_ready" else 1,
    "backend": "metal",
    "mlx_enabled": False,
    "chat_enabled": True,
    "context_limit": context,
    "model_context_limit": 131072,
    "dflash_active": draft_active,
    "load_seconds": 0.01,
    "version": "fake-1",
    "runtime_version": "fake-runtime",
})
if MODE == "closed":
    os.close(1)

for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    try:
        request = json.loads(line)
    except json.JSONDecodeError:
        send({"type": "error", "message": "fake bad request"})
        continue
    log({"event": "request", "pid": os.getpid(), "request": request})
    rid = request.get("request_id")
    if MODE == "timeout":
        time.sleep(30)
        continue
    if MODE == "malformed":
        sys.stdout.write("{not valid json\n")
        sys.stdout.flush()
        time.sleep(30)
        continue
    if MODE == "crash":
        sys.exit(7)
    if MODE == "mutate_model":
        with open(os.path.join(model, "model.safetensors"), "ab") as stream:
            stream.write(b"x")
    if SIGNAL_FILE:
        with open(SIGNAL_FILE, "w", encoding="utf-8") as stream:
            stream.write(str(os.getpid()))
    start = time.monotonic()
    prompt = request["messages"][0]["content"]
    prompt_tokens = max(4, len(prompt.encode("utf-8")) // 7 + 1)
    max_tokens = int(request.get("max_tokens", 96))
    if prompt_tokens + max_tokens > context:
        prompt_tokens = max(1, context - max_tokens)
    send({
        "type": "context_usage",
        "request_id": rid,
        "used_tokens": prompt_tokens,
        "context_limit": context,
    })
    if MODE == "error_event":
        send({"type": "error", "request_id": rid, "message": "fake engine boom"})
        continue
    digest = hashlib.sha256(prompt.encode("utf-8")).hexdigest()[:8]
    answer = TEXT + ":" + digest
    midpoint = max(1, len(answer) // 2)
    for part in (answer[:midpoint], answer[midpoint:]):
        if part:
            send({"type": "delta", "request_id": rid, "phase": "answer", "text": part})
            time.sleep(0.001)
    elapsed = max(time.monotonic() - start, 0.0001)
    ttft = elapsed * 0.4
    stats = {
        "prompt_tokens": prompt_tokens,
        "cached_prompt_tokens": 0,
        "evaluated_prompt_tokens": prompt_tokens,
        "generated_tokens": max_tokens,
        "context_used": prompt_tokens + max_tokens,
        "context_limit": context,
        "ttft_seconds": ttft,
        "elapsed_seconds": elapsed,
        "prefill_tps": prompt_tokens / max(ttft, 1e-6),
        "decode_tps": max(max_tokens - 1, 1) / max(elapsed - ttft, 1e-6),
    }
    if MODE == "bad_stats":
        stats["generated_tokens"] = max_tokens - 1
    if MODE != "missing_dflash":
        if draft_active:
            stats.update({"dflash_blocks": 1, "dflash_proposed": 3, "dflash_accepted": 2})
        else:
            stats.update({"dflash_blocks": 0, "dflash_proposed": 0, "dflash_accepted": 0})
    if MODE == "zero_dflash":
        stats.update({"dflash_blocks": 0, "dflash_proposed": 0, "dflash_accepted": 0})
    elif MODE == "incoherent_dflash":
        stats.update({"dflash_blocks": 2, "dflash_proposed": 3, "dflash_accepted": 4})
    elif MODE == "incoherent_blocks":
        stats.update({"dflash_blocks": 0, "dflash_proposed": 2, "dflash_accepted": 1})
    elif MODE == "nonzero_dflash":
        stats.update({"dflash_blocks": 1, "dflash_proposed": 3, "dflash_accepted": 2})
    elif MODE == "partial_dflash":
        stats.pop("dflash_accepted", None)
    final = "DIFFERENT" if MODE == "stream_mismatch" else answer
    send({
        "type": "complete",
        "request_id": rid,
        "stats": stats,
        "assistant_reasoning": "",
        "assistant_context": final,
        "stop_reason": "length",
    })
'''


class FakeProbes:
    """Deterministic CPU probes; never touches pmset/ioreg/ps."""

    def __init__(
        self,
        *,
        power=None,
        gpu=None,
        compilers=None,
        busy_signal=None,
        busy_once=False,
        lock_path=None,
        check_lock=False,
    ):
        self.power_value = power or {"source": "AC", "lowpowermode": 0, "battery_percent": 100}
        self.gpu_value = gpu or {"utilization_percent": 0, "in_use_mib": 128}
        self.compilers_value = list(compilers or [])
        self.busy_signal = Path(busy_signal) if busy_signal else None
        self.busy_once = busy_once
        self.busy_consumed = False
        self.lock_path = Path(lock_path) if lock_path else None
        self.check_lock = check_lock
        self.lock_checked = False
        self.gpu_calls = 0

    def power(self):
        return dict(self.power_value)

    def compilers(self):
        return list(self.compilers_value)

    def gpu(self):
        self.gpu_calls += 1
        if self.check_lock and self.lock_path is not None and not self.lock_checked:
            self._assert_lock_is_held()
            self.lock_checked = True
        if self.busy_signal is not None and self.busy_signal.exists():
            if not self.busy_once:
                return {"utilization_percent": 50, "in_use_mib": 128}
            if not self.busy_consumed:
                self.busy_consumed = True
                return {"utilization_percent": 50, "in_use_mib": 128}
        return dict(self.gpu_value)

    def _assert_lock_is_held(self):
        code = (
            "import fcntl,sys\n"
            "f=open(sys.argv[1],'a')\n"
            "try:\n"
            " fcntl.flock(f, fcntl.LOCK_EX|fcntl.LOCK_NB)\n"
            "except BlockingIOError:\n"
            " sys.exit(1)\n"
            "sys.exit(0)\n"
        )
        proc = subprocess.run(
            [sys.executable, "-c", code, str(self.lock_path)],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            check=False,
        )
        if proc.returncode != 1:
            raise AssertionError("shared GPU lock was not held during preflight/run")


class QualifyBridgeTests(unittest.TestCase):
    def test_isolation_detects_installed_engines_even_in_paths_with_spaces(self):
        probes = qb.SystemProbes()
        probes.bridge_pid = 81
        listing = (" 81 /work dir/lfm3_blood\n"
                   " 82 /Applications/Trellis Desktop.app/Contents/Resources/lfm3_blood\n"
                   " 83 /Users/me/.blood/bin/blood\n 84 /usr/bin/python3\n")
        with mock.patch.object(subprocess, "check_output", return_value=listing):
            self.assertEqual([row.split()[0] for row in probes.compilers()], ["82", "83"])
            probes.bridge_pid = None
            self.assertEqual(len(probes.compilers()), 3)

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="qualify-bridge-test-"))
        self.addCleanup(shutil.rmtree, self.tmp, ignore_errors=True)
        self.model = self.tmp / "model"
        self.model.mkdir()
        (self.model / "model.safetensors").write_bytes(b"fake-weights-v1")
        (self.model / "tokenizer.json").write_text("{}", encoding="utf-8")
        (self.model / "config.json").write_text('{"fake":true}', encoding="utf-8")
        self.draft = self.tmp / "draft"
        self.draft.mkdir()
        (self.draft / "model.safetensors").write_bytes(b"fake-draft-v1")
        (self.draft / "config.json").write_text("{}", encoding="utf-8")
        self.lock_dir = self.tmp / "gpu"
        self.lock_dir.mkdir()
        self.lock = self.lock_dir / "gpu.lock"
        self.counter = 0

    def make_fake(self, name, mode="normal", text="fake", signal_file=None):
        self.counter += 1
        log = self.tmp / f"{name}-{self.counter}.log.jsonl"
        script = self.tmp / f"{name}-{self.counter}.py"
        content = (
            FAKE_TEMPLATE.replace("__PYTHON__", sys.executable)
            .replace("__MODE__", json.dumps(mode))
            .replace("__TEXT__", json.dumps(text))
            .replace("__LOG__", json.dumps(str(log)))
            .replace("__SIGNAL__", json.dumps(str(signal_file) if signal_file else ""))
        )
        script.write_text(content, encoding="utf-8")
        script.chmod(0o755)
        return script, log

    def make_config(self, control, candidate, **overrides):
        self.counter += 1
        values = {
            "control": control,
            "candidate": candidate,
            "model": self.model,
            "output": self.tmp / f"out-{self.counter}",
            "lock": self.lock,
            "runs": 6,
            "warmup": 1,
            "cases": ("text",),
            "stabilization_timeout": 0.02,
            "stabilization_interval": 0.002,
        }
        values.update(overrides)
        return qb.BenchmarkConfig(**values)

    @staticmethod
    def read_log(path):
        if not Path(path).exists():
            return []
        records = []
        for line in Path(path).read_text(encoding="utf-8").splitlines():
            if line.strip():
                records.append(json.loads(line))
        return records

    @staticmethod
    def requests_from_log(path):
        return [r["request"] for r in QualifyBridgeTests.read_log(path) if r["event"] == "request"]

    def test_authorization_required_and_cli_rejects_without_launch(self):
        fake, log = self.make_fake("fake")
        config = self.make_config(fake, fake)
        with self.assertRaises(qb.AuthorizationError):
            qb.run_benchmark(config, authorized=False, probes=FakeProbes())
        self.assertFalse(config.output.exists())
        self.assertFalse(log.exists())

        base = [
            sys.executable,
            str(TOOLS / "qualify_bridge.py"),
            "--control",
            str(fake),
            "--candidate",
            str(fake),
            "--model",
            str(self.model),
            "--output",
            str(self.tmp / "cli-out"),
            "--lock",
            str(self.lock),
        ]
        proc = subprocess.run(base, capture_output=True, text=True, check=False)
        self.assertEqual(proc.returncode, 2)
        self.assertIn("--authorize-gpu", proc.stderr)
        self.assertFalse((self.tmp / "cli-out").exists())
        self.assertFalse(log.exists())

        proc = subprocess.run(
            base + ["--authorize-gpu", "--runs", "1"],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(proc.returncode, 2)
        self.assertIn("at least 6", proc.stderr)
        self.assertFalse((self.tmp / "cli-out").exists())
        self.assertFalse(log.exists())

        short = self.make_config(fake, fake, runs=5)
        with self.assertRaises(qb.QualifyError):
            qb.run_benchmark(short, authorized=True, probes=FakeProbes())
        self.assertFalse(short.output.exists())
        self.assertFalse(log.exists())

    def test_ok_report_loads_one_engine_per_block_and_holds_shared_lock(self):
        control, control_log = self.make_fake("control", text="same-answer")
        candidate, candidate_log = self.make_fake("candidate", text="same-answer")
        config = self.make_config(
            control,
            candidate,
            candidate_draft=self.draft,
            include_target=True,
            warmup=1,
            cases=("text", "code"),
        )
        probes = FakeProbes(lock_path=self.lock, check_lock=True)
        model_before = (self.model / "model.safetensors").read_bytes()
        report = qb.run_benchmark(config, authorized=True, probes=probes)

        self.assertEqual(report["status"], "ok", report.get("error"))
        self.assertIsNone(report["error"])
        self.assertTrue(probes.lock_checked)
        self.assertTrue(report["conclusion"]["texts_match"])
        self.assertEqual(report["conclusion"]["speed"], "valid")

        variants = ["control", "candidate", "candidate-target"]
        blocks = 6
        self.assertEqual(len(report["loads"]), blocks * len(variants))
        self.assertEqual(len(report["warmups"]), blocks * len(variants) * 2)
        self.assertEqual(len(report["samples"]), blocks * len(variants) * 2)
        self.assertEqual(report["fingerprints"], report["fingerprints_after"])
        self.assertEqual(
            report["fingerprints"]["model"]["tree_sha256"],
            qb.fingerprint_tree(self.model)["tree_sha256"],
        )
        self.assertEqual(len(report["fingerprints"]["binaries"]), 2)
        self.assertEqual(len(report["fingerprints"]["drafts"]), 1)
        self.assertEqual(
            report["fingerprints"]["harness"]["sha256"],
            qb.fingerprint_file(TOOLS / "qualify_bridge.py")["sha256"],
        )
        self.assertEqual((self.model / "model.safetensors").read_bytes(), model_before)

        def expected_order(block):
            shift = (block // 2) % len(variants)
            base = variants[shift:] + variants[:shift]
            return base if block % 2 == 0 else list(reversed(base))

        self.assertNotEqual(expected_order(0), expected_order(1))
        for block in range(blocks):
            order = expected_order(block)
            loads = [row for row in report["loads"] if row["repetition"] == block]
            self.assertEqual([row["variant"] for row in loads], order)
            self.assertEqual([row["order_index"] for row in loads], list(range(len(order))))
            warmups = [
                (row["variant"], row["case"])
                for row in report["warmups"]
                if row["repetition"] == block
            ]
            self.assertEqual(
                warmups,
                [(variant, case) for variant in order for case in ("text", "code")],
            )
            samples = [
                (row["variant"], row["case"])
                for row in report["samples"]
                if row["repetition"] == block
            ]
            self.assertEqual(
                samples,
                [(variant, case) for variant in order for case in ("text", "code")],
            )

        # Ledger chronology proves one variant is loaded, warmed, measured and
        # unloaded before the next variant load appears.
        ledger_lines = (config.output / "ledger.jsonl").read_text(encoding="utf-8").splitlines()
        parsed = [json.loads(line) for line in ledger_lines]
        self.assertEqual(len(parsed), 18 + 36 + 36)
        index = 0
        for block in range(blocks):
            for order_index, variant in enumerate(expected_order(block)):
                load = parsed[index]
                index += 1
                self.assertEqual(load["kind"], "load")
                self.assertEqual(load["variant"], variant)
                self.assertEqual(load["repetition"], block)
                self.assertEqual(load["order_index"], order_index)
                expected_rows = [
                    ("warmup", "text"),
                    ("warmup", "code"),
                    ("sample", "text"),
                    ("sample", "code"),
                ]
                for expected_kind, expected_case in expected_rows:
                    row = parsed[index]
                    index += 1
                    self.assertEqual(row["kind"], expected_kind)
                    self.assertEqual(row["variant"], variant)
                    self.assertEqual(row["case"], expected_case)
                    self.assertEqual(row["repetition"], block)
        self.assertEqual(index, len(parsed))
        self.assertEqual(sum(1 for row in parsed if row["kind"] == "load"), 18)
        self.assertEqual(sum(1 for row in parsed if row["kind"] == "warmup"), 36)
        self.assertEqual(sum(1 for row in parsed if row["kind"] == "sample"), 36)

        loads_by_variant = {
            label: [row for row in report["loads"] if row["variant"] == label]
            for label in variants
        }
        for label in variants:
            self.assertEqual(len(loads_by_variant[label]), blocks)
            first_argv = loads_by_variant[label][0]["argv"]
            for load in loads_by_variant[label]:
                self.assertEqual(load["argv"], first_argv)
                self.assertTrue(load["isolation_ok"])
                self.assertEqual(load["ready"]["dflash_active"], label == "candidate")
                self.assertLessEqual(load["gpu_before_percent"], 10)
                self.assertLessEqual(load["gpu_after_stabilized_percent"], 10)
                self.assertEqual(
                    load["gpu_polls"][0]["utilization_percent"],
                    load["gpu_after_immediate_percent"],
                )
                self.assertEqual(
                    load["gpu_polls"][-1]["utilization_percent"],
                    load["gpu_after_stabilized_percent"],
                )
                self.assertLessEqual(load["stabilization_seconds"], 0.02 + 0.01)
            summary = report["load_summary"][label]
            self.assertEqual(summary["n_loads"], blocks)
            for key in ("load_wall_seconds", "engine_load_seconds", "rss_after_load_mib"):
                self.assertEqual(summary["metrics"][key]["n"], blocks)
                self.assertAlmostEqual(
                    summary["metrics"][key]["range"],
                    summary["metrics"][key]["max"] - summary["metrics"][key]["min"],
                    places=6,
                )
        self.assertIn("--dflash2", loads_by_variant["candidate"][0]["argv"])
        self.assertIn("--draft-width", loads_by_variant["candidate"][0]["argv"])
        self.assertNotIn("--dflash2", loads_by_variant["control"][0]["argv"])
        self.assertNotIn("--dflash2", loads_by_variant["candidate-target"][0]["argv"])

        launches = [
            record
            for path in (control_log, candidate_log)
            for record in self.read_log(path)
            if record["event"] == "launch"
        ]
        self.assertEqual(len(launches), blocks * len(variants))
        pids = [record["pid"] for record in launches]
        self.assertEqual(len(set(pids)), len(pids))
        for pid in pids:
            with self.assertRaises(ProcessLookupError):
                os.kill(pid, 0)

        all_requests = []
        for path in (control_log, candidate_log):
            all_requests.extend(self.requests_from_log(path))
        self.assertEqual(len(all_requests), 72)
        grouped = {"text": [], "code": []}
        warmup_requests = []
        dflash_flags = {}
        for request in all_requests:
            rid = request["request_id"]
            if "-text-" in rid:
                case = "text"
            elif "-code-" in rid:
                case = "code"
            else:
                self.fail(f"request id has no case: {rid}")
            self.assertEqual(request["type"], "generate")
            self.assertEqual(request["max_tokens"], 96)
            self.assertEqual(request["temperature"], 0.2)
            self.assertEqual(request["top_k"], 80)
            self.assertEqual(request["repetition_penalty"], 1.05)
            self.assertEqual(request["seed"], 1729)
            self.assertEqual(request["top_p"], 1.0)
            self.assertEqual(request["min_p"], 0.0)
            self.assertEqual(request["presence_penalty"], 0.0)
            self.assertEqual(request["frequency_penalty"], 0.0)
            self.assertEqual(request["reasoning_effort"], "none")
            self.assertIs(request["reuse_prompt_cache"], False)
            self.assertIs(request["memory_saver"], False)
            self.assertIs(request["mtp"], False)
            self.assertEqual(request["mtp_depth"], 1)
            self.assertEqual(request["mtp_head_path"], "")
            self.assertEqual(request["tools"], [])
            self.assertEqual(request["stop"], [])
            self.assertIs(request["mcp_enabled"], False)
            self.assertEqual(request["messages"][0]["role"], "user")
            if "-warmup" in rid:
                self.assertEqual(request["messages"][0]["content"], qb.WARMUP_PROMPT)
                warmup_requests.append(request)
            else:
                self.assertNotEqual(request["messages"][0]["content"], qb.WARMUP_PROMPT)
                self.assertEqual(
                    request["messages"][0]["content"], qb.PROMPTS[case]
                )
            if rid.startswith("qualify-candidate-target-"):
                label = "target"
            elif rid.startswith("qualify-candidate-"):
                label = "candidate"
            elif rid.startswith("qualify-control-"):
                label = "control"
            else:
                self.fail(f"unexpected request id {rid}")
            dflash_flags.setdefault(label, set()).add(request["dflash2"])
            if request["dflash2"]:
                self.assertEqual(request["dflash_mode"], 3)
            else:
                self.assertEqual(request["dflash_mode"], 1)
            if "-warmup" in rid:
                continue
            stripped = {
                key: value
                for key, value in request.items()
                if key not in ("request_id", "conversation_id", "dflash2", "dflash_mode")
            }
            grouped[case].append(stripped)
        self.assertEqual(len(warmup_requests), 36)
        self.assertNotIn(qb.WARMUP_PROMPT, qb.PROMPTS.values())
        for case in ("text", "code"):
            self.assertEqual(len(grouped[case]), 18)
            for item in grouped[case][1:]:
                self.assertEqual(item, grouped[case][0])
        self.assertEqual(dflash_flags["candidate"], {True})
        self.assertEqual(dflash_flags["target"], {False})
        self.assertEqual(dflash_flags["control"], {False})

        dflash_by_variant = {}
        hashes_by_case = {}
        for row in report["samples"] + report["warmups"]:
            self.assertEqual(row["generated_tokens"], 96)
            if row["kind"] == "sample":
                self.assertTrue(row["warmup"] is False)
                self.assertFalse(row["isolation_ok"] is False)
                self.assertEqual(row["cached_prompt_tokens"], 0)
                self.assertEqual(row["text"], row["text"].strip())
                self.assertGreater(row["wall_seconds"], 0)
                self.assertGreater(row["elapsed_seconds"], 0)
                self.assertGreater(row["ttft_seconds"], 0)
                self.assertGreater(row["prefill_seconds"], 0)
                self.assertGreater(row["decode_seconds"], 0)
                self.assertGreater(row["prefill_tps"], 0)
                self.assertGreater(row["decode_tps"], 0)
                self.assertIsNotNone(row["peak_rss_mib"])
                self.assertGreater(row["peak_rss_mib"], 0)
                self.assertIsNotNone(row["first_delta_wall_seconds"])
                self.assertEqual(row["power_source"], "AC")
                self.assertEqual(row["lowpowermode"], 0)
                hashes_by_case.setdefault(row["case"], set()).add(row["text_sha256"])
            dflash_by_variant.setdefault(row["variant"], set()).add(
                (row["dflash_blocks"], row["dflash_proposed"], row["dflash_accepted"])
            )
        self.assertEqual(dflash_by_variant["control"], {(0, 0, 0)})
        self.assertEqual(dflash_by_variant["candidate"], {(1, 3, 2)})
        self.assertEqual(dflash_by_variant["candidate-target"], {(0, 0, 0)})
        for case in ("text", "code"):
            self.assertEqual(len(hashes_by_case[case]), 1)
        for row in report["warmups"]:
            self.assertTrue(row["warmup"])
            self.assertEqual(row["cached_prompt_tokens"], 0)
            self.assertIsInstance(row["gpu_polls"], list)
        for row in report["samples"] + report["warmups"] + report["loads"]:
            self.assertTrue(row["gpu_polls"])
            self.assertEqual(row["gpu_polls"][0]["elapsed_seconds"], 0.0)
            self.assertEqual(
                row["gpu_polls"][0]["utilization_percent"],
                row["gpu_after_immediate_percent"],
            )
            self.assertEqual(
                row["gpu_polls"][-1]["utilization_percent"],
                row["gpu_after_stabilized_percent"],
            )
            self.assertLessEqual(row["gpu_after_stabilized_percent"], 10)

        for variant in variants:
            for case in ("text", "code"):
                entry = report["summary"][variant][case]
                self.assertEqual(entry["n_samples"], blocks)
                elapsed = entry["metrics"]["elapsed_seconds"]
                self.assertEqual(elapsed["n"], blocks)
                self.assertLessEqual(elapsed["min"], elapsed["median"])
                self.assertLessEqual(elapsed["median"], elapsed["max"])
                self.assertAlmostEqual(
                    elapsed["range"], elapsed["max"] - elapsed["min"], places=6
                )
        for variant in ("candidate", "candidate-target"):
            self.assertIn(variant, report["comparisons"])
            for case in ("text", "code"):
                self.assertIsNotNone(
                    report["comparisons"][variant][case]["elapsed_seconds"]
                )
        saved = json.loads((config.output / "report.json").read_text(encoding="utf-8"))
        self.assertEqual(saved["status"], "ok")
        markdown = (config.output / "report.md").read_text(encoding="utf-8")
        self.assertIn("Summary", markdown)
        self.assertIn("Loads", markdown)

    def test_divergence_invalidates_without_speed_conclusion(self):
        control, _ = self.make_fake("control", text="control-answer")
        candidate, _ = self.make_fake("candidate", text="candidate-answer")
        config = self.make_config(control, candidate, cases=("text", "code"))
        report = qb.run_benchmark(config, authorized=True, probes=FakeProbes())
        self.assertEqual(report["status"], "invalid")
        self.assertIn("divergence", report["error"])
        self.assertFalse(report["conclusion"]["texts_match"])
        self.assertIsNone(report["conclusion"]["speed"])
        self.assertIsNone(report["summary"])
        self.assertIsNone(report["comparisons"])
        self.assertTrue(report["divergences"])
        self.assertEqual(report["divergences"][0]["case"], "text")
        self.assertTrue((config.output / "report.json").is_file())

    def test_request_timeout_kills_child_and_writes_failed_report(self):
        control, _ = self.make_fake("control")
        candidate, candidate_log = self.make_fake("candidate", mode="timeout")
        config = self.make_config(
            control,
            candidate,
            output=self.tmp / "timeout-out",
            request_timeout=0.3,
            startup_timeout=3.0,
        )
        report = qb.run_benchmark(config, authorized=True, probes=FakeProbes())
        self.assertEqual(report["status"], "failed")
        self.assertIn("timed out", report["error"])
        self.assertIsNone(report["summary"])
        self.assertIsNone(report["conclusion"]["speed"])
        launches = [r for r in self.read_log(candidate_log) if r["event"] == "launch"]
        self.assertEqual(len(launches), 1)
        pid = launches[0]["pid"]
        deadline = time.monotonic() + 2.0
        alive = True
        while time.monotonic() < deadline:
            try:
                os.kill(pid, 0)
            except ProcessLookupError:
                alive = False
                break
            time.sleep(0.05)
        self.assertFalse(alive, "timed-out child was not killed")
        saved = json.loads((config.output / "report.json").read_text(encoding="utf-8"))
        self.assertEqual(saved["status"], "failed")

    def test_startup_timeout_kills_child(self):
        control, _ = self.make_fake("control")
        candidate, candidate_log = self.make_fake("candidate", mode="startup_timeout")
        config = self.make_config(
            control,
            candidate,
            output=self.tmp / "startup-timeout-out",
            request_timeout=2.0,
            startup_timeout=0.3,
        )
        report = qb.run_benchmark(config, authorized=True, probes=FakeProbes())
        self.assertEqual(report["status"], "failed")
        self.assertIn("timed out", report["error"])
        launches = [r for r in self.read_log(candidate_log) if r["event"] == "launch"]
        pid = launches[0]["pid"]
        time.sleep(0.2)
        with self.assertRaises(ProcessLookupError):
            os.kill(pid, 0)
        self.assertIsNone(report["summary"])

    def test_protocol_errors_stats_errors_and_crashes_are_reported(self):
        cases = {
            "error_event": "fake engine boom",
            "malformed": "non-JSON",
            "bad_stats": "generated_tokens",
            "stream_mismatch": "streamed answer",
            "crash": "stdout closed",
            "bad_ready": "bridge_protocol",
            "no_loading": "ready event before loading",
            "closed": "stdout closed",
            "no_ready": "stdout closed",
        }
        for mode, expected in cases.items():
            with self.subTest(mode=mode):
                control, _ = self.make_fake("control-" + mode)
                candidate, _ = self.make_fake("candidate-" + mode, mode=mode)
                config = self.make_config(
                    control,
                    candidate,
                    output=self.tmp / ("out-" + mode),
                    request_timeout=0.6,
                    startup_timeout=0.6,
                )
                report = qb.run_benchmark(config, authorized=True, probes=FakeProbes())
                self.assertEqual(report["status"], "failed", mode)
                self.assertTrue(report["error"], mode)
                self.assertIn(expected, report["error"], mode)
                self.assertIsNone(report["summary"])
                self.assertIsNone(report["comparisons"])
                self.assertIsNone(report["conclusion"]["speed"])
                saved = json.loads((config.output / "report.json").read_text(encoding="utf-8"))
                self.assertEqual(saved["status"], "failed")

    def test_battery_comparison_requires_constant_source_and_full_power(self):
        fake, _ = self.make_fake("fake")
        cfg = self.make_config(fake, fake, power_source="Battery")
        state = qb.capture_isolation(FakeProbes(power={
            "source": "Battery", "lowpowermode": 0, "battery_percent": 71,
        }))
        self.assertIsNone(qb.isolation_problem(state, cfg))
        state["power"]["lowpowermode"] = 1
        self.assertIn("low power", qb.isolation_problem(state, cfg))
        state["power"].update(source="AC", lowpowermode=0)
        self.assertIn("Battery", qb.isolation_problem(state, cfg))
        state["power"]["source"] = "Battery"
        state["gpu"]["utilization_percent"] = 11
        self.assertIn("GPU busy", qb.isolation_problem(state, cfg))

    def test_preflight_refuses_busy_gpu_bad_power_compilers_and_metal_flags(self):
        fake, log = self.make_fake("fake")
        scenarios = [
            ("busy", FakeProbes(gpu={"utilization_percent": 50, "in_use_mib": 128}), "GPU busy"),
            ("battery", FakeProbes(power={"source": "Battery", "lowpowermode": 0, "battery_percent": 90}), "AC"),
            ("lowpower", FakeProbes(power={"source": "AC", "lowpowermode": 1, "battery_percent": 100}), "low power"),
            ("compiler", FakeProbes(compilers=["42 /usr/bin/clang"]), "compiler"),
        ]
        for name, probes, expected in scenarios:
            with self.subTest(name=name):
                config = self.make_config(fake, fake, output=self.tmp / ("pre-" + name))
                report = qb.run_benchmark(config, authorized=True, probes=probes)
                self.assertEqual(report["status"], "invalid")
                self.assertIn(expected, report["error"])
                self.assertIsNone(report["summary"])
                self.assertIsNone(report["conclusion"]["speed"])
                self.assertFalse(report["evidence"]["real_engine_started"])
                before = report["environment"]["preflight"]
                self.assertIn(expected, qb.isolation_problem(before, config))
                self.assertFalse(log.exists(), "no child may be launched after preflight refusal")
                self.assertTrue((config.output / "report.json").is_file())

        config = self.make_config(fake, fake, output=self.tmp / "pre-metal-env")
        with mock.patch.dict(os.environ, {"MTL_DEBUG_LAYER": "1"}):
            report = qb.run_benchmark(config, authorized=True, probes=FakeProbes())
        self.assertEqual(report["status"], "invalid")
        self.assertIn("MTL_DEBUG_LAYER", report["error"])
        self.assertFalse(log.exists())

    def test_post_request_transient_gpu_spike_is_stabilized_with_raw_values(self):
        signal = self.tmp / "transient-spike.signal"
        control, _ = self.make_fake("control", signal_file=signal)
        candidate, _ = self.make_fake("candidate")
        config = self.make_config(control, candidate)
        probes = FakeProbes(busy_signal=signal, busy_once=True)
        report = qb.run_benchmark(config, authorized=True, probes=probes)
        self.assertEqual(report["status"], "ok", report.get("error"))
        first = report["warmups"][0]
        self.assertEqual(first["variant"], "control")
        self.assertEqual(first["gpu_after_immediate_percent"], 50)
        self.assertEqual(first["gpu_after_stabilized_percent"], 0)
        self.assertEqual(first["gpu_polls"][0]["utilization_percent"], 50)
        self.assertEqual(first["gpu_polls"][-1]["utilization_percent"], 0)
        self.assertGreaterEqual(len(first["gpu_polls"]), 2)
        self.assertTrue(first["isolation_ok"])
        self.assertLessEqual(first["stabilization_seconds"], 0.02 + 0.01)
        for row in report["samples"]:
            self.assertLessEqual(row["gpu_after_stabilized_percent"], 10)
            self.assertTrue(row["isolation_ok"])

    def test_mid_run_gpu_contamination_invalidates_report(self):
        signal = self.tmp / "busy.signal"
        control, _ = self.make_fake("control", signal_file=signal)
        candidate, _ = self.make_fake("candidate")
        config = self.make_config(control, candidate)
        probes = FakeProbes(busy_signal=signal)
        report = qb.run_benchmark(config, authorized=True, probes=probes)
        self.assertEqual(report["status"], "invalid")
        self.assertIn("GPU busy", report["error"])
        self.assertIsNone(report["summary"])
        self.assertIsNone(report["comparisons"])
        self.assertIsNone(report["conclusion"]["speed"])
        self.assertTrue(report["warmups"])
        blocked = report["warmups"][-1]
        self.assertFalse(blocked["isolation_ok"])
        self.assertEqual(blocked["gpu_after_immediate_percent"], 50)
        self.assertEqual(blocked["gpu_after_stabilized_percent"], 50)
        self.assertTrue(blocked["gpu_polls"])
        self.assertTrue((config.output / "report.json").is_file())

    def test_model_mutation_during_run_invalidates_fingerprints(self):
        control, _ = self.make_fake("control")
        candidate, _ = self.make_fake("candidate", mode="mutate_model")
        config = self.make_config(control, candidate)
        report = qb.run_benchmark(config, authorized=True, probes=FakeProbes())
        self.assertEqual(report["status"], "invalid")
        self.assertIn("fingerprints changed", report["error"])
        self.assertIsNone(report["summary"])
        self.assertIsNone(report["conclusion"]["speed"])
        self.assertNotEqual(
            report["fingerprints"]["model"]["tree_sha256"],
            report["fingerprints_after"]["model"]["tree_sha256"],
        )

    def test_lock_contention_times_out_without_launching_child(self):
        fake, log = self.make_fake("fake")
        config = self.make_config(fake, fake, lock_timeout=0.2)
        held = qb.acquire_shared_lock(self.lock, 1.0)
        try:
            report = qb.run_benchmark(config, authorized=True, probes=FakeProbes())
        finally:
            qb.release_lock(held)
        self.assertEqual(report["status"], "failed")
        self.assertIn("timed out waiting for GPU lock", report["error"])
        self.assertFalse(log.exists())
        self.assertTrue((config.output / "report.json").is_file())


    def test_dflash_counters_enforced_with_explicit_baseline_tolerance(self):
        # Only control without draft (an explicit baseline) may omit counters.
        control, _ = self.make_fake("control-legacy", mode="missing_dflash")
        candidate, _ = self.make_fake("candidate-active")
        config = self.make_config(
            control,
            candidate,
            candidate_draft=self.draft,
            output=self.tmp / "dflash-baseline-missing",
        )
        report = qb.run_benchmark(config, authorized=True, probes=FakeProbes())
        self.assertEqual(report["status"], "ok", report.get("error"))
        for row in report["samples"]:
            if row["variant"] == "control":
                self.assertIsNone(row["dflash_blocks"])
                self.assertIsNone(row["dflash_proposed"])
                self.assertIsNone(row["dflash_accepted"])
            else:
                self.assertEqual(
                    (row["dflash_blocks"], row["dflash_proposed"], row["dflash_accepted"]),
                    (1, 3, 2),
                )
            self.assertEqual(row["generated_tokens"], 96)

        # Enabled all-zero counters are coherent (for example when sampling uses
        # ordinary target decoding without proposals).
        control_zero, _ = self.make_fake("control-zero")
        candidate_zero, _ = self.make_fake("candidate-zero", mode="zero_dflash")
        config = self.make_config(
            control_zero,
            candidate_zero,
            candidate_draft=self.draft,
            output=self.tmp / "dflash-zero-enabled",
        )
        report = qb.run_benchmark(config, authorized=True, probes=FakeProbes())
        self.assertEqual(report["status"], "ok", report.get("error"))
        for row in report["samples"]:
            self.assertEqual(
                (row["dflash_blocks"], row["dflash_proposed"], row["dflash_accepted"]),
                (0, 0, 0),
            )

        failures = [
            ("enabled-missing", "missing_dflash", True, False, "missing dflash counters"),
            ("disabled-candidate-missing", "missing_dflash", False, False, "missing dflash counters"),
            ("baseline-disabled-nonzero", "nonzero_dflash", False, True, "must be zero when disabled"),
            ("disabled-candidate-nonzero", "nonzero_dflash", False, False, "must be zero when disabled"),
            ("accepted-gt-proposed", "incoherent_dflash", True, False, "exceeds proposed"),
            ("zero-blocks-inconsistent", "incoherent_blocks", True, False, "is inconsistent"),
            ("partial-counters", "partial_dflash", True, False, "partial dflash counters"),
        ]
        for name, mode, draft, make_control_bad, expected in failures:
            with self.subTest(name=name):
                control, _ = self.make_fake(
                    "control-" + name, mode=mode if make_control_bad else "normal"
                )
                candidate, _ = self.make_fake(
                    "candidate-" + name, mode="normal" if make_control_bad else mode
                )
                config = self.make_config(
                    control,
                    candidate,
                    candidate_draft=self.draft if draft else None,
                    output=self.tmp / ("dflash-" + name),
                )
                report = qb.run_benchmark(config, authorized=True, probes=FakeProbes())
                self.assertEqual(report["status"], "failed", name)
                self.assertIn(expected, report["error"], name)
                self.assertIsNone(report["summary"])
                self.assertIsNone(report["conclusion"]["speed"])


class ProtocolHardeningTests(unittest.TestCase):
    def test_isolated_environment_blocks_inherited_flags_and_stock_cold_cache(self):
        with tempfile.TemporaryDirectory(prefix="qb-env-test-") as tmp:
            root = Path(tmp)
            with mock.patch.dict(
                os.environ,
                {
                    "HOME": "/Users/should-not-leak",
                    "MLXL3_QWEN4_PREFIX_STORE": "1",
                    "TRELLIS_BLOOD_DFLASH2": "/bad",
                    "NEMO_MAGIC": "1",
                },
            ):
                env = qb.isolated_environment(root, stock=False)
            self.assertEqual(env["HOME"], str(root / "home"))
            self.assertEqual(env["TMPDIR"], str(root / "tmp"))
            prefixed = [
                key for key in env
                if key.startswith(("MLXL3_", "TRELLIS_", "BLOOD_", "NEMO_"))
            ]
            self.assertEqual(prefixed, ["MLXL3_HOME"])
            self.assertTrue(Path(env["HOME"]).is_dir())
            stock = qb.isolated_environment(root / "stock", stock=True)
            for key, value in qb.STOCK_COLD_ENV.items():
                self.assertEqual(stock[key], value)
            self.assertEqual(stock["MLXL3_QWEN4_PREFIX_STORE_DIR"], str(root / "stock" / "qwen4-prefix"))
            self.assertTrue(Path(stock["MLXL3_QWEN4_PREFIX_STORE_DIR"]).is_dir())
            self.assertNotIn("MLXL3_NEMO_MTP_HEAD", stock)
            self.assertNotIn("MLXL3_LFM3_BACKEND", stock)

    def test_request_body_is_canonical_and_uses_draft_width_as_dflash_mode(self):
        config = qb.BenchmarkConfig(
            Path("/x/control"), Path("/x/candidate"), Path("/x/model"), Path("/x/out"), Path("/x/lock"),
            candidate_draft=Path("/x/draft"), draft_width=3,
        )
        draft = qb.Variant("candidate", Path("/x/candidate"), Path("/x/draft"))
        no_draft = qb.Variant("candidate-target", Path("/x/candidate"), None)
        body = qb._request_body(config, draft, "text", "sample", 0, None, 0)
        self.assertIs(body["reuse_prompt_cache"], False)
        self.assertIs(body["memory_saver"], False)
        self.assertIs(body["mtp"], False)
        self.assertEqual(body["mtp_depth"], 1)
        self.assertEqual(body["mtp_head_path"], "")
        self.assertIs(body["dflash2"], True)
        self.assertEqual(body["dflash_mode"], 3)
        self.assertEqual(body["min_p"], 0.0)
        self.assertEqual(body["presence_penalty"], 0.0)
        self.assertEqual(body["frequency_penalty"], 0.0)
        self.assertEqual(body["tools"], [])
        self.assertEqual(body["stop"], [])
        self.assertEqual(body["messages"][0]["content"], qb.PROMPTS["text"])
        warm = qb._request_body(config, draft, "text", "warmup", 0, 0, 0)
        self.assertEqual(warm["messages"][0]["content"], qb.WARMUP_PROMPT)
        base = qb._request_body(config, no_draft, "code", "sample", 0, None, 0)
        self.assertIs(base["dflash2"], False)
        self.assertEqual(base["dflash_mode"], 1)

    def _stats(self, **overrides):
        stats = {
            "prompt_tokens": 40,
            "generated_tokens": 96,
            "cached_prompt_tokens": 0,
            "evaluated_prompt_tokens": 40,
            "context_used": 136,
            "context_limit": 2048,
            "ttft_seconds": 0.5,
            "elapsed_seconds": 2.0,
            "prefill_tps": 80.0,
            "decode_tps": 64.0,
            "dflash_blocks": 0,
            "dflash_proposed": 0,
            "dflash_accepted": 0,
        }
        stats.update(overrides)
        return stats

    def test_short_warmup_single_token_allows_null_decode_tps(self):
        stats = self._stats()
        stats["generated_tokens"] = 1
        stats["context_used"] = stats["prompt_tokens"] + 1
        stats["decode_tps"] = None
        out = qb.validate_stats(
            stats, 8, 2048, "t", dflash_active=False,
            allow_missing_dflash=False, allow_short=True,
            stop_reason="eos",
        )
        self.assertEqual(out["decode_tps"], 0.0)
        measured = self._stats(decode_tps=None)
        with self.assertRaisesRegex(qb.ProtocolError, "decode_tps"):
            qb.validate_stats(
                measured, 96, 2048, "t", dflash_active=False,
                allow_missing_dflash=False, allow_short=False,
                stop_reason="length",
            )

    def test_stats_reject_nano_reuse_mtp_and_accept_stock_counter_aliases(self):
        with self.assertRaisesRegex(qb.ProtocolError, "nano_reused_tokens"):
            qb.validate_stats(self._stats(nano_reused_tokens=2), 96, 2048, "t",
                              dflash_active=False, allow_missing_dflash=False)
        with self.assertRaisesRegex(qb.ProtocolError, "missing stats.nano_reused_tokens"):
            qb.validate_stats(self._stats(), 96, 2048, "t",
                              dflash_active=False, allow_missing_dflash=False,
                              require_nano_reused=True)
        with self.assertRaisesRegex(qb.ProtocolError, "mtp_active"):
            qb.validate_stats(self._stats(mtp_active=True), 96, 2048, "t",
                              dflash_active=False, allow_missing_dflash=False)
        with self.assertRaisesRegex(qb.ProtocolError, "mtp counters must be zero"):
            qb.validate_stats(self._stats(mtp_proposed=2, mtp_accepted=1), 96, 2048, "t",
                              dflash_active=False, allow_missing_dflash=False)
        alias_stats = self._stats()
        alias_stats.pop("dflash_proposed")
        alias_stats.pop("dflash_accepted")
        alias_stats.update({"dflash_proposed_tokens": 0, "dflash_accepted_tokens": 0})
        normalized = qb.validate_stats(alias_stats, 96, 2048, "t",
                                       dflash_active=False, allow_missing_dflash=False)
        self.assertEqual(normalized["dflash_proposed"], 0)
        self.assertEqual(normalized["dflash_accepted"], 0)
        with self.assertRaisesRegex(qb.ProtocolError, "inconsistent dflash"):
            bad = self._stats(dflash_proposed_tokens=1)
            qb.validate_stats(bad, 96, 2048, "t",
                              dflash_active=False, allow_missing_dflash=False)

    def test_common_prefix_is_unicode_safe_and_divergence_is_non_conclusive(self):
        self.assertEqual(qb.common_prefix_chars("forêt", "forêt"), 5)
        self.assertEqual(qb.common_prefix_chars("forêt", "forêt"), len("forêt"))
        self.assertEqual(qb.common_prefix_chars("abc", "abd"), 2)
        self.assertEqual(qb.common_prefix_chars("", "x"), 0)
        control, _ = self.make_divergence_fake("control-div", "A" * 40 + "X")
        candidate, _ = self.make_divergence_fake("candidate-div", "A" * 40 + "Y")
        config = self.make_divergence_config(control, candidate)
        report = qb.run_benchmark(config, authorized=True, probes=FakeProbes())
        self.assertEqual(report["status"], "invalid")
        self.assertIn("non-conclusive divergence", report["error"])
        details = report["divergences"][0]
        self.assertEqual(details["common_prefix_chars"], 40)
        self.assertTrue(details["horizon_rerun_required"])
        self.assertEqual(details["suggested_horizon_tokens"], 40)
        self.assertTrue(details["non_conclusive"])
        self.assertIsNone(report["conclusion"]["speed"])

    def make_divergence_fake(self, name, text):
        # Reuse the fixture setup from QualifyBridgeTests without starting a real engine.
        fixture = QualifyBridgeTests("test_authorization_required_and_cli_rejects_without_launch")
        fixture.setUp()
        self.addCleanup(fixture.doCleanups)
        self.__dict__.setdefault("_fixtures", []).append(fixture)
        return fixture.make_fake(name, text=text)

    def make_divergence_config(self, control, candidate):
        fixture = self._fixtures[-1]
        return fixture.make_config(
            control, candidate, output=fixture.tmp / "div-out", cases=("text",),
            max_tokens=64,
        )



if __name__ == "__main__":
    unittest.main(verbosity=2)
