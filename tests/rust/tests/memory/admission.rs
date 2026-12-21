use super::*;
const FREE: &str = "Pages free";
const COMP: &str = "Pages occupied by compressor";
const KEYS: [&str; 3] = [
    "load_headroom_bytes",
    "minimum_live_free_bytes",
    "maximum_compressor_bytes",
];
const MIN: u64 = 512 << 20;
const MAX: u64 = 7_000_000_000;
fn policy() -> Value {
    json!({"command":["python"],"env":{},(KEYS[0]):4u64<<30,(KEYS[1]):MIN,(KEYS[2]):MAX})
}
fn gauges() -> Value {
    json!({(FREE):4u64<<30,(COMP):MAX})
}

#[test]
fn launch_and_live_guards() {
    let mut cases = Vec::new();
    let mut expected = Vec::new();
    let mut push = |record: Value, gauges: Value, launching: bool, pass: bool, msg: &str| {
        cases.push(json!([record, gauges, launching]));
        expected.push((pass, msg.to_owned()));
    };
    for budget in [1, 4u64 << 30, u64::MAX] {
        for delta in [-1, 0, 1] {
            let mut r = policy();
            r[KEYS[0]] = json!(budget);
            let mut g = gauges();
            g["File-backed pages"] = json!("__U64_PLUS_ONE__");
            g[FREE] = budget
                .checked_add_signed(delta)
                .map_or(json!("__U64_PLUS_ONE__"), |v| json!(v));
            push(r, g, true, delta >= 0, "headroom");
        }
    }
    for free in MIN - 1..=MIN + 1 {
        for compressor in MAX - 1..=MAX + 1 {
            push(
                policy(),
                json!({(FREE):free,(COMP):compressor}),
                false,
                free >= MIN && compressor <= MAX,
                "",
            );
        }
    }
    for key in KEYS {
        for value in json!([null, true, false, 0, -1, 1.5, "4GiB"])
            .as_array()
            .unwrap()
        {
            let mut r = policy();
            r[key] = value.clone();
            r["env"]["MLXL3_FLASH_MODEL"] = json!("unused");
            push(r, gauges(), true, false, "load_headroom_bytes");
        }
        for launching in [true, false] {
            push(
                json!({"command":["python"],"env":{},(key):null}),
                gauges(),
                launching,
                false,
                "positive integer",
            );
        }
    }
    for key in [FREE, COMP] {
        for value in json!([null, true, -1, 1.5, "missing"]).as_array().unwrap() {
            let mut g = gauges();
            if value == "missing" {
                g.as_object_mut().unwrap().remove(key);
            } else {
                g[key] = value.clone();
            }
            push(policy(), g, true, false, "");
        }
    }
    for r in [
        json!({"command":["python"]}),
        json!({"command":["/bin/sleep"],"env":{"MLXL3_FLASH_MODEL":"x"}}),
    ] {
        push(r, json!({}), false, true, "unbudgeted");
    }
    let rows = batch(
        r#"
import sys,json
from scripts.profile_flash import memory_headroom
for r,g,launching in json.load(sys.stdin):
    saved=g.copy()
    error=None
    try: memory_headroom(r,g,launching=launching)
    except (AssertionError,KeyError) as e: error=str(e)
    print(json.dumps([error,g==saved,r.get('memory_guard','absent')]))
"#,
        &cases,
    );
    assert_eq!(rows.len(), 57);
    for (i, (row, (pass, msg))) in rows.iter().zip(expected).enumerate() {
        assert_eq!(row[0].is_null(), pass, "{i} {row}");
        assert_eq!(row[1], true);
        if msg == "unbudgeted" {
            assert_eq!(row[2], "absent");
            continue;
        }
        if !pass {
            assert!(row[0].as_str().unwrap().contains(&msg), "{row}");
        }
        assert_eq!(row[2]["status"], if pass { "passed" } else { "failed" });
        if msg == "positive integer" {
            assert_eq!(
                row[2],
                json!({"status":"failed","stage":if cases[i][2]==true{"before_launch"}else{"live"}})
            );
        }
    }
}

