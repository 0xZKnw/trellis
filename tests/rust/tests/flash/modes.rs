use super::*;
use sha2::{Digest, Sha256};
const SOURCE: &str = "scripts/benchmark_flash_modes.py";
const PROFILES: [&str; 9] = [
    "shipped-off",
    "shipped-mtp1",
    "shipped-auto",
    "shipped-precap",
    "tuned-auto",
    "tuned-b2",
    "tuned-b3",
    "tuned-b4",
    "tuned-precap",
];

fn stats(width: usize) -> Value {
    let mut hist = [0; 8];
    hist[width] = 70;
    json!({"generated_tokens":128,"decode_tokens":127,"decode_seconds":127./16.,"decode_tps":16,"ttft_seconds":0.5,"prefill_tps":100,
        "context_limit":4096,"prompt_tokens":64,"elapsed_seconds":9,"end_to_end_ttft_seconds":1,
        "mtp_blocks":0,"mtp_proposed_tokens":0,"mtp_accepted_tokens":0,"dflash_blocks":70,"dflash_proposed_tokens":width*70,
        "dflash_accepted_tokens":56,"dflash_block_seconds":7,"dflash_profile":{"drafted_rows":(width+1)*70,"verified_rows":(width+1)*70,
        "drafted_widths":hist,"verified_widths":hist,"expert_demand_bytes":124801200,"draft_seconds":0.5,"verification_seconds":6,"commit_cache_seconds":0.1}})
}
fn entry(name: &str, prompt: &str) -> Value {
    let df = !matches!(name, "shipped-off" | "shipped-mtp1");
    let width = match name {
        "tuned-b2" => 1,
        "tuned-b3" => 2,
        "tuned-b4" | "tuned-precap" | "shipped-precap" => 3,
        _ => 7,
    };
    json!({"prompt":prompt,"token_hash":prompt,"text":format!("nonempty {prompt}"),"stats":stats(width),
        "generation_mode":{"mtp_active":name=="shipped-mtp1","dflash_active":df,"dflash_proposals":if df{width}else{0}}})
}
fn arms() -> Vec<Value> {
    PROFILES.iter().chain(PROFILES.iter().rev()).enumerate().map(|(index,name)|{
        let rows=["MAIN","HOLD"].map(|p|entry(name,p));
        json!({"index":index,"profile":name,"report":{"status":"validated","reaped":true,"reader_joined":true,"warmup":rows,"runs":rows}})
    }).collect()
}

#[test]
fn matrix() {
    let data = arms();
    let base = json!([data, 128, 1, 15]);
    let mut drift = base.clone();
    let s = &mut drift[0][17]["report"]["runs"][0]["stats"];
    s["decode_tps"] = json!(14.9);
    s["decode_seconds"] = json!(127. / 14.9);
    let mut args = vec![
        base.clone(),
        drift,
        json!([data[..17], 128, 1, 15]),
        change(&base, "/0/17", data[0].clone()),
    ];
    for (field, v) in [
        ("status", json!("failed")),
        ("reaped", json!(false)),
        ("reader_joined", json!(false)),
        ("runs", json!([data[17]["report"]["runs"][0]])),
        ("runs/0/prompt", json!("OTHER")),
        ("warmup/0/token_hash", json!("different")),
        ("runs/0/text", json!("different")),
    ] {
        args.push(change(&base, &format!("/0/17/report/{field}"), v));
    }
    for v in [
        json!("__NONFINITE_NAN__"),
        json!("__NONFINITE_INF__"),
        json!(-1),
        json!(0),
        json!(true),
    ] {
        args.push(change(&base, "/3", v));
    }
    let rows = calls(SOURCE, "summarize", &args);
    assert_eq!(rows[0]["ok"]["shipped-off"]["MAIN"]["target_reached"], true);
    assert_eq!(
        rows[0]["ok"]["tuned-b2"]["HOLD"]["measurements"][0]["verified_rows_per_decode_token"]
            .as_f64(),
        Some(140. / 127.)
    );
    let drift = &rows[1]["ok"]["shipped-off"];
    assert!(
        drift["MAIN"]["target_reached"] == false
            && drift["MAIN"]["stable_within_3_percent"] == false
            && drift["HOLD"]["target_reached"] == true
    );
    rejected(&rows[2..], "ValueError");
}

#[test]
fn costs() {
    let base = json!([entry("tuned-b2", "MAIN"), "tuned-b2", 128]);
    let mut args = vec![base.clone()];
    for (key, v) in [
        ("stats/decode_tps", json!("__NONFINITE_NAN__")),
        ("generation_mode/dflash_proposals", json!(3)),
        ("stats/dflash_block_seconds", json!(1)),
        ("stats/dflash_blocks", json!(0)),
    ] {
        args.push(change(&base, &format!("/0/{key}"), v));
    }
    for (key, v) in [
        ("expert_demand_bytes", json!(true)),
        ("draft_seconds", json!(-1)),
        ("drafted_widths", json!([])),
        ("drafted_widths/0", json!(false)),
        ("drafted_widths/1", json!(69)),
        ("verified_rows", json!(141)),
        ("expert_demand_bytes", json!(124801201)),
        ("verified_widths", json!([35, 35, 0, 0, 0, 0, 0, 0])),
    ] {
        args.push(change(&base, &format!("/0/stats/dflash_profile/{key}"), v));
    }
    for v in [json!(0), json!(-1), json!(true), json!(3968), json!(4096)] {
        args.push(change(&base, "/0/stats/prompt_tokens", v));
    }
    for v in [
        json!([]),
        json!({"bytes":"__NONFINITE_NAN__"}),
        json!({"bytes":true}),
        json!({"bytes":-1}),
        json!({"bytes":0,"optional":null}),
    ] {
        let mut row = entry("shipped-off", "MAIN");
        row["stats"]["memory"] = v;
        args.push(json!([row, "shipped-off", 128]));
    }
    let rows = calls(SOURCE, "entry_metrics", &args);
    assert!(rows[0]["ok"].is_object());
    rejected(&rows[1..rows.len() - 1], "ValueError");
    assert_eq!(
        rows.last().unwrap()["ok"]["memory"],
        json!({"bytes":0,"optional":null})
    );
}

