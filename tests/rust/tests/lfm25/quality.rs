use super::*;
use std::f64::consts::LN_2;
const QUALITY: &str = "eval_lfm25_quality";

#[test]
fn ranges() {
    let rows = calls(
        QUALITY,
        "window_count",
        &[
            json!([8, 2]),
            json!([0, 1]),
            json!([1, 0]),
            json!([-1, 2]),
            json!([3, 2]),
            json!([2, -1]),
        ],
    );
    assert_eq!(rows[0]["ok"], 4);
    outcomes(&rows[1..], "ValueError");
    let mut cases = Vec::new();
    let mut expected = Vec::new();
    for n in 1..=16u8 {
        for a in -1..=i16::from(n) {
            for b in -1..=i16::from(n) {
                cases.push(json!([n, a, b]));
                expected.push(mlxl3_regression::scored_positions(n, a, b));
            }
        }
    }
    for (r, want) in calls(QUALITY, "scored_count", &cases).iter().zip(expected) {
        if let Some(n) = want {
            assert_eq!(r["ok"], n);
        } else {
            assert_eq!(r["error"], "ValueError");
        }
    }
}

fn close(v: &Value, want: f64) {
    assert!((v.as_f64().unwrap() - want).abs() < 1e-10, "{v} != {want}");
}

#[test]
fn losses() {
    let mut args = vec![json!([[3f64.ln(), 0], [0, 0], 0])];
    let mut expected = vec![[(4f64 / 3.).ln(), LN_2, 0.5 * ((2f64 / 3.).ln() + LN_2)]];
    let mut seed = 184u64;
    let mut random = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 32) as f64 / u32::MAX as f64 * 8. - 4.
    };
    // Direct probabilities, independent of production's shifted log-softmax.
    let distribution = |v: &[f64]| {
        let total: f64 = v.iter().map(|x| x.exp()).sum();
        v.iter().map(|x| x.exp() / total).collect::<Vec<_>>()
    };
    for n in 1..=16 {
        let x: Vec<_> = (0..n).map(|_| random()).collect();
        let y: Vec<_> = (0..n).map(|_| random()).collect();
        let (p, q) = (distribution(&x), distribution(&y));
        let kl: f64 = (0..n).map(|i| q[i] * (q[i] / p[i]).ln()).sum();
        for i in 0..n {
            for (dx, dy) in [(0., 0.), (2048., -1024.)] {
                args.push(json!([
                    x.iter().map(|v| v + dx).collect::<Vec<_>>(),
                    y.iter().map(|v| v + dy).collect::<Vec<_>>(),
                    i
                ]));
                expected.push([-p[i].ln(), -q[i].ln(), kl]);
            }
            args.push(json!([x, x, i]));
            expected.push([-p[i].ln(), -p[i].ln(), 0.]);
        }
    }
    args.extend([
        json!([[], [], 0]),
        json!([["__NONFINITE_NAN__"], [0], 0]),
        json!([["__NONFINITE_INF__"], [0], 0]),
        json!([[[0]], [0], 0]),
        json!([[0], [0, 0], 0]),
        json!([[0], [0], -1]),
        json!([[0], [0], 1]),
        json!([[0], [0], true]),
    ]);
    let rows = calls(QUALITY, "losses", &args);
    outcomes(&rows[expected.len()..], "ValueError");
    for (row, want) in rows.iter().zip(expected) {
        let a = row["ok"].as_array().unwrap();
        assert_eq!(a.len(), 3);
        for (v, w) in a.iter().zip(want) {
            close(v, w);
        }
        if want[2] == 0. {
            assert_eq!(a[2].as_f64(), Some(0.));
        }
    }
}

