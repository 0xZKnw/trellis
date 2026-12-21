use super::*;
mod slots;
use sha2::{Digest, Sha256};

const LARGE: &str = "docs/measurements/flash-next-ssd-impl/opt-50-larger-cache/bench.txt";
const HYBRID: &str = "docs/measurements/flash-next-ssd-impl/opt-56-hybrid-hot/bench.py";
const LIMIT: u64 = 12_000_000_000;
const HASH: &str = "1234567890abcdef";
const TEXT: &str = "known prefix continued";

fn banks(slots: usize) -> String {
    (1..=48)
        .map(|i| format!("Flash Next: loading layer {i}/48, {slots} exact expert slots"))
        .collect::<Vec<_>>()
        .join("\n")
}
fn stats(mode: &str, tps: f64) -> Value {
    let active = mode == "mtp";
    json!({"generated_tokens":128,"decode_tokens":127,"decode_tps":tps,"decode_seconds":127./tps,"ttft_seconds":1.,"prefill_tps":1.,
        "memory":{"process_lifetime_peak_bytes":LIMIT},"mtp_proposed_tokens":active.then_some(70),"mtp_accepted_tokens":active.then_some(57),"mtp_blocks":active.then_some(70)})
}
fn golden() -> Value {
    json!({"token_hash":HASH,"cache_context":TEXT})
}
fn data(item: &Value, tps: f64) -> Value {
    let row = |repeat: usize| json!({"repeat":repeat,"mode":item["mode"],"prompt":item["prompt"],"token_hash":HASH,"text":TEXT,"stats":stats(item["mode"].as_str().unwrap(),tps)});
    json!({"status":"validated","tokens":128,"repeats":1,"expert_cache_gib":item["cache_gib"],"warmup":[row(0)],"runs":[row(1)],
        "engine":item["engine"],"model":item["model"],"binary_sha256":item["binary_sha256"]})
}
#[test]
fn report_limits() {
    let mut args = Vec::new();
    for mode in ["baseline", "mtp"] {
        let item = json!({"engine":"/engine","model":"/model","binary_sha256":"1".repeat(64),"cache_gib":6,"mode":mode,"prompt":"MAIN","label":"C","index":1});
        args.push(json!([data(&item, 10.), item, banks(107), golden()]));
    }
    let base = args[1].clone();
    for (ptr, v) in [
        ("/0/status", json!("incomplete")),
        ("/0/runs", json!([])),
        ("/0/repeats", json!(2)),
        ("/0/expert_cache_gib", json!(3)),
        ("/0/engine", json!("wrong")),
        ("/0/binary_sha256", json!("wrong")),
        ("/0/warmup/0/token_hash", json!("wrong")),
        ("/0/runs/0/text", json!(format!("{TEXT}wrong"))),
        (
            "/0/runs/0/stats/memory/process_lifetime_peak_bytes",
            json!(LIMIT + 1),
        ),
        ("/0/runs/0/stats/decode_tps", json!("__NONFINITE_NAN__")),
        ("/0/runs/0/stats/decode_seconds", json!(1.)),
        ("/0/warmup/0/stats", stats("mtp", 7.)),
        ("/0/runs/0/stats/mtp_accepted_tokens", json!(56)),
        ("/2", json!(banks(89))),
        ("/2", json!(banks(107).split_once('\n').unwrap().1)),
    ] {
        args.push(change(&base, ptr, v));
    }
    let rows = call_batch(LARGE, "check_report", &args, true);
    for row in &rows[..2] {
        assert_eq!(row["ok"]["peak_bytes"], LIMIT);
        assert_eq!(row["ok"]["tps"].as_f64(), Some(10.));
    }
    for r in &rows[2..] {
        assert!(
            matches!(r["error"].as_str(), Some("AssertionError" | "ValueError")),
            "{r}"
        );
    }
    let rows = calls(
        LARGE,
        "native_footprint",
        &[
            json!([format!(" {LIMIT}  peak memory footprint\n")]),
            json!([""]),
            json!(["0 peak memory footprint"]),
            json!([format!("{} peak memory footprint", LIMIT + 1)]),
            json!(["1 peak memory footprint\n2 peak memory footprint"]),
        ],
    );
    assert_eq!(rows[0]["ok"], LIMIT);
    rejected(&rows[1..], "AssertionError");
}

