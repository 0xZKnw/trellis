use super::*;
const IDLE: &str = "benchmarks/benchmark_idle_memory.py";
const TRANSITIONS: &str = "docs/measurements/memory-saver/check-transitions.py";

fn completion() -> Value {
    json!({"type":"complete","token_hash":"123456","cache_context":"Useful text",
        "stats":{"generated_tokens":32,"prompt_tokens":600,"cached_prompt_tokens":256,"evaluated_prompt_tokens":344,
        "context_used":632,"context_limit":32768,"decode_tps":20.,"prefill_tps":100.,"ttft_seconds":1.}})
}

#[test]
fn outputs() {
    let base = json!([completion()]);
    let mut cases = vec![base.clone()];
    for (key, value) in [
        ("generated_tokens", json!(0)),
        ("generated_tokens", json!(true)),
        ("generated_tokens", json!(33)),
        ("prompt_tokens", json!(0)),
        ("context_used", json!(631)),
        ("cached_prompt_tokens", json!(0)),
        ("context_limit", json!(10)),
        ("decode_tps", json!("__NONFINITE_NAN__")),
        ("prefill_tps", json!("__NONFINITE_INF__")),
        ("ttft_seconds", json!(0)),
    ] {
        cases.push(change(&base, &format!("/0/stats/{key}"), value));
    }
    for key in ["token_hash", "cache_context"] {
        cases.push(change(&base, &format!("/0/{key}"), json!("")));
    }
    let rows = calls(IDLE, "quality", &cases);
    rejected(&rows[1..], "ValueError");
    for r in &rows[11..] {
        assert!(r["message"].as_str().unwrap().contains("oracle"));
    }
    let quality = &rows[0]["ok"];
    assert_eq!(quality["token_hash"], "123456");
    assert_eq!(
        quality["text_sha256"],
        format!("{:x}", Sha256::digest("Useful text"))
    );
    assert_eq!(quality["stats"]["generated_tokens"], 32);
    assert_eq!(quality["stats"]["cached_prompt_tokens"], 256);
    let records=["short-normal","short-mtp","cache-cold","cache-warm","invalid-depth","cache-after-error","long-mtp","cancel","recovery"]
        .map(|case|json!({"case":case,"idle_bytes":1024,"quality":if matches!(case,"cancel"|"invalid-depth"){&Value::Null}else{quality}}));
    let normal = json!({"records":records,"status":"complete","reaped":true});
    let full = json!([normal, normal]);
    let mut cases = vec![json!([full, false]), json!([[], false])];
    for (ptr, value) in [
        ("/1/records", json!(records[..8])),
        ("/1/reaped", json!(false)),
        ("/1/records/0/idle_bytes", json!(0)),
        ("/1/records/0/idle_bytes", json!(true)),
        ("/1/records/0/quality/token_hash", json!("changed")),
        ("/1/records/3/quality/stats/cached_prompt_tokens", json!(0)),
    ] {
        cases.push(json!([change(&full, ptr, value), false]));
    }
    let mut short = normal;
    short["records"].as_array_mut().unwrap().remove(6);
    let mut saver = short.clone();
    saver["memory_saver"] = json!(true);
    for row in saver["records"].as_array_mut().unwrap() {
        row["idle_memory"] = json!({"mlx_cache_bytes":0});
        if !row["quality"].is_null() {
            row["quality"]["stats"]["cached_prompt_tokens"] = json!(0);
            row["quality"]["stats"]["evaluated_prompt_tokens"] = json!(600);
        }
    }
    let pair = json!([short, saver]);
    cases.extend([json!([pair, true]), json!([[saver, short], true])]);
    for (ptr, value) in [
        (
            "/1/records/0/quality/stats/cached_prompt_tokens",
            json!(256),
        ),
        ("/1/records/0/idle_memory/mlx_cache_bytes", json!(1)),
        ("/1/records/0/idle_memory/mlx_cache_bytes", json!(false)),
        ("/1/records/0/quality/token_hash", json!("changed")),
        ("/1/records/0/quality/stats/mtp_blocks", json!(1)),
        ("/0/records/1", records[0].clone()),
    ] {
        cases.push(json!([change(&pair, ptr, value), true]));
    }
    let results = batch(
        r#"
import sys,copy,json
from benchmarks.benchmark_idle_memory import validate_runs
for runs,short in json.load(sys.stdin):
    before=copy.deepcopy(runs)
    try: validate_runs(runs,short_only=short)
    except ValueError as e: error=str(e)
    else: error=None
    print(json.dumps([error,before==runs]))
"#,
        &cases,
    );
    for (i, row) in results.iter().enumerate() {
        assert_eq!(row[0].is_null(), matches!(i, 0 | 8 | 9), "{i} {row}");
        assert_eq!(row[1], true);
    }
    assert!(results[7][0].as_str().unwrap().contains("changed"));
}

#[test]
fn tuning() {
    let grid=[0,1,2,3].map(|depth|json!({"depth":depth,"decode_tokens":190,"decode_tps":50.,"decode_seconds":3.8,"token_hashes":["a","b"],"accepted_tokens":0,"proposed_tokens":0}));
    let base = json!([{"type":"mtp_tune_complete","rows":grid},{"type":"pong","memory":{"mlx_cache_bytes":0}}]);
    let mut cases = vec![base.clone()];
    for (ptr, v) in [
        ("/0/rows", json!([])),
        ("/0/rows/3/depth", json!(2)),
        ("/0/rows/0/decode_tokens", json!(0)),
        ("/0/rows/1/token_hashes/0", json!("different")),
        ("/0/rows/0/decode_tps", json!("__NONFINITE_NAN__")),
        ("/1/memory/mlx_cache_bytes", json!(false)),
        ("/1/memory/mlx_cache_bytes", json!(1)),
        ("/0/rows/1/accepted_tokens", json!(1)),
    ] {
        cases.push(change(&base, ptr, v));
    }
    let rows = calls(TRANSITIONS, "validate_tune_result", &cases);
    assert!(rows[0].get("ok").is_some());
    rejected(&rows[1..], "ValueError");
}