#[test]
fn cumulative_limits() {
    let mut cases = Vec::new();
    let mut expected = Vec::new();
    for start in [0, u64::MAX] {
        for limit in [0, 1, 256 << 20] {
            for offset in [-1, 0, 1] {
                let incoming = limit + offset;
                let current = i128::from(start) + i128::from(incoming);
                cases.push(json!([start, limit, current.to_string()]));
                expected.push(incoming >= 0 && incoming <= limit);
            }
        }
    }
    for bad in json!([true, -1, 1.5, "256MiB"]).as_array().unwrap() {
        cases.push(json!([0, bad, "0"]));
        expected.push(false);
    }
    let rows = batch(
        r#"
import json,sys
from scripts.profile_flash import cumulative_monitor
def monitor(child,record,parse):
    parse('sample')
    return 0
for start,limit,current in json.load(sys.stdin):
    baseline={'Swapins':start,'Swapouts':100}
    r={'before':{'vm_bytes':baseline.copy()}}
    try:
        wrapped=cumulative_monitor(monitor,baseline,limit)
        result=wrapped(None,r,lambda _:{'Swapins':int(current),'Swapouts':100})
    except AssertionError as e: result=str(e)
    print(json.dumps([result,r['before']['vm_bytes']]))
"#,
        &cases,
    );
    assert_eq!(rows.len(), 22);
    for (i, (row, ok)) in rows.iter().zip(expected).enumerate() {
        if ok {
            assert_eq!(row[0], 0);
        } else {
            assert!(row[0].is_string());
        }
        assert_eq!(row[1], json!({"Swapins":cases[i][0],"Swapouts":100}));
        if i >= 18 {
            assert!(
                row[0]
                    .as_str()
                    .unwrap()
                    .contains("invalid cumulative swapin limit")
            );
        }
    }
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("run.json");
    for field in KEYS.into_iter().chain(["model"]) {
        let item = if field == "model" {
            json!({"env":{"MLXL3_FLASH_MODEL":"x"}})
        } else {
            json!({(field):1})
        };
        fs::write(&path, json!([item]).to_string()).unwrap();
        let out=run(python().args(["-c","from scripts.profile_flash import run_sampler; from pathlib import Path; import sys; run_sampler(Path(sys.argv[1]))"]).arg(&path),10);
        assert!(!out.status.success() && out.stderr.contains("AssertionError: model memory admission requires an explicit cumulative VM baseline"),"{out:?}");
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 1);
    }
}

pub(crate) const SAMPLER: &str =
    "docs/measurements/flash-next-ssd-impl/opt-49-variance-diagnostic/sample-system.txt";
pub(crate) const SUPERVISOR: &str =
    "docs/measurements/flash-next-ssd-impl/opt-45-audit-prerequisites/run-supervisor.txt";
pub(crate) const MONITOR: &str =
    "docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/speed-heads/bench-supervisor.txt";
pub(crate) fn install(dir: &Path) {
    for path in [
        SAMPLER,
        SUPERVISOR,
        MONITOR,
        "benchmarks/benchmark_flash_memory.py",
        "scripts/native_json_process.py",
        "scripts/benchmark-flash-bridge.py",
    ] {
        let target = dir.join(path);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::copy(root().join(path), target).unwrap();
    }
}
pub(crate) const DRIVER: &str = r#"
import os,sys,json,threading,subprocess,runpy
from datetime import datetime
from pathlib import Path
from types import SimpleNamespace
import scripts.profile_flash as m
root=Path(sys.argv[1])
baseline,before,live=json.load(sys.stdin)
class FastEvent(threading.Event):
    def wait(self,timeout=None):
        return super().wait(min(timeout,0.001) if timeout is not None else timeout)
calls=[]
def vm_stat(cmd,**kw):
    calls.append([cmd,kw])
    return 'synthetic memory sample'
original=runpy.run_path
def load(path):
    ns=original(path)
    name=Path(path).name
    if name=='sample-system.txt':
        g=ns['main'].__globals__
        g['snapshot']=lambda:{'errors':[],'test_fixture':True}
        g['threading']=SimpleNamespace(Event=FastEvent,Thread=threading.Thread)
    if name=='run-supervisor.txt':
        ns['main'].__globals__['datetime']=SimpleNamespace(now=lambda:datetime(2028,3,1).astimezone())
    if name=='bench-supervisor.txt':
        ns['snapshot']=lambda _:{'vm_bytes':before.copy(),'pmset -g batt':"Now drawing from 'AC Power'"}
        ns['monitor'].__globals__['subprocess']=SimpleNamespace(TimeoutExpired=subprocess.TimeoutExpired,check_output=vm_stat)
    if name=='benchmark_flash_memory.py': ns['parse_vm']=lambda _:live.copy()
    return ns