fn records(mode: &str, hybrid: bool) -> Vec<Value> {
    let mut rows = Vec::new();
    for prompt in ["MAIN", "HOLD"] {
        for (i, label) in ["H", "C", "C", "H"].iter().enumerate() {
            let candidate = *label == "C";
            let mut row = json!({"mode":mode,"prompt":prompt,"index":i,"label":label,"status":"validated","swapouts_bytes":0,"peak_bytes":LIMIT,
                "tps":if !candidate{10.}else if hybrid{10.2}else{10.3},"cache_gib":if !hybrid && candidate{6}else{3},"token_hash":HASH,"text":TEXT,
                "mtp_counts":if mode=="mtp"{json!([70,57,70])}else{json!([null,null,null])}});
            if hybrid {
                row["engine"] = json!(format!("/{label}"));
                row["gpu_hot"] = json!(usize::from(candidate));
                row["binary_sha256"] = json!(if candidate { "b" } else { "a" }.repeat(64));
            }
            rows.push(row);
        }
    }
    rows
}

#[test]
fn paired_gains() {
    for (script, mode) in [(LARGE, "baseline"), (HYBRID, "baseline"), (HYBRID, "mtp")] {
        let hybrid = script == HYBRID;
        let matrix = records(mode, hybrid);
        let base = json!([matrix, mode]);
        let mut bad = base.clone();
        if hybrid {
            bad[0][1]["tps"] = json!(10.);
        } else {
            for row in bad[0].as_array_mut().unwrap() {
                if row["label"] == "C" {
                    row["tps"] = json!(9.9);
                }
            }
        }
        let mut args = vec![
            base.clone(),
            bad,
            if hybrid {
                change(&base, "/0/0/tps", json!(9.4))
            } else {
                change(&base, "/0/3/tps", json!(10.6))
            },
            change(
                &base,
                "/0/1/tps",
                if hybrid { json!(10.6) } else { json!(11.) },
            ),
            change(&base, "/0", json!([])),
            change(&base, "/0", json!(matrix[..7])),
            change(&base, "/0/7", matrix[0].clone()),
        ];
        let index = if hybrid { 1 } else { 7 };
        for (key, value) in [
            ("swapouts_bytes", json!(if hybrid { 16384 } else { 1 })),
            ("peak_bytes", json!(LIMIT + 1)),
            ("tps", json!("__NONFINITE_NAN__")),
            ("tps", json!(0)),
            ("token_hash", json!("wrong")),
            ("text", json!(format!("{TEXT}wrong"))),
            (
                "mtp_counts",
                if mode == "mtp" {
                    json!([70, 58, 70])
                } else {
                    json!([1, 0, 1])
                },
            ),
            (
                "mode",
                if mode == "mtp" {
                    json!("baseline")
                } else {
                    json!("mtp")
                },
            ),
        ] {
            args.push(change(&base, &format!("/0/{index}/{key}"), value));
        }
        if hybrid {
            args.extend([
                change(&base, "/0/1/gpu_hot", json!(0)),
                change(&base, "/0/1/gpu_hot", json!(true)),
                change(&base, "/0/1/cache_gib", json!(6)),
                change(
                    &base,
                    "/0/1/binary_sha256",
                    matrix[0]["binary_sha256"].clone(),
                ),
            ]);
        } else {
            args.push(change(&base, "/0/5/cache_gib", json!(5)));
        }
        let rows = calls(script, "qualify", &args);
        for (i, status) in [
            "validated_gain",
            "rejected_gain",
            "inconclusive_drift",
            "inconclusive_drift",
        ]
        .iter()
        .enumerate()
        {
            assert_eq!(rows[i]["ok"]["status"], *status);
            assert_eq!(rows[i]["ok"]["confirmed_gain"], i == 0);
        }
        rejected(&rows[4..], "AssertionError");
    }
}

fn save(dir: &Path, name: &str, v: Value) {
    fs::write(dir.join(name), v.to_string()).unwrap();
}

