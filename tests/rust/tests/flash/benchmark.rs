use super::*;
const SOURCE: &str = "scripts/benchmark-flash-bridge.py";
const MAIN: &str = "Explique en français, avec un exemple concret, comment un cache LFU évite les lectures SSD inutiles pendant l’inférence d’un modèle MoE.";
const HOLD: &str = "Écris une fonction Python merge_intervals qui fusionne les intervalles qui se chevauchent, puis explique sa complexité et donne un exemple.";

#[test]
fn rejected_settings() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let mut cases = Vec::new();
    let mut reasons = Vec::new();
    let mut add = |opts: Value, reason| {
        cases.push(json!([SOURCE, dir, opts]));
        reasons.push(reason);
    };
    for p in [
        json!({}),
        json!([]),
        json!({"":"x"}),
        json!("integer_key"),
        json!({"X":" "}),
        json!({"X":null}),
    ] {
        add(json!({"prompts":p}), "prompts");
    }
    for v in [
        json!(0),
        json!(0.59),
        json!(12.01),
        json!("__INF__"),
        json!("__NAN__"),
    ] {
        add(json!({"cache_gib":v}), "expert cache");
    }
    for name in ["", "missing", "main"] {
        add(json!({"prompt":name}), "unknown benchmark prompt");
    }
    for v in [
        json!({"tokens":1}),
        json!({"repeats":0}),
        json!({"timeout":0}),
        json!({"timeout":"__NAN__"}),
    ] {
        add(v, "finite timeout");
    }
    for mut v in [
        json!({"mtp":true}),
        json!({"compare":true}),
        json!({"dflash_mode":0}),
        json!({"dflash_mode":true}),
    ] {
        v["dflash_draft"] = json!(dir);
        add(v, "DFlash");
    }
    let rows = memory::batch(
        r#"
import json,sys,runpy,subprocess
from pathlib import Path
from unittest.mock import patch
for source,folder,opts in json.load(sys.stdin):
    root=Path(folder)
    if opts.get('prompts')=='integer_key': opts['prompts']={1:'x'}
    run=runpy.run_path(source)['run']
    with patch.object(subprocess,'Popen',side_effect=AssertionError('unexpected process')):
        try: run(root/'missing',root,root/'out',**opts)
        except ValueError as e: print(json.dumps(str(e)))
"#,
        &cases,
    );
    for (r, reason) in rows.iter().zip(reasons) {
        assert!(r.as_str().unwrap().contains(reason), "{r}");
    }
    assert!(!dir.join("out").exists());
}

fn cli(dir: &Path, name: &str, args: &[&str], code: i32, reason: &str) -> Value {
    let dest = dir.join(name);
    let out = run(
        python()
            .current_dir(dir)
            .arg(root().join(SOURCE))
            .arg(dir.join("bridge"))
            .arg(dir)
            .arg(&dest)
            .args(args)
            .env("MLXL3_SSD_CACHE_GIB", "12"),
        if code == 1 { 5 } else { 10 },
    );
    assert_eq!(out.status.code(), Some(code), "{out:?}");
    assert!(out.stderr.contains(reason), "{out:?}");
    if code != 0 && name != "timed-out" {
        assert!(!dest.exists());
        return Value::Null;
    }
    let r = report(&dest.join("report.json"));
    assert_eq!(r["status"], if code == 0 { "validated" } else { "failed" });
    assert!(r["reaped"] == true && r["reader_joined"] == true);
    r
}

#[test]
fn timeout() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    fixture(dir, "bridge", "benchmark", "silent");
    cli(
        dir,
        "conflict",
        &["--auto-cache", "--cache-gib", "4.75"],
        2,
        "not allowed",
    );
    for s in ["0", "nan", "inf"] {
        cli(
            dir,
            "invalid",
            &["--timeout", s],
            1,
            "finite timeout > 0 required",
        );
    }
    check_pids(dir, "bridge", 0);
    let r = cli(
        dir,
        "timed-out",
        &[
            "--cache-gib",
            "3",
            "--tokens",
            "17",
            "--repeats",
            "1",
            "--timeout",
            "0.2",
        ],
        1,
        "bridge deadline:",
    );
    assert!(r["error"].as_str().unwrap().contains("TimeoutError"));
    assert_eq!(r["warmup"], json!([]));
    assert_eq!(r["runs"], json!([]));
    assert!(r.get("median_decode_tps").is_none());
    check_pids(dir, "bridge", 1);
}

