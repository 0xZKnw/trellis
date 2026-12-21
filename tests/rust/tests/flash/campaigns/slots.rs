use super::*;
const SOURCE: &str =
    "docs/measurements/flash-next-ssd-impl/opt-46-slot-nt2/speed-final/speed-supervisor.txt";
const PEAK: u64 = 8 << 30;

fn item(mode: &str) -> Value {
    json!({"stage":0,"mode":mode,"prompt":"MAIN","label":"H","engine":"/engine","model":"/model","binary_sha256":"1".repeat(64),"cache_gib":3})
}
fn sample(item: &Value, tps: f64) -> Value {
    let mut report = data(item, tps);
    report["repeats"] = json!(2);
    // Historical baseline rows still include the counters, which must be
    // ignored outside MTP. Only the MTP report carries them into qualification.
    let mut stats = stats("mtp", tps);
    stats["memory"]["process_lifetime_peak_bytes"] = json!(PEAK);
    report["warmup"][0]["stats"] = stats.clone();
    report["runs"][0]["stats"] = stats;
    let mut last = report["runs"][0].clone();
    last["repeat"] = json!(2);
    report["runs"].as_array_mut().unwrap().push(last);
    report
}

#[test]
fn check_report() {
    let mut args = vec![];
    for mode in ["baseline", "mtp"] {
        let item = item(mode);
        args.push(json!([sample(&item,10.),item,{"text":"known prefix"}]));
    }
    let base = args[1].clone();
    for (ptr, value) in [
        ("/0/status", json!("incomplete")),
        ("/0/runs", json!([])),
        ("/0/warmup", json!([])),
        ("/0/runs/1/repeat", json!(1)),
        ("/0/runs/0/token_hash", json!("foo")),
        ("/0/runs/1/text", json!(format!("{TEXT} divergence"))),
        ("/2/text", json!("")),
        ("/0/binary_sha256", json!("2".repeat(64))),
        ("/0/engine", json!("/wrong")),
        ("/0/model", json!("/wrong")),
        (
            "/0/runs/0/stats/memory/process_lifetime_peak_bytes",
            json!((10u64 << 30) + 1),
        ),
        ("/0/runs/0/stats/decode_tps", json!("__NONFINITE_NAN__")),
        ("/0/runs/0/stats/decode_seconds", json!(1.)),
        ("/0/runs/1/stats/mtp_accepted_tokens", json!(56)),
    ] {
        args.push(change(&base, ptr, value));
    }
    for (path, tps) in [("/0/runs/1/stats", 10.6), ("/0/warmup/0/stats", 7.)] {
        let mut bad = base.clone();
        let s = bad.pointer_mut(path).unwrap();
        s["decode_tps"] = json!(tps);
        s["decode_seconds"] = json!(127. / tps);
        args.push(bad);
    }
    let rows = call_batch(SOURCE, "check_report", &args, true);
    for (i, r) in rows[..2].iter().enumerate() {
        let result = &r["ok"];
        assert_eq!(result["peak_bytes"], PEAK);
        assert_eq!(result["tps"].as_f64(), Some(10.));
        assert_eq!(
            result.get("mtp_counts"),
            Some(&if i == 0 {
                Value::Null
            } else {
                json!([70, 57, 70])
            })
        );
    }
    for row in &rows[2..] {
        assert!(matches!(
            row["error"].as_str(),
            Some("AssertionError" | "ValueError")
        ));
    }
}

