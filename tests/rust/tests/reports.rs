use super::*;

#[test]
fn smallm_profile() {
    let orders = [[0, 1, 3, 2], [1, 2, 0, 3], [2, 3, 1, 0], [3, 0, 2, 1]];
    let mut samples = Vec::new();
    for (phase, n) in [("warmup", 2), ("measure", 8)] {
        for round in 0..n {
            for rows in 1..=4 {
                for config in if phase == "measure" {
                    orders[round % 4]
                } else {
                    [0, 1, 2, 3]
                } {
                    samples.push(json!({"rows":rows,"config":config,"round":round,"phase":phase,
                        "seconds":f64::from(4*rows)*if config==0{1.}else{0.8},"blocks":4,"logits":rows*248320,
                        "hidden":5120,"state_arrays":128,"batch":config&1!=0,"mb3":config&2!=0,"bit_exact":true}));
                }
            }
        }
    }
    let base = json!({"status":"complete","parity":true,"samples":samples});
    let mut drift = base.clone();
    for row in &mut drift["samples"].as_array_mut().unwrap()[96..] {
        row["seconds"] = json!(row["seconds"].as_f64().unwrap() * 1.04);
    }
    let mut args = vec![json!([base]), json!([drift])];
    for (key, value) in [
        ("seconds", json!(0)),
        ("seconds", json!(true)),
        ("seconds", json!("__NONFINITE_NAN__")),
        ("seconds", json!("__NONFINITE_INF__")),
        ("rows", json!(true)),
        ("config", json!(4)),
        ("bit_exact", json!(false)),
        ("logits", json!(0)),
        ("state_arrays", json!(0)),
        ("phase", json!("partial")),
        ("blocks", json!(true)),
        ("batch", json!(1)),
    ] {
        let mut bad = base.clone();
        bad["samples"][0][key] = value;
        args.push(json!([bad]));
    }
    for (key, value) in [
        ("status", json!("running")),
        ("parity", json!(false)),
        ("samples", json!([])),
    ] {
        let mut bad = base.clone();
        bad[key] = value;
        args.push(json!([bad]));
    }
    for index in [0, 2, 5] {
        let mut bad = base.clone();
        bad["samples"][index] = samples[3].clone();
        args.push(json!([bad]));
    }
    let mut swapped = base;
    swapped["samples"].as_array_mut().unwrap().swap(32, 33);
    args.push(json!([swapped]));
    let results = calls("benchmarks/analyze_smallm_profile.py", "analyze", &args);
    for (i, r) in results.iter().take(2).enumerate() {
        let rows = r["ok"]["comparisons"].as_array().unwrap();
        assert_eq!(rows.len(), 16);
        assert_eq!(r["ok"]["parity"], true);
        for row in rows {
            let enabled = row["config"].as_u64().unwrap() != 0;
            assert_eq!(row["speed_gate_passed"], i == 0 && enabled);
            if i == 0 {
                assert!(
                    (row["rho_vs_AR"].as_f64().unwrap() - row["rows"].as_f64().unwrap()).abs()
                        < 1e-10
                );
                assert!(
                    (row["paired_gain_percent"].as_f64().unwrap() - if enabled { 25. } else { 0. })
                        .abs()
                        < 1e-10
                );
            }
        }
    }
    for r in &results[2..] {
        assert_eq!(r["error"], "ValueError");
    }
}
use sha2::{Digest, Sha256};

#[test]
fn flash_state_words() {
    let raw = |v: f32| [v.to_le_bytes(), 1.5f32.to_le_bytes()].concat();
    let data = raw(-0.0);
    let mut cases = json!([
        [data, 2],
        [raw(0.0), 2],
        [[], 0],
        [data[..7], 2],
        [data, 1],
        [[], -1]
    ]);
    for value in [f32::NAN, f32::NEG_INFINITY, f32::INFINITY] {
        cases
            .as_array_mut()
            .unwrap()
            .push(json!([value.to_le_bytes(), 1]));
    }
    let out = execute(
        python().args([
            "-c",
            r#"
import sys,json
sys.path.insert(0,'tests')
from physical_flash_trace import state_digest
for data,n in json.load(sys.stdin):
    try: print(state_digest(bytes(data),n))
    except ValueError: print('ValueError')
"#,
        ]),
        &serde_json::to_vec(&cases).unwrap(),
        Duration::from_secs(10),
    )
    .unwrap();
    assert!(out.status.success(), "{out:?}");
    let rows: Vec<_> = out.stdout.lines().collect();
    assert_eq!(rows.len(), 9);
    assert_eq!(rows[0], format!("{:x}", Sha256::digest(data)));
    assert_eq!(rows[1], format!("{:x}", Sha256::digest(raw(0.))));
    assert_ne!(rows[0], rows[1]);
    assert!(rows[2..].iter().all(|s| *s == "ValueError"));
}

#[test]
fn flash_trace_divergence() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let layers = ["linear_attention", "full_attention"].repeat(24);
    fs::write(
        dir.join("config.json"),
        json!({"text_config":{"layer_types":layers}}).to_string(),
    )
    .unwrap();
    fs::write(dir.join("cli"), b"test").unwrap();
    let inputs = json!([[{"tensors":["a","b"]},3],[{"tensors":["b","a"]},2]]);
    let out = execute(
        python()
            .args([
                "-c",
                r#"
import os,sys,json
from unittest.mock import Mock
sys.path.insert(0,'tests')
import physical_flash_trace as trace
os.chdir(sys.argv.pop(1))
trace.observe=Mock(side_effect=json.load(sys.stdin))
trace.main()
"#,
            ])
            .arg(dir)
            .args([
                "--cli", "cli", "--stock", "cli", "--model", ".", "--report", "report",
            ]),
        &serde_json::to_vec(&inputs).unwrap(),
        Duration::from_secs(10),
    )
    .unwrap();
    assert!(
        !out.status.success()
            && out.stderr.contains("ValueError:")
            && out.stderr.contains("differ"),
        "{out:?}"
    );
    let r = report(&dir.join("report"));
    assert_eq!(r["status"], "failed");
    assert!(r.get("batch").is_none());
}

