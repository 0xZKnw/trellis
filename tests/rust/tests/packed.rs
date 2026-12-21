use super::*;
use std::collections::BTreeSet;
const WIRE: &str = r#"
import sys,io,json,contextlib
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch,Mock
sys.path.insert(0,'tests/fixtures')
from q4_wire import driver as m,Tokenizer,MemoryBridge,completion
def trial(folder,fault,args):
    seen=[]
    def start(command,**kwargs):
        env=kwargs['env']
        p=Mock(pid=42,returncode=0,stdin=io.BytesIO(),stdout=io.BytesIO())
        p.fault=tuple(fault) if isinstance(fault,list) else fault
        p.wait.return_value=0
        for key in flags: setattr(p,key.lower(),env['TRELLIS_Q4_'+key])
        seen.append((p,command[1:],env['MLXL3_QWEN4_PREFIX_STORE']))
        return p
    flags=['REFERENCE','P0','P1','DECODE','HEAD']
    argv=['driver','--binary',sys.executable,'--model',folder,'--out',folder+'/report',*args]
    with contextlib.ExitStack() as stack:
        for ctx in (patch.dict(m.os.environ,{'TRELLIS_Q4_'+k:'1' for k in flags}),patch.object(sys,'argv',argv),
            patch.dict(sys.modules,tokenizers=SimpleNamespace(Tokenizer=Tokenizer)),
            patch.object(m.subprocess,'Popen',side_effect=start),patch.object(m,'conditions',return_value={}),
            patch.object(m,'Wire',MemoryBridge),patch.object(m.signal,'signal'),contextlib.redirect_stdout(io.StringIO())):
            stack.enter_context(ctx)
        kill=stack.enter_context(patch.object(m.os,'killpg'))
        status=m.main()
    return [status,kill.call_count,[[cmd,prefix,p.stdin.closed,p.stdout.closed,[c.kwargs for c in p.wait.call_args_list],
        ''.join(getattr(p,k.lower()) for k in flags)] for p,cmd,prefix in seen]]
for op,*args in json.load(sys.stdin):
    try:
        if op=='trial': result=trial(*args)
        elif op=='stats':
            event=completion('word',128)
            event['stats'][args[0]]=args[1]
            result=m.check(event,128,4,False)
        elif op=='ids': result=m.ids_for(Tokenizer(),args[0],[('answer',args[1])])
        else:
            wire=object.__new__(m.Wire)
            wire.raw=io.StringIO()
            wire.buffer=bytearray((args[0]+'\n').encode())
            result=wire.read(float('inf'))
    except ValueError as e: result=['ValueError',str(e)]
    except RuntimeError as e: result=['RuntimeError',str(e)]
    print(json.dumps(result,allow_nan=False))