fn setup(dir: &Path, mode: &str, fault: &str) {
    let mut identity = json!({});
    for label in ["H", "C"] {
        let engine = dir.join(label);
        fs::write(&engine, label).unwrap();
        identity[engine.to_str().unwrap()] = json!(format!("{:x}", Sha256::digest(label)));
    }
    let mut matrix = Vec::new();
    for row in records(mode, true) {
        let mut item = json!({});
        for key in ["mode", "prompt", "index", "label", "gpu_hot", "cache_gib"] {
            item[key] = row[key].clone();
        }
        let label = row["label"].as_str().unwrap();
        let name = format!("{}-{}", row["prompt"].as_str().unwrap(), row["index"]);
        let dest = dir.join(&name);
        fs::create_dir(&dest).unwrap();
        let engine = dir.join(label);
        item["engine"] = json!(engine);
        item["binary_sha256"] = identity[engine.to_str().unwrap()].clone();
        item["model"] = json!("/model");
        item["golden"] = json!(dir.join("golden.json"));
        item["plan"] = json!(dest.join("run.json"));
        item["report"] = json!(dest.join("report.json"));
        let mut plan = json!([{"name":name,"env":{"MLXL3_SSD_GPU_HOT":row["gpu_hot"].to_string()},
            "command":["python",root().join(HYBRID),"generate",engine,"/model",dest,mode,row["prompt"],item["golden"]]}]);
        if matrix.is_empty() {
            match fault {
                "flag" => plan[0]["env"]["MLXL3_SSD_GPU_HOT"] = json!("1"),
                "command" => plan[0]["command"][5] = json!("/wrong-report-directory"),
                "reportpath" => item["report"] = json!(dir.join("wrong.json")),
                _ => (),
            }
        }
        save(&dest, "run.json", plan);
        let mut process = json!({"status":"completed_expected_outcome","reaped":fault!="unreaped","swapouts_bytes":if fault=="swap"{16384}else{0}});
        if fault == "timeout" {
            process["status"] = json!("failed_or_interrupted");
            process["exit_code"] = json!(124);
        }
        save(&dest, "process.json", json!({"commands":[process]}));
        if fault != "timeout" {
            let mut r = data(&item, row["tps"].as_f64().unwrap());
            if fault == "empty_report" {
                r["runs"] = json!([]);
            }
            if fault == "divergence" {
                r["runs"][0]["text"] = json!(format!("{TEXT}wrong"));
            }
            save(&dest, "sample.json", r);
            fs::write(dest.join("stderr.log"), banks(53)).unwrap();
        }
        matrix.push(item);
    }
    if fault == "identity" {
        fs::write(dir.join("H"), "changed").unwrap();
    }
    save(dir, &format!("{mode}-matrix.json"), json!(matrix));
    save(dir, "speed-identity.json", identity);
    save(
        dir,
        "campaign-baseline.json",
        json!({"original_vm_baseline":{"Swapins":0,"Swapouts":0}}),
    );
    save(dir, "golden.json", golden());
    save(
        dir,
        "quality-summary.json",
        json!({"status":"validated_quality_not_speed","cache_gib":3}),
    );
}

