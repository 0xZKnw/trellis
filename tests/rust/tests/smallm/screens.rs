use super::*;
use half::f16;

#[test]
fn refusals() {
    let tmp = tempdir().unwrap();
    let mut cases = Vec::new();
    let mut add = |screen: &str, opts: Vec<&str>, fault: &str, partial: Value| {
        let output = tmp.path().join(format!("{}.json", cases.len()));
        if fault == "existing" {
            fs::write(&output, "negative evidence").unwrap();
        }
        cases.push(json!([screen, tmp.path(), output, opts, fault, partial]));
    };
    add("_tensor", vec![], "disabled", Value::Null);
    for screen in ["", "_gdn", "_inventory", "_tensor", "_reuse"] {
        for n in if screen == "_reuse" {
            ["0", "7", "9"]
        } else {
            ["0", "-1", "invalid"]
        } {
            add(screen, vec!["--iterations", n], "invalid", Value::Null);
        }
        add(screen, vec![], "existing", Value::Null);
        if screen == "_reuse" {
            continue;
        }
        if !screen.is_empty() {
            add(screen, vec![], "empty", json!({}));
        }
        let partial = match screen {
            "" => json!({"inventory":[{}],"checks":[{"passed_fixture":true}],"timings":[]}),
            "_inventory" => json!({"rows":[{"visited":true}]}),
            _ => json!({"checks":[{"visited":true}],"timings":[]}),
        };
        for fault in ["interrupt", "divergence"] {
            add(screen, vec![], fault, partial.clone());
        }
    }
    let table = "--codebook-table";
    add("_reuse", vec!["--rows", "4", table], "invalid", Value::Null);
    for fault in ["incomplete", "interrupt", "divergence"] {
        add(
            "_reuse",
            vec![table],
            fault,
            json!({"checks":[],"timings":[],"table":{"count":65536,"bit_exact_cpu_gpu":false}}),
        );
        for rows in ["2", "4"] {
            add(
                "_reuse",
                vec!["--rows", rows],
                fault,
                json!({"checks":[{"visited":true}]}),
            );
        }
    }
    for fault in ["table_parity", "table_count", "mutation"] {
        add(
            "_reuse",
            vec![table],
            fault,
            json!({"checks":vec![json!({"bit_exact":true});8],"timings":vec![json!({"status":"complete"});4],
            "table":{"count":if fault=="table_count"{65535}else{65536},"bit_exact_cpu_gpu":fault!="table_parity"},
            "mutation":{"rejected":true,"different_fp32_words":usize::from(fault!="mutation")}}),
        );
    }
    let rows = memory::batch(
        r#"
import os,sys,json,importlib,contextlib,io
from unittest.mock import patch
sys.path.insert(0,'benchmarks')
for screen,path,out,args,fault,data in json.load(sys.stdin):
    module=importlib.import_module('benchmark_smallm'+screen)
    if fault=='disabled': os.environ.pop('MLXL3_EXPERIMENTAL_SMALLM_TENSOR',None)
    else: os.environ['MLXL3_EXPERIMENTAL_SMALLM_TENSOR']='1'
    def fake(*args):
        report=args[2] if screen else args[3]
        report.update(data)
        if screen=='_reuse': args[3]()
        if fault=='interrupt': raise KeyboardInterrupt
        if fault=='divergence': raise AssertionError('different bits')
    with patch.object(module,'run',side_effect=fake) as run,contextlib.redirect_stderr(io.StringIO()):
        try: module.main(['--checkpoint',path,'--output',out,*args])
        except (SystemExit,KeyboardInterrupt,AssertionError) as e:
            print(json.dumps([type(e).__name__,str(e),run.call_count]))
"#,
        &cases,
    );
    for (a, row) in cases.iter().zip(rows) {
        let path = Path::new(a[2].as_str().unwrap());
        if a[5].is_null() {
            assert_eq!(row, json!(["SystemExit", "2", 0]), "{a}");
            if a[4] == "existing" {
                assert_eq!(fs::read_to_string(path).unwrap(), "negative evidence");
            } else {
                assert!(!path.exists());
            }
        } else {
            assert_eq!(row[2], 1);
            assert_eq!(
                row[0],
                if a[4] == "interrupt" {
                    "KeyboardInterrupt"
                } else {
                    "AssertionError"
                }
            );
            if a[4] == "empty" {
                assert!(row[1].as_str().unwrap().contains("incomplete"));
            }
            let r = report(path);
            assert!(r["status"] == "failed" && r["parity"] == false);
            for (key, value) in a[5].as_object().unwrap() {
                assert_eq!(&r[key], value);
            }
        }
    }
}