#[test]
fn deadlines() {
    let tmp = tempdir().unwrap();
    let rows = batch(
        r#"
import sys,json,numpy as np
from pathlib import Path
from types import SimpleNamespace
sys.path.insert(0,'benchmarks')
import eval_lfm25_quality as q
q.time=SimpleNamespace(monotonic=lambda:now)
class Clock:
    def __init__(self,*args,**kw):
        self.buffer=b''
        self.process=SimpleNamespace(wait=lambda timeout:0,stdout=SimpleNamespace(read=lambda:b''))
    def __enter__(self): return self
    def __exit__(self,*args): pass
    def receive(self,deadline):
        global now
        limits.append(deadline)
        now+=1.5
        if now>=deadline: raise TimeoutError
        return {'token':0,'logits':[0,0]}
q.JsonProcess=Clock
for folder,budget in json.load(sys.stdin):
    now,limits=0,[]
    root=Path(folder)
    try: result=q.native_window('exe',root,[0]*4,[1]*4,np.zeros((4,2)),root/'stderr',budget,response_timeout=2)
    except TimeoutError: result='timeout'
    print(json.dumps([result,limits]))
"#,
        &[json!([tmp.path(), 8]), json!([tmp.path(), 5])],
    );
    assert_eq!(rows[0][0]["tokens"], 4);
    assert_eq!(rows[1][0], "timeout");
    for (r, last) in rows.iter().zip([6.5, 5.]) {
        let actual: Vec<_> = r[1]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        assert_eq!(actual, [2., 3.5, 5., last]);
    }
}

#[test]
fn native_windows() {
    let tmp = tempdir().unwrap();
    let mut args = Vec::new();
    for (fault, first, last) in [
        ("ok", json!(0), 1),
        ("ok", json!(1), 1),
        ("first_nonfinite", json!(1), 1),
        ("extra", json!(1), 1),
        ("short", json!(1), 1),
        ("short", json!(0), 1),
        ("extra", json!(0), 1),
        ("nonfinite", json!(0), 1),
        ("boolean", json!(0), 1),
        ("wrong_token", json!(0), 1),
        ("malformed", json!(0), 1),
        ("silent", json!(0), 1),
        ("exit_error", json!(0), 1),
        ("silent", json!(0), 1),
        ("absent", json!(0), -1),
        ("absent", json!(2), 2),
        ("absent", json!(-1), 1),
        ("absent", json!(1), 0),
        ("absent", json!(true), 1),
        ("teacher", json!(1), 1),
        ("label", json!(1), 1),
    ] {
        let index = args.len();
        let dir = tmp.path().join(index.to_string());
        fs::create_dir(&dir).unwrap();
        if index < 14 {
            fixture(&dir, "native", "quality", fault);
        }
        let teacher = if index == 1 {
            json!(3f64.ln())
        } else if fault == "teacher" {
            json!("__NAN__")
        } else {
            json!(0.)
        };
        let label = if fault == "label" {
            json!(true)
        } else {
            json!(1)
        };
        args.push(json!([
            dir,
            first,
            last,
            teacher,
            label,
            if index == 13 {
                10.
            } else if index >= 5 {
                0.5
            } else {
                2.
            },
            if index == 13 { json!(0.3) } else { Value::Null }
        ]));
    }
    let rows = batch(
        r#"
import os,sys,json,numpy as np
from pathlib import Path
sys.path.insert(0,'benchmarks')
import eval_lfm25_quality as q
for folder,first,last,x,label,budget,response in json.load(sys.stdin):
    d=Path(folder)
    os.chdir(d)
    try: result=q.native_window(d/'native',d,[0,1],[label,0],np.array([[x,0.],[0.,0.]]),d/'stderr',budget,score_first=first,score_last=last,response_timeout=response)
    except (ValueError,RuntimeError,TimeoutError) as e: result=[type(e).__name__,str(e)]
    print(json.dumps(result,allow_nan=False))
"#,
        &args,
    );
    for (i, r) in rows.iter().enumerate() {
        let dir = tmp.path().join(i.to_string());
        check_pids(&dir, "native", usize::from(i < 14));
        match i {
            0 | 1 => {
                assert_eq!(r["tokens"], 2 - i);
                assert_eq!(r["greedy_matches"], 2 - i);
                close(&r["nll"], LN_2);
                close(&r["bf16_nll"], LN_2);
                close(&r["kl"], 0.);
            }
            11 | 13 => {
                assert_eq!(r[0], "TimeoutError");
                assert!(r[1].as_str().unwrap().contains("timed out"));
            }
            2..=12 => assert!(r[0] == "ValueError" || r[0] == "RuntimeError", "{i}: {r}"),
            _ => {
                assert_eq!(r[0], "ValueError");
                assert!(!dir.join("stderr").exists());
            }
        }
    }
}

