"""CPU-only Qwen4 profile and ledger checks with a disposable JSONL peer."""

import hashlib
import io
import json
import os
import sys
import tempfile
import unittest
from argparse import Namespace
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
from unittest.mock import patch

import bench_pairs as bp
import bench_trellis as bt
import check_acceleration as acceleration
import compact_head as ch

PEER = """
import json, os, sys
from pathlib import Path
home = Path(os.environ["HOME"])
models = Path(os.environ["MLXL3_MODELS_DIR"])
assert models == home / "Library/Application Support/io.mlxl3.desktop/Models"
drafts = models.with_name("Drafts")
assert models.is_dir() and not list(models.iterdir())
assert drafts.is_dir() and not drafts.is_symlink()
assert "TRELLIS_BLOOD_DFLASH2" not in os.environ
assert "MLXL3_QWEN4_PREFIX_STORE_DIR" not in os.environ
assert not (drafts / "written").exists()
files = sorted(p.name for p in drafts.rglob("*") if p.is_file())
(drafts / "written").write_text("private")
print(json.dumps(dict(type="ready", context_limit=2048)), flush=True)
for line in sys.stdin:
    r = json.loads(line)
    if r["type"] == "probe":
        print(json.dumps(dict(type="probe", files=files, args=sys.argv[1:],
            home=str(home), coupled=os.getenv("MLXL3_NEMO_MTP_COUPLED"))), flush=True)
    else:
        print(json.dumps(dict(type="delta", text="ok", request_id=r["request_id"])))
        print(json.dumps(dict(type="complete", request_id=r["request_id"],
            token_hash="token", stop_reason="eos", stats=dict(prompt_tokens=5,
            cached_prompt_tokens=0, generated_tokens=1, prefill_tps=10,
            decode_tps=1, ttft_seconds=0.1))), flush=True)
"""


class CompactHeadTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.key = "ab" * 32
        self.source = self.root / "source" / self.key
        self.source.mkdir(parents=True)
        self.weights = self.source / ch.WEIGHTS
        self.weights.write_bytes(b"synthetic q4 data")
        self.projection = hashlib.sha256(self.weights.read_bytes()).hexdigest()
        (self.source / ch.CHECKSUM).write_text(self.projection)
        (self.source / ch.METADATA).write_text('{"bits":4}')
        self.model = self.root / "explicit model"
        self.model.mkdir()
        (self.model / "config.json").write_text('{"model_type":"qwen4_moe"}')
        self.engine = self.root / "engine"
        self.engine.write_text(f"#!{sys.executable}\n" + PEER)
        self.engine.chmod(0o700)
        self.cfg = Namespace(
            family="qwen4_moe", model=self.model, context_length=2048, draft=None
        )
        self.output = self.root / "ledger"
        self.fake_home = self.root / "unrelated"
        self.fake_home.mkdir()
        hostile = {
            name: str(self.fake_home)
            for name in (
                "HOME",
                "MLXL3_HOME",
                "MLXL3_MODELS_DIR",
                "MLXL3_QWEN4_PREFIX_STORE_DIR",
                "XDG_CACHE_HOME",
                "HF_HOME",
                "TRELLIS_BLOOD_DFLASH2",
            )
        }
        hostile["MLXL3_NEMO_MTP_COUPLED"] = "1"
        inherited = patch.dict(os.environ, hostile)
        inherited.start()
        self.addCleanup(inherited.stop)
        home = patch.object(
            Path, "home", side_effect=AssertionError("probing real HOME")
        )
        home.start()
        self.addCleanup(home.stop)

    def test_acceleration_always_starts_empty_and_removes_private_files(self):
        for _ in range(2):
            with acceleration.bridge(self.engine, self.model, "--mtp") as proc:
                event = acceleration.exchange(proc, "probe", type="probe")
                self.assertEqual(event["files"], [])
                self.assertEqual(event["args"][1], str(self.model))
                self.assertEqual(event["coupled"], "1")
                self.assertNotEqual(Path(event["home"]), self.fake_home)
            self.assertFalse(Path(event["home"]).exists())
        self.assertEqual(list(self.fake_home.iterdir()), [])

    def test_qwen_arms_are_cold_or_independent_copies_even_for_stock(self):
        for seeded in (False, True):
            if seeded:
                self.cfg.compact_head = ch.CompactHead.parse(self.source)
            for rust in (False, True):
                for width in (0, 1):
                    arm = bt.Arm("test", width, self.engine, rust)
                    work = self.root / f"{seeded}-{rust}-{width}"
                    args, env = bt.launch(self.cfg, arm, work)
                    self.assertIn(str(self.model), args)
                    self.assertNotIn(str(self.fake_home), env.values())
                    models = Path(env["MLXL3_MODELS_DIR"])
                    self.assertTrue(models.is_relative_to(Path(env["HOME"])))
                    drafts = models.with_name("Drafts")
                    self.assertFalse(drafts.is_symlink())
                    if not seeded:
                        self.assertEqual(list(drafts.iterdir()), [])
                        continue
                    target = drafts / ch.CACHE / self.key
                    self.assertEqual({p.name for p in target.iterdir()}, set(ch.LIMITS))
                    for src in self.source.iterdir():
                        dst = target / src.name
                        self.assertFalse(dst.is_symlink() or dst.samefile(src))
                        self.assertEqual(dst.read_bytes(), src.read_bytes())
                    (target / ch.WEIGHTS).write_bytes(b"local change")
                    self.assertEqual(self.weights.read_bytes(), b"synthetic q4 data")

    def test_explicit_dflash_weight_paths_still_work(self):
        self.cfg.family = "lfm3"
        self.cfg.draft = self.model
        for rust in (False, True):
            args, env = bt.launch(
                self.cfg, bt.Arm("test", 3, self.engine, rust), self.root / str(rust)
            )
            if rust:
                drafts = Path(env["MLXL3_MODELS_DIR"]).with_name("Drafts")
                self.assertTrue((drafts / self.model.name).samefile(self.model))
            else:
                self.assertEqual(args[args.index("--dflash2") + 1], str(self.model))

    def test_invalid_key_or_members(self):
        for name in ("a" * 63, "a" * 65, "z" * 64):
            with self.assertRaises(ValueError):
                ch.CompactHead.parse(self.source.with_name(name))
        extra = self.source / "extra"
        extra.touch()
        with self.assertRaises(ValueError):
            ch.CompactHead.parse(self.source)
        extra.unlink()
        for name, value in (
            (ch.METADATA, b"[]"),
            (ch.METADATA, b"{"),
            (ch.CHECKSUM, b"f" * 64),
            (ch.CHECKSUM, b"0" * 65),
            (ch.WEIGHTS, b""),
        ):
            path = self.source / name
            original = path.read_bytes()
            path.write_bytes(value)
            with self.subTest(name=name), self.assertRaises(ValueError):
                ch.CompactHead.parse(self.source)
            path.write_bytes(original)
        self.weights.unlink()
        with self.assertRaises(ValueError):
            ch.CompactHead.parse(self.source)

    def test_no_links_in_path_or_files_and_no_special_files(self):
        alias = self.root / "alias"
        alias.symlink_to(self.source.parent)
        key_alias = self.root / self.key
        key_alias.symlink_to(self.source)
        for path in (alias / self.key, key_alias):
            with self.assertRaises(OSError):
                ch.CompactHead.parse(path)
        real = self.root / "regular"
        self.weights.rename(real)
        for create in (
            lambda: self.weights.symlink_to(real),
            lambda: os.link(real, self.weights),
            lambda: os.mkfifo(self.weights),
        ):
            create()
            with self.assertRaises((ValueError, OSError)):
                ch.CompactHead.parse(self.source)
            self.weights.unlink()
        real.replace(self.weights)
        for name, limit in ch.LIMITS.items():
            path = self.source / name
            original = path.read_bytes()
            with path.open("wb") as stream:
                stream.truncate(limit + 1)
            with self.subTest(name=name), self.assertRaisesRegex(ValueError, name):
                ch.CompactHead.parse(self.source)
            path.write_bytes(original)

    def test_copy_detects_truncation_growth_and_same_length_rewrite(self):
        head = ch.CompactHead.parse(self.source)
        drafts = self.root / "drafts"
        drafts.mkdir()
        original = self.weights.read_bytes()
        fstat = os.fstat
        for contents in (b"", original + b"+", b"!" * len(original)):
            self.weights.write_bytes(original)
            inode = self.weights.stat().st_ino
            changed = False

            def replace_after_stat(fd):
                nonlocal changed
                info = fstat(fd)
                if info.st_ino == inode and not changed:
                    changed = True
                    self.weights.write_bytes(contents)
                    stamp = info.st_mtime_ns + 1_000_000_000
                    os.utime(self.weights, ns=(stamp, stamp))
                return info

            with (
                patch.object(os, "fstat", side_effect=replace_after_stat),
                self.assertRaisesRegex(ValueError, "changed|truncated"),
            ):
                head.stage(drafts)
            self.assertTrue(changed)
            self.assertEqual(list(drafts.iterdir()), [])

    def test_open_directory_remains_pinned_after_a_path_swap(self):
        head = ch.CompactHead.parse(self.source)
        drafts = self.root / "drafts"
        drafts.mkdir()
        original = self.root / "original"
        listdir = os.listdir

        def swap_after_listing(fd):
            names = listdir(fd)
            if isinstance(fd, int) and not original.exists():
                self.source.rename(original)
                self.source.symlink_to(self.fake_home)
            return names

        with patch.object(os, "listdir", side_effect=swap_after_listing):
            head.stage(drafts)
        self.assertEqual(
            (drafts / ch.CACHE / self.key / ch.WEIGHTS).read_bytes(),
            (original / ch.WEIGHTS).read_bytes(),
        )
        self.assertEqual(list(self.fake_home.iterdir()), [])
        with self.assertRaises(OSError):
            ch.CompactHead.parse(self.source)

    def test_mutation_after_preflight_does_not_publish_partial_data(self):
        head = ch.CompactHead.parse(self.source)
        drafts = self.root / "drafts"
        drafts.mkdir()
        (self.source / ch.METADATA).write_text('{"bits":8}')
        with self.assertRaisesRegex(ValueError, "changed between runs"):
            head.stage(drafts)
        self.assertEqual(list(drafts.iterdir()), [])
        self.weights.write_bytes(b"other")
        with self.assertRaisesRegex(ValueError, "projection.sha256"):
            head.stage(drafts)
        self.assertEqual(list(drafts.iterdir()), [])

    def cli(self, *extra, width="1"):
        return [
            "bench_trellis",
            "--model",
            str(self.model),
            "--case",
            "text:0:8:0",
            "--variant",
            "ar",
            "0",
            str(self.engine),
            "--variant",
            "mtp",
            width,
            str(self.engine),
            "--output",
            str(self.output),
            "--lock",
            str(self.root / "guard"),
            *extra,
        ]

    def test_invalid_cli_rejected_before_lock_and_output(self):
        for model_type, args in (
            ("qwen4_moe", self.cli("--compact-head", str(self.source), width="0")),
            ("qwen4_moe", self.cli("--compact-head", str(self.source.parent))),
            ("nemochonk", self.cli("--compact-head", str(self.source))),
        ):
            (self.model / "config.json").write_text(
                json.dumps({"model_type": model_type})
            )
            with (
                patch.object(sys, "argv", args),
                redirect_stderr(io.StringIO()),
                self.assertRaises(SystemExit),
            ):
                bt.main()
            self.assertFalse(self.output.exists() or (self.root / "guard").exists())

    def test_cli_and_pair_comparison(self):
        probes = bt.qb.SystemProbes
        power = dict(source="AC", lowpowermode=0, battery_percent=95)
        gpu = dict(utilization_percent=0, in_use_mib=0)
        usage = dict(rss=1024, phys=512, pageins=0, read=0, peak_phys=512)
        pairs = []
        for args in (self.cli(), self.cli("--compact-head", str(self.source))):
            with (
                patch.object(sys, "argv", args),
                patch.object(probes, "power", return_value=power),
                patch.object(probes, "gpu", return_value=gpu),
                patch.object(probes, "compilers", return_value=[]),
                patch.object(bt, "usage", return_value=usage),
                patch.object(bt, "system_memory", return_value=(1, 0)),
                redirect_stdout(io.StringIO()),
            ):
                bt.main()
            raw = self.output.read_text()
            self.assertNotIn(str(self.source), raw)
            self.output.unlink()
            rows = [
                r for r in map(json.loads, raw.splitlines()) if r["phase"] == "warm"
            ]
            self.assertEqual(bp.summarize(rows, "ar", "mtp")[0]["identical"], 1)
            pairs.append(rows)
        cold, seeded = pairs
        self.assertEqual(cold[0]["compact_head"], "cold")
        identity = seeded[0]["compact_head"]
        self.assertEqual(identity["key"], self.key)
        self.assertEqual(identity["projection_sha256"], self.projection)
        self.assertEqual(
            identity["metadata_sha256"],
            hashlib.sha256((self.source / ch.METADATA).read_bytes()).hexdigest(),
        )
        unknown = dict(cold[0])
        del unknown["compact_head"]
        self.assertFalse(bp.paired(unknown, cold[1])[0])
        for field in identity:
            changed = dict(identity, **{field: "f" * 64})
            self.assertFalse(
                bp.paired(seeded[0], dict(seeded[1], compact_head=changed))[0]
            )
        result = bp.summarize([cold[0], seeded[1]], "ar", "mtp")[0]
        self.assertEqual(result["comparable"], 0)
        self.assertNotIn("delta_pct", result["wall_ms"])
        with self.assertRaisesRegex(ValueError, "mixed compact heads"):
            bp.summarize(cold + [dict(row, pair=1) for row in seeded], "ar", "mtp")
