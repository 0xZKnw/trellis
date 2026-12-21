use super::*;
mod conversion;
mod golden;
mod nt2;
use std::collections::BTreeSet;

// Pass fully specified reference and candidate rows to the real CPU checkers.
// Only the GPU calls are replaced. Each mutation changes one property.
fn oracle(
    module: &str,
    packet: Value,
    refs: Vec<Value>,
    bad: Vec<Value>,
    rejections: usize,
    count: usize,
) {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let gdn = module == "physical_qwen_gdn";
    if gdn {
        fs::write(dir.join("config.json"),json!({"text_config":{"hidden_size":128,"linear_num_key_heads":1,"linear_num_value_heads":4,"linear_conv_kernel_dim":2,"linear_key_head_dim":128,"linear_value_head_dim":128}}).to_string()).unwrap();
    }
    let script = r#"
import sys,importlib,json
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import Mock
sys.path.insert(0,'tests')
m=importlib.import_module(sys.argv[1])
root=Path(sys.argv[2])
packet,refs,prefix,rows=json.load(sys.stdin)
args=SimpleNamespace(qwen=None,lfm=None,previous=None,cli='native',stock='stock')
for first in rows:
    native=[first,*refs[1:]]
    m.run=Mock(side_effect=[(refs,0),(prefix+native+[native[-1]],0)])
    report={'status':'started'}
    try:
        if packet is None:
            m.verify(Path('native'),Path('stock'),root,report)
        else:
            m.synthetic=Mock(return_value=[packet])
            m.verify(args,root,report)
        error=None
    except Exception as e:
        error=type(e).__name__
    print(json.dumps([error,report,m.run.call_count]))
"#;
    let mut rows = vec![refs[0].clone()];
    rows.extend(bad);
    let input = json!([
        packet,
        refs,
        vec![json!({"error":"expected rejection"}); rejections],
        rows
    ]);
    let out = execute(
        python().args(["-c", script, module]).arg(dir),
        serde_json::to_string(&input)
            .unwrap()
            .replace("\"__NAN__\"", "NaN")
            .as_bytes(),
        Duration::from_secs(20),
    )
    .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert_eq!(out.stdout.lines().count(), 6);
    for (i, line) in out.stdout.lines().enumerate() {
        let row: Value = serde_json::from_str(line).unwrap();
        assert_eq!(row[2], 2);
        if i == 0 {
            assert!(row[0].is_null(), "{module} {row}");
            assert_eq!(row[1]["status"], "verified");
            assert_eq!(row[1]["compared"], count);
            assert_eq!(row[1][if gdn { "mismatches" } else { "unequal" }], 0);
            assert_eq!(row[1]["cases"].as_array().unwrap().len(), refs.len());
        } else {
            assert!(
                row[0] == "AssertionError"
                    || (module == "physical_projection_group" && i == 1 && row[0] == "KeyError"),
                "{module} {i} {row}"
            );
            assert_ne!(row[1]["status"], "verified");
        }
    }
    for path in ["native", "stock"] {
        fs::write(dir.join(path), path).unwrap();
    }
    let path = dir.join("report.json");
    let script = r#"
import importlib,sys
from unittest.mock import Mock
sys.path.insert(0,'tests')
driver=importlib.import_module(sys.argv.pop(1))
driver.verify=Mock(side_effect=KeyboardInterrupt)
driver.main()
"#;
    let mut cmd = python();
    cmd.args(["-c", script, module])
        .arg(dir.join("native"))
        .arg(dir.join("stock"));
    if gdn {
        cmd.arg(dir);
    }
    cmd.arg(&path);
    let interrupted = run(&mut cmd, 10);
    assert!(
        !interrupted.status.success() && interrupted.stderr.contains("KeyboardInterrupt"),
        "{interrupted:?}"
    );
    assert_eq!(report(&path)["status"], "failed");
    let saved = fs::read(&path).unwrap();
    let repeat = run(&mut cmd, 10);
    assert!(!repeat.status.success() && repeat.stderr.contains("FileExistsError:"));
    assert_eq!(saved, fs::read(&path).unwrap());
}

#[test]
fn qwen_gdn() {
    let refs:Vec<_>=[1,2,4,1,2,4].map(|n|json!({"data":{"output":vec![0x3c00;n*128],"conv_state":vec![0x3c00;768],"state":vec![0.25;65536]}})).into();
    let mut bad = vec![refs[0].clone(); 5];
    bad[0] = json!({"error":"unexpected oracle failure"});
    bad[1]["data"]["output"].as_array_mut().unwrap().pop();
    bad[2]["data"]["state"][0] = json!("__NAN__");
    bad[3]["data"]["state"][0] = json!(0.5);
    bad[4]["data"]["output"][0] = json!(-1);
    oracle(
        "physical_qwen_gdn",
        Value::Null,
        refs,
        bad,
        3,
        14 * 128 + 6 * (768 + 65536),
    );
}