"#;
#[test]
fn malformed() {
    let event = json!({"stats":{"generated_tokens":2},"token_hash":"fece5a30e12404d4"});
    let mut args = vec![json!(["ids", event, "ab"]), json!(["ids", event, "ba"])];
    for (field, v) in [
        ("cached_prompt_tokens", json!(1)),
        ("evaluated_prompt_tokens", json!(100)),
        ("generated_tokens", json!(0)),
        ("decode_tokens", json!(0)),
        ("mtp_accepted_tokens", json!(1)),
        ("prefill_tps", json!("__NAN__")),
    ] {
        args.push(json!(["stats", field, v]));
    }
    args.extend(
        [
            "{",
            "[]",
            "NaN",
            r#"{"type":"error"}"#,
            r#"{"type":"cancelled"}"#,
        ]
        .map(|s| json!(["wire", s])),
    );
    let rows = memory::batch(WIRE, &args);
    assert_eq!(rows[0], json!([10, 11]));
    assert!(rows[1][1].as_str().unwrap().contains("cannot reconstruct"));
    for (i, row) in rows.iter().enumerate().skip(1) {
        assert_eq!(row[0], if i < 11 { "ValueError" } else { "RuntimeError" });
    }
}
#[test]
fn qualification() {
    let tmp = tempdir().unwrap();
    let mut cases = Vec::new();
    let mut expected = Vec::new();
    let mut add = |base: &str, order: &str, n: usize, fault: Value, error: &str| {
        let dir = tmp
            .path()
            .canonicalize()
            .unwrap()
            .join(cases.len().to_string());
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("tokenizer.json"), "{}").unwrap();
        let mut args = vec!["--mode", "qualify"];
        if base != "reference" {
            args.extend(["--baseline", base]);
        }
        if fault.is_null() && matches!(base, "gen" | "full") {
            args.extend(["--mode", "time"]);
        } else {
            args.extend([
                "--order",
                order,
                "--lengths",
                "128",
                "--tokens",
                if matches!(base, "p1" | "gen" | "full") {
                    "128"
                } else {
                    "4"
                },
            ]);
            if n == 3 {
                args.extend(["--repeat", "3"]);
            }
            if order == "ABBA" {
                args.extend(["--mode", "time"]);
            }
        }
        cases.push(json!(["trial", dir, fault, args]));
        expected.push((base.to_owned(), order.to_owned(), n, error.to_owned()));
    };
    for (base, order, n) in [
        ("reference", "AB", 1),
        ("packed", "BA", 1),
        ("p0", "AB", 1),
        ("p0", "BA", 1),
        ("p0", "AB", 3),
        ("p1", "ABBA", 2),
        ("gen", "ABBA", 2),
        ("full", "ABBA", 2),
    ] {
        add(base, order, n, Value::Null, "");
    }
    for (fault, msg) in [
        ("silent", "TimeoutError"),
        ("crash", "EOFError"),
        ("trailing", "unexpected trailing"),
        ("wrong-city", "not Paris"),
        ("wrong-id", "wrong request ID"),
        ("bad-hash", "cannot reconstruct"),
        ("diverge", "paired A/B disagreement"),
    ] {
        add("reference", "AB", 1, json!(fault), msg);
    }
    for (fault, msg) in [
        ("long-hash", "bad ordered-token hash"),
        ("empty-sequence", "non-empty ordered-token"),
        ("empty-answer", "empty visible answer"),
        ("hash-only", "paired A/B disagreement"),
        ("long-text", "paired A/B disagreement"),
        ("rate", "inconsistent decode_tps"),
        ("short", "generation length mismatch"),
        ("early-eos", "full decode budget"),
        ("duration", "exceed elapsed_seconds"),
    ] {
        add("p1", "AB", 1, json!(fault), msg);
    }
    add("p0", "AB", 3, json!("late"), "paired A/B disagreement");
    for base in ["gen", "full"] {
        for stage in ["ready", "timed"] {
            for (field, v) in [
                ("", Value::Null),
                ("mlx_active_bytes", Value::Null),
                ("process_footprint_bytes", json!(true)),
                ("process_lifetime_peak_bytes", json!(1.)),
                ("process_footprint_bytes", json!(0)),
                ("mlx_active_bytes", json!(-1)),
            ] {
                let loc = if stage == "ready" {
                    "ready"
                } else {
                    "timed.stats"
                };
                let key = if field.is_empty() {
                    "mlx_active_bytes"
                } else {
                    field
                };
                add(
                    base,
                    "AB",
                    1,
                    json!([stage, (!field.is_empty()).then_some(field), v]),
                    &format!("{loc}.memory.{key}"),
                );
            }
        }
    }
    for ((case, row), (base, order, n, error)) in
        cases.iter().zip(memory::batch(WIRE, &cases)).zip(expected)
    {
        let dir = Path::new(case[1].as_str().unwrap());
        let report_dir = dir.join("report");
        let r = report(&report_dir.join("report.json"));
        let ok = error.is_empty();
        assert_eq!(row[0], u8::from(!ok), "{case} {}", r["error"]);
        assert_eq!(row[1], row[0]);
        assert_eq!(r["parity"], ok);
        assert_eq!(r["status"], if ok { "complete" } else { "failed" });
        let runs = r["runs"].as_array().unwrap();
        let children = row[2].as_array().unwrap();
        assert!(!runs.is_empty());
        assert_eq!(runs.len(), children.len());
        for child in children {
            assert_eq!(child[0], json!(["bridge", dir]));
            assert!(child[1] == "0" && child[2] == true && child[3] == true);
            assert!(
                child[4]
                    .as_array()
                    .unwrap()
                    .contains(&json!({"timeout":10}))
            );
        }
        if !ok {
            assert!(
                r["error"].as_str().unwrap().contains(&error),
                "{case} {}",
                r["error"]
            );
            assert!(r.get("summary").is_none());
            if base == "reference" || case[2].is_array() {
                assert_eq!(runs.last().unwrap()["finished"], false);
            }
            if case[2].is_array() {
                assert!(runs.len() == 2 && runs[0]["finished"] == true);
            }
            if case[2] == "late" {
                assert_eq!(runs.len(), 2);
            }
            continue;
        }
        assert_eq!(r["baseline"], base);
        assert_eq!(runs.len(), order.len());
        let summary = &r["summary"]["128"];
        let mut hashes = vec![];
        if n > 1 {
            assert_eq!(r["repeat"], n);
        }
        if n == 2 {
            assert_eq!(r["timed_identity"], "engine_token_hash_and_text");
            assert_eq!(r["order"], "ABBA");
            assert_eq!(r["max_tokens"], 128);
            assert_eq!(r["target_prompt_lengths"], json!([128]));
            for arm in ["A", "B"] {
                assert_eq!(
                    summary["decode_by_arm"][arm],
                    json!({"requests":4,"decode_tokens":508,"decode_seconds":8.0,"median_decode_tps":63.5,"weighted_decode_tps":63.5})
                );
            }
        }
        if n == 3 {
            assert_eq!(
                summary["pairs"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| p["repetition"].as_u64().unwrap())
                    .collect::<Vec<_>>(),
                [0, 1, 2]
            );
        }
        if base == "reference" {
            assert_eq!(summary["median_prefill_tps_gain_pct"].as_f64(), Some(0.));
        }
        let flags = match base.as_str() {
            "reference" => ["10000", "00000"],
            "packed" => ["00000", "01000"],
            "p0" => ["01000", "01100"],
            "p1" => ["01100", "01110"],
            "gen" => ["01110", "01111"],
            "full" => ["01100", "01111"],
            _ => unreachable!(),
        };
        for ((run, child), arm) in runs.iter().zip(children).zip(order.chars()) {
            let expected = flags[usize::from(arm == 'B')];
            assert_eq!(child[5], expected);
            assert_eq!(run["arm"], arm.to_string());
            assert_eq!(run["finished"], true);
            for (key, value) in ["REFERENCE", "P0", "P1", "DECODE", "HEAD"]
                .into_iter()
                .zip(expected.chars())
            {
                let key = format!("TRELLIS_Q4_{key}");
                assert_eq!(run["flags"][&key], value.to_string());
                assert_eq!(r["preset"][format!("arm_{arm}_{key}")], value.to_string());
            }
            let req = run["requests"].as_array().unwrap();
            assert_eq!(req.len(), n + 2);
            assert!(
                req[0]["kind"] == "warmup"
                    && req[1]["kind"] == "smoke"
                    && req[1]["answer"] == "Paris"
            );
            let prompts: Vec<_> = req[2..]
                .iter()
                .map(|p| p["prompt_sha256"].as_str().unwrap())
                .collect();
            assert_eq!(prompts.iter().collect::<BTreeSet<_>>().len(), n);
            hashes.push(prompts);
            let path = report_dir.join(format!(
                "{:02}-{arm}.jsonl",
                run["serial"].as_u64().unwrap()
            ));
            let raw: Vec<_> = fs::read_to_string(path)
                .unwrap()
                .lines()
                .map(|s| serde_json::from_str::<Value>(s).unwrap())
                .filter(|v| v["direction"] == "request")
                .map(|v| v["data"].clone())
                .collect();
            assert_eq!(raw.len(), n + 2);
            assert_eq!(
                raw.iter()
                    .map(|v| v["conversation_id"].as_str().unwrap())
                    .collect::<BTreeSet<_>>()
                    .len(),
                n + 2
            );
            for q in &raw {
                for k in [
                    "mtp",
                    "dspark",
                    "dflash2",
                    "lookup",
                    "reuse_prompt_cache",
                    "live_prompt_cache",
                ] {
                    assert_eq!(q[k], false);
                }
            }
            assert!(req[2..].iter().all(|q| q["kind"] == "timed"));
            if n == 2 {
                assert_eq!(req[1]["generated_ids"], json!([7]));
                assert!(req[2].get("generated_ids").is_none());
                assert_eq!(req[0]["token_hash"], req[2]["token_hash"]);
                assert_eq!(
                    req.iter()
                        .map(|q| q["stats"]["generated_tokens"].as_u64().unwrap())
                        .collect::<Vec<_>>(),
                    [8, 1, 128, 128]
                );
                assert_eq!(
                    raw.iter()
                        .map(|q| q["max_tokens"].as_u64().unwrap())
                        .collect::<Vec<_>>(),
                    [8, 12, 128, 128]
                );
                assert!(
                    raw[3]["messages"][0]["content"]
                        .as_str()
                        .unwrap()
                        .contains("Python module")
                );
                assert!(
                    raw[1]["messages"][0]["content"]
                        .as_str()
                        .unwrap()
                        .contains("capital city")
                );
                if base != "p1" {
                    assert!(run["ready"]["memory"]["mlx_active_bytes"].as_u64().unwrap() > 0);
                    for q in &req[2..] {
                        assert_eq!(q["stats"]["memory"]["process_lifetime_peak_bytes"], 2500);
                    }
                }
            } else if base == "reference" {
                assert_eq!(req[2]["generated_ids"], json!([1, 2, 3, 4]));
            }
        }
        if n == 2 {
            assert_eq!(hashes[0], hashes[1]);
            assert_eq!(hashes[2], hashes[3]);
            assert_ne!(hashes[0], hashes[2]);
        }
    }
}
