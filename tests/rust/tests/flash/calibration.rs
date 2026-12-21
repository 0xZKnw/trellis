use super::*;
const DRAFT: &str = "scripts/calibrate_flash_draft.py";
const SPEED: &str =
    "docs/measurements/flash-next-ssd-impl/opt-47-layer-cache/runtime/speed-supervisor.txt";

#[test]
fn resident_gate() {
    let mut args = Vec::new();
    for candidate in [0.98, 0.995, 1.01, 0.98] {
        let samples: Vec<_> = (0..10)
            .map(|i| {
                let enabled = matches!(i % 4, 1 | 2);
                json!({"pair":i/2,"candidate":enabled,"seconds":if enabled{candidate}else{1.}})
            })
            .collect();
        args.push(
            json!([{"status":"complete","parity":"exact_route_ids","layers":48,"route_rows":2,
            "route_count":960,"resident_gate_bytes":240<<20,"no_expert_io":true,"warmup_sweeps":4,
            "warmup_seconds":2.1,"sweeps_per_sample":32,"samples":samples}]),
        );
    }
    args[3][0]["samples"][0]["seconds"] = json!(1.1);
    let samples = args[0][0]["samples"].as_array().unwrap().clone();
    for (ptr, value) in [
        ("/0/status", json!("incomplete")),
        ("/0/parity", json!("diverged")),
        ("/0/resident_gate_bytes", json!((240 << 20) + 1)),
        ("/0/no_expert_io", json!(false)),
        ("/0/warmup_seconds", json!(1.99)),
        ("/0/warmup_seconds", json!("__NONFINITE_NAN__")),
        ("/0/samples", json!(samples[..9])),
        ("/0/samples/0", samples[1].clone()),
        (
            "/0/samples",
            json!(samples.iter().rev().collect::<Vec<_>>()),
        ),
        ("/0/samples", json!([])),
        ("/0/samples/0/seconds", json!(true)),
        ("/0/samples/0/seconds", json!("__NONFINITE_NAN__")),
        ("/0/samples/0/seconds", json!("__NONFINITE_INF__")),
        ("/0/samples/0/seconds", json!(0)),
    ] {
        args.push(change(&args[0], ptr, value));
    }
    let rows = calls(
        "docs/measurements/flash-next-ssd-impl/opt-49-resident-gates/qualify-micro.txt",
        "qualify",
        &args,
    );
    for (i, status) in [
        "eligible_component_only",
        "rejected_component",
        "rejected_component",
        "inconclusive_drift",
    ]
    .iter()
    .enumerate()
    {
        let r = &rows[i]["ok"];
        assert_eq!(r["status"], *status);
        assert_eq!(r["full_model_eligible"], i == 0);
        assert_eq!(r["throughput_gain_confirmed"], false);
    }
    rejected(&rows[4..], "AssertionError");
}

#[test]
fn probability() {
    let mut args = Vec::new();
    for t in [0.25, 0.5, 0.75, 1., 1.5, 2., 3., 4., 6., 8.] {
        args.extend([0., 0.1, 0.5, 0.9, 1.].map(|p| json!([p, t])));
    }
    args.extend([
        json!([0.25, 1]),
        json!([0.75, 1]),
        json!(["__NONFINITE_NAN__", 1]),
        json!([-1, 1]),
        json!([2, 1]),
        json!([0.5, 0]),
        json!([0.5, "__NONFINITE_INF__"]),
        json!([true, 1]),
    ]);
    let rows = calls(DRAFT, "calibrated_probability", &args);
    for chunk in rows[..50].as_chunks::<5>().0 {
        let values: Vec<_> = chunk.iter().map(|r| r["ok"].as_f64().unwrap()).collect();
        assert!(values.iter().all(|p| (0.0..=1.0).contains(p)) && values.is_sorted());
    }
    for i in [50, 51] {
        assert!((rows[i]["ok"].as_f64().unwrap() - args[i][0].as_f64().unwrap()).abs() < 1e-12);
    }
    rejected(&rows[52..], "ValueError");
    let rows = calls(
        DRAFT,
        "prefix_ece",
        &[
            json!([[0.25, 0.75], [0, 1]]),
            json!([[0., 1.], [0, 1]]),
            json!([[], []]),
            json!([[0.5], []]),
            json!([["__NONFINITE_NAN__"], [0]]),
            json!([[0.5], [2]]),
        ],
    );
    assert_eq!(rows[0]["ok"], 0.25);
    assert_eq!(rows[1]["ok"].as_f64(), Some(0.));
    rejected(&rows[2..], "ValueError");
}