#[test]
fn projection_group() {
    let packet = json!({"native":{"path":".","prefixes":["p0","p1"],"x":vec![0;128]},"stock":{},"widths":[128,256]});
    let row = json!({"data":{"grouped":true,"outputs":[vec![0x3c00;128],vec![0x4000;256]]}});
    let mut bad = vec![row.clone(); 5];
    bad[0] = json!({});
    bad[1]["data"]["outputs"][0].as_array_mut().unwrap().pop();
    bad[2]["data"]["outputs"][0][0] = json!(0x7c00);
    bad[3]["data"]["outputs"][1][0] = json!(0);
    bad[4]["data"]["grouped"] = json!(false);
    oracle("physical_projection_group", packet, vec![row], bad, 5, 384);
}

#[test]
fn mapped_expert() {
    let packet = json!({"path":".","prefix":"experts","key_heads":1,"selected":[0],"beta":[0x3c00],"x":vec![0;4]});
    let bad = [
        vec![],
        vec![0x3c00],
        vec![-1; 4],
        vec![0x7c00; 4],
        vec![0; 4],
    ]
    .map(|data| json!({"data":data}));
    oracle(
        "physical_mapped_expert",
        packet,
        vec![json!({"data":vec![0x3c00;4]})],
        bad.into(),
        6,
        4,
    );
    let tmp = tempdir().unwrap();
    let script = r#"
import sys,json
from pathlib import Path
sys.path.insert(0,'tests')
from physical_mapped_expert import synthetic
from safetensors.numpy import load_file
cases=synthetic(Path(sys.argv[1]))
tensors=load_file(Path(cases[0]['path'])/'model.safetensors')
print(json.dumps([cases,{k:str(v.dtype) for k,v in tensors.items()}]))
"#;
    let out = run(python().args(["-c", script]).arg(tmp.path()), 20);
    assert!(out.status.success(), "{out:?}");
    let data: Value = serde_json::from_str(&out.stdout).unwrap();
    let cases = data[0].as_array().unwrap();
    assert_eq!(cases.len(), 22);
    assert_eq!(
        cases
            .iter()
            .map(|r| r["path"].as_str().unwrap())
            .collect::<BTreeSet<_>>()
            .len(),
        21
    );
    let mut duplicate = false;
    for row in cases {
        let selected = row["selected"].as_array().unwrap();
        duplicate |= selected
            .iter()
            .map(|v| v.as_u64().unwrap())
            .collect::<BTreeSet<_>>()
            .len()
            < selected.len();
        assert_eq!(selected.len(), row["beta"].as_array().unwrap().len());
        assert!(!row["x"].as_array().unwrap().is_empty());
    }
    assert!(duplicate);
    assert_eq!(data[1].as_object().unwrap().len(), 36);
    assert_eq!(data[1]["experts.0.gate_proj.suh"], "float16");
    assert_eq!(data[1]["experts.0.gate_proj.trellis"], "uint16");
}

