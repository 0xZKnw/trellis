use super::*;
use std::collections::BTreeSet;

const COVERAGE: &str = "scripts/check_native_coverage.py";

#[test]
fn reviewed_sources() {
    let out = run(python().arg(COVERAGE), 20);
    assert!(
        out.status.success() && out.stdout.contains("MLX source inventory matches"),
        "{out:?}"
    );
    let text = |path: &str| fs::read_to_string(root().join(path)).unwrap();
    let symbols = |pattern: &str, data: &str| {
        regex::Regex::new(pattern)
            .unwrap()
            .captures_iter(data)
            .map(|c| c[1].to_owned())
            .collect::<BTreeSet<_>>()
    };
    let main = text("native/src/main.rs");
    let dispatch = main
        .split_once("impl NativeChatModel {")
        .unwrap()
        .1
        .split_once("match checkpoint.model_type.as_str() {")
        .unwrap()
        .1
        .split_once("other =>")
        .unwrap()
        .0;
    let models = symbols(r#""([a-z0-9_]+)""#, dispatch);
    assert!(models.contains("qwen4_exp"));
    assert_eq!(
        models,
        symbols(
            r"(?m)^\| `([a-z0-9_]+)` \|",
            &text("docs/native-coverage/README.md")
        )
    );
    let declared = symbols(r"\bfn (mlxl3_\w+)\s*\(", &text("native/src/array.rs"));
    assert!(declared.contains("mlxl3_flash_prepare128"));
    assert_eq!(
        declared,
        symbols(
            r"(?m)^(?:[\w:*]+\s+)+(mlxl3_\w+)\s*\(",
            &text("native/ffi/mlx_bridge.cpp")
        )
    );
}

#[test]
fn inventory_mutations() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    assert!(
        run(Command::new("git").args(["init", "-q"]).arg(dir), 20)
            .status
            .success()
    );
    let baseline = dir.join("docs/native-coverage/mlx-sites.json");
    for path in ["docs/native-coverage", "native/src", "src"] {
        fs::create_dir_all(dir.join(path)).unwrap();
    }
    fs::write(dir.join("native/src/array.rs"), "pub fn eval(&self) {}").unwrap();
    let gpu = "native/src/gpu.rs";
    fs::write(dir.join(gpu),"let option = \"MLXL3_NATIVE_QSA_PREPARE\";\ninclude_str!(\"../shaders/flash_expert_axis.metal\");\n").unwrap();
    let source = dir.join("src/converter.py");
    let sync = "from mlx.core import eval as sync\nsync(1)\n";
    fs::write(&source, sync).unwrap();
    let cmd = || {
        let mut cmd = python();
        cmd.args([COVERAGE, "--root"]).arg(dir);
        cmd
    };
    let out = run(cmd().arg("--inventory"), 20);
    assert!(out.status.success(), "{out:?}");
    let reviewed: Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(
        reviewed[gpu]["shader ../shaders/flash_expert_axis.metal"],
        1
    );
    assert_eq!(reviewed["src/converter.py"]["call mlx.core.eval"], 1);
    let check = |data: &Value, messages: &[&str]| {
        fs::write(&baseline, data.to_string()).unwrap();
        let out = run(&mut cmd(), 20);
        assert_eq!(
            out.status.code(),
            Some(i32::from(!messages.is_empty())),
            "{out:?}"
        );
        for msg in messages {
            assert!(out.stderr.contains(msg), "{out:?}");
        }
    };
    let mut missing = reviewed.clone();
    missing[gpu]
        .as_object_mut()
        .unwrap()
        .remove("config MLXL3_NATIVE_QSA_PREPARE")
        .unwrap();
    check(&missing, &["config MLXL3_NATIVE_QSA_PREPARE 0 -> 1"]);
    let mut moved = reviewed.clone();
    moved["native/src/other.rs"] = moved.as_object_mut().unwrap().remove(gpu).unwrap();
    check(
        &moved,
        &["native/src/other.rs: shader ../shaders/flash_expert_axis.metal 1 -> 0"],
    );
    check(&reviewed, &[]);
    fs::write(&source, format!("{sync}sync(2)\n")).unwrap();
    check(&reviewed, &["mlx.core.eval 1 -> 2"]);
    fs::remove_file(source).unwrap();
    fs::write(
        dir.join("native/src/new.rs"),
        "fn run(a: Array) { a.eval(); }",
    )
    .unwrap();
    check(
        &reviewed,
        &[
            "new.rs: .eval 0 -> 1",
            "converter.py: call mlx.core.eval 1 -> 0",
        ],
    );
}

#[test]
fn aliases_and_empty_inventory() {
    let rows = calls(
        COVERAGE,
        "python_calls",
        &[
            json!([
                "import mlx.core as a\nfrom mlx_lm import load as b\na.fast.rms_norm(x)\nb()\n"
            ]),
            json!(["import math as mx\nmx.sqrt(4)"]),
            json!(["import ("]),
        ],
    );
    assert_eq!(
        rows[0]["ok"],
        json!({"call mlx.core.fast.rms_norm":1,"call mlx_lm.load":1})
    );
    assert_eq!(rows[1]["ok"], json!({}));
    assert_eq!(rows[2]["error"], "SyntaxError");
    let choices = json!([{},{"a":{}},{"a":{"b":1}},{"a":{"b":2}},{"c":{"b":1}}]);
    let choices = choices.as_array().unwrap();
    let cases: Vec<_> = choices
        .iter()
        .flat_map(|a| choices.iter().map(move |b| json!([a, b])))
        .collect();
    assert_eq!(cases.len(), 25);
    for (row, pair) in calls(COVERAGE, "differences", &cases).iter().zip(cases) {
        assert_eq!(row["ok"].as_array().unwrap().is_empty(), pair[0] == pair[1]);
    }
}