fn cells(stages: usize) -> Vec<Value> {
    let mut rows = Vec::new();
    for stage in 0..stages {
        for mode in ["baseline", "mtp"] {
            for prompt in ["MAIN", "HOLD"] {
                for label in ["H", "C"] {
                    rows.push(json!({"stage":stage,"mode":mode,"prompt":prompt,"label":label,"status":"validated","swapouts_bytes":0,
                        "tps":if label=="C"{10.3}else{10.},"peak_bytes":PEAK,"token_hash":HASH,"text":prompt,
                        "mtp_counts":if mode=="mtp"{json!([70,57,70])}else{Value::Null}}));
                }
            }
        }
    }
    rows
}
#[test]
fn qualification() {
    let mut args = Vec::new();
    for stages in [1, 2] {
        let mut data = cells(stages);
        let max = PEAK + (256 << 20);
        for r in &mut data {
            if r["label"] == "C" {
                r["peak_bytes"] = json!(max);
            }
        }
        args.push(json!([data, stages]));
        data.last_mut().unwrap()["peak_bytes"] = json!(max + 1);
        args.push(json!([data, stages]));
    }
    for fault in ["no_gain", "confirmation_drift", "control_drift"] {
        let mut data = cells(2);
        for r in &mut data[8..] {
            if r["label"] == "C" {
                r["tps"] = json!(if fault == "no_gain" { 10. } else { 10.7 });
            }
            if fault == "control_drift" {
                r["tps"] = json!(r["tps"].as_f64().unwrap() * 1.06);
            }
        }
        args.push(json!([data, 2]));
    }
    let cells = cells(2);
    args.extend([json!([[], 2]), json!([[], 0]), json!([cells[..15], 2])]);
    let base = json!([cells, 2]);
    for (ptr, v) in [
        ("/0/15", cells[0].clone()),
        ("/0/15/status", json!("running")),
        ("/0/15/swapouts_bytes", json!(16384)),
        ("/0/15/tps", json!("__NONFINITE_NAN__")),
        ("/0/15/peak_bytes", json!(true)),
        ("/0/15/text", json!("diverged")),
        ("/0/15/mtp_counts", json!([70, 56, 70])),
    ] {
        args.push(change(&base, ptr, v));
    }
    let rows = calls(SOURCE, "qualification", &args);
    for (i, r) in rows[..7].iter().enumerate() {
        assert_eq!(r["ok"]["eligible"], matches!(i, 0 | 2));
        assert_eq!(
            r["ok"]["pairs"].as_array().unwrap().len(),
            if i < 2 { 4 } else { 8 }
        );
    }
    rejected(&rows[7..], "AssertionError");
}

fn setup(dir: &Path, fault: &str) {
    let done = json!({"status":"completed_expected_outcome","reaped":true,"swapouts_bytes":0});
    save(
        dir,
        "quality-plan-result.json",
        json!({"status":"completed_expected_outcomes_not_speed","commands":vec![done.clone();13]}),
    );
    save(
        dir,
        "oracle.json",
        json!({"runs":[{"text":"known prefix"}]}),
    );
    let pinned = dir.join("source");
    fs::write(&pinned, "pinned").unwrap();
    save(
        dir,
        "speed-identity.json",
        json!({(pinned.to_str().unwrap()):format!("{:x}",Sha256::digest("pinned"))}),
    );
    let mut matrix = Vec::new();
    for row in cells(2) {
        let mode = row["mode"].as_str().unwrap();
        let mut entry = item(mode);
        for k in ["stage", "prompt", "label"] {
            entry[k] = row[k].clone();
        }
        let name = format!(
            "{}-{mode}-{}-{}",
            row["stage"],
            row["prompt"].as_str().unwrap(),
            row["label"].as_str().unwrap()
        );
        entry["plan"] = json!(format!("{name}.json"));
        entry["report"] = json!(format!("{name}/report.json"));
        entry["oracle64"] = json!(dir.join("oracle.json"));
        let mut r = sample(
            &entry,
            if row["label"] == "C" && fault != "reject" {
                10.3
            } else {
                10.
            },
        );
        if fault == "diverge" && row["label"] == "C" {
            for ptr in ["/warmup/0", "/runs/0", "/runs/1"] {
                r.pointer_mut(ptr).unwrap()["text"] = json!(format!("{TEXT} changed"));
            }
        }
        if fault == "partial" {
            r["status"] = json!("incomplete");
        }
        if fault != "missing" {
            fs::create_dir(dir.join(&name)).unwrap();
            save(dir, &format!("{name}/report.json"), r);
        }
        save(
            dir,
            &format!("{name}-result.json"),
            json!({"commands":[done]}),
        );
        matrix.push(entry);
    }
    save(dir, "speed-matrix.json", json!(matrix));
}

