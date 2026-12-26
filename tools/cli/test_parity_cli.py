"""Exercise separate OS processes in a disposable registry, without a GPU or a model."""

import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path


def main(binary: Path) -> None:
    with tempfile.TemporaryDirectory(prefix="trellis-cli-") as work:
        root = Path(work)
        env = dict(os.environ, HOME=work, MLXL3_HOME=str(root / "config"))
        env.pop("TRELLIS_BLOOD_MODEL", None)

        def cli(*args, ok=True):
            cmd = [binary, *args]
            result = subprocess.run(
                cmd, check=False, capture_output=True, env=env, text=True, timeout=15
            )
            if (result.returncode == 0) != ok:
                raise AssertionError(
                    (cmd, result.returncode, result.stdout, result.stderr)
                )
            return json.loads(result.stdout) if ok and result.stdout.strip() else None

        model = root / "example folder"
        model.mkdir()
        cli("inspect", root / "missing", ok=False)
        cli("register", model, ok=False)
        cfg = {
            "model_type": "fixture",
            "quantization_config": {"bits": 6, "quant_method": "exl3"},
        }
        (model / "config.json").write_text(json.dumps(cfg))
        cli("register", "demo", model, ok=False)
        (model / "model.safetensors").write_bytes(b"fixture")
        cli("register", "demo", model)
        rows = cli("list", "--json")
        assert len(rows) == 1 and rows[0]["name"] == "demo", rows
        info = cli("inspect", "demo")
        assert (
            info["path"] == str(model.resolve()) and info["model_type"] == "fixture"
        ), info
        assert info["bits"] == 6 and not info["tool_calls_supported"], info
        cli("inspect", "demo", "--summary", ok=False)
        cli("remove", "demo", "--expected-path", root, ok=False)
        assert cli("ls", "--json") == rows
        cli("rm", "demo", "--expected-path", model)
        assert cli("list", "--json") == [] and (model / "model.safetensors").is_file()
        cli("inspect", "demo", ok=False)

        export = root / "studio"
        export.mkdir()
        shard = export / "model-00001-of-00001.safetensors"
        (export / "config.json").write_text('{"model_type":"lfm3"}')
        (export / "tokenizer.json").write_text("{}")
        (export / "quantization_config.json").write_text('{"quant_method":"exl3"}')
        (export / "model.safetensors.index.json").write_text(
            json.dumps({"weight_map": {"a.trellis": shard.name}})
        )
        report = {
            "schema": 1,
            "status": "complete",
            "family": "lfm3",
            "converter": {"name": "Trellis Blood"},
            "bits": 5,
            "codebook": 1,
            "shards": [shard.name],
            "total_size": 7,
        }
        (export / "mlxl3_convert_report.json").write_text(json.dumps(report))
        shard.write_bytes(b"cut")
        cli("register", "studio", export, ok=False)
        assert cli("list", "--json") == []
        shard.write_bytes(b"fixture")
        cli("register", "studio", export)
        assert cli("inspect", "studio")["bits"] == 5
        cli("rm", "studio", "--expected-path", export)

        registry = root / "config/models.json"
        registry.write_text("invalid")
        cli("register", "demo", model, ok=False)
        assert registry.read_text() == "invalid"
        if binary.name == "trellis":
            cli("run", "demo", "-p", "failed", ok=False)
            cli("mcp", "add", "demo", "/usr/bin/true", "--example")
            assert "demo" in cli("mcp", "list", "--json")
            cli("mcp", "remove", "demo")
            assert "demo" not in cli("mcp", "list")
        print("Registry round-trip, inspection, removal and invalid inputs passed")


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