fn campaign(faults: &[&str], ok: bool) {
    let tmp = tempdir().unwrap();
    let mut args = Vec::new();
    let prompts = json!({"LONG":"Long context fixture"});
    for &fault in faults {
        let dir = tmp.path().join(fault);
        fs::create_dir(&dir).unwrap();
        fixture(&dir, "bridge", "benchmark", fault);
        let df = fault.starts_with("df_");
        let mut opts = json!({"tokens":if df{8}else{2},"repeats":if df{2}else{1},"timeout":if ok{2.}else{0.5}});
        if df {
            opts["dflash_draft"] = json!(dir);
        } else if ok {
            match fault {
                "auto_cache" => opts["auto_cache"] = json!(true),
                "fixed_cache" => opts["cache_gib"] = json!(4.75),
                "custom_prompts" => opts["prompts"] = prompts.clone(),
                _ => (),
            }
            if fault == "one_prompt" {
                args.push(json!([SOURCE,dir,"selected",{"tokens":2,"repeats":1,"timeout":2,"mtp":true,"prompt":"HOLD"},false]));
            }
            if fault != "custom_prompts" {
                args.push(json!([SOURCE,dir,"comparison",{"tokens":2,"repeats":2,"timeout":2,"compare":true},fault=="ok"]));
            }
        } else {
            opts["compare"] = json!(
                ["compare", "counter", "negative", "missing"]
                    .iter()
                    .any(|prefix| fault.starts_with(prefix))
            );
        }
        args.push(json!([SOURCE, dir, "results", opts, fault == "ok"]));
    }
    let rows = memory::batch(
        r#"
import json,os,runpy,sys,contextlib,io
from pathlib import Path
repo=Path.cwd()
os.environ['MLXL3_SSD_CACHE_GIB']='12'
for source,folder,name,opts,legacy in json.load(sys.stdin):
    root=Path(folder)
    os.chdir(root)
    run=runpy.run_path(str(repo/source))['run']
    if legacy:
        original=run.__globals__['validate']
        run.__globals__['validate']=lambda event,mode,mtp,budget:original(event,mode,mtp,budget)
    try:
        with contextlib.redirect_stdout(io.StringIO()): run(root/'bridge',root,root/name,**opts)
    except (ValueError,RuntimeError,TimeoutError) as e: print(json.dumps(str(e)))
    else: print('null')
"#,
        &args,
    );
    let median = json!({"MAIN":10.,"HOLD":10.});
    for (a, row) in args.iter().zip(rows) {
        let dir = Path::new(a[1].as_str().unwrap());
        let fault = dir.file_name().unwrap().to_str().unwrap();
        let name = a[2].as_str().unwrap();
        let r = report(&dir.join(name).join("report.json"));
        assert_eq!(row.is_null(), ok, "{fault} {row}");
        assert!(
            r["reader_joined"] == true && r["reaped"] == true,
            "{fault} {r}"
        );
        if !ok {
            assert_eq!(r["status"], "failed");
            assert!(
                !r["error"].as_str().unwrap().is_empty() && r.get("median_decode_tps").is_none()
            );
            check_pids(dir, "bridge", 1);
            continue;
        }
        assert_eq!(r["status"], "validated");
        let runs = r["runs"].as_array().unwrap();
        let warm = r["warmup"].as_array().unwrap();
        let med = &r["median_decode_tps"];
        if name == "comparison" {
            assert_eq!((runs.len(), warm.len()), (8, 4));
            for mode in ["baseline", "mtp"] {
                for key in ["MAIN", "HOLD"] {
                    assert_eq!(med[mode][key].as_f64(), Some(10.));
                }
            }
            let modes: Vec<_> = runs.iter().map(|r| r["mode"].as_str().unwrap()).collect();
            assert_eq!(
                modes,
                [
                    "mtp", "baseline", "mtp", "baseline", "baseline", "mtp", "baseline", "mtp"
                ]
            );
            continue;
        }
        if name == "selected" {
            assert_eq!(r["prompts"], json!({"HOLD":HOLD}));
            assert_eq!((runs.len(), warm.len()), (1, 1));
            assert_eq!(runs[0]["mode"], "mtp");
            assert_eq!(med["HOLD"].as_f64(), Some(10.));
            assert_eq!(med.as_object().unwrap().len(), 1);
            continue;
        }
        if fault == "custom_prompts" {
            assert_eq!(r["prompts"], prompts);
            assert_eq!(med["LONG"].as_f64(), Some(10.));
            assert_eq!(med.as_object().unwrap().len(), 1);
            assert!(r["spawn_to_ready_seconds"].as_f64().unwrap() > 0.);
            fs::write(dir.join("prompts.json"), prompts.to_string()).unwrap();
            let cli = cli(
                dir,
                "cli",
                &[
                    "--prompts-json",
                    "prompts.json",
                    "--tokens",
                    "2",
                    "--repeats",
                    "1",
                    "--timeout",
                    "2",
                ],
                0,
                "",
            );
            assert_eq!(cli["prompts"], prompts);
            check_pids(dir, "bridge", 2);
            continue;
        }
        let df = fault == "df_ok";
        assert_eq!(runs.len(), if df { 4 } else { 2 });
        assert_eq!(warm.len(), 2);
        assert_eq!(med.as_object().unwrap().len(), 2);
        for key in ["MAIN", "HOLD"] {
            assert_eq!(med[key].as_f64(), median[key].as_f64());
        }
        for s in runs.iter().chain(warm) {
            assert_eq!(s["generation_mode"]["dflash_active"], df);
        }
        if df {
            assert!(r["mode"] == "dflash2" && runs.iter().all(|s| s["mode"] == "dflash2"));
            check_pids(dir, "bridge", 1);
            continue;
        }
        let cache = |r: &Value| {
            let budget = match fault {
                "auto_cache" => None,
                "fixed_cache" => Some(4.75),
                _ => Some(8.),
            };
            assert_eq!(
                r["runtime"].get("expert_cache"),
                Some(&json!(budget.map(|v| v.to_string())))
            );
            assert_eq!(r.get("expert_cache_gib").unwrap().as_f64(), budget);
        };
        cache(&r);
        let count = match fault {
            "one_prompt" => {
                let cli = cli(dir, "main", &["--prompt", "MAIN", "--repeats", "1"], 0, "");
                assert_eq!(cli["prompts"], json!({"MAIN":MAIN}));
                for key in ["warmup", "runs"] {
                    assert_eq!(cli[key].as_array().unwrap().len(), 1);
                }
                4
            }
            "auto_cache" | "fixed_cache" => {
                let args: &[&str] = if fault == "auto_cache" {
                    &["--compare", "--auto-cache"]
                } else {
                    &["--compare", "--cache-gib", "4.75"]
                };
                let cli = cli(dir, "cli", args, 0, "");
                assert_eq!(cli["runs"].as_array().unwrap().len(), 12);
                cache(&cli);
                3
            }
            _ => 2,
        };
        check_pids(dir, "bridge", count);
    }
}