#[test]
fn hybrid_campaign() {
    let script = r#"
import runpy,sys,json,io,contextlib
from pathlib import Path
for source,folder,mode,timeout in json.load(sys.stdin):
    root=Path(folder)
    calls=[]
    main=runpy.run_path(source)['main']
    def sample(plan,baseline):
        calls.append([plan.parent.name,baseline])
        plan.with_name('process.json').rename(plan.with_name('run-result.json'))
        if timeout: raise TimeoutError('joined fake child')
        plan.with_name('sample.json').rename(plan.with_name('report.json'))
    main.__globals__.update(BASE=root,JOURNAL=root/'opti.md',PROFILE={'run_sampler':sample})
    errors=[]
    before=None
    path=root/(mode+'-result.json')
    with contextlib.redirect_stdout(io.StringIO()):
        for _ in range(2):
            try: main(mode)
            except (AssertionError,TimeoutError) as e: errors.append(type(e).__name__)
            else: errors.append(None)
            if before is None: before=path.read_bytes()
    print(json.dumps([errors,calls,before==path.read_bytes()]))
"#;
    let tmp = tempdir().unwrap();
    let mut args = Vec::new();
    for mode in ["baseline", "mtp"] {
        for fault in [
            "ok",
            "timeout",
            "empty_report",
            "divergence",
            "unreaped",
            "swap",
            "identity",
            "flag",
            "command",
            "reportpath",
        ] {
            let dir = tmp.path().join(mode).join(fault);
            fs::create_dir_all(&dir).unwrap();
            setup(&dir, mode, fault);
            args.push(json!([root().join(HYBRID), dir, mode, fault == "timeout"]));
        }
    }
    for (a, row) in args.iter().zip(memory::batch(script, &args)) {
        let dir = Path::new(a[1].as_str().unwrap());
        let mode = a[2].as_str().unwrap();
        let fault = dir.file_name().unwrap().to_str().unwrap();
        let ok = fault == "ok";
        assert_eq!(
            row[0][0],
            match fault {
                "ok" => Value::Null,
                "timeout" => json!("TimeoutError"),
                _ => json!("AssertionError"),
            },
            "{mode} {fault}"
        );
        assert_eq!(row[0][1], "AssertionError");
        assert_eq!(row[2], true);
        let n = match fault {
            "ok" => 8,
            "identity" | "flag" | "command" | "reportpath" => 0,
            _ => 1,
        };
        let calls = row[1].as_array().unwrap();
        assert_eq!(calls.len(), n);
        for (i, call) in calls.iter().enumerate() {
            assert_eq!(
                call,
                &json!([format!("{}-{}",if i<4{"MAIN"}else{"HOLD"},i%4),{"Swapins":0,"Swapouts":0}])
            );
        }
        let r = report(&dir.join(format!("{mode}-result.json")));
        assert_eq!(r["confirmed_gain"], ok);
        assert_eq!(
            r["status"],
            if ok {
                "validated_gain"
            } else {
                "failed_or_interrupted"
            }
        );
        let records = r["records"].as_array().unwrap();
        assert_eq!(records.len(), n);
        if !ok && n > 0 {
            let record = records.last().unwrap();
            assert_eq!(record["status"], "failed_or_interrupted");
            if fault == "timeout" {
                assert_eq!(record["process"]["reaped"], true);
            }
        }
    }
}

#[test]
fn hybrid_cli() {
    let tmp = tempdir().unwrap();
    let script = r#"
import runpy,json,sys
from pathlib import Path
from unittest.mock import Mock
original=runpy.run_path
old=Path(sys.argv.pop(1)).resolve()
generate=Mock()
runpy.run_path=lambda p,*a,**kw: {'generate':generate} if Path(p).resolve()==old else original(p,*a,**kw)
sys.argv.pop(0)
original(sys.argv[0],run_name='__main__')
print(json.dumps(generate.call_args_list))
"#;
    let dest = tmp.path().join("output");
    let gold = tmp.path().join("golden.json");
    for mode in ["baseline", "mtp"] {
        let out = run(
            python()
                .args(["-c", script, LARGE, HYBRID, "generate", "/engine", "/model"])
                .arg(&dest)
                .args([mode, "HOLD"])
                .arg(&gold),
            10,
        );
        assert!(out.status.success(), "{out:?}");
        assert_eq!(
            serde_json::from_str::<Value>(&out.stdout).unwrap(),
            json!([[["/engine", "/model", dest, mode, "HOLD", 3, gold], {}]])
        );
    }
}