#[test]
fn profile() {
    let ids = ["0".repeat(16), "1".repeat(16)];
    let arms:Vec<_>=(0..4).map(|p|{
        let trace:Vec<_>=(0..16).map(|i|json!({"drafted":3,"selected":p,"accepted":p.min(i%4),"round_seconds":(p+1)as f64/16.,"confidence":[0.9,0.8,0.7]})).collect();
        let runs:Vec<_>=ids.iter().map(|id|json!({"warmup":false,"prompt_id":id,"trace":trace})).collect();
        json!({"status":"complete_calibration_arm","identity":{"fixture":1},"forced_prefix":p,"runs":runs})
    }).collect();
    let base = json!([arms]);
    let rows = call_batch(DRAFT, "build_profile", std::slice::from_ref(&base), true);
    let r = &rows[0]["ok"];
    assert_eq!(r["status"], "calibrated_greedy_profile");
    assert_eq!(r["round_seconds"], json!([0.0625, 0.125, 0.1875, 0.25]));
    assert_eq!(r["cost_observations"], json!([32, 32, 32, 32]));
    assert_eq!(r["calibration_blocks"], 32);
    assert_eq!(r["calibration_prompt_ids"], json!(ids));
    assert_eq!(r["identity"], json!({"fixture":1}));
    let temperatures = r["temperatures"].as_array().unwrap();
    assert!(
        !temperatures.is_empty()
            && temperatures
                .iter()
                .all(|t| (0.25..=8.).contains(&t.as_f64().unwrap()))
    );
    let ece = &r["calibration_ece"][0];
    assert!(ece["after_ece"].as_f64().unwrap() <= ece["before_ece"].as_f64().unwrap());
    let mut invalid = Vec::new();
    for (ptr, v) in [
        ("/0", json!(arms[..3])),
        ("/0/1/identity/fixture", json!(2)),
        ("/0/0/status", json!("running")),
        ("/0/0/runs/0/trace", json!([])),
        (
            "/0/0/runs/0/trace/0/round_seconds",
            json!("__NONFINITE_NAN__"),
        ),
        ("/0/0/runs/0/trace/0/accepted", json!(1)),
        ("/0/0/runs/0/trace/0/confidence", json!([0.5])),
        (
            "/0/3/runs/0/trace",
            json!(arms[3]["runs"][0]["trace"].as_array().unwrap()[..15]),
        ),
    ] {
        invalid.push(change(&base, ptr, v));
    }
    let mut one = base;
    for arm in one[0].as_array_mut().unwrap() {
        arm["runs"][1]["prompt_id"] = json!(ids[0]);
    }
    invalid.push(one);
    rejected(&calls(DRAFT, "build_profile", &invalid), "ValueError");
    let tmp = tempdir().unwrap();
    let mut cmd = python();
    cmd.arg(DRAFT);
    for (i, arm) in arms.iter().enumerate() {
        let file = tmp.path().join(i.to_string());
        fs::write(&file, arm.to_string()).unwrap();
        cmd.arg(file);
    }
    let path = tmp.path().join("profile.json");
    cmd.arg("--output").arg(&path);
    assert!(run(&mut cmd, 10).status.success());
    let saved = fs::read(&path).unwrap();
    let repeat = run(&mut cmd, 10);
    assert!(!repeat.status.success() && repeat.stderr.contains("FileExistsError:"));
    assert_eq!(fs::read(&path).unwrap(), saved);
    fs::remove_file(&path).unwrap();
    fs::write(tmp.path().join("0"), r#"{"status":"incomplete"}"#).unwrap();
    let fail = run(&mut cmd, 10);
    assert!(!fail.status.success() && fail.stderr.contains("ValueError:"));
    let failed = report(&path);
    assert_eq!(failed["status"], "failed_or_interrupted");
    assert!(failed.get("round_seconds").is_none());
}

#[test]
fn cache_profile() {
    let bridge = root()
        .join("docs/measurements/flash-next-ssd-impl/opt-47-layer-cache/calibration-bridge.txt");
    let script = r#"
import runpy,sys,json
from unittest.mock import Mock
load=runpy.run_path
api={'PROMPTS':{},'run':Mock()}
runpy.run_path=Mock(return_value=api)
sys.argv.pop(0)
try: load(sys.argv[0],run_name='__main__')
finally:
    print(json.dumps([runpy.run_path.call_count,api['PROMPTS'],api['run'].call_args_list],default=str))
"#;
    for n in [2, 3, 4] {
        let out = run(
            python()
                .args(["-c", script])
                .arg(&bridge)
                .args(&["/engine", "/model", "/output", "extra"][..n]),
            10,
        );
        let data: Value = serde_json::from_str(&out.stdout).unwrap();
        if n == 3 {
            assert!(out.status.success(), "{out:?}");
            assert_eq!(
                data[1],
                json!({"CAL":"Explain the difference between CPU caches and virtual memory. Give a numerical example."})
            );
            assert_eq!(
                data[2],
                json!([[["/engine","/model","/output"],{"tokens":128,"repeats":1,"timeout":120,"cache_gib":3,"prompt":"CAL"}]])
            );
        } else {
            assert!(!out.status.success() && out.stderr.contains("ValueError") && data[0] == 0);
        }
    }
    let lines: Vec<_> = (1..=48)
        .map(|i| format!("Flash Next: loading layer {i}/48, 53 exact expert slots"))
        .collect();
    let all = lines.join("\n");
    let partial = lines[..47].join("\n");
    let mut cases = Vec::new();
    for s in [
        &all,
        "",
        &partial,
        &all.replace(&lines[0], &lines[1]),
        &all.replacen("53 exact", "54 exact", 1),
        &format!("{all}\n{}", lines[0]),
    ] {
        cases.push(json!([s, vec![53; 48]]));
    }
    cases.push(change(&cases[0], "/1/0", json!(true)));
    let rows = calls(SPEED, "validate_banks", &cases);
    assert_eq!(rows[0], json!({"ok":null}));
    rejected(&rows[1..], "AssertionError");
    let script = r#"
import sys,runpy,json
from pathlib import Path
from unittest.mock import Mock
ns=runpy.run_path(str(Path(sys.argv[1]).resolve()))
entry=Mock()
entry.__globals__={}
ns['main'].__globals__['API']['main']=entry
ns['main'](0)
installed=entry.__globals__
print(json.dumps([entry.call_args_list,sorted(installed),installed['__file__'],installed['check_report'] is ns['check_report']]))
g=ns['check_report'].__globals__
g['__file__']=sys.argv[2]
g['OLD_REPORT']=orig=Mock(return_value={'status':'validated'})
try: print(json.dumps(ns['check_report'](*json.load(sys.stdin))))
finally: print(json.dumps(orig.call_args_list))
"#;
    let args = json!([{"report":"original"},{"report":"bridge/report.json","layer_slots":vec![53;48]},{"oracle":"independent"}]);
    for text in [&all, &partial] {
        let tmp = tempdir().unwrap();
        fs::create_dir(tmp.path().join("bridge")).unwrap();
        fs::write(tmp.path().join("bridge/stderr.log"), text).unwrap();
        let out = execute(
            python()
                .args(["-c", script, SPEED])
                .arg(tmp.path().join("speed-supervisor.txt")),
            &serde_json::to_vec(&args).unwrap(),
            Duration::from_secs(10),
        )
        .unwrap();
        assert_eq!(out.status.success(), text == &all, "{out:?}");
        let data: Vec<Value> = out
            .stdout
            .lines()
            .map(|s| serde_json::from_str(s).unwrap())
            .collect();
        assert_eq!(
            data[0],
            json!([
                [[[0], {}]],
                ["__file__", "check_report"],
                root().join(SPEED),
                true
            ])
        );
        assert_eq!(data.last().unwrap(), &json!([[args, {}]]));
        if out.status.success() {
            assert_eq!(data[1], json!({"status":"validated"}));
        } else {
            assert!(out.stderr.contains("AssertionError: incomplete bank"));
        }
    }
}
