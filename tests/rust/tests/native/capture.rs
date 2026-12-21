use super::*;
use sha2::{Digest, Sha256};

fn payload(path: &Path, n: usize, first: f32) -> String {
    let bytes: Vec<_> = (0..n)
        .flat_map(|i| if i == 0 { first } else { i as f32 }.to_le_bytes())
        .collect();
    fs::write(path, &bytes).unwrap();
    format!("{:x}", Sha256::digest(bytes))
}

fn sample(dir: &Path, fault: &str) -> Value {
    let path = dir.join("a.f32");
    let first = match fault {
        "nonfinite" => f32::INFINITY,
        "rounding" => 1.0001,
        _ => 0.,
    };
    let mut record = json!({"shape":[3,4],"path":"a.f32","sha256":payload(&path,12,first),"storage_dtype":"float32","original_dtype":"bfloat16","observed_rows":4});
    let source = json!({"path":"/checkpoint","config_sha256":"a".repeat(64),"weights":[{"name":"model.safetensors","size":16,"mtime_ns":1}]});
    let request = json!({"tokens_sha256":"b".repeat(64),"modules_sha256":"c".repeat(64),"max_rows":3,"capture_dtype":"float16","logits":false});
    let mut m = json!({"schema":1,"status":"complete","source":source,"request":request,"projections":{},"processed_segment_lengths":[2,2]});
    let mut args = json!({"source_identity":source,"request":request,"features":{"layer.a":4},"segment_lengths":[2,2]});
    match fault {
        "schema" => m["schema"] = json!(true),
        "status" => m["status"] = json!("in_progress"),
        "source" => m["source"] = json!({"path":"/other"}),
        "request" => m["request"]["max_rows"] = json!(99),
        "coverage" => m["projections"]["extra"] = record.clone(),
        "width" => record["shape"] = json!([3, 3]),
        "rows" => record["shape"] = json!([0, 4]),
        "count" => record["observed_rows"] = json!(true),
        "dtype" => record["original_dtype"] = json!("float64"),
        "storage" => record["storage_dtype"] = json!("float16"),
        "path" => record["path"] = json!("../a.f32"),
        "absolute" => record["path"] = json!(path),
        "hash" => record["sha256"] = json!("d".repeat(64)),
        "truncated" => fs::write(path, []).unwrap(),
        "symlink" => {
            fs::rename(&path, dir.join("other.f32")).unwrap();
            std::os::unix::fs::symlink("other.f32", path).unwrap();
        }
        "segments" => m["processed_segment_lengths"] = json!([1, 2]),
        "emptysegments" => m["processed_segment_lengths"] = json!([]),
        "unrequested_logits" => m["logits"] = record.clone(),
        "cold" | "cold_partial" => {
            args["features"]["cold.expert"] = json!(8);
            m["projections"]["cold.expert"] = json!({"shape":[0,8],"path":null,"sha256":null,"storage_dtype":"float32","original_dtype":"bfloat16","observed_rows":0});
        }
        "cap" => {
            record["observed_rows"] = json!(3);
            m["processed_segment_lengths"] = json!([2, 1]);
        }
        "teacher" | "teacher_partial" => {
            args["vocab_size"] = json!(5);
            args["request"]["logits"] = json!(true);
            m["request"] = args["request"].clone();
            m["logits"] = json!({"path":"teacher.f32","shape":[4,5],"storage_dtype":"float32","original_dtype":"float32","sha256":payload(&dir.join("teacher.f32"),20,0.)});
        }
        "alias" => {
            args["features"]["alias"] = json!(4);
            m["projections"]["alias"] = record.clone();
        }
        "excess" => record["observed_rows"] = json!(5),
        "empty" | "duplicate" | "traversal" | "size" | "mtime" | "0" | "-1" | "1" => {
            let weights = &mut args["source_identity"]["weights"];
            match fault {
                "empty" => *weights = json!([]),
                "duplicate" => *weights = json!([weights[0], weights[0]]),
                "traversal" => weights[0]["name"] = json!("../model.safetensors"),
                "size" => weights[0]["size"] = json!(true),
                "mtime" => weights[0]["mtime_ns"] = json!(true),
                _ => weights[0]["mtime_ns"] = json!(fault.parse::<i32>().unwrap()),
            }
            m["source"] = args["source_identity"].clone();
        }
        "NaN" | "Infinity" | "-Infinity" => m["metrics"] = json!({"loss":"constant"}),
        "ok" | "later" | "nonfinite" | "rounding" | "keys" => (),
        _ => unreachable!(),
    }
    if fault.ends_with("_partial") {
        m["processed_segment_lengths"] = json!([2, 1]);
    }
    m["projections"]["layer.a"] = record;
    let mut raw = m.to_string().replace("\"constant\"", fault);
    if fault == "keys" {
        raw = raw.replace("\"schema\":1", "\"schema\":2,\"schema\":1");
    }
    fs::write(dir.join("manifest.json"), raw).unwrap();
    json!([dir, args, fault == "later"])
}