m.ROOT=root
m.datetime=SimpleNamespace(now=lambda:datetime(2028,2,29,23,59,59).astimezone())
m.runpy=SimpleNamespace(run_path=load)
m.subprocess=SimpleNamespace(check_output=vm_stat)
os.chdir(root)
try: m.run_sampler(root/'run.json',baseline)
finally: Path('calls').write_text(json.dumps([calls,baseline,runpy.run_path is original]))
"#;

#[test]
fn real_sampler() {
    for fault in [
        "short",
        "missing_budget",
        "live_free",
        "live_compressor",
        "after_swap",
        "after_swapin",
        "none",
    ] {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        install(dir);
        let baseline = json!({"Swapins":100,"Swapouts":100});
        let mut before = gauges();
        before
            .as_object_mut()
            .unwrap()
            .extend(baseline.as_object().unwrap().clone());
        if fault == "short" {
            before[FREE] = json!((4u64 << 30) - 1);
        }
        let mut live = before.clone();
        match fault {
            "live_free" => live[FREE] = json!(MIN - 1),
            "live_compressor" => live[COMP] = json!(MAX + 1),
            "after_swap" => live["Swapouts"] = json!(101),
            "after_swapin" => live["Swapins"] = json!(101 + (256 << 20)),
            _ => (),
        }
        let mut item = policy();
        if fault == "missing_budget" {
            item.as_object_mut().unwrap().remove(KEYS[0]);
        }
        let delay = if fault.starts_with("live") { "3" } else { "0" };
        item["command"] = json!([
            "/bin/sh",
            "-c",
            "touch child-started; exec /bin/sleep \"$1\"",
            "admission",
            delay
        ]);
        item["name"] = json!("admission");
        item["env"]["MLXL3_FLASH_MODEL"] = json!("path-never-loaded");
        item["expected_exit"] = json!(0);
        item["timeout_seconds"] = json!(5);
        fs::write(dir.join("run.json"), json!([item]).to_string()).unwrap();
        let out = execute(
            python().args(["-c", DRIVER]).arg(dir),
            &serde_json::to_vec(&json!([baseline, before, live])).unwrap(),
            Duration::from_secs(15),
        )
        .unwrap();
        let ok = fault == "none";
        assert_eq!(out.status.success(), ok, "{fault} {out:?}");
        if !ok {
            assert!(out.stderr.contains("AssertionError"), "{fault} {out:?}");
        }
        let calls = report(&dir.join("calls"));
        for call in calls[0].as_array().unwrap() {
            assert_eq!(call, &json!([["vm_stat"],{"text":true,"timeout":5}]));
        }
        assert_eq!(calls[1], baseline);
        assert_eq!(calls[2], true);
        let result = report(&dir.join("run-result.json"));
        let r = &result["commands"][0];
        let launched = !matches!(fault, "short" | "missing_budget");
        assert_eq!(r["reaped"], true, "{r}");
        assert_eq!(dir.join("child-started").exists(), launched, "{fault} {r}");
        assert_eq!(r.get("pid").is_some(), launched);
        if launched {
            assert_eq!(
                test_kill_process(Pid::from_raw(r["pid"].as_i64().unwrap() as i32).unwrap()),
                Err(rustix::io::Errno::SRCH)
            );
        }
        assert_eq!(r["before"]["vm_bytes"], before);
        assert_eq!(
            r["status"],
            if ok {
                "completed_expected_outcome"
            } else {
                "failed_or_interrupted"
            }
        );
        if fault.starts_with("live") {
            assert_eq!(r["memory_guard"]["status"], "failed");
            assert_eq!(r["live_memory_samples"].as_array().unwrap().len(), 1);
            let mut s = r["live_memory_samples"][0].clone();
            let epoch = s.as_object_mut().unwrap().remove("epoch").unwrap();
            assert!(epoch.is_f64() && epoch.as_f64().unwrap() > 0.);
            assert_eq!(s, live);
        }
        if fault == "after_swap" {
            assert_eq!(r["maximum_live_swapout_bytes"], 1);
            assert!(r["error"].as_str().unwrap().contains("Swapouts changed"));
        }
        if fault == "after_swapin" {
            assert_eq!(r["maximum_live_swapin_bytes"], (256 << 20) + 1);
            assert!(r["error"].as_str().unwrap().contains("swapin limit"));
        }
        assert_eq!(
            report(&dir.join("system-samples.json"))["sampler_joined"],
            true
        );
    }
}