fn shard(dir: &Path, header: Value, bytes: &[u8]) {
    let mut raw = serde_json::to_vec(&header).unwrap();
    raw.resize(raw.len().next_multiple_of(8), b' ');
    let mut out = fs::File::create(dir.join("model.safetensors")).unwrap();
    out.write_all(&(raw.len() as u64).to_le_bytes()).unwrap();
    out.write_all(&raw).unwrap();
    out.write_all(bytes).unwrap();
}

#[test]
fn bounds() {
    let tmp = tempdir().unwrap();
    shard(
        tmp.path(),
        json!({"a":{"dtype":"F16","shape":[2],"data_offsets":[0,4]}}),
        &[0, 60, 0, 64],
    );
    let rows = memory::batch(
        r#"
from benchmarks.benchmark_smallm import Checkpoint
from pathlib import Path
import sys,json
for path in json.load(sys.stdin):
    c=Checkpoint(Path(path))
    a=c.load('a')
    c.tensors['a'][2]['data_offsets']=[4,8]
    try: c.load('a')
    except ValueError as e: print(json.dumps([str(a.dtype),a.tolist(),str(e)]))
"#,
        &[json!(tmp.path())],
    );
    assert_eq!(rows[0][0], "float16");
    assert_eq!(rows[0][1], json!([1., 2.]));
    assert!(rows[0][2].as_str().unwrap().contains("outside shard"));
}

fn checkpoint(dir: &Path, fault: &str) {
    let mut header = json!({});
    let mut data = Vec::new();
    for i in 0..16 {
        let d = (i / 4 + 1) * 128;
        let c = (i % 4 + 1) * 128;
        let scale = match fault {
            "nan" => f16::NAN,
            "partial" if i == 1 => f16::NAN,
            "inf" => f16::INFINITY,
            _ => f16::ONE,
        };
        for (name, shape, value, ty) in [
            ("trellis", vec![d / 16, c / 16, 16], f16::ZERO, "I16"),
            ("suh", vec![d], f16::ONE, "F16"),
            ("svh", vec![c], scale, "F16"),
        ] {
            let start = data.len();
            for _ in 0..shape.iter().product::<usize>() {
                data.extend(value.to_le_bytes());
            }
            header[format!("model.language_model.layers.{i}.self_attn.q_proj.{name}")] =
                json!({"dtype":ty,"shape":shape,"data_offsets":[start,data.len()]});
        }
    }
    shard(dir, header, &data);
}

#[test]
fn inventory() {
    let tmp = tempdir().unwrap();
    let faults = [
        "finite",
        "nan",
        "inf",
        "overflow",
        "late_overflow",
        "partial",
    ];
    let cases = faults.map(|fault| {
        let dir = tmp.path().join(fault);
        fs::create_dir(&dir).unwrap();
        checkpoint(&dir, fault);
        json!([
            dir,
            match fault {
                "overflow" => 1,
                "late_overflow" => 4,
                _ => 0,
            }
        ])
    });
    let rows = memory::batch(
        r#"
import sys,json,numpy as np,contextlib,io
from types import SimpleNamespace
sys.path.insert(0,'benchmarks')
import benchmark_smallm_inventory as m
mx=SimpleNamespace(array=np.array,float16=np.float16,uint32=np.uint32,concatenate=np.concatenate,
    hadamard_transform=lambda x,scale:x,eval=lambda *args:None,tile=np.tile,tanh=np.tanh)
sys.modules.update({'mlx':SimpleNamespace(core=mx),'mlx.core':mx})
def qmv(_,shape,rows,*geometry):
    calls=0
    def project(*inputs):
        nonlocal calls
        calls+=1
        return np.full((rows,1,sum(shape['widths'])),1e10 if limit and calls>=limit else 1,np.float32)
    return project
def paired(_,functions,iterations,steps=1):
    timed.append([steps,all(bool(np.isfinite(f(steps)).all()) for f in functions)])
    return {'medians_ms':[None,None]}
m.qmv=qmv
m.paired=paired
for folder,limit in json.load(sys.stdin):
    timed=[]
    with np.errstate(over='ignore',invalid='ignore'),contextlib.redirect_stdout(io.StringIO()):
        try: m.main(['--checkpoint',folder,'--output',folder+'/result.json'])
        except AssertionError as e: error=str(e)
        else: error=None
    print(json.dumps([error,timed]))
"#,
        &cases,
    );
    for (fault, row) in faults.into_iter().zip(rows) {
        let r = report(&tmp.path().join(fault).join("result.json"));
        let ok = fault == "finite";
        assert_eq!(r["status"], if ok { "complete" } else { "failed" });
        assert_eq!(r["parity"], ok);
        if ok {
            assert!(row[0].is_null());
        } else {
            assert_eq!(row[0], "non-finite dependent output");
        }
        let n = match fault {
            "finite" => 80,
            "partial" => 5,
            _ => 0,
        };
        assert_eq!(r["rows"].as_array().unwrap().len(), n);
        assert_eq!(row[1], json!([(1, true), (8, true)].repeat(n)));
    }
}
