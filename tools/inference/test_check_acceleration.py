"""Verify sampled Nano mode negotiation with a disposable JSONL peer."""

import io
import os
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest.mock import patch

import check_acceleration as check

PEER = """
import json, os, sys
def send(**event):
    print(json.dumps(event), flush=True)

coupled = os.getenv("MLXL3_NEMO_MTP_COUPLED") in (None, "1")
send(type="ready", mtp_experimental=True, mtp_sampling_supported=coupled)
for line in sys.stdin:
    r = json.loads(line)
    if r["type"] == "set_mtp":
        wanted = r["enabled"]
        send(type="mtp_status", request_id=r["request_id"])
    else:
        sampled = r["temperature"] > 0
        active = wanted and (coupled or not sampled)
        stats = dict(generated_tokens=3, mtp_active=active,
                     mtp_sampling=active and sampled, mtp_accepted=0,
                     mtp_proposed=int(active), mtp_mode_reason="nano_greedy_only")
        send(type="complete", request_id=r["request_id"], token_hash="hash",
             stop_reason="eos", stats=stats, assistant_context="ok")
"""


class NanoAcceleration(unittest.TestCase):
    def exercise(self, value: str | None, script: str = PEER) -> int:
        with tempfile.TemporaryDirectory() as work, patch.dict(os.environ):
            root = Path(work)
            (root / "config.json").write_text('{"model_type":"nemochonk"}')
            peer = root / "bridge"
            peer.write_text(f"#!{sys.executable}\n" + script)
            peer.chmod(0o700)
            key = "MLXL3_NEMO_MTP_COUPLED"
            os.environ.pop(key, None)
            if value is not None:
                os.environ[key] = value
            with redirect_stdout(io.StringIO()) as events:
                check.verify(peer, root, None)
            return len(events.getvalue().splitlines())

    def test_explicit_and_default_modes(self):
        for value in (None, "1", "0", "invalid"):
            with self.subTest(value=value):
                self.assertEqual(self.exercise(value), 15)

    def test_missing_status_and_false_successes(self):
        for old, new in (
            ("mtp_sampling_supported=coupled", "legacy=True"),
            ("mtp_sampling=active and sampled", "mtp_sampling=1"),
            ("nano_greedy_only", "not_loaded"),
            ("mtp_proposed=int(active)", "mtp_proposed=active"),
            ("generated_tokens=3", "generated_tokens=0"),
            ('token_hash="hash"', "token_hash=str(wanted)"),
        ):
            with self.subTest(new=new), self.assertRaises(ValueError):
                self.exercise("0", PEER.replace(old, new))
        with self.assertRaisesRegex(RuntimeError, "EOF"):
            self.exercise(None, PEER.split("for line")[0])
