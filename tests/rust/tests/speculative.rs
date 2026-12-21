use super::*;
mod dflash;

fn switch_case(fault: &str, message: &str) {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    fixture(dir, "engine", "switch", fault);
    let out = run(
        python()
            .current_dir(dir)
            .arg(root().join("scripts/check-mtp-model-switch.py"))
            .arg(dir.join("engine"))
            .args(["dense", "moe", "--timeout", "2", "--output", "report.json"]),
        15,
    );
    let r = report(&dir.join("report.json"));
    let ok = message.is_empty();
    assert_eq!(out.status.success(), ok, "{out:?}");
    assert_eq!(r["parity"], ok);
    assert_eq!(r["status"], if ok { "passed" } else { "failed" });
    if ok {
        let models = r["models"].as_array().unwrap();
        assert_eq!(models.len(), 3);
        for (row, expected) in models.iter().zip(["dense", "moe", "dense"]) {
            assert_eq!(row["model"], expected);
            assert_eq!(row["cases"].as_array().unwrap().len(), 12);
        }
    } else {
        assert!(
            r["error"].as_str().unwrap().contains(message),
            "{fault}: {r}"
        );
    }
    check_pids(
        dir,
        "engine",
        match fault {
            "download_error" => 1,
            "same_heads" => 2,
            "success" | "slow_success" => 5,
            _ => 3,
        },
    );
}

macro_rules! switches{
    ($($name:ident:$msg:literal),+) => {$(
        #[test]
        fn $name(){switch_case(stringify!($name),$msg);}
    )+}
}
mod switching {
    use super::*;
    switches!(success:"",download_error:"CalledProcessError",same_heads:"same MTP head",missing_caps:"managed MTP capabilities missing",
        silent:"TimeoutError",stream:"TimeoutError",invalid_json:"invalid JSON",retained_failure:"failed MTP load retained the previous head",
        retained_off:"MTP OFF retained head allocations",reuse_growth:"MTP load/reuse memory mismatch",missing_memory:"KeyError",
        cancelled:"cancelled",empty:"MTP changed target IDs/history/budget",mismatch:"MTP changed target IDs/history/budget",
        slow_success:"",slow_reuse_growth:"MTP load/reuse memory mismatch");
}

#[test]
fn matching_completions() {
    let mut cases = Vec::new();
    let mut expected = Vec::new();
    for count in json!([
        null,
        false,
        true,
        -1,
        0,
        1,
        3,
        17,
        9223372036854775808u64,
        1.5
    ])
    .as_array()
    .unwrap()
    {
        for budget in [-1i128, 0, 1, 3, 17, 1 << 64] {
            let original = json!({"token_hash":"hash","cache_context":"history","stats":{"generated_tokens":count}});
            let valid = count
                .as_u64()
                .is_some_and(|n| n > 0 && i128::from(n) <= budget);
            for (key, value) in [
                ("", Value::Null),
                ("token_hash", json!("different")),
                ("token_hash", json!("")),
                ("cache_context", json!("different")),
                ("cache_context", json!("")),
                ("stats", Value::Null),
                ("stats", json!({})),
                ("stats", json!({"generated_tokens":-1})),
            ] {
                let mut changed = original.clone();
                if !key.is_empty() {
                    changed[key] = value;
                }
                cases.push(json!([original, changed, budget.to_string()]));
                expected.push(valid && key.is_empty());
            }
        }
    }
    // Decimal transport retains the 2^64 boundary outside serde_json's u64.
    let out = execute(
        python().args([
            "-c",
            r#"
import json,sys,runpy
sys.path.insert(0,'scripts')
fn=runpy.run_path('scripts/check-mtp-model-switch.py')['matching_completions']
print(json.dumps([fn(a,b,int(n)) for a,b,n in json.load(sys.stdin)]))
"#,
        ]),
        &serde_json::to_vec(&cases).unwrap(),
        Duration::from_secs(10),
    )
    .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert_eq!(cases.len(), 480);
    assert_eq!(
        serde_json::from_str::<Vec<bool>>(&out.stdout).unwrap(),
        expected
    );
}

#[test]
fn invalid_protocol() {
    let cases = json!([
        [[], 4, 1, "mtp"],
        [[0], 4, 1, "mtp"],
        [[true], 4, 1, "mtp"],
        [[1], 0, 1, "mtp"],
        [[1], 4, 0, "mtp"],
        [[1], 4, "__NONFINITE_NAN__", "mtp"],
        [[1], 4096, 300, "other"]
    ]);
    let args: Vec<_> = cases
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            json!([
                "missing", "model", "head", c[0], "prompt", c[1], true, false, c[2], c[3]
            ])
        })
        .collect();
    for r in calls("scripts/check-mtp-bridge.py", "run", &args) {
        assert_eq!(r["error"], "ValueError");
        assert!(r["message"].as_str().unwrap().contains("positive budgets"));
    }
}