#[test]
fn protocol() {
    let tmp = tempdir().unwrap();
    let mut cases = vec![];
    let faults = ["error", "saver", "partial", "identity", "failed", "silent"];
    for fault in faults {
        let dir = tmp.path().join(fault);
        fs::create_dir(&dir).unwrap();
        let transition = matches!(fault, "failed" | "silent");
        if transition {
            fs::create_dir_all(dir.join("build/memory-saver")).unwrap();
        }
        fixture(&dir, "engine", "idle", fault);
        if transition {
            fs::rename(
                dir.join("engine"),
                dir.join("build/memory-saver/candidate-rs"),
            )
            .unwrap();
        }
        let mut data = completion();
        data["stats"]["cached_prompt_tokens"] = json!(0);
        data["stats"]["evaluated_prompt_tokens"] = json!(600);
        fs::write(dir.join("completion.json"), data.to_string()).unwrap();
        cases.push(json!([
            root().join(if transition { TRANSITIONS } else { IDLE }),
            dir,
            fault
        ]));
    }
    let rows = batch(
        r#"
import os,sys,runpy,json,signal,contextlib,io
from pathlib import Path
from unittest.mock import Mock
for source,folder,fault in json.load(sys.stdin):
    os.chdir(folder)
    ns=runpy.run_path(source)['main'].__globals__
    result={}
    before=signal.getsignal(signal.SIGTERM)
    try:
        with contextlib.redirect_stdout(io.StringIO()):
            if fault=='identity':
                child=Mock()
                child.receive.return_value={'type':'complete','request_id':'other'}
                ns['exchange'](child,{'request_id':'ours'})
            elif fault=='partial':
                sys.argv=['memory','--baseline','stock','--candidate','new','--model','model','--head','head','--output','failed.json']
                def fail(*args,result,progress,timeout,**kwargs):
                    result['records']=[{'case':'partial','idle_bytes':1024}]
                    progress()
                    raise TimeoutError(str(timeout))
                ns['run']=fail
                ns['main']()
            elif fault in ('failed','silent'):
                ns['ROOT']=Path(folder)
                sys.argv=['check','failed.json','unused-model','unused-head']
                if fault=='silent':
                    exchange=ns['idle'].exchange
                    ns['idle'].exchange=lambda child,req:exchange(child,req,timeout=0.1)
                ns['main']()
            else:
                ns['run'](Path(folder)/'engine','unused','unused',measure=lambda pid:1024,result=result,memory_saver=fault=='saver',short_only=fault=='saver',timeout=3)
    except (TimeoutError,ValueError) as e: error=[type(e).__name__,str(e)]
    else: error=None
    print(json.dumps([error,result,before==signal.getsignal(signal.SIGTERM)]))
"#,
        &cases,
    );
    for (fault, r) in faults.into_iter().zip(rows) {
        let dir = tmp.path().join(fault);
        let data = &r[1];
        assert_eq!(r[2], true);
        check_pids(
            &dir,
            "engine",
            usize::from(!matches!(fault, "partial" | "identity")),
        );
        if fault == "saver" {
            assert!(
                r[0].is_null() && data["status"] == "complete" && data["reaped"] == true,
                "{r}"
            );
            assert_eq!(data["records"].as_array().unwrap().len(), 8);
            let wire = fs::read_to_string(dir.join("wire.jsonl")).unwrap();
            let requests: Vec<Value> = wire
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect();
            let generations: Vec<_> = requests
                .iter()
                .filter(|v| v["type"] == "generate")
                .collect();
            assert_eq!(generations.len(), 8);
            assert!(generations.iter().all(|v| v["memory_saver"] == true));
            assert_eq!(requests.last().unwrap()["type"], "shutdown");
            continue;
        }
        assert_eq!(
            r[0][0],
            if matches!(fault, "partial" | "silent") {
                "TimeoutError"
            } else {
                "ValueError"
            },
            "{fault} {r}"
        );
        match fault {
            "error" => {
                assert!(r[0][1].as_str().unwrap().contains("fixture failure"));
                assert_eq!(data["stderr"], "fixture stderr\n");
            }
            "identity" => assert!(r[0][1].as_str().unwrap().contains("identity")),
            _ => {
                let report = report(&dir.join("failed.json"));
                assert!(report["status"] == "failed" && report["parity"] == false);
                if fault == "partial" {
                    assert_eq!(r[0][1].as_str().unwrap().parse::<f64>().unwrap(), 180.);
                    assert_eq!(
                        report["runs"][0]["records"],
                        json!([{"case":"partial","idle_bytes":1024}])
                    );
                } else {
                    assert_eq!(report["reaped"], true);
                    assert_eq!(report["requests"], json!([]));
                    assert_eq!(
                        report["stderr"],
                        format!(
                            "pid={}",
                            fs::read_to_string(dir.join("engine.pids")).unwrap()
                        )
                    );
                }
            }
        }
    }
}
