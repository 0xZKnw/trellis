use super::*;
mod reuse;
mod screens;

const BRIDGE: &str = "benchmark_smallm_bridge";
const REUSE: &str = "benchmark_smallm_reuse";

#[test]
fn fingerprints() {
    let mut cases = Vec::new();
    let counters = [[150, 190, 95], [0, 1, 1], [256, 512, 256]];
    for [accepted, proposed, blocks] in counters {
        cases.push(json!([{"token_hash":"1234","cache_context":"test","stats":{"generated_tokens":256,"decode_tps":8.0,"decode_seconds":32.,
            "mtp_accepted_tokens":accepted,"mtp_proposed_tokens":proposed,"mtp_blocks":blocks}},"target",256]));
    }
    for (ptr, v) in [
        ("/1", json!("")),
        ("/0/stats/generated_tokens", json!(255)),
        ("/0/stats/decode_tps", json!("__NONFINITE_NAN__")),
        ("/0/stats/decode_seconds", json!(-1)),
        ("/0/token_hash", Value::Null),
        ("/0/stats/decode_tps", json!(true)),
        ("/0/token_hash", json!(true)),
        ("/0/cache_context", json!("")),
    ] {
        cases.push(change(&cases[0], ptr, v));
    }
    let rows = calls(BRIDGE, "fingerprint", &cases);
    for (r, counts) in rows.iter().zip(counters) {
        let sig = r["ok"].as_array().unwrap();
        assert_eq!(sig.len(), 7);
        assert_eq!(sig[..3], [json!("1234"), json!("test"), json!(256)]);
        assert_eq!(sig[4..], counts.map(|x| json!(x)));
    }
    rejected(&rows[3..], "AssertionError");
    let rows = memory::batch(
        r#"
import json,sys
from unittest.mock import Mock
from benchmarks.benchmark_smallm_bridge import until
for deadline in json.load(sys.stdin):
    process=Mock()
    process.receive.return_value={'type':'error','message':'interrupted'}
    try: until(process,'complete',deadline,'test')
    except RuntimeError as e: print(json.dumps([str(e),process.receive.call_args_list]))
"#,
        &[json!(123)],
    );
    assert!(rows[0][0].as_str().unwrap().contains("interrupted"));
    assert_eq!(rows[0][1], json!([[[123], {}]]));
}

fn bridges(faults: &[&str]) {
    let tmp = tempdir().unwrap();
    let mut args = Vec::new();
    for fault in faults {
        let dir = tmp.path().join(fault);
        fs::create_dir(&dir).unwrap();
        fixture(&dir, "engine", "smallm", fault);
        args.push(json!([dir, *fault == "partial"]));
    }
    let rows = memory::batch(
        r#"
import contextlib,io,json,sys,os,time
from unittest.mock import patch
from benchmarks import benchmark_smallm_bridge as bridge
orig=bridge.until
def bounded(process,kind,deadline,request=None):
    return orig(process,kind,min(deadline,time.monotonic()+3),request)
def fail(args,report):
    report['runs'].append({'status':'running'})
    raise TimeoutError('silent child')
for path,partial in json.load(sys.stdin):
    os.chdir(path)
    with patch.object(bridge.subprocess,'check_output',return_value='fixture'),patch.object(bridge,'until',bounded),patch.object(bridge,'run',fail if partial else bridge.run),contextlib.redirect_stdout(io.StringIO()):
        try: bridge.main(['--engine','engine','--model','.','--head','.','--output','result.json'])
        except (AssertionError,RuntimeError,TimeoutError) as e: error=type(e).__name__
        else: error=None
    print(json.dumps(error))
"#,
        &args,
    );
    for (&fault, error) in faults.iter().zip(rows) {
        let dir = tmp.path().join(fault);
        let r = report(&dir.join("result.json"));
        let runs = r["runs"].as_array().unwrap();
        let ok = fault == "valid";
        assert_eq!(r["parity"], ok);
        assert_eq!(r["status"], if ok { "complete" } else { "failed" });
        let (count, expected) = match fault {
            "valid" => {
                assert_eq!(runs.len(), 8);
                for (run, enabled) in runs
                    .iter()
                    .zip([false, true, true, false, true, false, false, true])
                {
                    assert_eq!(run["enabled"], enabled);
                    assert_eq!(run["parity"], true);
                }
                (8, Value::Null)
            }
            "partial" => {
                assert_eq!(r["runs"], json!([{"status":"running"}]));
                (0, json!("TimeoutError"))
            }
            "silent" => (1, json!("TimeoutError")),
            "invalid" | "eof" => (1, json!("RuntimeError")),
            _ => {
                assert_eq!(runs.len(), 2);
                assert!(runs[0]["parity"] == true && runs[1]["status"] != "complete");
                (2, json!("AssertionError"))
            }
        };
        assert_eq!(error, expected, "{fault} {r}");
        check_pids(&dir, "engine", count);
    }
}
#[test]
fn work() {
    bridges(&[
        "valid",
        "mtp_accepted_tokens",
        "mtp_proposed_tokens",
        "mtp_blocks",
        "invalid",
        "eof",
        "partial",
    ]);
}
#[test]
fn silence() {
    bridges(&["silent"]);
}

#[test]
fn layouts() {
    let geometry = [
        (true, 2, 2, 2, 4),
        (true, 3, 1, 2, 4),
        (true, 4, 2, 2, 4),
        (true, 6, 2, 2, 4),
        (true, 8, 2, 2, 4),
        (false, 3, 3, 1, 8),
        (false, 8, 2, 2, 8),
    ];
    let mut args = geometry
        .map(|(grouped, rows, ..)| json!([rows, grouped, 34816, 5120, 2]))
        .to_vec();
    args.extend([
        json!([3, false, 1024, 5120, 3]),
        json!([3, false, 5120, 17408, 2]),
    ]);
    let rows = calls("benchmark_smallm", "layout", &args);
    for (r, (_, _, mb, nt, sg)) in rows.iter().zip(geometry) {
        let r = &r["ok"];
        assert_eq!(
            [&r["mb"], &r["nt"], &r["sg"], &r["splits"]].map(|v| v.as_i64().unwrap()),
            [mb, nt, sg, 1]
        );
    }
    assert_eq!(rows[7]["ok"]["splits"], 8);
    assert_eq!(rows[8]["ok"]["splits"], 4);
    let mut args = vec![json!([2]), json!([4]), json!([true]), json!([2.])];
    args.extend([-1, 0, 1, 3, 5, 8, 23, 24, i32::MAX].map(|n| json!([n])));
    let rows = calls(REUSE, "geometries", &args);
    assert_eq!(
        rows[0]["ok"],
        json!([
            ["stock", 2, 1],
            ["stock", 2, 2],
            ["stock", 2, 4],
            ["shared", 2, 1],
            ["shared", 2, 2],
            ["shared", 2, 4]
        ])
    );
    assert_eq!(
        rows[1]["ok"],
        json!([
            ["stock", 2, 2],
            ["stock", 4, 1],
            ["stock", 4, 2],
            ["shared", 4, 1],
            ["shared", 4, 2]
        ])
    );
    rejected(&rows[2..], "ValueError");
}
