use rustix::process::{
    Pid, Signal, kill_process_group, test_kill_process, test_kill_process_group,
};
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{Read, Seek, Write},
    os::unix::{fs::PermissionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, ExitStatus},
    thread,
    time::{Duration, Instant},
};
use tempfile::{tempdir, tempfile};

mod desktop;
mod draft;
mod engine;
mod flash;
mod hub;
mod image;
mod inventory;
mod journal;
mod kani_ci;
mod lfm25;
mod memory;
mod native;
mod nemo;
mod p09;
mod packed;
mod physical;
mod qmm;
mod qwen;
mod release;
mod reports;
mod runner;
mod shaders;
mod smallm;
mod speculative;
mod studio;
mod transforms;
mod transport;
mod workflows;

fn mul1(word: u16) -> half::f16 {
    let half = |bits| half::f16::from_bits(bits).to_f64();
    half::f16::from_f64(half(mlxl3_regression::mul1_operand(word)) * half(0x1eee) + half(0xc931))
}

fn change(base: &Value, ptr: &str, value: Value) -> Value {
    let mut row = base.clone();
    *row.pointer_mut(ptr).unwrap_or_else(|| panic!("{ptr}")) = value;
    row
}
fn rejected(rows: &[Value], error: &str) {
    assert!(!rows.is_empty());
    for (i, row) in rows.iter().enumerate() {
        assert_eq!(row["error"], error, "{i}: {row}");
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned()
}

#[test]
#[cfg_attr(not(feature = "ling"), ignore = "local Ling model not installed")]
fn ling_config() {
    let path = root().join("models/source/Ling-3.0-tiny-HF/config.json");
    let rows = memory::batch(
        r#"
import sys,json
from mlx_lm.models.bailing_moe_v3 import ModelArgs
for config in json.load(sys.stdin):
    a=ModelArgs.from_dict(config)
    print(json.dumps([a.model_type,a.num_hidden_layers,a.layer_group_size,a.num_experts,a.num_experts_per_tok]))
"#,
        &[report(&path)],
    );
    assert_eq!(rows[0], json!(["bailing_hybrid", 24, 4, 128, 8]));
}

fn python() -> Command {
    let exe = env::var_os("MLXL3_TEST_PYTHON")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let local = root().join(".venv/bin/python");
            if local.exists() {
                local
            } else {
                "python3".into()
            }
        });
    let mut cmd = Command::new(if exe.is_relative() && exe.components().count() > 1 {
        root().join(exe)
    } else {
        exe
    });
    cmd.current_dir(root())
        .env("MLXL3_FIXTURE", env!("CARGO_BIN_EXE_fixture"));
    cmd
}

#[test]
fn missing_runtime_mode() {
    let out = run(
        python().args([
            "scripts/smoke-dflash-bridge.py",
            "tests/fake-desktop-engine.py",
            "fixture",
            "draft",
            "--tokens",
            "1",
        ]),
        15,
    );
    assert!(
        !out.status.success() && out.stderr.contains("engine mode mismatch"),
        "{out:?}"
    );
}

fn prepare_fixture() {
    // macOS may hold concurrent first launches of a freshly linked image
    // for verification. Keep that one-time cost outside protocol deadlines.
    static READY: std::sync::Once = std::sync::Once::new();
    READY.call_once(|| {
        let out = run(Command::new(env!("CARGO_BIN_EXE_fixture")).arg("ping"), 10);
        assert!(
            out.status.success() && out.stdout.trim() == "ready",
            "{out:?}"
        );
    });
}

