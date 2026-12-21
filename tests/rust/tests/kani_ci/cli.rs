use super::*;
use std::process::Stdio;

const ICE: &str = "flash_profile::cross_layer_ancestry_checks_actual_two_event_parent_guards";
const AGING: &str =
    "flash_cache_profile::shared::global_frequency_aging_matches_wide_arithmetic_for_all_counters";

fn setup(dir: &Path) -> String {
    prepare_fixture();
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_fixture"), dir.join("cargo")).unwrap();
    if !cfg!(target_os = "linux") {
        // For explicit portability checks only. Linux always uses real prlimit.
        let wrapper = dir.join("prlimit");
        fs::write(&wrapper,"#!/bin/sh\n[ \"$1\" = --as=12884901888 ] && [ \"$2\" = -- ] || exit 23\nshift 2\nexec \"$@\"\n").unwrap();
        fs::set_permissions(wrapper, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let names = &required() | &Names::from(["core::a".into(), "core::b".into()]);
    fs::write(dir.join("inventory.json"), inventory(&names).to_string()).unwrap();
    fs::write(dir.join("loops"), verdict::loops()).unwrap();
    fs::write(
        dir.join("stubs.json"),
        json!({
            (BUDGET):"allocate_valid_levels -> reject_unreachable_dp",
            (FILL):"super :: slru :: Slru :: clear -> reject_unreachable_slru_clear",
            (PARSER):"super :: parse_slot_capacity -> proof_two_byte_capacity"
        })
        .to_string(),
    )
    .unwrap();
    fs::create_dir_all(dir.join("target/kani")).unwrap();
    fs::write(dir.join("target/kani/marker"), "listed build").unwrap();
    format!("{}:/usr/bin:/bin", dir.display())
}
fn command(dir: &Path, shard: &str, workers: usize, fault: &str, broken: &str) -> Command {
    let mut cmd = python();
    cmd.current_dir(dir)
        .env("PATH", setup(dir))
        .env_remove("CARGO_TARGET_DIR")
        .env("KANI_FAULT", fault)
        .env("KANI_BROKEN", broken)
        .arg(root().join("scripts/kani_ci.py"))
        .args([
            "--shard",
            shard,
            "--report-dir",
            "results",
            "--workers",
            &workers.to_string(),
        ]);
    cmd
}
fn check(dir: &Path, cmd: &mut Command, ok: bool) -> Value {
    let out = run(cmd, 90);
    let r = report(&dir.join("results/report.json"));
    assert_eq!(
        out.status.code(),
        Some(if ok { 0 } else { 1 }),
        "{:?} {}",
        out.stderr,
        r["error"]
    );
    assert_eq!(r["status"], if ok { "success" } else { "failure" });
    assert_eq!(r["address_space_limit_bytes"], 12u64 << 30);
    r
}
fn proofs(r: &Value) -> &[Value] {
    r["proofs"].as_array().unwrap()
}
fn names(r: &Value) -> Vec<String> {
    proofs(r)
        .iter()
        .map(|p| p["name"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "Linux proof runner")]
fn outcomes() {
    let meta = info();
    let targets = set(&meta["targets"]);
    let mut expected = set(&calls(CI, "select_names", &[json!([required(), "core"])])[0]["ok"]);
    expected.extend(["core::a".into(), "core::b".into(), API.into()]);
    let extras: Vec<_> = targets
        .iter()
        .filter(|n| n.starts_with("flash_profile::"))
        .cloned()
        .collect();
    assert_eq!(extras.len(), 4);
    expected.extend(extras);
    let expected: Vec<_> = expected.into_iter().collect();
    for (fault, broken, workers) in [
        ("", "", 1),
        ("fail", "core::a", 1),
        ("empty", "core::a", 1),
        ("duplicate", API, 1),
        ("ice", ICE, 1),
        ("fail", "core::a", 3),
        ("stale", "", 1),
    ] {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        let mut cmd = command(dir, "core", workers, fault, broken);
        if fault == "stale" {
            fs::copy(dir.join("inventory.json"), dir.join("kani-list.json")).unwrap();
        }
        let r = check(dir, &mut cmd, fault.is_empty());
        if fault == "stale" {
            assert_eq!(r["proofs"], json!([]));
            continue;
        }
        assert_eq!(r["discovered"], required().len() + 2);
        assert_eq!(r["part"], "1/1");
        assert_eq!(names(&r), expected);
        for rec in proofs(&r) {
            let name = rec["name"].as_str().unwrap();
            if targets.contains(name) {
                assert_eq!(rec["expected_instances"], 1);
            }
            assert_eq!(rec["status"] == "success", name != broken, "{rec}");
            if name == broken {
                match fault {
                    "ice" => assert_eq!(rec["diagnostic"], "compiler_internal_error"),
                    "duplicate" => {
                        assert_eq!(rec["diagnostic"], "unclassified_tool_or_verdict_failure")
                    }
                    "empty" => assert_eq!(rec["status"], "invalid_output"),
                    "fail" => assert_eq!(rec["returncode"], 23),
                    _ => unreachable!(),
                }
            }
        }
    }
}
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "Linux proof runner")]
fn shards() {
    for shard in [
        "core",
        "all",
        "allocator",
        "speculative",
        "flash",
        "bad-loops",
    ] {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        let bad = shard == "bad-loops";
        let mut cmd = command(dir, if bad { "flash" } else { shard }, 1, "", "");
        if matches!(shard, "core" | "all") {
            cmd.args(["--part", "2/3"]);
        }
        if shard == "all" {
            cmd.args(["--balance", "measured"]);
        }
        if bad {
            fs::write(dir.join("loops"), "no compiled loops").unwrap();
        }
        let r = check(dir, &mut cmd, !bad);
        let records = proofs(&r);
        assert!(!records.is_empty());
        let find = |name: &str| records.iter().find(|p| p["name"] == name).unwrap();
        match shard {
            "core" => {
                let core = set(&r["assignment"]["core"]);
                assert!(core.contains(API) && core.contains("core::a"));
                assert_eq!(
                    names(&r),
                    core.into_iter().skip(1).step_by(3).collect::<Vec<_>>()
                );
                assert_eq!(r["part"], "2/3");
            }
            "all" => {
                let all: Names = r["assignment"]
                    .as_object()
                    .unwrap()
                    .values()
                    .flat_map(strings)
                    .collect();
                let expected = calls(
                    CI,
                    "select_balanced_part",
                    &[json!([all, [2, 3], info()["seconds"]])],
                );
                assert_eq!(names(&r), strings(&expected[0]["ok"]));
                assert!(r["part"] == "2/3" && r["balance"] == "measured");
            }
            "allocator" => {
                let rec = find(AGING);
                assert_eq!(rec["status"], "success");
                assert!(strings(&rec["command"]).iter().any(|a| a == "--tests"));
            }
            "speculative" => {
                let expected = calls(CI, "select_names", &[json!([required(), shard])]);
                assert_eq!(names(&r), strings(&expected[0]["ok"]));
                assert!(records.iter().all(|p| p["status"] == "success"));
            }
            _ => {
                let rec = find(PARSER);
                assert_eq!(
                    rec["status"],
                    if bad { "invalid_output" } else { "success" }
                );
                assert!(
                    dir.join("results")
                        .join(rec["loop_inventory"]["log"].as_str().unwrap())
                        .is_file()
                );
                let companions: Vec<_> = records
                    .iter()
                    .filter(|p| p["name"].as_str().unwrap().contains("::slot_capacity_"))
                    .collect();
                assert_eq!(companions.len(), 3);
                assert!(companions.iter().all(|p| p["status"] == "success"));
            }
        }
    }
}
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "Linux proof runner")]
fn copies() {
    let mut serial = vec![];
    for workers in 1..=3 {
        let tmp = tempdir().unwrap();
        let dir = tmp.path().canonicalize().unwrap();
        let mut cmd = command(
            &dir,
            "core",
            workers,
            if workers == 1 { "" } else { "overlap" },
            "",
        );
        let r = check(&dir, &mut cmd, true);
        assert_eq!(r["workers"], workers);
        assert!(proofs(&r).iter().all(|p| p["status"] == "success"));
        if workers == 1 {
            serial = names(&r);
            continue;
        }
        assert_eq!(names(&r), serial);
        let mut events = vec![];
        let mut ran = vec![];
        let mut used = BTreeSet::new();
        for line in fs::read_to_string(dir.join("calls.log")).unwrap().lines() {
            let fields: Vec<_> = line.split('\t').collect();
            let &[name, target, copied, a, b] = fields.as_slice() else {
                panic!("{line}")
            };
            ran.push(name.to_owned());
            let worker = proofs(&r).iter().find(|p| p["name"] == name).unwrap()["worker"]
                .as_u64()
                .unwrap() as usize;
            used.insert(worker);
            if worker == 0 {
                assert_eq!((target, copied), ("", "false"));
            } else {
                assert_eq!(
                    Path::new(target),
                    dir.join(format!("target/kani-workers/{worker}"))
                );
                assert_eq!(copied, "true");
            }
            events.push((a.parse::<u128>().unwrap(), 1i32));
            events.push((b.parse::<u128>().unwrap(), -1));
        }
        ran.sort();
        assert_eq!(ran, serial);
        assert_eq!(used, (0..workers).collect());
        events.sort();
        let mut level = 0;
        let mut peak = 0;
        for (_, delta) in events {
            level += delta;
            peak = peak.max(level);
        }
        assert_eq!(level, 0);
        assert!((2..=workers as i32).contains(&peak));
    }
}
struct Controller(std::process::Child);
impl Drop for Controller {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = rustix::process::kill_process(
                Pid::from_raw(self.0.id() as i32).unwrap(),
                Signal::TERM,
            );
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(3) {
                if self.0.try_wait().ok().flatten().is_some() {
                    return;
                }
                thread::sleep(Duration::from_millis(10));
            }
            let _ = self.0.kill();
        }
        let _ = self.0.wait();
    }
}
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "Linux proof runner")]
fn interruptions() {
    let seconds = info()["seconds"].clone();
    for (shard, workers, running) in [("core", 1, 1), ("allocator", 3, 3), ("core", 3, 1)] {
        let selected = calls(CI, "select_names", &[json!([required(), shard])]);
        assert_eq!(
            strings(&selected[0]["ok"])
                .iter()
                .any(|s| seconds[s].as_f64().unwrap() >= 200.),
            running == 1
        );
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        let mut runner = Controller(
            command(dir, shard, workers, "sleep", "")
                .stdout(Stdio::null())
                .spawn()
                .unwrap(),
        );
        let timeout = Duration::from_secs(if workers == 1 { 5 } else { 10 });
        let start = Instant::now();
        let pids = || {
            fs::read_to_string(dir.join("started.pids"))
                .unwrap_or_default()
                .lines()
                .count()
        };
        while pids() < running {
            assert!(start.elapsed() < timeout && runner.0.try_wait().unwrap().is_none());
            thread::sleep(Duration::from_millis(10));
        }
        if workers > 1 {
            thread::sleep(Duration::from_millis(500));
        }
        assert_eq!(pids(), running);
        rustix::process::kill_process(Pid::from_raw(runner.0.id() as i32).unwrap(), Signal::TERM)
            .unwrap();
        let start = Instant::now();
        loop {
            if let Some(status) = runner.0.try_wait().unwrap() {
                assert_eq!(status.code(), Some(1));
                break;
            }
            assert!(start.elapsed() < timeout);
            thread::sleep(Duration::from_millis(10));
        }
        check_pids(dir, "started", running);
        let r = report(&dir.join("results/report.json"));
        assert_eq!(r["status"], "failure");
        let statuses: Vec<_> = proofs(&r)
            .iter()
            .map(|p| p["status"].as_str().unwrap())
            .collect();
        assert_eq!(
            statuses.iter().filter(|s| **s == "interrupted").count(),
            running
        );
        assert_eq!(
            statuses.iter().copied().collect::<BTreeSet<_>>(),
            BTreeSet::from(["interrupted", "pending"])
        );
        if workers == 1 {
            assert_eq!(&statuses[..2], ["interrupted", "pending"]);
        }
    }
}
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "Linux proof runner")]
fn process_failures() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let path = setup(dir);
    let cases = [
        ("process_error", "raise SystemExit(23)", 0.3),
        (
            "signal",
            "import os,signal;os.kill(os.getpid(),signal.SIGTERM)",
            0.3,
        ),
        ("timeout", "import time;time.sleep(30)", 0.3),
        (
            "timeout",
            r#"import os,signal,time,sys
if not os.fork():
    signal.signal(signal.SIGTERM,signal.SIG_IGN)
    with open(sys.argv[1],'w') as f: f.write(str(os.getpid()))
time.sleep(30)"#,
            0.5,
        ),
    ];
    let rows = memory::batch(
        r#"
import os,sys,json
from pathlib import Path
from scripts import kani_ci as c
for folder,path,source,timeout in json.load(sys.stdin):
    env=dict(os.environ,PATH=path)
    print(json.dumps(c.run_process([sys.executable,'-c',source,str(Path(folder)/'pid')],Path(folder)/'child.log',timeout,env)))
"#,
        &cases.map(|(_, source, t)| json!([dir, path, source, t])),
    );
    for ((want, _, _), r) in cases.into_iter().zip(rows) {
        assert_eq!(r["status"], want, "{r}");
        assert!(r["returncode"].is_i64() && r["seconds"].as_f64().unwrap() < 4.);
    }
    let pid = fs::read_to_string(dir.join("pid")).unwrap();
    let start = Instant::now();
    loop {
        let dead = if cfg!(target_os = "linux") {
            match fs::read_to_string(format!("/proc/{pid}/stat")) {
                Ok(s) => s.split_whitespace().nth(2) == Some("Z"),
                Err(e) => e.kind() == std::io::ErrorKind::NotFound,
            }
        } else {
            test_kill_process(Pid::from_raw(pid.parse().unwrap()).unwrap())
                == Err(rustix::io::Errno::SRCH)
        };
        if dead {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(1));
        thread::sleep(Duration::from_millis(10));
    }
}
#[test]
#[cfg_attr(not(target_os = "linux"), ignore = "requires real Linux prlimit")]
fn address_space() {
    let tmp = tempdir().unwrap();
    let log = tmp.path().join("limit.log");
    let rows = memory::batch(
        r#"
import sys,json
from pathlib import Path
from scripts import kani_ci as c
for path in json.load(sys.stdin):
    print(json.dumps(c.run_process([sys.executable,'-c','import resource;print(resource.getrlimit(resource.RLIMIT_AS))'],Path(path),5)))
"#,
        &[json!(log)],
    );
    assert_eq!(rows[0]["status"], "completed");
    assert_eq!(
        fs::read_to_string(log).unwrap().trim(),
        "(12884901888, 12884901888)"
    );
}
