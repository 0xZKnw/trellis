"""CPU-only bridge processes with a word counter, no model files or Metal."""

import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import bench_context as ctx

FIXTURE = r"""
import hashlib, json, os, re, signal, sys, time
from pathlib import Path

assert sys.argv[1] == "bridge"
assert Path(os.environ["HOME"]).name == "home"
mode = Path(sys.argv[2]).name
capacity = int(sys.argv[4])
cancelled = False

def cancel(*_):
    global cancelled
    cancelled = True

def emit(**event):
    print(json.dumps(event), flush=True)

signal.signal(signal.SIGUSR1, cancel)
emit(type="ready", context_limit=capacity)
previous, owner = [], ""
for line in sys.stdin:
    cancelled = False
    r = json.loads(line)
    rid = r["request_id"]
    assert r["temperature"] == 0 and not r["mtp"] and not r["dflash2"]
    history = r["messages"]
    used = sum(3 + len(re.findall(r"\w+|[^\w\s]", m["content"])) for m in history)
    if used >= capacity:
        emit(type="error", request_id=rid, message="prompt fills the available context")
        continue
    emit(type="context_usage", request_id=rid, used_tokens=used, context_limit=capacity)
    if rid.startswith(("size-", "cancel-")):
        if rid.startswith("cancel-"):
            emit(type="delta", request_id=rid, text="1")
        deadline = time.monotonic() + 3
        while not cancelled and time.monotonic() < deadline:
            time.sleep(.001)
        assert cancelled
        previous, owner = [], ""
        emit(type="cancelled", request_id=rid)
        continue
    codes = re.findall(r"carries the retrieval code (\w+)\.", history[0]["content"])
    assert len(codes) == 3
    reply = " ".join(codes) if len(history) == 1 else codes[1]
    if rid.startswith("single_"):
        pos = rid.split("-")[0][len("single_"):]
        reply = codes[["start", "middle", "end"].index(pos)]
    cached = 0
    if (r["reuse_prompt_cache"] and previous and history[:len(previous)] == previous
        and (mode == "leak" or r["conversation_id"] == owner)):
        cached = used - 64
    owner = r["conversation_id"] if r["reuse_prompt_cache"] else ""
    previous = history + [dict(role="assistant",content=reply)]
    digest = hashlib.sha256(reply.encode()).hexdigest()
    if mode == "drift" and cached:
        digest = "f" * 64
    emit(type="delta", request_id=rid, text=reply)
    emit(type="complete", request_id=rid, assistant_context=reply, stop_reason="eos", token_hash=digest,
         stats=dict(prompt_tokens=used, cached_prompt_tokens=cached, evaluated_prompt_tokens=used-cached,
                    generated_tokens=3, prefill_tps=80, decode_tps=10, ttft_seconds=0.1))
"""