#[test]
fn fresh_processes() {
    prepare_fixture();
    let script = r#"
import runpy,sys,queue
from pathlib import Path
fn=runpy.run_path(sys.argv[1])['generate']
root=Path(sys.argv[2])
if sys.argv[3]=='silent':
    get=queue.Queue.get
    waits=iter([2])
    queue.Queue.get=lambda self,**kw:get(self,timeout=next(waits,0.2))
if sys.argv[3]=='interrupt':
    def interrupt(*args): raise KeyboardInterrupt
    fn.__globals__['check_event']=interrupt
fn(root/'engine',root,root/sys.argv[4],'baseline','MAIN',6,root/'golden.json')
"#;
    for fault in ["ok", "hash", "memory", "silent", "crash", "interrupt"] {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        let engine = dir.join("engine");
        fs::write(&engine,format!("#!/bin/sh\ncd \"$(dirname \"$0\")\" || exit 1\nexec \"$MLXL3_FIXTURE\" pool engine {fault} \"$@\"\n")).unwrap();
        fs::set_permissions(&engine, fs::Permissions::from_mode(0o700)).unwrap();
        let mut reply = golden();
        reply["stats"] = stats("baseline", 10.);
        if fault == "memory" {
            reply["stats"]["memory"]["process_lifetime_peak_bytes"] = json!(LIMIT + 1);
        }
        if fault == "hash" {
            reply["token_hash"] = json!("wrong");
        }
        save(dir, "reply.json", reply);
        save(dir, "golden.json", golden());
        let mut pids = Vec::new();
        let runs = if fault == "ok" { 2 } else { 1 };
        for i in 0..runs {
            let name = format!("output{i}");
            let out = run(
                python()
                    .args(["-c", script, LARGE])
                    .arg(dir)
                    .args([fault, &name]),
                12,
            );
            assert_eq!(out.status.success(), fault == "ok", "{fault}: {out:?}");
            let r = report(&dir.join(&name).join("report.json"));
            if fault == "ok" {
                assert_eq!(r["status"], "validated");
                pids.push(r["runtime"]["pid"].as_u64().unwrap());
            } else {
                assert_eq!(r["status"], "failed");
                assert!(r.get("median_decode_tps").is_none());
                assert!(
                    out.stderr.contains(match fault {
                        "hash" => "golden output divergence",
                        "memory" => "process footprint limit",
                        "silent" => "TimeoutError: bridge deadline: complete",
                        "crash" => "RuntimeError: bridge exited before complete",
                        "interrupt" => "KeyboardInterrupt",
                        _ => unreachable!(),
                    }),
                    "{out:?}"
                );
            }
        }
        check_pids(dir, "engine", runs);
        if runs == 2 {
            assert_ne!(pids[0], pids[1]);
            assert_eq!(
                fs::read_to_string(dir.join("engine.pids")).unwrap(),
                format!("{}\n{}\n", pids[0], pids[1])
            );
        }
    }
}

#[test]
fn supervision() {
    let script = r#"
import json,sys,runpy,os,subprocess
from pathlib import Path
main=runpy.run_path(sys.argv[1])['main']
root=Path(sys.argv[2])
os.chdir(root)
main.__globals__['BASE']=root
calls=[]
def supervise(path):
    calls.append(path.name)
    if sys.argv[3]=='interrupt': raise KeyboardInterrupt
    raise subprocess.TimeoutExpired('child',1)
runpy.run_path=lambda p:{'main':supervise} if 'run-supervisor' in str(p) else {'snapshot':dict}
for _ in range(2):
    try: main('baseline')
    except BaseException as e: print(json.dumps([type(e).__name__,str(e),calls]))
"#;
    for (fault, reason) in [
        ("missing", "FileNotFoundError"),
        ("schedule", "AssertionError"),
        ("interrupt", "KeyboardInterrupt"),
        ("timeout", "TimeoutExpired"),
    ] {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        if fault != "missing" {
            let mut matrix = records("baseline", false);
            for (i, r) in matrix.iter_mut().enumerate() {
                r["plan"] = json!(format!("arm-{i}.json"));
            }
            if fault == "schedule" {
                matrix.reverse();
            }
            save(dir, "baseline-matrix.json", json!(matrix));
            save(
                dir,
                "quality-summary.json",
                json!({"status":"validated_quality_not_speed","cache_gib":6}),
            );
            let frozen = dir.join("frozen");
            fs::write(&frozen, "frozen").unwrap();
            save(
                dir,
                "speed-identity.json",
                json!({(frozen.to_str().unwrap()):format!("{:x}",Sha256::digest("frozen"))}),
            );
            save(
                dir,
                "arm-0-result.json",
                json!({"commands":[{"status":"failed_or_interrupted","reaped":true}]}),
            );
        }
        let out = run(python().args(["-c", script, LARGE]).arg(dir).arg(fault), 10);
        assert!(out.status.success(), "{out:?}");
        let lines: Vec<Value> = out
            .stdout
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0][0], reason);
        assert!(
            lines[1][0] == "AssertionError" && lines[1][1].as_str().unwrap().contains("overwrite")
        );
        let r = report(&dir.join("baseline-result.json"));
        assert!(r["status"] == "failed_or_interrupted" && r["confirmed_gain"] == false);
        let started = matches!(fault, "interrupt" | "timeout");
        assert_eq!(
            lines[0][2],
            if started {
                json!(["arm-0.json"])
            } else {
                json!([])
            }
        );
        assert_eq!(lines[1][2], lines[0][2]);
        assert_eq!(r["records"].as_array().unwrap().len(), usize::from(started));
        if started {
            let row = &r["records"][0];
            assert!(row["process"]["reaped"] == true && row["status"] == "failed_or_interrupted");
        }
    }
}