fn exercise(mode: &str, fault: &str) {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    prepare_fixture();
    let ok = fault == "ok";
    let script = r#"
import os,runpy,sys,subprocess,json
run=runpy.run_path('scripts/check-mtp-bridge.py')['run']
os.chdir(sys.argv[1])
children=[]
spawn=subprocess.Popen
def capture(*args,**kw):
    p=spawn(*args,**kw)
    children.append(p)
    return p
subprocess.Popen=capture
try:
    run(os.environ['MLXL3_FIXTURE'],'model','model',json.loads(sys.argv[2]),'prompt',timeout=float(sys.argv[3]),mode=sys.argv[4])
finally:
    with open('children.json','w') as f:
        json.dump([[p.poll(),p.stdin.closed,p.stdout.closed] for p in children],f)
"#;
    let out = run(
        python()
            .env("FIXTURE_MODE", mode)
            .env("FIXTURE_FAULT", fault)
            .args(["-c", script])
            .arg(dir)
            .args([
                if ok { "[1,2,3]" } else { "[1,2]" },
                if matches!(fault, "silent" | "endless") {
                    "0.2"
                } else {
                    "2"
                },
                mode,
            ]),
        20,
    );
    assert_eq!(out.status.success(), ok, "{mode} {fault} {out:?}");
    let rows: Vec<Value> = out
        .stdout
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    let (last, rest) = rows.split_last().unwrap();
    assert!(rest.iter().all(|row| row["status"] != "validated"));
    assert_eq!(
        last["status"],
        if ok { "validated" } else { "failed" },
        "{mode} {fault} {out:?}"
    );
    if ok {
        assert_eq!(last["budgets"], json!([1, 2, 3]));
        assert_eq!(last["mode"], mode);
        assert_eq!(last["cancel_checked"], true);
        for phase in ["context_usage", "delta"] {
            assert!(
                rest.iter()
                    .any(|r| r["cancel_at"] == phase && r["recovery_parity"] == true)
            );
        }
    } else {
        let expected = match fault {
            "silent" | "endless" => "TimeoutError: bridge deadline: complete",
            "invalid" => "ValueError: invalid bridge event",
            "malformed" | "crash" => "RuntimeError:",
            "mode" => "engine mode mismatch",
            "empty" | "hash" => "missing tokens, text or context",
            "count" => "invalid generation count",
            "divergence" => "changed target token IDs",
            "accept_invalid" => "invalid MTP request was accepted",
            "cancel_corruption" => "cancellation polluted",
            "configure" => "configuration did not match",
            _ => unreachable!(),
        };
        assert!(
            last["error"].as_str().unwrap().contains(expected),
            "{mode} {fault} {last}"
        );
    }
    let children = report(&dir.join("children.json"));
    assert_eq!(children.as_array().unwrap().len(), 1);
    assert!(children[0][0].is_i64() && children[0][1] == true && children[0][2] == true);
    check_pids(dir, "engine", 1);
}

macro_rules! faults{
    ($($name:ident),+) => {$(
        #[test]
        fn $name(){for mode in ["mtp","dflash"]{exercise(mode,stringify!($name));}}
    )+}
}
faults!(
    ok,
    invalid,
    malformed,
    silent,
    endless,
    crash,
    mode,
    empty,
    hash,
    count,
    divergence,
    accept_invalid,
    cancel_corruption,
    configure
);

#[test]
fn ordinary_qwen_gate() {
    for fault in [
        "ok",
        "empty",
        "hash",
        "count",
        "history",
        "crash",
        "silent",
        "invalid",
        "malformed",
    ] {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        prepare_fixture();
        let script = r#"
import os,sys,json
from pathlib import Path
sys.path.insert(0,'tests')
from physical_qwen_bridge import exercise
os.chdir(sys.argv[1])
def call(timeout):
    try:
        return len(exercise(Path(os.environ['MLXL3_FIXTURE']),Path.cwd(),Path('report'),native=False,timeout=timeout))
    except Exception as e:
        return type(e).__name__
print(json.dumps([call(float(sys.argv[2])),call(1)]))
"#;
        let ok = fault == "ok";
        let out = run(
            python()
                .env("FIXTURE_MODE", "ordinary")
                .env("FIXTURE_FAULT", fault)
                .args(["-c", script])
                .arg(dir)
                .arg(if fault == "silent" { "0.2" } else { "1" }),
            10,
        );
        assert!(out.status.success(), "{fault} {out:?}");
        let calls: Value = serde_json::from_str(out.stdout.lines().last().unwrap()).unwrap();
        assert_eq!(calls[1], "FileExistsError");
        if ok {
            assert_eq!(calls[0], 3);
        } else {
            assert!(
                matches!(
                    calls[0].as_str(),
                    Some("RuntimeError" | "ValueError" | "TimeoutError")
                ),
                "{fault} {calls}"
            );
        }
        let r = report(&dir.join("report/report.json"));
        assert_eq!(r["parity"], ok);
        assert_eq!(r["status"], if ok { "validated" } else { "failed" });
        assert_eq!(r["reaped"], true);
        check_pids(dir, "engine", 1);
    }
}