#[test]
fn validated() {
    campaign(
        &[
            "ok",
            "auto_cache",
            "fixed_cache",
            "one_prompt",
            "custom_prompts",
            "late_status",
            "df_ok",
        ],
        true,
    );
}
#[test]
fn invalid() {
    campaign(
        &[
            "mode",
            "hash",
            "empty",
            "timing",
            "short",
            "drift",
            "invalid",
            "silent",
            "crash",
            "compare_drift",
            "counter_type",
            "counter_range",
            "negative_counter",
            "missing_counter",
            "eof",
            "error",
            "malformed",
        ],
        false,
    );
}
#[test]
fn draft() {
    campaign(
        &[
            "df_mode",
            "df_hash",
            "df_empty",
            "df_timing",
            "df_short",
            "df_drift",
            "df_invalid",
            "df_silent",
            "df_crash",
            "df_counter_range",
            "df_counter_type",
            "df_missing_counter",
        ],
        false,
    );
}
#[test]
fn shutdown() {
    campaign(
        &[
            "late_error",
            "late_invalid",
            "late_null",
            "late_missing_type",
            "late_bad_type",
            "late_empty_type",
            "late_array",
            "late_nonzero",
            "df_late_error",
            "df_late_invalid",
            "df_late_nonzero",
            "compare_late_error",
            "compare_late_invalid",
            "compare_late_nonzero",
        ],
        false,
    );
}