#[test]
fn manifests() {
    let tmp = tempdir().unwrap();
    let faults = [
        "ok",
        "cold",
        "teacher",
        "cap",
        "-1",
        "0",
        "1",
        "schema",
        "status",
        "source",
        "request",
        "coverage",
        "width",
        "rows",
        "count",
        "dtype",
        "storage",
        "path",
        "absolute",
        "hash",
        "truncated",
        "nonfinite",
        "rounding",
        "symlink",
        "segments",
        "emptysegments",
        "unrequested_logits",
        "cold_partial",
        "teacher_partial",
        "later",
        "keys",
        "alias",
        "excess",
        "empty",
        "duplicate",
        "traversal",
        "size",
        "mtime",
        "NaN",
        "Infinity",
        "-Infinity",
    ];
    let mut args = vec![];
    for (i, fault) in faults.iter().enumerate() {
        let dir = tmp.path().join(i.to_string());
        fs::create_dir(&dir).unwrap();
        args.push(sample(&dir, fault));
    }
    let rows = memory::batch(
        r#"
import sys,json,numpy as np
from pathlib import Path
sys.path.insert(0,'src')
from mlxl3_quantizer.capture import read_native_capture
for folder,opts,later in json.load(sys.stdin):
    root=Path(folder)
    phase='open'
    try:
        c=read_native_capture(root,**opts)
        phase='fetch'
        if later: (root/'a.f32').write_bytes(b'')
        a=c['layer.a']
        teacher=c.teacher_logits()
        cold=c['cold.expert'].shape if 'cold.expert' in c else None
        try: c['missing']
        except KeyError: missing=True
        else: missing=False
        result=[list(c),len(c),isinstance(a,np.memmap),a.flags.writeable,a.tolist(),None if teacher is None else teacher.tolist(),cold,missing]
    except ValueError as e: result={'error':str(e),'phase':phase}
    print(json.dumps(result,allow_nan=False))
"#,
        &args,
    );
    for (i, (fault, r)) in faults.into_iter().zip(&rows).enumerate() {
        if i < 7 {
            assert_eq!(r[1], if fault == "cold" { 2 } else { 1 }, "{fault} {r}");
            if fault == "cold" {
                assert_eq!(r[6], json!([0, 8]));
            } else {
                assert_eq!(r[0], json!(["layer.a"]));
            }
            assert!(r[2] == true && r[3] == false && r[7] == true);
            for (idx, h, w) in [(4, 3, 4), (5, 4, 5)] {
                if idx == 5 && fault != "teacher" {
                    assert!(r[idx].is_null());
                    continue;
                }
                let rows = r[idx].as_array().unwrap();
                assert_eq!(rows.len(), h);
                for (j, row) in rows.iter().enumerate() {
                    assert_eq!(row.as_array().unwrap().len(), w);
                    for k in 0..w {
                        assert_eq!(row[k].as_f64(), Some((j * w + k) as f64));
                    }
                }
            }
        } else {
            let reason = match fault {
                "cold_partial" | "teacher_partial" => "prefix",
                "later" => "incomplete",
                "keys" => "duplicate",
                "alias" => "alias",
                "excess" => "processed token",
                "empty" | "duplicate" | "traversal" | "size" | "mtime" => "source identity",
                "NaN" | "Infinity" | "-Infinity" => "nonfinite JSON",
                _ => "",
            };
            assert_eq!(
                r["phase"],
                if fault == "later" { "fetch" } else { "open" },
                "{fault} {r}"
            );
            assert!(r["error"].as_str().unwrap().contains(reason), "{fault} {r}");
        }
    }
}

#[test]
fn first_n() {
    let mut cases = Vec::new();
    let mut expected = Vec::new();
    for observed in [
        "0",
        "1",
        "18446744073709551616",
        &format!("1{}", "0".repeat(100)),
    ] {
        for cap in ["1", "4294967296", &format!("1{}", "0".repeat(90))] {
            cases.push(json!([observed, cap]));
            expected.push(if observed.len() <= cap.len() {
                observed.to_owned()
            } else {
                cap.to_owned()
            });
        }
    }
    let rows = memory::batch(
        r#"
import sys,json
sys.path.insert(0,'src')
from mlxl3_quantizer.capture import captured_rows
for a,b in json.load(sys.stdin): print(json.dumps(str(captured_rows(int(a),int(b)))))
"#,
        &cases,
    );
    assert_eq!(rows, json!(expected).as_array().unwrap().as_slice());
    for r in calls(
        "src.mlxl3_quantizer.capture",
        "captured_rows",
        &[
            json!([-1, 1]),
            json!([0, 0]),
            json!([true, 2]),
            json!([1, null]),
        ],
    ) {
        assert_eq!(r["error"], "ValueError");
    }
}
