use super::*;
pub(super) mod admission;
mod idle;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

const SCRIPT: &str = "scripts/analyze_flash_process_memory.py";
const QUALIFIED: &str = "observed_process_pressure_within_budget";
const FIELDS: [&str; 9] = [
    "process_id",
    "process_start_abstime",
    "process_footprint_bytes",
    "process_compressed_logical_bytes",
    "process_lifetime_peak_bytes",
    "process_compressed_peak_logical_bytes",
    "process_compressed_lifetime_logical_bytes",
    "process_decompressions",
    "process_ledger_swapins_logical_bytes",
];

fn sample() -> Value {
    let mut m = json!({});
    for (field, v) in FIELDS
        .iter()
        .zip([123u64, 456, 7_800_000_000, 0, 8_000_000_000, 0, 0, 0, 0])
    {
        m[*field] = json!(v);
    }
    m
}
fn checker(first: &Value, last: &Value) -> Value {
    json!({"status":"complete","parity":true,"ready":{"type":"ready","memory":first},
        "events":[{"type":"ready","memory":first},{"type":"error","message":"expected invalid-mode error"},
        {"type":"complete","request_id":"0","stats":{"memory":last}}]})
}

// Keep non-JSON numbers and out-of-range integers intact across the boundary.
pub(super) fn batch(script: &str, cases: &[Value]) -> Vec<Value> {
    let data = serde_json::to_string(cases)
        .unwrap()
        .replace("\"__NAN__\"", "NaN")
        .replace("\"__INF__\"", "Infinity")
        .replace("\"__U64_PLUS_ONE__\"", "18446744073709551616");
    let out = execute(
        python().args(["-c", script]),
        data.as_bytes(),
        Duration::from_secs(15),
    )
    .unwrap();
    assert!(out.status.success(), "{out:?}");
    let rows: Vec<Value> = out
        .stdout
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert!(!cases.is_empty());
    assert_eq!(rows.len(), cases.len());
    rows
}

fn analyze(cases: &[(Value, &str)]) -> Vec<Value> {
    let docs: Vec<_> = cases.iter().map(|(doc, _)| doc.clone()).collect();
    let rows = batch(
        r#"
import json,sys,copy
from scripts.analyze_flash_process_memory import analyze,AnalysisError
for doc in json.load(sys.stdin):
    original=copy.deepcopy(doc)
    try: result=[None,analyze(doc)]
    except AnalysisError as e: result=[str(e),e.report]
    print(json.dumps([doc==original,*result],allow_nan=False))
"#,
        &docs,
    );
    rows.into_iter()
        .zip(cases)
        .enumerate()
        .map(|(i, (mut row, (_, message)))| {
            assert_eq!(row[0], true);
            let r = row[2].take();
            if *message == "ok" {
                assert!(row[1].is_null(), "{i} {row}");
                assert_eq!(r["status"], "complete");
                assert_eq!(r["qualification"], QUALIFIED);
                assert!(r.get("parity").is_none());
            } else {
                assert!(
                    row[1].as_str().is_some_and(|s| s.contains(message)),
                    "{i} {message} {row}"
                );
                assert_eq!(r["status"], "failed");
                assert_eq!(r.get("qualification"), Some(&Value::Null));
            }
            r
        })
        .collect()
}

#[test]
fn counter_types() {
    let bounds: Vec<_> = (0..=64)
        .map(|bits| json!([((1u128 << bits) - 1) as u64]))
        .collect();
    for (r, value) in calls(SCRIPT, "u64", &bounds).iter().zip(&bounds) {
        assert_eq!(r["ok"], value[0]);
    }
    let mut cases = Vec::new();
    for field in FIELDS {
        for value in json!([
            null,
            true,
            false,
            -1,
            "__U64_PLUS_ONE__",
            0.0,
            "0",
            [],
            {},
            "__NAN__",
            "__INF__",
            "missing"
        ])
        .as_array()
        .unwrap()
        {
            let mut last = sample();
            if value == "missing" {
                last.as_object_mut().unwrap().remove(field);
            } else {
                last[field] = value.clone();
            }
            cases.push((checker(&sample(), &last), field));
        }
    }
    assert_eq!(cases.len(), 108);
    for (r, (_, field)) in analyze(&cases).iter().zip(cases) {
        assert_eq!(r["samples"].as_array().unwrap().len(), 2);
        let s = &r["samples"][1];
        assert_eq!(s["memory"].get(field), Some(&Value::Null));
        assert_eq!(s.get("deltas_since_ready"), Some(&Value::Null));
        assert_eq!(r.get("final_deltas_since_ready"), Some(&Value::Null));
    }
}

