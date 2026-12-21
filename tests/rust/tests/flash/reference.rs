use super::*;
use sha2::{Digest, Sha256};

const ORACLE: &str = "scripts/check-flash-reference.py";

fn query(body: &str, cases: &[Value]) -> Vec<Value> {
    let code = format!(
        r#"
import os,sys,json,runpy,numpy as np
from pathlib import Path
api=runpy.run_path('{ORACLE}')
{body}
for args in json.load(sys.stdin):
    try: result={{"ok":invoke(*args)}}
    except ValueError as e: result={{"error":str(e)}}
    print(json.dumps(result,allow_nan=False))
"#
    );
    crate::memory::batch(&code, cases)
}

#[test]
fn hidden_rows() {
    let tmp = tempdir().unwrap();
    let modes = [
        "dflash2",
        "dspark",
        "native",
        "ambiguous",
        "rounded",
        "missing",
        "hash",
        "size",
        "empty",
        "shape",
        "path",
        "old_norm",
        "nan",
    ];
    let mut cases = Vec::new();
    for mode in modes {
        let dir = tmp.path().join(mode);
        fs::create_dir(&dir).unwrap();
        let native = matches!(mode, "native" | "rounded" | "ambiguous");
        let mut bytes = Vec::new();
        for i in 1..=4 {
            let x = match mode {
                "rounded" => 1.0001,
                "nan" => f32::NAN,
                _ => i as f32,
            };
            bytes.extend(x.to_le_bytes().repeat(2560));
        }
        let mut data = json!({"status":if native{"complete_native_probe"}else{"complete_cpu_oracle"},
            "kind":if mode=="dspark"{"dspark"}else{"dflash2"},"proposals":if mode=="dspark"{4}else{3},
            "residual_norm":"sglang-3c560089-fp32-variance-bf16-residual",
            "arrays":{"hidden":{"file":"hidden.f32","shape":[4,2560],"count":10240,"sha256":format!("{:x}",Sha256::digest(&bytes))}}});
        match mode {
            "size" => bytes.push(0),
            "hash" => data["arrays"]["hidden"]["sha256"] = json!("0".repeat(64)),
            "empty" => data["status"] = json!("failed"),
            "shape" => data["arrays"]["hidden"]["shape"] = json!([4, 2559]),
            "path" => data["arrays"]["hidden"]["file"] = json!("../hidden.f32"),
            "old_norm" => data["residual_norm"] = json!("legacy"),
            _ => (),
        }
        fs::write(dir.join("hidden.f32"), bytes).unwrap();
        if native {
            fs::write(dir.join("native-probe.json"), data.to_string()).unwrap();
        }
        if !native && mode != "missing" || mode == "ambiguous" {
            fs::write(dir.join("oracle.json"), data.to_string()).unwrap();
        }
        cases.push(json!([dir]));
    }
    let result = query(
        "def invoke(path): return api['draft_head_input'](Path(path))[1].tolist()",
        &cases,
    );
    for (mode, r) in modes.into_iter().zip(result) {
        match mode {
            "native" | "dspark" | "dflash2" => {
                let expected: Vec<_> = (if mode == "dspark" { 1 } else { 2 }..=4)
                    .map(|i| vec![f64::from(i); 2560])
                    .collect();
                assert_eq!(r["ok"], json!(expected));
            }
            _ => {
                let error = r["error"].as_str().unwrap();
                assert!(
                    error.contains(match mode {
                        "ambiguous" | "missing" => mode,
                        "rounded" => "BF16",
                        "nan" => "nonfinite",
                        _ => "",
                    }) && !error.is_empty(),
                    "{mode}: {error}"
                );
            }
        }
    }
}

#[test]
fn tokens_and_circular_ngrams() {
    let tokens = |n| vec!["1"; n].join(",");
    let args = [
        "0,248319",
        &tokens(32),
        "",
        "-1",
        "248320",
        "1,",
        "hello",
        &tokens(33),
    ]
    .map(|s| json!([s]));
    let rows = calls(ORACLE, "parse_tokens", &args);
    assert_eq!(rows[0]["ok"], json!([0, 248319]));
    assert_eq!(rows[1]["ok"], json!(vec![1; 32]));
    rejected(&rows[2..], "ValueError");
    let rows = query(
        r#"
def invoke(n,dtype,scale):
    words=np.random.default_rng(771).integers(0,65536,41,dtype=np.uint16)
    words[0]=scale
    return [words.tolist(),api['decode_ngram'](words[:n].astype(dtype)).tolist()]
"#,
        &[
            json!([41, "uint16", 0x3800]),
            json!([40, "uint16", 0x3800]),
            json!([41, "uint32", 0x3800]),
            json!([41, "uint16", 0x7e00]),
        ],
    );
    let words: Vec<u16> = serde_json::from_value(rows[0]["ok"][0].clone()).unwrap();
    let actual: Vec<f32> = serde_json::from_value(rows[0]["ok"][1].clone()).unwrap();
    assert_eq!((words.len(), actual.len()), (41, 160));
    for (i, &value) in actual.iter().enumerate() {
        let mut code = 0u32;
        for lag in 0..4 {
            let (word, shift) = mlxl3_regression::predecessor(i as u8, lag).unwrap();
            code |= u32::from((words[word] >> shift) & 15) << (4 * lag);
        }
        let expected = mul1(u16::try_from(code).unwrap());
        assert_eq!(value, expected.to_f32() * 0.5, "symbol {i}");
    }
    for r in &rows[1..3] {
        assert_eq!(r["error"], "invalid ngram record");
    }
    assert!(rows[3]["error"].as_str().unwrap().contains("nonfinite"));
}