fn fixture(dir: &Path, arm: &str, kind: &str, fault: &str) {
    prepare_fixture();
    assert!(
        [arm, kind, fault]
            .iter()
            .all(|s| s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'))
    );
    let path = dir.join(arm);
    // Distinct tiny executables let the real CLI fingerprint both arms.
    let signals = if fault == "ignore" {
        "trap '' TERM\n"
    } else {
        ""
    };
    fs::write(
        &path,
        format!("#!/bin/sh\n{signals}exec \"$MLXL3_FIXTURE\" {kind} {arm} '{fault}' \"$@\"\n"),
    )
    .unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

#[derive(Debug)]
struct Run {
    status: ExitStatus,
    stdout: String,
    stderr: String,
}

// Files avoid pipe deadlocks, even when the child stops reading or inherits
// descriptors into a grandchild. Every test owns a separate process group.
fn execute(cmd: &mut Command, input: &[u8], limit: Duration) -> Result<Run, &'static str> {
    let mut stdin = tempfile().unwrap();
    stdin.write_all(input).unwrap();
    stdin.rewind().unwrap();
    let mut stdout = tempfile().unwrap();
    let mut stderr = tempfile().unwrap();
    let mut child = cmd
        .process_group(0)
        .stdin(stdin)
        .stdout(stdout.try_clone().unwrap())
        .stderr(stderr.try_clone().unwrap())
        .spawn()
        .unwrap_or_else(|e| panic!("{cmd:?}: {e}"));
    let group = Pid::from_raw(child.id() as i32).unwrap();
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) if start.elapsed() < limit => thread::sleep(Duration::from_millis(5)),
            Ok(None) => break Err("timeout"),
            Err(_) => break Err("wait failed"),
        }
    };
    if status.is_err() {
        let _ = kill_process_group(group, Signal::KILL);
        let _ = child.kill();
        child.wait().unwrap();
    }
    let status = status?;
    // macOS may still report a just-exited group after waitpid. Probe it
    // without killing it first; never extend the command's original deadline.
    let until = limit.min(start.elapsed() + Duration::from_millis(50));
    while test_kill_process_group(group) != Err(rustix::io::Errno::SRCH) {
        if start.elapsed() >= until {
            let _ = kill_process_group(group, Signal::KILL);
            return Err("surviving process group");
        }
        thread::sleep(Duration::from_millis(1));
    }
    let text = |file: &mut fs::File| {
        file.rewind().unwrap();
        let mut s = String::new();
        file.read_to_string(&mut s).unwrap();
        s
    };
    Ok(Run {
        status,
        stdout: text(&mut stdout),
        stderr: text(&mut stderr),
    })
}

fn run(cmd: &mut Command, seconds: u64) -> Run {
    execute(cmd, &[], Duration::from_secs(seconds)).unwrap_or_else(|e| panic!("{cmd:?}: {e}"))
}

fn check_pids(dir: &Path, arm: &str, count: usize) {
    let path = dir.join(format!("{arm}.pids"));
    let data = if count == 0 && !path.exists() {
        String::new()
    } else {
        fs::read_to_string(path).unwrap()
    };
    assert_eq!(data.lines().count(), count, "{arm}");
    for pid in data.lines() {
        assert_eq!(
            test_kill_process(Pid::from_raw(pid.parse().unwrap()).unwrap()),
            Err(rustix::io::Errno::SRCH)
        );
    }
}

fn report(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())))
        .unwrap()
}

// Transport only: Rust owns case generation, expected values and assertions.
fn calls(module: &str, function: &str, args: &[Value]) -> Vec<Value> {
    call_batch(module, function, args, false)
}

fn call_batch(module: &str, function: &str, args: &[Value], immutable: bool) -> Vec<Value> {
    let script = r#"
import copy, importlib, json, runpy, sys
sys.path.extend(['benchmarks','scripts','tests'])
module, name, immutable=sys.argv[1:]
fn=runpy.run_path(module)[name] if '/' in module else getattr(importlib.import_module(module),name)
for args in json.load(sys.stdin):
    if immutable=='true': before=copy.deepcopy(args)
    try:
        result={'ok':fn(*args)}
    except Exception as e:
        result={'error':type(e).__name__,'message':str(e)}
    if immutable=='true' and args!=before: raise RuntimeError('mutated input')
    print(json.dumps(result,allow_nan=False))
"#;
    let out = execute(
        python().args(["-c", script, module, function, &immutable.to_string()]),
        serde_json::to_string(args)
            .unwrap()
            .replace("\"__NONFINITE_NAN__\"", "NaN")
            .replace("\"__NONFINITE_INF__\"", "Infinity")
            .as_bytes(),
        Duration::from_secs(20),
    )
    .unwrap();
    assert!(out.status.success(), "{out:?}");
    let results: Vec<_> = out
        .stdout
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(args.len(), results.len());
    results
}

#[test]
fn subprocess_failures() {
    let shell = |s: &str| {
        execute(
            Command::new("sh").args(["-c", s]),
            &[],
            Duration::from_millis(500),
        )
    };
    assert_eq!(shell("exit 7").unwrap().status.code(), Some(7));
    assert_eq!(shell("kill -TERM $$").unwrap().status.code(), None);
    assert_eq!(shell("sleep 30").unwrap_err(), "timeout");
    assert!(shell("sleep 0.01 & exit 0").unwrap().status.success());
    let tmp = tempdir().unwrap();
    let err = execute(
        Command::new("sh")
            .current_dir(tmp.path())
            .args(["-c", "sleep 30 & echo $! > child.pids"]),
        &[],
        Duration::from_millis(500),
    );
    assert_eq!(err.unwrap_err(), "surviving process group");
    let pid = Pid::from_raw(
        fs::read_to_string(tmp.path().join("child.pids"))
            .unwrap()
            .trim()
            .parse()
            .unwrap(),
    )
    .unwrap();
    let start = Instant::now();
    while test_kill_process(pid) != Err(rustix::io::Errno::SRCH) {
        assert!(start.elapsed() < Duration::from_secs(2), "orphan {pid:?}");
        thread::sleep(Duration::from_millis(5));
    }
}