class Context(unittest.TestCase):
    def test_sizing_window_reserves_room_for_follow_up(self):
        for cap in range(4096, 65537):
            lo, hi = ctx.window(cap)
            self.assertTrue(cap * 90 <= lo * 100 < hi * 100 < cap * 100)
            self.assertGreaterEqual(lo, cap - 384)
            self.assertGreaterEqual(cap - hi, 160)

    def test_markers_are_unique_and_branch_only_changes_the_middle(self):
        for seed in range(24):
            doc = ctx.Document(seed)
            prompt = doc.prompt(400)
            self.assertEqual(len({*doc.codes, doc.replacement}), 4)
            self.assertEqual(
                doc.prompt(400, True), prompt.replace(doc.codes[1], doc.replacement)
            )
            self.assertEqual(doc.prompt(400), ctx.Document(seed).prompt(400))
            for key, code, target in zip(doc.keys, doc.codes, (0.05, 0.5, 0.95)):
                self.assertEqual(prompt.count(code), 1)
                self.assertNotIn(code, doc.follow)
                self.assertAlmostEqual(
                    prompt.index(key) / len(prompt), target, delta=0.04
                )

    def test_quality_is_not_inferred_from_matching_hashes_or_loose_substrings(self):
        codes = {"start": "fox", "middle": "mint", "end": "otter"}
        for output in ["fox mint otter fox", "foxy mint otter", "mint fox otter", ""]:
            self.assertFalse(all(ctx.score(output, codes)["recall"].values()))
        self.assertEqual(
            ctx.score("fox wrong otter", codes)["recall"],
            {"start": True, "middle": False, "end": True},
        )
        self.assertTrue(
            ctx.score("<think>guess</think>fox mint otter", codes)["strict"]
        )

    def campaign(self, mode="normal", capacity=4096, *extra):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            model = root / mode
            model.mkdir()
            (model / "config.json").write_text('{"model_type":"lfm3"}')
            binary = root / "engine"
            binary.write_text(f"#!{sys.executable}\n" + FIXTURE)
            binary.chmod(0o700)
            log = root / "context.jsonl"
            argv = [
                "bench_context",
                "--binary",
                str(binary),
                "--model",
                str(model),
                "--context-length",
                str(capacity),
                "--output",
                str(log),
                "--timeout",
                "8",
                "--lock",
                str(root / "lock"),
                *extra,
            ]
            power = {"source": "AC", "lowpowermode": 0, "battery_percent": 100}
            stats = {
                "rss": 1024,
                "phys": 512,
                "pageins": 0,
                "read": 0,
                "peak_phys": 512,
            }
            with (
                patch.object(sys, "argv", argv),
                patch.object(ctx.qb.SystemProbes, "power", return_value=power),
                patch.object(ctx.bench, "usage", return_value=stats),
                patch.object(ctx.bench, "system_memory", return_value=(1, 0)),
            ):
                ctx.main()
            text = log.read_text()
            self.assertNotIn("Registry note", text)
            return [json.loads(line) for line in text.splitlines()]

    def test_native_pipe_phases_owner_change_edit_and_cancel_resume(self):
        rows = self.campaign("normal", 4096, "--seed", "4", "--seed", "5")
        self.assertEqual(rows[-1]["cache_hits"], 2)
        self.assertEqual(rows[-1]["cold_correct"], {"start": 2, "middle": 2, "end": 2})
        for seed in (4, 5):
            phases = {r["phase"]: r for r in rows if r.get("seed") == seed}
            self.assertGreater(phases["follow"]["cached"], 0)
            self.assertEqual(phases["follow_uncached"]["ttft_saved_ms"], 0)
            self.assertNotIn("ttft_saved_ms", phases["branch_uncached"])
            for phase in ("cold", "branch", "switch", "resume"):
                self.assertEqual(phases[phase]["cached"], 0)
            self.assertIn("cancel_after_delta", phases)
            self.assertEqual(sum(r.get("identical", False) for r in phases.values()), 5)
            self.assertTrue(all(r["strict"] for r in phases.values() if "recall" in r))

    def test_individual_questions_isolate_recall_from_output_format(self):
        doc = ctx.Document(42)
        for i in range(3):
            body, question = doc.single(400, i).rsplit("\n", 1)
            self.assertEqual(body, doc.prompt(400).rsplit("\n", 1)[0])
            self.assertIn(doc.keys[i], question)
            self.assertNotIn(doc.codes[i], question)
        row = ctx.score("the code is mint", {"start": "mint"})
        self.assertTrue(row["mentioned"]["start"])
        self.assertFalse(row["recall"]["start"])
        rows = self.campaign("normal", 4096, "--single-probes", "--retrieval-only")
        self.assertEqual(
            rows[-1]["single_correct"], {"start": 1, "middle": 1, "end": 1}
        )
        self.assertEqual(rows[-1]["cache_hits"], 0)

    def test_long_sizes_retrieval_only(self):
        for capacity in (8192, 32768, 65536):
            rows = self.campaign("normal", capacity, "--retrieval-only")
            (read,) = [row for row in rows if "recall" in row]
            self.assertTrue(read["strict"])
            self.assertLess(read["in"], capacity)
            self.assertGreaterEqual(read["in"], capacity - 384)

    def test_detect_foreign_owner_and_token_drift_despite_same_text(self):
        with self.assertRaisesRegex(ctx.qb.ProtocolError, "at switch"):
            self.campaign("leak")
        with self.assertRaisesRegex(ctx.qb.ProtocolError, "divergences"):
            self.campaign("drift")


if __name__ == "__main__":
    unittest.main()