// NPY 1.0, little-endian FP32, two rows, zero logits.
fn teacher(dir: &Path, width: usize) -> PathBuf {
    let mut bytes = b"\x93NUMPY\x01\x00\x76\x00".to_vec();
    bytes.extend(
        format!("{{'descr': '<f4', 'fortran_order': False, 'shape': (2, {width}), }}").as_bytes(),
    );
    bytes.resize(127, b' ');
    bytes.push(b'\n');
    bytes.resize(128 + 8 * width, 0);
    let p = dir.join("teacher-00.npy");
    fs::write(&p, bytes).unwrap();
    p
}

#[test]
fn quality_cli() {
    let script = r#"
import sys,os,types
from pathlib import Path
sys.path.insert(0,str(Path('benchmarks').resolve()))
import eval_lfm25_quality as q
sys.modules['transformers']=types.SimpleNamespace(PreTrainedTokenizerFast=types.SimpleNamespace(from_pretrained=lambda _:types.SimpleNamespace(encode=lambda _:[0,1,0])))
os.chdir(sys.argv[1])
q.main(sys.argv[1:])
"#;
    for width in [2, 3] {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        fixture(dir, "native", "quality", "ok");
        save(dir, "config.json", json!({"vocab_size":2}));
        fs::write(dir.join("data"), "corpus").unwrap();
        teacher(dir, width);
        let mut cmd = python();
        cmd.args(["-c", script])
            .arg(dir)
            .arg(dir)
            .arg("--native-binary")
            .arg(dir.join("native"))
            .args([
                "--data",
                "data",
                "--teacher-dir",
                ".",
                "--work-dir",
                "work",
                "--output",
                "quality.json",
                "--tokens",
                "2",
                "--window",
                "2",
            ]);
        let out = run(&mut cmd, 12);
        let path = dir.join("quality.json");
        let data = report(&path);
        assert_eq!(out.status.success(), width == 2, "{out:?}");
        if width == 2 {
            assert_eq!(data["status"], "complete");
            assert_eq!(data["windows"].as_array().unwrap().len(), 1);
            assert_eq!(data["windows"][0]["tokens"], 2);
            for k in ["native", "bf16"] {
                close(&data[k]["perplexity"], 2.);
            }
            for k in ["mean_kl_bf16_to_native", "ppl_change_percent"] {
                close(&data[k], 0.);
            }
        } else {
            assert!(out.stderr.contains("invalid BF16 teacher logits"));
            assert_eq!(data["status"], "failed");
            assert_eq!(data["windows"], json!([]));
            assert!(data.get("native").is_none() && data["elapsed_seconds"].as_f64().unwrap() > 0.);
        }
        let before = fs::read(&path).unwrap();
        assert_eq!(run(&mut cmd, 12).status.code(), Some(2));
        assert_eq!(fs::read(path).unwrap(), before);
        check_pids(dir, "native", usize::from(width == 2));
    }
}