#[test]
fn stages() {
    let script = r#"
import os,runpy,sys,json
from pathlib import Path
repo=Path.cwd()
main=runpy.run_path(sys.argv[1])['main']
root=Path(sys.argv[2])
os.chdir(root)
main.__globals__['__file__']=str(root/'speed-supervisor.txt')
original=runpy.run_path
calls=[]
def supervise(path):
    calls.append(path.name)
    if sys.argv[3]=='timeout': raise TimeoutError('bounded child failed')
runpy.run_path=lambda p:{'main':supervise} if str(p).endswith('run-supervisor.txt') else original(str(repo/p))
for stage in json.load(sys.stdin):
    try: main(stage)
    except Exception as e: error=[type(e).__name__,str(e)]
    else: error=None
    print('result:'+json.dumps([error,calls]))
"#;
    for fault in ["timeout", "gain", "reject", "diverge", "missing", "partial"] {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        setup(dir, fault);
        let args = if matches!(fault, "gain" | "reject") {
            json!([0, 1])
        } else {
            json!([0])
        };
        let invoke = |args: &Value| {
            let out = execute(
                python().args(["-c", script, SOURCE]).arg(dir).arg(fault),
                args.to_string().as_bytes(),
                Duration::from_secs(12),
            )
            .unwrap();
            assert!(out.status.success(), "{out:?}");
            let rows: Vec<Value> = out
                .stdout
                .lines()
                .filter_map(|s| s.strip_prefix("result:"))
                .map(|s| serde_json::from_str(s).unwrap())
                .collect();
            assert_eq!(rows.len(), args.as_array().unwrap().len());
            rows
        };
        let rows = invoke(&args);
        let path = dir.join("speed-result-0.json");
        let first = report(&path);
        assert_eq!(first["confirmed_gain"], false);
        let count = rows[0][1].as_array().unwrap().len();
        match fault {
            "gain" | "reject" => {
                assert!(rows[0][0].is_null());
                assert_eq!(count, 8);
                if fault == "gain" {
                    assert_eq!(first["status"], "screen_eligible");
                    assert!(rows[1][0].is_null());
                    let final_run = report(&dir.join("speed-result-1.json"));
                    assert_eq!(final_run["status"], "validated_gain");
                    assert_eq!(final_run["confirmed_gain"], true);
                    assert_eq!(rows[1][1].as_array().unwrap().len(), 16);
                } else {
                    assert_eq!(first["status"], "rejected_screen");
                    assert_eq!(rows[1][0][0], "AssertionError");
                    assert_eq!(rows[1][1].as_array().unwrap().len(), 8);
                }
            }
            _ => {
                assert_eq!(first["status"], "failed_or_interrupted");
                assert_eq!(
                    rows[0][0][0],
                    match fault {
                        "timeout" => "TimeoutError",
                        "missing" => "FileNotFoundError",
                        _ => "AssertionError",
                    }
                );
                assert_eq!(count, if fault == "diverge" { 2 } else { 1 });
            }
        }
        let before = fs::read(&path).unwrap();
        let repeat = invoke(&json!([0]));
        assert!(
            repeat[0][0][0] == "AssertionError"
                && repeat[0][0][1].as_str().unwrap().contains("overwrite")
        );
        assert_eq!(fs::read(&path).unwrap(), before);
    }
}

#[test]
fn driver() {
    let script = r#"
import sys,runpy,json
from unittest.mock import Mock
original=runpy.run_path
run=Mock()
runpy.run_path=lambda p:{'run':run}
original(sys.argv.pop(1))
print(json.dumps(run.call_args_list,default=str))
"#;
    for mode in ["baseline", "mtp"] {
        let out = run(
            python()
                .args(["-c", script])
                .arg(root().join(SOURCE).with_file_name("bridge-driver.txt"))
                .args(["an engine", "a model", "an output", mode, "MAIN"]),
            10,
        );
        assert!(out.status.success(), "{out:?}");
        assert_eq!(
            serde_json::from_str::<Value>(&out.stdout).unwrap(),
            json!([[["an engine","a model","an output"],{"mtp":mode=="mtp","tokens":128,"repeats":2,"timeout":120,"cache_gib":3,"prompt":"MAIN"}]])
        );
    }
}