#[test]
fn model_ops() {
    let tmp = tempdir().unwrap();
    let script = r#"
import sys,numpy as np,json
from pathlib import Path
sys.path.insert(0,'tests')
import physical_model_ops as m
print(json.dumps(m.packed(np.arange(35,dtype=np.float16).reshape(5,7),strided=True)))
for n in sys.argv[2:]:
    try: m.run(Path(m.__file__),Path(sys.argv[1]),timeout=float(n))
    except ValueError: print('ValueError')
"#;
    let dest = tmp.path().join("unused");
    let out = run(
        python()
            .args(["-c", script])
            .arg(&dest)
            .args(["0", "-1", "nan", "inf"]),
        10,
    );
    assert!(out.status.success() && !dest.exists(), "{out:?}");
    let mut lines = out.stdout.lines();
    let packed: Value = serde_json::from_str(lines.next().unwrap()).unwrap();
    assert_eq!(lines.collect::<Vec<_>>(), ["ValueError"; 4]);
    let layout = &packed["layout"];
    let offset = layout["offset"].as_i64().unwrap();
    let strides = &layout["strides"];
    let (a, b) = (strides[0].as_i64().unwrap(), strides[1].as_i64().unwrap());
    assert!(offset > 0 && b < 0);
    for i in 0..35 {
        let index = usize::try_from(offset + i / 7 * a + i % 7 * b).unwrap();
        assert_eq!(packed["values"][index].as_f64(), Some(i as f64));
    }
    let script = r#"
import os,sys,json,subprocess
from pathlib import Path
sys.path.insert(0,'tests')
import physical_model_ops as m
os.chdir(sys.argv[1])
run=subprocess.run
def call(cmd,**kw):
    if '--oracle' not in cmd: return run(cmd,**kw)
    Path(cmd[-1]).write_bytes(sys.stdin.buffer.read())
    return subprocess.CompletedProcess(cmd,0)
subprocess.run=call
m.run(Path.cwd()/'engine',Path('report'),timeout=float(sys.argv[2]))
"#;
    for fault in [
        "ok",
        "zero",
        "mismatch",
        "mlx",
        "fail",
        "timeout",
        "missing_rejection",
    ] {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        fixture(dir, "engine", "ops", fault);
        let mut cases = vec![json!({"expected":[0]}); 20];
        if fault == "missing_rejection" {
            cases[0]["expected_error"] = json!("unqualified shape");
        }
        let out = execute(
            python()
                .args(["-c", script])
                .arg(dir)
                .arg(if fault == "timeout" { "0.2" } else { "1" }),
            &serde_json::to_vec(&cases).unwrap(),
            Duration::from_secs(10),
        )
        .unwrap();
        let r = report(&dir.join("report/report.json"));
        let ok = fault == "ok";
        assert_eq!(out.status.success(), ok, "{fault} {out:?}");
        assert_eq!(r["parity"], ok);
        assert_eq!(r["status"], if ok { "validated" } else { "failed" });
        if !ok {
            let expected = match fault {
                "timeout" => "TimeoutExpired:",
                "fail" => "CalledProcessError:",
                _ => "RuntimeError:",
            };
            assert!(
                r["error"].as_str().unwrap().starts_with(expected),
                "{fault} {r}"
            );
        }
        check_pids(dir, "engine", 1);
    }
}

#[test]
fn flash_ar() {
    let tmp = tempdir().unwrap();
    let script = r#"
import json,sys
from unittest.mock import Mock
from pathlib import Path
sys.path.insert(0,'tests')
import physical_flash_ar_bridge as m
m.JsonProcess=Mock()
for context in json.load(sys.stdin):
    try: m.verify(Path('unused'),Path('unused'),Path(sys.argv[1]),{},context_length=context)
    except AssertionError: print(m.JsonProcess.call_count)
"#;
    let out = execute(
        python().args(["-c", script]).arg(tmp.path()),
        b"[0,1,255,257,4097,true,4096.0]",
        Duration::from_secs(10),
    )
    .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert_eq!(out.stdout.lines().collect::<Vec<_>>(), ["0"; 7]);
    let event =
        json!({"stats":{"generated_tokens":2.0,"decode_tokens":1},"token_hash":"9f850af1cbba074b"});
    assert_eq!(
        calls(
            "physical_flash_ar_bridge",
            "complete",
            &[json!([event, {}, "answer"])]
        )[0]["error"],
        "AssertionError"
    );
    prepare_fixture();
    for fault in [
        "ok",
        "hash",
        "count",
        "nonfinite",
        "mode",
        "empty",
        "invalid",
        "silent",
        "endless",
        "accept_invalid",
        "corrupt",
    ] {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        let ok = fault == "ok";
        let timeout = if matches!(fault, "silent" | "endless") {
            "0.2"
        } else {
            "2"
        };
        let context = if ok { "4096" } else { "256" };
        let out = run(
            python()
                .current_dir(dir)
                .env("FIXTURE_MODE", "ar")
                .env("FIXTURE_FAULT", fault)
                .env("PYTHONPATH", root())
                .arg(root().join("tests/physical_flash_ar_bridge.py"))
                .args([
                    env!("CARGO_BIN_EXE_fixture"),
                    "model",
                    "report.json",
                    "--timeout",
                    timeout,
                    "--context-length",
                    context,
                ]),
            15,
        );
        let r = report(&dir.join("report.json"));
        assert_eq!(out.status.success(), ok, "{fault} {out:?}");
        assert_eq!(r["parity"], ok);
        assert_eq!(r["status"], if ok { "verified" } else { "failed" });
        assert_eq!(fs::read_to_string(dir.join("context")).unwrap(), context);
        assert!(dir.join("report/events.jsonl").is_file());
        if ok {
            assert_eq!(r["completed"], 4);
            assert_eq!(r["cancelled"], json!(["context_usage", "delta"]));
        } else {
            let expected = match fault {
                "silent" | "endless" => "TimeoutError",
                "nonfinite" | "count" | "mode" => "ValueError",
                "invalid" => "RuntimeError('native JSON response must be an object')",
                _ => "AssertionError",
            };
            assert!(
                r["error"].as_str().unwrap().starts_with(expected),
                "{fault} {r}"
            );
        }
        check_pids(dir, "engine", 1);
    }
}