#[test]
fn environment() {
    let rows = memory::batch(
        r#"
import os,runpy,json,sys
os.environ.update(MLXL3_FLASH_DRAFT_WIDTH='7',MLXL3_SSD_CACHE_GIB='12',MLXL3_UNRELATED_EXPERIMENT='1')
for source,name in json.load(sys.stdin):
    try: env,opts=runpy.run_path(source)['configuration'](name)
    except ValueError: print('null')
    else: print(json.dumps([{k:v for k,v in env.items() if k.startswith('MLXL3_')},opts]))
"#,
        &["shipped-auto", "tuned-b2", "tuned-b3", "tuned-b4", "b2"]
            .map(|name| json!([SOURCE, name])),
    );
    assert!(rows[0][0] == json!({}) && rows[0][1]["auto_cache"] == true);
    for (r, width) in rows[1..4].iter().zip(["1", "2", "3"]) {
        assert_eq!(r[0]["MLXL3_FLASH_DRAFT_WIDTH"], width);
        assert_eq!(r[0]["MLXL3_FLASH_DRAFT_ADAPTIVE"], "0");
        assert!(r[0].get("MLXL3_UNRELATED_EXPERIMENT").is_none() && r[1]["auto_cache"] == false);
    }
    assert!(rows[4].is_null());
}

#[test]
fn persistent() {
    let tmp = tempdir().unwrap();
    let faults = [
        "ok",
        "diverge",
        "interrupt",
        "power",
        "changed_binary",
        "nan",
        "real",
    ];
    let mut args = Vec::new();
    for fault in faults {
        let dir = tmp.path().join(fault);
        fs::create_dir(&dir).unwrap();
        let engine = dir.join("engine");
        if fault == "real" {
            for width in [1, 2, 3, 7] {
                fs::write(
                    dir.join(format!("stats-{width}.json")),
                    stats(width).to_string(),
                )
                .unwrap();
            }
            // The benchmark strips MLXL3_* from the bridge environment.
            fs::write(
                &engine,
                "#!/bin/sh\nexec \"$TEST_BRIDGE\" modes engine ok \"$@\"\n",
            )
            .unwrap();
            fs::set_permissions(&engine, fs::Permissions::from_mode(0o700)).unwrap();
        } else {
            fs::write(&engine, "engine").unwrap();
        }
        let mut data = arms();
        for r in &mut data {
            r["report"]["binary_sha256"] = json!(format!("{:x}", Sha256::digest("engine")));
        }
        if fault == "nan" {
            data[0]["report"]["runs"][0]["stats"]["decode_tps"] = json!("__NAN__");
        }
        if fault == "diverge" {
            data[1]["report"]["runs"][0]["token_hash"] = json!("bad");
        }
        args.push(json!([root().join(SOURCE), dir, fault, data]));
    }
    let rows = memory::batch(
        r#"
import contextlib,io,json,sys,runpy,os
from pathlib import Path
os.environ['TEST_BRIDGE']=os.environ['MLXL3_FIXTURE']
for source,folder,fault,arms in json.load(sys.stdin):
    root=Path(folder)
    os.chdir(root)
    engine=root/'engine'
    run=runpy.run_path(source)['run']
    run.__globals__['conditions']=lambda:{'pmset batt':'Battery Power' if fault=='power' else 'AC Power'}
    calls=[]
    def runner(*args,**kwargs):
        data=arms[len(calls)]['report']
        calls.append(True)
        if fault=='interrupt': raise KeyboardInterrupt
        if fault=='changed_binary': engine.write_bytes(b'changed')
        return data
    try:
        with contextlib.redirect_stdout(io.StringIO()): run(engine,root,root,root/'out',runner=None if fault=='real' else runner)
    except (ValueError,RuntimeError,KeyboardInterrupt) as e: failure=str(e)
    else: failure=None
    print(json.dumps([failure,len(calls)]))
"#,
        &args,
    );
    for (fault, row) in faults.into_iter().zip(rows) {
        let dir = tmp.path().join(fault);
        let report = report(&dir.join("out/campaign.json"));
        let ok = matches!(fault, "ok" | "real");
        assert_eq!(row[0].is_null(), ok, "{fault} {row}");
        assert_eq!(report["parity"], ok);
        if ok {
            assert_eq!(report["status"], "completed");
            let arms = report["arms"].as_array().unwrap();
            assert_eq!(arms.len(), 18);
            if fault == "real" {
                check_pids(&dir, "engine", 18);
                for arm in arms {
                    let r = &arm["report"];
                    assert!(r["reaped"] == true && r["reader_joined"] == true);
                }
                assert!(
                    arms[2]["report"]["environment"]
                        .get("MLXL3_FLASH_DRAFT_WIDTH")
                        .is_none()
                );
                assert_eq!(
                    arms[5]["report"]["environment"]["MLXL3_FLASH_DRAFT_WIDTH"],
                    "1"
                );
            } else {
                assert_eq!(row[1], 18);
            }
        } else {
            assert!(report.get("summary").is_none() && row[1].as_u64().unwrap() <= 2);
            assert_eq!(
                report["status"],
                if fault == "interrupt" {
                    "interrupted"
                } else {
                    "failed"
                }
            );
        }
    }
}