#[test]
fn candidate() {
    let results = calls(
        "eval_lfm25_candidate",
        "ppl_gate",
        &[
            json!([28.1536261114, 26.8616281999, 28.1536261114]),
            json!([2, 1.95, 2]),
            json!([2.1, 1.95, 2]),
            json!([0, 1.95, 2]),
            json!([-1, 1.95, 2]),
            json!(["__NONFINITE_NAN__", 1.95, 2]),
            json!(["__NONFINITE_INF__", 1.95, 2]),
        ],
    );
    for (r, want) in results.iter().zip([true, true, false]) {
        assert_eq!(r["ok"], want);
    }
    outcomes(&results[3..], "ValueError");
    for fault in [
        "ok",
        "ids",
        "teacher",
        "labels",
        "binary",
        "incomplete",
        "empty",
        "native",
    ] {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        fixture(
            dir,
            "native",
            "quality",
            if fault == "native" {
                "first_nonfinite"
            } else {
                "ok"
            },
        );
        let hash = |path: PathBuf| sha(fs::read(path).unwrap());
        let path = teacher(dir, 2);
        let ids = [0u32, 1, 0];
        let mut baseline =
            json!({"status":"complete","native_sha256":hash(dir.join("native")),"cases":{}});
        for (name, first) in [("main-8192", 0), ("bos-paired", 1)] {
            save(dir, &format!("{name}.json"), json!(ids));
            baseline["cases"][name] = json!({"input_tokens":2,"window":2,"scored_tokens":2-first,"score_first":first,"score_last":1,
                "token_sha256":sha(ids.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>()),"teacher_dir":dir,
                "teacher_files":{"teacher-00.npy":hash(path.clone())},"windows":[{"tokens":2-first,"bf16_nll":LN_2,"kl":0.1}],
                "native":{"perplexity":1.95},"bf16":{"perplexity":2},"mean_kl_bf16_to_native":0.1});
        }
        match fault {
            "ids" => save(dir, "bos-paired.json", json!([0, 0, 0])),
            "teacher" => {
                let mut b = fs::read(&path).unwrap();
                b[128..132].copy_from_slice(&1f32.to_le_bytes());
                fs::write(path, b).unwrap();
            }
            "labels" => baseline["cases"]["bos-paired"]["windows"][0]["bf16_nll"] = json!(5),
            "binary" => baseline["native_sha256"] = json!("wrong"),
            "incomplete" => baseline["status"] = json!("failed"),
            "empty" => baseline["cases"] = json!({}),
            _ => (),
        }
        save(dir, "baseline.json", baseline);
        let mut cmd = python();
        cmd.current_dir(dir)
            .arg(root().join("benchmarks/eval_lfm25_candidate.py"))
            .args([
                "--baseline",
                "baseline.json",
                "--ids-dir",
                ".",
                "--model",
                ".",
                "--binary",
            ])
            .arg(dir.join("native"))
            .args(["--output", "result.json", "--timeout", "2"]);
        let out = run(&mut cmd, 12);
        let ok = fault == "ok";
        assert_eq!(out.status.success(), ok, "{fault} {out:?}");
        let path = dir.join("result.json");
        let data = report(&path);
        assert_eq!(data["status"], if ok { "complete" } else { "failed" });
        assert_eq!(data["quality_passed"], ok);
        assert_eq!(data["publication"], false);
        if ok {
            for (key, n) in [("bos-paired", 1), ("main-8192", 2)] {
                let c = &data["cases"][key];
                assert_eq!(c["scored_tokens"], n);
                close(&c["native"]["perplexity"], 2.);
                close(&c["mean_kl_bf16_to_native"], 0.);
            }
            let before = fs::read(&path).unwrap();
            let out = run(&mut cmd, 12);
            assert!(!out.status.success() && out.stderr.contains("FileExistsError"));
            assert_eq!(fs::read(path).unwrap(), before);
        } else {
            assert!(matches!(
                data["error"]["type"].as_str(),
                Some("ValueError" | "RuntimeError")
            ));
        }
        check_pids(
            dir,
            "native",
            if ok {
                2
            } else {
                usize::from(fault == "native")
            },
        );
    }
}