#[test]
fn flash_completed_turn() {
    let text = "\n— Answer —\n4";
    let footer = "\n[prefill 1.2 tok/s · decode 0.0 tok/s · TTFT 824 ms · 1 tokens]\n";
    let good = format!("{text}{footer}");
    let args = [
        good.clone(),
        text.to_owned(),
        footer.to_owned(),
        good.trim_end().to_owned(),
        format!("{good}crash"),
        good.replace("1.2", ".."),
        good.replace("1 tokens", "0 tokens"),
    ]
    .map(|s| json!([s]));
    let results = calls("physical_flash_run", "scored", &args);
    assert_eq!(results[0]["ok"], json!([text, 1]));
    for result in &results[1..] {
        assert_eq!(result["error"], "AssertionError");
    }
}

#[test]
fn decode_microbenchmarks() {
    let script = r#"
import importlib,sys,json
from unittest.mock import Mock
module=importlib.import_module(sys.argv[1])
mock=module.run=Mock()
spec=json.load(sys.stdin)
if 'error' in spec:
    mock.side_effect={'AssertionError':AssertionError('different bits'),'KeyboardInterrupt':KeyboardInterrupt()}[spec['error']]
else:
    mock.return_value=spec
try:
    module.main(sys.argv[2:])
finally:
    print(json.dumps(mock.call_count))
"#;
    for module in ["benchmark_decode_tiles", "benchmark_gdn_norm_gate"] {
        let tmp = tempdir().unwrap();
        let path = tmp.path().join("result.json");
        for n in ["0", "-1", "invalid"] {
            let out = run(
                python()
                    .arg(format!("benchmarks/{module}.py"))
                    .args(["--iterations", n, "--output"])
                    .arg(&path),
                10,
            );
            assert_eq!(out.status.code(), Some(2));
            assert!(!path.exists() && out.stderr.contains("error:") && !out.stderr.contains("mlx"));
        }
        let invoke = |data: &Value| {
            execute(
                python()
                    .args([
                        "-c",
                        script,
                        &format!("benchmarks.{module}"),
                        "--iterations",
                        "3",
                        "--output",
                    ])
                    .arg(&path),
                &serde_json::to_vec(data).unwrap(),
                Duration::from_secs(10),
            )
            .unwrap()
        };
        fs::write(&path, "previous evidence").unwrap();
        let out = invoke(&json!({}));
        assert_eq!(out.status.code(), Some(2), "{out:?}");
        assert_eq!(out.stdout.trim(), "0");
        assert_eq!(fs::read_to_string(&path).unwrap(), "previous evidence");
        for (error, data) in [
            ("AssertionError", json!({"error":"AssertionError"})),
            ("KeyboardInterrupt", json!({"error":"KeyboardInterrupt"})),
            ("RuntimeError", json!({"checks":[],"timings":[]})),
            (
                "",
                json!({"checks":[{"bit_exact":true}],"timings":[{"samples_ms":[1,2]}]}),
            ),
        ] {
            fs::remove_file(&path).unwrap();
            let out = invoke(&data);
            assert_eq!(out.status.success(), error.is_empty(), "{out:?}");
            assert_eq!(out.stdout.lines().last(), Some("1"), "{out:?}");
            let r = report(&path);
            assert_eq!(r["parity"], error.is_empty());
            if error.is_empty() {
                assert_eq!(r["status"], "complete");
                assert_eq!(r["checks"], data["checks"]);
                assert_eq!(r["timings"], data["timings"]);
            } else {
                assert_eq!(r["status"], "failed");
                assert_eq!(r["error"]["type"], error);
                assert!(out.stderr.contains(error) && r.get("timings").is_none());
                if error == "RuntimeError" {
                    assert!(out.stderr.contains("empty comparison"));
                }
            }
        }
    }
}

fn no_fallback(directory: bool) {
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("mlx.metallib");
    if directory {
        fs::create_dir(&path).unwrap();
    }
    let binary =
        root().join(env::var_os("MLXL3_TEST_MLX_ENGINE").expect("set MLXL3_TEST_MLX_ENGINE"));
    let out = execute(
        Command::new(binary)
            .arg("codec")
            .env("MLXL3_METALLIB_PATH", &path),
        b"{\"op\":\"mlx-router\",\"data\":[0],\"cols\":1,\"top_k\":1}\n",
        Duration::from_secs(10),
    )
    .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert_eq!(out.stdout.lines().count(), 1);
    let row: Value = serde_json::from_str(&out.stdout).unwrap();
    assert!(row.get("data").is_none());
    assert!(
        row["error"]
            .as_str()
            .unwrap()
            .contains(&format!("MLX metallib missing: {}", path.display()))
    );
}
#[test]
#[cfg_attr(not(feature = "metallib"), ignore = "requires MLXL3_TEST_MLX_ENGINE")]
fn metallib_missing() {
    no_fallback(false)
}
#[test]
#[cfg_attr(not(feature = "metallib"), ignore = "requires MLXL3_TEST_MLX_ENGINE")]
fn metallib_directory() {
    no_fallback(true)
}
