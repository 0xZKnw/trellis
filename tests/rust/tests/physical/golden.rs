use super::*;
use sha2::{Digest, Sha256};

fn keys(data: &Value) -> BTreeSet<&str> {
    data.as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect()
}
fn strings(data: &Value) -> BTreeSet<&str> {
    data.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap())
        .collect()
}
fn digest(data: &Value) {
    let s = data["sha256"].as_str().unwrap();
    assert!(s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit()));
}

#[test]
fn expectations() {
    let records = memory::batch(
        r#"
import sys,json
sys.path.insert(0,'tests')
import physical_convert_prepare as prepare, physical_convert_module as module, physical_convert_model as model
for _ in json.load(sys.stdin):
    models={k:[a,*rest] for k,(a,builder,*rest) in model.CASES.items()}
    print(json.dumps([[prepare.CASES,prepare.SETS,prepare.load('prepare')],[module.CASES,module.SETS,module.load('module'),module.STATS],[models,model.SETS,model.load('model'),model.PLAN_FIELDS,model.MANIFEST]],allow_nan=False))
"#,
        &[Value::Null],
    );
    let data = &records[0];
    let mut retried = false;
    for (index, n) in [(0, 11), (1, 7)] {
        let cases = data[index][0].as_array().unwrap();
        let sets = &data[index][1];
        let golden = &data[index][2];
        assert_eq!(cases.len(), n);
        assert_eq!(keys(golden).len(), n);
        let indices = |name: &str| {
            sets[name]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_u64().unwrap() as usize)
                .collect::<BTreeSet<_>>()
        };
        assert_eq!(indices("full"), (0..n).collect());
        assert!(indices("smoke").is_subset(&indices("full")));
        for (i, case) in cases.iter().enumerate() {
            let frozen = &golden[i.to_string()];
            assert_eq!(frozen["seed"], 20261202 + i);
            assert_eq!(&frozen["case"], case);
            let (r, c) = (case[0].as_u64().unwrap(), case[1].as_u64().unwrap());
            if index == 0 {
                let input = &frozen["input"];
                digest(input);
                assert_eq!(
                    input,
                    &json!({"dtype":"<f4","shape":[r,c],"sha256":input["sha256"]})
                );
                let expected = &frozen["expected"];
                for key in ["hessian", "factor"] {
                    let entry = &expected[key];
                    assert_eq!(entry["dtype"], "<f4");
                    assert_eq!(entry["shape"], json!([c, c]));
                    digest(entry);
                }
                assert!(expected["diag_mean"].as_f64().unwrap() > 0.);
                assert!(expected["dead"].is_u64());
                retried |= expected["retries"].as_u64().unwrap() > 0;
            } else {
                let packed = &frozen["packed"];
                digest(packed);
                assert_eq!(
                    packed,
                    &json!({"dtype":"<u2","shape":[r/16,c/16,16*case[3].as_u64().unwrap()],"sha256":packed["sha256"]})
                );
                assert_eq!(frozen["suh"]["shape"], json!([r]));
                assert_eq!(frozen["svh"]["shape"], json!([c]));
                let inputs = frozen["inputs"].as_array().unwrap();
                assert_eq!(inputs.len(), 2);
                for (i, shape, dtype) in
                    [(0, json!([r, c]), "<f4"), (1, json!([case[2], r]), "<f2")]
                {
                    assert_eq!(inputs[i]["shape"], shape);
                    assert_eq!(inputs[i]["dtype"], dtype);
                }
                assert_eq!(keys(&frozen["scalars"]), strings(&data[index][3]));
            }
        }
    }
    assert!(retried);
    let cases = &data[2][0];
    let sets = &data[2][1];
    let golden = &data[2][2];
    assert_eq!(keys(cases).len(), 6);
    assert_eq!(keys(cases), keys(golden));
    assert_eq!(
        keys(cases),
        sets.as_object()
            .unwrap()
            .values()
            .flat_map(strings)
            .collect()
    );
    for name in keys(golden) {
        let frozen = &golden[name];
        for (i, k) in ["family", "bits", "head_bits", "codebook", "shard_size_gb"]
            .iter()
            .enumerate()
        {
            assert_eq!(frozen[k], cases[name][i], "{name} {k}");
        }
        let files = &frozen["files"];
        assert!(!keys(files).contains(data[2][4].as_str().unwrap()));
        assert!(keys(files).contains("quantization_config.json"));
        assert!(keys(files).iter().any(|k| k.ends_with(".safetensors")));
        for file in files.as_object().unwrap().values() {
            assert!(file["bytes"].as_u64().unwrap() > 0);
            digest(file);
        }
        let uniform = frozen["plan_mode"] == "fixed_uniform";
        let mut fields = BTreeSet::from(["bit_plan"]);
        if !uniform {
            fields.extend(strings(&data[2][3]));
        }
        assert_eq!(keys(&frozen["plan"]), fields);
        let scores = frozen["scores"].as_array().unwrap();
        assert_eq!(scores.is_empty(), uniform);
        let score = |r: &Value| {
            (
                r[0].as_str().unwrap().to_owned(),
                r[1].as_f64().unwrap(),
                r[2].as_f64().unwrap(),
            )
        };
        assert!(scores.iter().map(score).is_sorted());
    }
}

#[test]
fn malformed_and_order() {
    let tmp = tempdir().unwrap();
    let a = tmp.path().join("wrong");
    let b = tmp.path().join("empty");
    fs::write(&a, r#"{"schema":2,"harnesses":{"prepare":{"0":{}}}}"#).unwrap();
    fs::write(&b, r#"{"schema":1,"harnesses":{"prepare":{}}}"#).unwrap();
    let rows = memory::batch(
        r#"
import sys,json,numpy as np
from pathlib import Path
sys.path.insert(0,'tests')
import converter_golden as m
x=np.arange(12,dtype='<f4').reshape(3,4)
for i,path in json.load(sys.stdin):
    try:
        if path:
            m.GOLDEN=Path(path)
            result=m.load('prepare')
        elif i==6: result=m.bytes_digest(b'')
        else: result=m.array_digest([x,x.astype('>f4'),np.asfortranarray(x),x.T,np.zeros((0,4),np.float32),np.array([1.,np.nan],np.float32)][i])
    except ValueError as e: result=str(e)
    print(json.dumps(result))
"#,
        &[
            json!([0, null]),
            json!([1, null]),
            json!([2, null]),
            json!([3, null]),
            json!([4, null]),
            json!([5, null]),
            json!([6, null]),
            json!([7, a]),
            json!([8, b]),
        ],
    );
    let bytes: Vec<u8> = (0..12).flat_map(|i| (i as f32).to_le_bytes()).collect();
    let expected =
        json!({"shape":[3,4],"dtype":"<f4","sha256":format!("{:x}",Sha256::digest(bytes))});
    for row in &rows[..3] {
        assert_eq!(row, &expected);
    }
    assert_ne!(rows[3]["sha256"], expected["sha256"]);
    assert_eq!(rows[3]["shape"], json!([4, 3]));
    for (r, reason) in
        rows[4..]
            .iter()
            .zip(["empty", "nonfinite", "empty", "schema", "no frozen cases"])
    {
        assert!(r.as_str().unwrap().contains(reason));
    }
}