#[test]
fn deltas_and_qualification() {
    let set = |updates: &[(usize, u64)]| {
        let mut m = sample();
        for &(i, n) in updates {
            m[FIELDS[i]] = json!(n);
        }
        m
    };
    let first = set(&[(3, 10), (5, 10)]);
    let second = set(&[(2, 7_700_000_000), (5, 10), (6, 20), (7, 4)]);
    let last = set(&[(2, 7_700_000_000), (5, 10), (6, 25), (7, 5)]);
    let mut doc = checker(&first, &second);
    doc["events"]
        .as_array_mut()
        .unwrap()
        .push(json!({"type":"complete","request_id":"1","stats":{"memory":last}}));
    doc["global_vm"] = json!({"Swapouts":9876543210u64});
    let bench = json!({"status":"validated","reaped":true,"reader_joined":true,"runtime":{"memory":sample()},
        "warmup":[{"stats":{"memory":set(&[(7,1)])}}],"runs":[{"stats":{"memory":set(&[(7,2)])}},{"stats":{"memory":set(&[(7,3)])}}]});
    let zero = set(&[(0, 1), (1, 1), (2, 0), (4, 0)]);
    let large = set(&[
        (0, u64::MAX),
        (1, u64::MAX),
        (6, u64::MAX),
        (7, 2147483646),
        (8, u64::MAX),
    ]);
    let mut cases = vec![
        (doc.clone(), "ok"),
        (bench.clone(), "ok"),
        (checker(&zero, &zero), "ok"),
        (checker(&large, &large), "ok"),
    ];
    let mut altered = bench.clone();
    altered["runs"][0]["stats"]["memory"][FIELDS[1]] = json!(457);
    cases.push((altered, "identity changed"));
    doc["events"][2]["stats"] = Value::Null;
    cases.push((doc, "missing memory"));
    let mut event = checker(&sample(), &sample());
    event["events"]
        .as_array_mut()
        .unwrap()
        .insert(2, Value::Null);
    cases.push((event, "invalid event at 2"));
    for field in ["warmup", "runs"] {
        let mut empty = bench.clone();
        empty[field] = json!([]);
        cases.push((empty, "nonempty"));
    }
    for v in [
        Value::Null,
        json!([]),
        json!({}),
        json!({"status":"complete","events":[]}),
        json!({"status":"complete","ready":{"memory":sample()},"events":[]}),
    ] {
        cases.push((v, ""));
    }
    for i in [0, 1] {
        cases.push((checker(&sample(), &set(&[(i, 999)])), "identity changed"));
        cases.push((checker(&set(&[(i, 0)]), &sample()), "nonpositive"));
    }
    for i in 4..9 {
        let n = if i == 4 { 8_000_000_000 } else { 10 };
        cases.push((checker(&set(&[(i, n)]), &set(&[(i, n - 1)])), "reversed"));
    }
    for change in [&[(4, 1)][..], &[(3, 1), (5, 0)]] {
        cases.push((checker(&set(change), &sample()), "peak below"));
    }
    let rows = analyze(&cases);
    let r = &rows[0];
    assert_eq!(r["samples"].as_array().unwrap().len(), 3);
    for (i, n) in [(2, -100_000_000), (3, -10), (6, 25), (7, 5), (8, 0)] {
        assert_eq!(r["final_deltas_since_ready"][FIELDS[i]], n);
    }
    assert_eq!(r["maxima"][FIELDS[3]], 10);
    assert_eq!(r["startup_already_affected"], false);
    assert_eq!(
        rows[1]["samples"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["label"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["ready", "warmup[0]", "runs[0]", "runs[1]"]
    );
    assert_eq!(rows[1]["final_deltas_since_ready"][FIELDS[7]], 3);
    assert_eq!(rows[2]["startup_already_affected"], false);
    assert_eq!(rows[3]["startup_already_affected"], true);
    assert_eq!(rows[3]["startup_ledger_swapins_logical_bytes"], u64::MAX);
    for i in [6, 8] {
        assert_eq!(rows[3]["final_deltas_since_ready"][FIELDS[i]], 0);
    }
    assert_eq!(rows[5]["samples"].as_array().unwrap().len(), 2);
    assert_eq!(
        rows[5]["samples"][1]["memory"].get(FIELDS[0]),
        Some(&Value::Null)
    );
    assert_eq!(rows[5].get("final_deltas_since_ready"), Some(&Value::Null));
    assert_eq!(rows[6]["samples"].as_array().unwrap().len(), 1);
    let mut cases = Vec::new();
    for n in [2147483647, 2147483648, u64::MAX] {
        cases.push((checker(&set(&[(7, n)]), &sample()), "saturated"));
    }
    let limits = [(4, 12_000_000_000u64), (3, 512 << 20), (5, 512 << 20)];
    for (i, n) in limits {
        for extra in [0, 1] {
            let mut s = set(&[(i, n + extra)]);
            if i == 3 {
                s[FIELDS[5]] = json!(n + extra);
            }
            cases.push((
                checker(&s, &s),
                if extra == 0 { "ok" } else { "exceeds budget" },
            ));
        }
    }
    for (i, start, end, err) in [
        (6, 7 << 30, 8 << 30, "lifetime delta exceeds"),
        (8, 17, 17, "logical swapin delta exceeds"),
    ] {
        for extra in [0, 1] {
            cases.push((
                checker(&set(&[(i, start)]), &set(&[(i, end + extra)])),
                if extra == 0 { "ok" } else { err },
            ));
        }
    }
    cases.push((
        checker(
            &set(&[(3, 3_900_000_000), (5, 3_983_000_000), (6, 5_000_000_000)]),
            &set(&[(5, 3_983_000_000), (6, 7_384_000_000)]),
        ),
        "exceeds budget",
    ));
    let rows = analyze(&cases);
    for r in &rows[..3] {
        assert_eq!(
            r["samples"][0].get("deltas_since_ready"),
            Some(&Value::Null)
        );
    }
    for (idx, (i, n)) in limits.into_iter().enumerate() {
        assert_eq!(rows[3 + idx * 2]["maxima"][FIELDS[i]], n);
        assert_eq!(rows[4 + idx * 2]["samples"][0]["memory"][FIELDS[i]], n + 1);
    }
    assert_eq!(rows[9]["final_deltas_since_ready"][FIELDS[6]], 1 << 30);
    assert_eq!(
        rows[10]["final_deltas_since_ready"][FIELDS[6]],
        (1 << 30) + 1
    );
    assert_eq!(rows[11]["startup_already_affected"], true);
    assert_eq!(rows[12]["final_deltas_since_ready"][FIELDS[8]], 1);
    let r = &rows[13];
    assert_eq!(r["samples"].as_array().unwrap().len(), 2);
    assert_eq!(r["maxima"][FIELDS[5]], 3_983_000_000u64);
    assert_eq!(r["final_deltas_since_ready"][FIELDS[6]], 2_384_000_000u64);
    assert_eq!(r["final_deltas_since_ready"][FIELDS[8]], 0);
    assert_eq!(
        r["budget_violations"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["metric"].as_str().unwrap())
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([FIELDS[3], FIELDS[5], "compressed_lifetime_delta_bytes"])
    );
}

#[test]
fn incomplete_sources() {
    let changes = json!([{"status":"failed"},{"status":"running"},{"status":"incomplete"},{"parity":false},{"parity":null},{"parity":1},{"reaped":false},{"reaped":null},{"reaped":1},{"reader_joined":false},{"sampler_joined":false},{"active_request":{"status":"running"}}]);
    let cases: Vec<_> = changes
        .as_array()
        .unwrap()
        .iter()
        .map(|v| {
            let mut doc = checker(&sample(), &sample());
            doc.as_object_mut()
                .unwrap()
                .extend(v.as_object().unwrap().clone());
            (doc, "source")
        })
        .collect();
    for r in analyze(&cases) {
        assert_eq!(r["samples"].as_array().unwrap().len(), 2);
        assert_eq!(r["final_deltas_since_ready"][FIELDS[8]], 0);
    }
}

#[test]
fn analysis_cli() {
    for fault in ["ok", "json", "incomplete", "counter", "missing_input"] {
        let tmp = tempdir().unwrap();
        let source = tmp.path().join("input");
        let path = tmp.path().join("output");
        let mut doc = checker(&sample(), &sample());
        if fault == "incomplete" {
            doc["status"] = json!("failed");
        }
        if fault == "counter" {
            doc["events"][2]["stats"]["memory"][FIELDS[3]] = Value::Null;
        }
        if fault != "missing_input" {
            fs::write(
                &source,
                if fault == "json" {
                    "not JSON".into()
                } else {
                    doc.to_string()
                },
            )
            .unwrap();
        }
        let cli = || run(python().arg(SCRIPT).arg(&source).arg(&path), 5);
        let out = cli();
        let r = report(&path);
        assert_eq!(out.status.success(), fault == "ok", "{out:?}");
        if fault == "ok" {
            assert_eq!(r["status"], "complete");
            assert_eq!(r["qualification"], QUALIFIED);
            assert_eq!(
                r["source_sha256"],
                format!("{:x}", Sha256::digest(fs::read(source.clone()).unwrap()))
            );
        } else {
            assert_eq!(r["status"], "failed");
            assert_eq!(r.get("qualification"), Some(&Value::Null));
            assert!(!r["error"].as_str().unwrap().is_empty());
            if fault == "counter" {
                assert_eq!(r["samples"][1]["memory"].get(FIELDS[3]), Some(&Value::Null));
            }
            if fault == "incomplete" {
                assert_eq!(r["samples"].as_array().unwrap().len(), 2);
            }
        }
        let saved = fs::read(&path).unwrap();
        assert!(!cli().status.success());
        assert_eq!(fs::read(&path).unwrap(), saved);
    }
}

#[test]
fn interrupted_fifo() {
    struct Owned(std::process::Child);
    impl Drop for Owned {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    for signal in [Signal::TERM, Signal::KILL] {
        let tmp = tempdir().unwrap();
        let source = tmp.path().join("blocked");
        let path = tmp.path().join("output");
        assert!(run(Command::new("mkfifo").arg(&source), 5).status.success());
        let mut child = Owned(
            python()
                .arg(SCRIPT)
                .arg(source)
                .arg(&path)
                .stderr(std::process::Stdio::null())
                .spawn()
                .unwrap(),
        );
        for phase in ["initialized", "exited"] {
            let start = Instant::now();
            loop {
                assert!(start.elapsed() < Duration::from_secs(3), "{phase}");
                let status = child.0.try_wait().unwrap();
                if phase == "initialized" {
                    assert!(status.is_none());
                    if fs::read(&path)
                        .ok()
                        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                        .is_some_and(|r| r["error"] == "analysis did not finish")
                    {
                        rustix::process::kill_process(
                            Pid::from_raw(child.0.id() as i32).unwrap(),
                            signal,
                        )
                        .unwrap();
                        break;
                    }
                } else if let Some(s) = status {
                    assert!(!s.success());
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
        }
        let r = report(&path);
        assert_eq!(r["status"], "failed");
        for k in ["qualification", "source_sha256"] {
            assert_eq!(r.get(k), Some(&Value::Null));
        }
        if signal == Signal::TERM {
            assert!(r["error"].as_str().unwrap().contains("InterruptedError"));
        } else {
            assert_eq!(r["error"], "analysis did not finish");
        }
    }
}

#[test]
fn vm_units() {
    let mut args = Vec::new();
    let keys = [
        "Pages free",
        "File-backed pages",
        "Pages occupied by compressor",
        "Swapins",
        "Swapouts",
    ];
    for size in [4096, 16384, 65536] {
        let mut raw = format!("Mach Virtual Memory Statistics: (page size of {size} bytes)");
        for (i, key) in keys.iter().enumerate() {
            raw.push_str(&format!("\n{key}: {i}."));
        }
        args.extend(
            [
                raw.clone(),
                String::new(),
                raw.replacen(&size.to_string(), "0", 1),
                raw.replace("Swapins:", "Wrong:"),
                format!("{raw}\nSwapins: 3."),
                raw.replace("Swapins: 3.", "Swapins: -3."),
                raw.replace("Swapins: 3.", "Swapins: nan."),
            ]
            .map(|s| json!([s])),
        );
    }
    for (idx, r) in calls("benchmarks/benchmark_flash_memory.py", "parse_vm", &args)
        .iter()
        .enumerate()
    {
        if idx % 7 == 0 {
            assert_eq!(r["ok"].as_object().unwrap().len(), 5);
            for (i, key) in keys.iter().enumerate() {
                assert_eq!(r["ok"][key], i * [4096, 16384, 65536][idx / 7]);
            }
        } else {
            assert_eq!(r["error"], "ValueError");
        }
    }
    let cases = json!([{"tokens":1},{"timeout":0},{"timeout":"__NAN__"},{"cache_gib":0.5},{"cache_gib":13},{"cache_gib":"__INF__"}]);
    for r in batch(
        r#"
import json,sys,tempfile
from pathlib import Path
from benchmarks.benchmark_flash_memory import run
with tempfile.TemporaryDirectory() as d:
    for kw in json.load(sys.stdin):
        try: run(Path(d),Path(d),Path(d),**kw)
        except ValueError: print('true')
"#,
        cases.as_array().unwrap(),
    ) {
        assert_eq!(r, true);
    }
}

#[test]
fn ram_campaign() {
    let script = r#"
import sys,os
from pathlib import Path
from benchmarks import benchmark_flash_memory as b
os.chdir(sys.argv[1])
n=0
def sample():
    global n
    n+=1
    if n==3 and sys.argv[2]=='interrupt': raise KeyboardInterrupt
    return {'bytes':{} if n>1 and sys.argv[2]=='sample' else dict.fromkeys(b.VM_KEYS,0)}
b.run(Path(os.environ['MLXL3_FIXTURE']),Path.cwd(),Path('results'),tokens=2,timeout=float(sys.argv[3]),sample=sample)
"#;
    prepare_fixture();
    for fault in [
        "ok",
        "silent",
        "crash",
        "invalid",
        "mode",
        "short",
        "empty",
        "drift",
        "memory",
        "identity",
        "sample",
        "interrupt",
        "exit",
    ] {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        let out = run(
            python()
                .env("FIXTURE_MODE", "memory")
                .env("FIXTURE_FAULT", fault)
                .args(["-c", script])
                .arg(dir)
                .args([fault, if fault == "ok" { "2" } else { "0.3" }]),
            10,
        );
        let r = report(&dir.join("results/report.json"));
        let ok = fault == "ok";
        assert_eq!(out.status.success(), ok, "{fault} {out:?}");
        assert_eq!(r["parity"], ok);
        assert_eq!(r["reaped"], true);
        assert_eq!(r["status"], if ok { "validated" } else { "failed" });
        if ok {
            assert_eq!(r["runs"].as_array().unwrap().len(), 4);
            assert!(r["samples"].as_array().unwrap().len() >= 6);
        } else {
            let expected = match fault {
                "silent" => "TimeoutError:",
                "crash" | "invalid" | "exit" => "RuntimeError:",
                "interrupt" => "KeyboardInterrupt:",
                _ => "ValueError:",
            };
            assert!(
                r["error"].as_str().unwrap().starts_with(expected),
                "{fault} {r}"
            );
        }
        check_pids(dir, "engine", 1);
    }
}