fn git_blob(bytes: &[u8]) -> String {
    let out = execute(
        Command::new("git").args(["hash-object", "--stdin"]),
        bytes,
        Duration::from_secs(10),
    )
    .unwrap();
    assert!(out.status.success(), "{out:?}");
    out.stdout.trim().to_owned()
}

#[test]
fn windows_ports() {
    assert_eq!(
        git_blob(b"hello\n"),
        "ce013625030ba8dba906f756967f9e9ca394464a"
    );
    assert_eq!(git_blob(b""), "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391");
    let ledger = report(&root().join("apps/MLXL3Windows/core/ports.json"));
    let ports = ledger["ports"].as_array().unwrap();
    assert!(!ports.is_empty());
    let mut seen = BTreeSet::new();
    for port in ports {
        let windows = port["windows"].as_str().unwrap();
        let native = port["native"].as_str().unwrap();
        let reviewed = port["reviewed_blob"].as_str().unwrap();
        assert!(port.as_object().unwrap().len() == 4 && port.get("not_ported").is_some());
        assert!(
            seen.insert(windows) && root().join(windows).is_file(),
            "{windows}"
        );
        let mut data = fs::read(root().join(native)).unwrap();
        let current = git_blob(&data);
        assert_eq!(
            current, reviewed,
            "{native} changed. Review git diff {reviewed} {current}, update {windows} and its ports.json entry including not_ported."
        );
        data.push(b'\n');
        assert_ne!(git_blob(&data), reviewed);
    }
    let src = root().join("apps/MLXL3Windows/core/src");
    assert!(!src.join("structured.rs").exists());
    assert!(
        fs::read_to_string(src.join("lib.rs"))
            .unwrap()
            .contains("#[path = \"../../../../native/src/structured.rs\"]\npub mod structured;")
    );
}

#[test]
fn environment_inventory() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let stale = dir.join("env-variables.md");
    let text = fs::read_to_string(root().join("docs/env-variables.md")).unwrap();
    fs::write(&stale, text.replacen("MLXL3_", "MLXL4_", 1)).unwrap();
    let out = run(python().args(["scripts/env_inventory.py", "--check"]), 15);
    assert!(out.status.success(), "{out:?}");
    let out=run(python().args(["-c","from scripts import env_inventory as e; import sys; e.OUTPUT=e.Path(sys.argv[1]); sys.exit(e.main(['--check']))"]).arg(stale),15);
    assert!(
        out.status.code() == Some(1) && out.stderr.contains("out of date"),
        "{out:?}"
    );
    let names = calls("scripts.env_inventory", "app_set", &[json!([])]);
    for key in ["MLXL3_NATIVE_QWEN_PROFILE", "MLXL3_OWNER_PID"] {
        assert!(names[0]["ok"].as_array().unwrap().contains(&json!(key)));
    }
    for (name, content) in [
        (
            "native/src/feature.rs",
            r#"fn on() -> bool { std::env::var("MLXL3_LIVE").is_ok() }
#[cfg(test)]
mod tests {
    fn t() { std::env::var("MLXL3_ONLY_TEST").ok(); std::env::var("MLXL3_LIVE").ok(); }
}
"#,
        ),
        (
            "native/tests/gpu.rs",
            "const MODEL: &str = \"MLXL3_GPU_MODEL\";\n",
        ),
        ("native/ffi/bridge.cpp", "auto v = getenv(\"MLXL3_FFI\");\n"),
    ] {
        let path = dir.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    let script = r#"
from scripts import env_inventory as e
import json,sys,dataclasses
e.ROOT=e.Path(sys.argv[1])
found=e.collect(sorted(e.source_files()))
print(json.dumps([{k:dataclasses.asdict(v) for k,v in found.items()},e.render(found,['MLXL3_LIVE'])]))
"#;
    let out = run(python().args(["-c", script]).arg(dir), 10);
    assert!(out.status.success(), "{out:?}");
    let data: Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(
        data[0]["MLXL3_LIVE"]["production"],
        json!(["native/src/feature.rs:1"])
    );
    assert_eq!(
        data[0]["MLXL3_LIVE"]["tests"],
        json!(["native/src/feature.rs:4"])
    );
    assert_eq!(
        data[0]["MLXL3_FFI"]["production"],
        json!(["native/ffi/bridge.cpp:1"])
    );
    let (prod, tests) = data[1]
        .as_str()
        .unwrap()
        .split_once("## Read only by tests")
        .unwrap();
    assert!(prod.contains("`MLXL3_LIVE` (set by the apps)") && prod.contains("MLXL3_FFI"));
    for key in ["MLXL3_ONLY_TEST", "MLXL3_GPU_MODEL"] {
        assert_eq!(data[0][key]["production"], json!([]));
        assert!(tests.contains(key));
    }
}