#[test]
fn tensor_files() {
    let tmp = tempdir().unwrap();
    let header = json!({"x":{"dtype":"BF16","shape":[2,2],"data_offsets":[0,8]}}).to_string();
    let mut bytes = Vec::from((header.len() as u64).to_le_bytes());
    bytes.extend(header.as_bytes());
    for x in [0x3f80u16, 0x4000, 0x4040, 0x4080] {
        bytes.extend(x.to_le_bytes());
    }
    let mut args = Vec::new();
    for kind in ["replace", "truncate", "duplicate"] {
        let dir = tmp.path().join(kind);
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("model-a.safetensors"), &bytes).unwrap();
        if kind == "duplicate" {
            fs::write(dir.join("model-b.safetensors"), &bytes).unwrap();
        }
        args.push(json!([dir, kind]));
    }
    let rows = query(
        r#"
from unittest.mock import patch
def invoke(path,kind):
    root=Path(path)
    file=root/'model-a.safetensors'
    if kind=='duplicate':
        with patch.object(os,'close',wraps=os.close) as close:
            try: api['Store'](root)
            except ValueError as e: return [str(e),close.call_count]
        return None
    store=api['Store'](root)
    try:
        if kind=='truncate':
            file.write_bytes(b'short')
            return store.read('x').tolist()
        results=[]
        for row in [1,-1,2]:
            try: results.append(store.read('x',row).tolist())
            except ValueError: results.append('ValueError')
        replacement=root/'replacement'
        replacement.write_bytes(b'bad')
        replacement.replace(file)
        return results+[store.read('x',0).tolist()]
    finally:
        store.close()
        store.close()
"#,
        &args,
    );
    assert_eq!(
        rows[0]["ok"],
        json!([[3., 4.], "ValueError", "ValueError", [1., 2.]])
    );
    assert!(rows[1]["error"].as_str().unwrap().contains("truncated"));
    assert!(rows[2]["ok"][0].as_str().unwrap().contains("duplicate"));
    assert_eq!(rows[2]["ok"][1], 2);
}

#[test]
fn probe() {
    let tmp = tempdir().unwrap();
    for width in [2560, 10240] {
        let mut args = Vec::new();
        let values: Vec<_> = (0..width)
            .map(|i| (-1. + 2. * f64::from(i) / f64::from(width - 1)) as f32)
            .collect();
        for i in 0..8 {
            let mut raw: Vec<_> = values.iter().flat_map(|x| x.to_le_bytes()).collect();
            let file = format!("{width}-{i}.f32");
            let mut entry = json!({"file":file,"shape":[1,1,width],"count":width});
            match i {
                1 => entry["count"] = json!(0),
                2 => entry["shape"] = json!([1, width]),
                3 => entry["shape"] = json!([0, 1, width]),
                4 => raw.clear(),
                5 => {
                    raw.pop();
                }
                6 => raw.push(1),
                7 => raw[..4].copy_from_slice(&f32::NAN.to_le_bytes()),
                _ => (),
            }
            fs::write(tmp.path().join(file), raw).unwrap();
            args.push(json!([tmp.path(), entry, width]));
        }
        let rows = query(
            "def invoke(path,entry,w): return api['probe_input'](Path(path),entry,w).tolist()",
            &args,
        );
        assert_eq!(rows[0]["ok"], json!([[values]]));
        for (i, r) in rows.iter().enumerate().skip(1) {
            assert!(r["error"].as_str().unwrap().contains(match i {
                1..=3 => "shape/count",
                4..=6 => "bytes",
                _ => "nonfinite",
            }));
        }
    }
    let flags = [
        "--norm-only",
        "--projections-only",
        "--attention-only fixture",
        "--mtp-only fixture",
    ];
    for (i, a) in flags.iter().enumerate() {
        for b in &flags[i + 1..] {
            let out = run(
                python()
                    .arg(root().join(ORACLE))
                    .args(["model", "output"])
                    .args(a.split_whitespace())
                    .args(b.split_whitespace())
                    .current_dir(tmp.path()),
                10,
            );
            assert_eq!(out.status.code(), Some(2), "{out:?}");
            assert!(out.stderr.contains("choose a single probe mode"), "{out:?}");
        }
    }
}
