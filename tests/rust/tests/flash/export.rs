use super::*;
use flate2::{Compression, write::GzEncoder};

pub(super) fn event(
    name: &str,
    parent: Option<usize>,
    start: usize,
    end: usize,
    data: Value,
) -> Value {
    json!({"name":name,"parent":parent,"start_ns":start,"end_ns":end,"data":data})
}
fn span(name: &str, parent: usize, start: usize, end: usize) -> Value {
    event(name, Some(parent), start, end, Value::Null)
}

fn pair() -> Value {
    let first = json!({"step":1,"token":11,"offset":4,"seconds":0.01,"elapsed_seconds":0.01,"mtp_proposed":1,"mtp_accepted":1,"mtp_blocks":1});
    let queued = json!({"step":2,"token":12,"offset":4,"seconds":0.0003,"elapsed_seconds":0.011,"mtp_proposed":0,"mtp_accepted":0,"mtp_blocks":0});
    let mut events = vec![
        event("decode", None, 0, 100_000_000, Value::Null),
        event("output_step", Some(0), 1, 10_000_000, first.clone()),
        span("mtp_head_proposal", 1, 100, 1000),
        span("verify_pair", 1, 2000, 9_000_000),
    ];
    for i in 0..48 {
        let b = 3000 + i * 1000;
        let layer = events.len();
        events.push(span(&format!("layer_{i}"), 3, b, b + 900));
        events.push(span("route_readback_inclusive", layer, b + 1, b + 10));
        let mapping: Vec<_> = (0..20).map(|id| json!([id, i != 0 || id != 0])).collect();
        let cold = usize::from(i == 0);
        events.push(event(
            "moe_forward_rows",
            Some(layer),
            b + 20,
            b + 800,
            json!({"rows":2,"capacity":53,"ids":(0..20).collect::<Vec<_>>(),
            "slots_hit":mapping,"hot_rows":20-cold,"cold_rows":cold}),
        ));
        if i == 0 {
            events.push(event(
                "disk_read_batch",
                Some(layer + 2),
                b + 30,
                b + 40,
                json!({"ok":true,"jobs":[[0,0]],"workers":4,
                "timings_job_worker_start_end_bytes_failed":[[0,0,0,7,BYTES,0]]}),
            ));
        }
    }
    events.push(span("commit_pair", 1, 9_000_010, 9_000_100));
    events.push(event(
        "output_step",
        Some(0),
        10_000_001,
        11_000_000,
        queued.clone(),
    ));
    json!([events,{"mtp":true,"prompt_ids":[1,2],"tokens":[10,11,12],"steps":[first,queued],
        "mtp_proposed":1,"mtp_accepted":1,"mtp_blocks":1,"decode_seconds":0.1}])
}

fn draft(width: usize, accepted: usize, fallback: bool) -> Value {
    let n = 1 + accepted + usize::from(fallback);
    let mut events = vec![event("decode", None, 0, (n + 1) * 10_000_000, Value::Null)];
    let mut steps = Vec::new();
    for i in 0..n {
        let block = usize::from(i == 0);
        let terminal = usize::from(fallback && i + 1 == n);
        let computed = block * (width + 1) + terminal;
        let data = json!({"step":i+1,"token":11+i,"offset":3+accepted+terminal,"target_rows":block*(accepted+1)+terminal,
            "seconds":0.01,"elapsed_seconds":0.01*(i+1)as f64,"mtp_proposed":0,"mtp_accepted":0,"mtp_blocks":0,
            "dflash":{"proposed":width*block,"accepted":accepted*block,"blocks":block,"verified_rows":(width+1)*block,
                "drafted_rows":(width+1)*block,"expert_demand_bytes":0}});
        let t = i * 10_000_000;
        let step = events.len();
        events.push(event(
            "output_step",
            Some(0),
            t + 1,
            t + 9_999_999,
            data.clone(),
        ));
        steps.push(data);
        if i == 0 {
            events.push(span("dflash_proposal_inclusive", step, 100, 1000));
            events.push(span("dflash_verification_inclusive", step, 2000, 9_000_000));
        }
        let parent = events.len() - 1;
        if computed > 0 {
            let mut route = routes(computed, true);
            route["capacity"] = json!(53);
            for layer in 0..48 {
                let b = t + 3000 + layer * 1000;
                let id = events.len();
                events.push(span(&format!("layer_{layer}"), parent, b, b + 900));
                events.push(event(
                    "moe_forward_rows",
                    Some(id),
                    b + 20,
                    b + 800,
                    route.clone(),
                ));
            }
        }
        if i == 0 {
            events.push(span(
                "dflash_commit_cache_build",
                step,
                9_000_010,
                9_000_100,
            ));
        }
    }
    json!([events,{"mtp":false,"dflash":true,"prompt_ids":[1,2],"tokens":(10..11+n).collect::<Vec<_>>(),"steps":steps,
        "mtp_proposed":0,"mtp_accepted":0,"mtp_blocks":0,"decode_seconds":(n+1)as f64*0.01,"dflash_stats":[width,accepted,1,0.01],
        "dflash_profile":{"verified_rows":width+1,"drafted_rows":width+1,"expert_demand_bytes":0}}])
}

fn export(cases: &[Value]) -> Vec<Value> {
    let script = r#"
import sys,json
from scripts import summarize_flash_profile as m
for events,summary in json.load(sys.stdin):
    try:
        rows,stats=m.output_steps(events,summary)
        result=[rows,m.clocks(events,summary,'decode',stats)]
    except (AssertionError,IndexError) as e: result=type(e).__name__
    print(json.dumps(result,allow_nan=False))
"#;
    let raw = serde_json::to_string(cases)
        .unwrap()
        .replace("\"__NAN__\"", "NaN")
        .replace("\"__INF__\"", "Infinity");
    let out = execute(
        python().args(["-c", script]),
        raw.as_bytes(),
        Duration::from_secs(20),
    )
    .unwrap();
    assert!(out.status.success(), "{out:?}");
    let results: Vec<_> = out
        .stdout
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(results.len(), cases.len());
    results
}

#[test]
fn all_widths() {
    let mut n = 0;
    for w in 1..=7 {
        let cases: Vec<_> = (0..=w)
            .flat_map(|a| [draft(w, a, false), draft(w, a, true)])
            .collect();
        for (i, row) in export(&cases).iter().enumerate() {
            let accepted = i / 2;
            let fallback = i % 2;
            let rows = row[0].as_array().unwrap_or_else(|| panic!("{w} {i} {row}"));
            assert_eq!(rows.len(), 1 + accepted + fallback);
            assert_eq!(
                rows[0]["classification"],
                if accepted == w {
                    "draft_accepted"
                } else {
                    "draft_rejected"
                }
            );
            assert_eq!(rows[0]["target_rows"], w + 1);
            assert_eq!(rows[0]["committed_rows"], accepted + 1);
            assert_eq!(rows[0]["target_rows_sum"], 48 * (w + 1));
            for (j, r) in rows.iter().enumerate().skip(1) {
                assert_eq!(
                    r["classification"],
                    if j <= accepted { "queued" } else { "fallback" }
                );
            }
            for (key, total) in [
                ("target_rows", w + 1 + fallback),
                ("committed_rows", accepted + 1 + fallback),
            ] {
                assert_eq!(
                    rows.iter().map(|r| r[key].as_u64().unwrap()).sum::<u64>(),
                    total as u64
                );
            }
            assert_eq!(row[1], (rows.len() + 1) * 10_000_000);
            n += 1;
        }
    }
    assert_eq!(n, 70);
}

// The original fixture shared the step object between the trace and summary.
fn step_change(base: &Value, index: usize, path: &str, value: Value) -> Value {
    let mut case = change(base, &format!("/1/steps/{index}/{path}"), value);
    let step = case[1]["steps"][index].clone();
    case[0]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .filter(|e| e["name"] == "output_step")
        .nth(index)
        .unwrap()["data"] = step;
    case
}
#[test]
fn mutations() {
    let d = draft(7, 3, true);
    let mut cases = vec![
        change(&d, "/0/3/name", json!("missing")),
        change(&d, "/1/dflash_profile/verified_rows", json!(4)),
        change(&d, "/1/mtp", json!(true)),
        step_change(&d, 1, "offset", json!(7)),
    ];
    for (ptr, v) in [
        ("dflash/verified_rows", json!(4)),
        ("target_rows", json!(8)),
        ("dflash/accepted", json!(8)),
        ("dflash/expert_demand_bytes", json!(1)),
        ("dflash/blocks", json!(true)),
    ] {
        cases.push(step_change(&d, 0, ptr, v));
    }
    for r in calls("scripts.summarize_flash_profile", "output_steps", &cases) {
        assert_eq!(r["error"], "AssertionError");
    }
    let base = pair();
    let mut cases = vec![base.clone()];
    for name in ["verify_pair", "commit_pair", "mtp_head_proposal"] {
        let i = base[0]
            .as_array()
            .unwrap()
            .iter()
            .position(|v| v["name"] == name)
            .unwrap();
        cases.push(change(&base, &format!("/0/{i}/name"), json!("missing")));
    }
    let mut route = routes(1, true);
    route["capacity"] = json!(53);
    assert_eq!(base[0][10]["name"], "moe_forward_rows");
    cases.extend([
        change(&base, "/0/10/data", route),
        change(&base, "/1/mtp_proposed", json!(2)),
        change(&base, "/1/steps", json!([base[1]["steps"][0]])),
        change(&base, "/0", json!([])),
        step_change(&base, 0, "offset", json!(3)),
        step_change(&base, 1, "offset", json!(5)),
        step_change(&base, 0, "mtp_accepted", json!(2)),
        step_change(&base, 0, "mtp_proposed", json!(true)),
    ]);
    for v in [
        json!(100),
        json!("__NAN__"),
        json!("__INF__"),
        json!(0),
        json!(-1),
        json!(true),
    ] {
        cases.push(change(&base, "/1/decode_seconds", v));
    }
    let results = export(&cases);
    let rows = &results[0][0];
    assert_eq!(rows.as_array().unwrap().len(), 2);
    assert_eq!(rows[0]["classification"], "accepted");
    assert_eq!(rows[1]["classification"], "queued");
    for (key, v) in [
        ("target_rows", 2),
        ("target_moe_calls", 48),
        ("hits", 959),
        ("misses", 1),
        ("returned_bytes", BYTES),
        ("ssd_jobs", 1),
        ("route_readback_ns", 432),
        ("ssd_batch_wall_ns", 10),
    ] {
        assert_eq!(rows[0][key], v);
    }
    assert_eq!(rows[1]["target_rows"], 0);
    assert_eq!(rows[1]["returned_bytes"], 0);
    assert_eq!(results[0][1], 100_000_000);
    for (i, r) in results.iter().enumerate().skip(1) {
        assert!(
            r == "AssertionError" || i <= 12 && r == "IndexError",
            "{i}: {r}"
        );
    }
}

#[test]
fn clocks() {
    let base = pair();
    let stats = calls(
        "scripts.summarize_flash_profile",
        "output_steps",
        std::slice::from_ref(&base),
    )[0]["ok"][1]
        .clone();
    let mut wrong = base[0].clone();
    for event in wrong.as_array_mut().unwrap() {
        for k in ["start_ns", "end_ns"] {
            event[k] = json!(event[k].as_u64().unwrap() * 1000);
        }
    }
    let total = stats["components"][0]["host_self_ns"]["total"]
        .as_u64()
        .unwrap();
    let invalid = change(&stats, "/components/0/host_self_ns/total", json!(total + 1));
    let mut args = vec![
        json!([wrong, base[1], "decode", stats]),
        json!([base[0], base[1], "decode", invalid]),
    ];
    let mut prefill = base;
    prefill[0][0]["name"] = json!("prefill");
    prefill[1]["prefill_seconds"] = json!(0.100000020);
    let events = prefill[0].as_array_mut().unwrap();
    events.push(event("host_readback",None,100000010,100000020,json!({"dtype":"UInt32","shape":[1],
        "sample":{"wait_ns":8,"copy_ns":1,"contiguous_build_ns":0,"bytes":4,"ready_before":false,"direct":true,"total_ns":9}})));
    let last = events.len() - 1;
    let stats = calls(
        "scripts.profile_flash",
        "validate_events",
        &[json!([events])],
    )[0]["ok"]
        .clone();
    assert_eq!(
        stats["components"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["host_self_ns"]["total"].as_u64().unwrap())
            .sum::<u64>(),
        100000010
    );
    args.push(json!([prefill[0], prefill[1], "prefill", stats]));
    args.push(change(
        &args[2],
        &format!("/0/{last}/name"),
        json!("unaccounted_work"),
    ));
    args.push(change(
        &args[2],
        &format!("/0/{last}/start_ns"),
        json!(99999999),
    ));
    let rows = calls("scripts.summarize_flash_profile", "clocks", &args);
    assert_eq!(rows[2]["ok"], 100000020);
    rejected(&rows[..2], "AssertionError");
    rejected(&rows[3..], "AssertionError");
}

#[test]
fn manifests() {
    let tmp = tempdir().unwrap();
    let base = tmp.path().join("base");
    fs::create_dir(&base).unwrap();
    let case = json!({"output":base.join("case/profile")});
    for (i, matrix) in [
        json!({"cases":[case]}),
        json!({"cases":[case,case]}),
        json!({"cases":[]}),
        Value::Null,
    ]
    .iter()
    .enumerate()
    {
        let dest = tmp.path().join(i.to_string());
        let mut cmd = python();
        cmd.args(["-c","import json,sys; from pathlib import Path; from scripts.summarize_flash_profile import summarize; summarize(Path(sys.argv[1]),Path(sys.argv[2]),json.loads(sys.argv[3]))"]).arg(&base).arg(&dest).arg(matrix.to_string());
        let path = dest.join("result.json");
        let mut saved = None;
        for _ in 0..2 {
            let out = run(&mut cmd, 10);
            assert!(
                !out.status.success() && out.stderr.contains("AssertionError"),
                "{out:?}"
            );
            let r = report(&path);
            assert_eq!(r["status"], "failed_or_interrupted");
            assert_eq!(r["parity"], false);
            let data = fs::read(&path).unwrap();
            if let Some(old) = saved {
                assert_eq!(data, old);
            }
            saved = Some(data);
        }
    }
}

#[test]
fn cache53() {
    let events = pair()[0].clone();
    let mut args = vec![json!([events, "decode"]), json!([[], "decode"])];
    for (ptr, v) in [
        ("/0/name", json!("prefill")),
        ("/6/name", json!("not_a_route")),
        ("/6/data/capacity", json!(54)),
        ("/6/data/ids/1", json!(0)),
        ("/6/data/ids/1", json!(512)),
        ("/6/data/rows", json!(1)),
    ] {
        args.push(json!([change(&events, ptr, v), "decode"]));
    }
    let rows = calls("scripts.replay_flash_cache53", "routes", &args);
    let expected = json!(vec![vec![(0..20).collect::<Vec<_>>()]; 48]);
    assert_eq!(rows[0]["ok"], expected);
    rejected(&rows[1..], "AssertionError");
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let mut compressed = GzEncoder::new(
        fs::File::create(dir.join("trace_1-decode.json.gz")).unwrap(),
        Compression::fast(),
    );
    serde_json::to_writer(&mut compressed, &events).unwrap();
    compressed.finish().unwrap();
    let out=run(python().args(["-c","import json,sys; from pathlib import Path; from scripts.replay_flash_cache53 import read_routes; print(json.dumps(read_routes(Path(sys.argv[1]),'decode')))"]).arg(dir),10);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        serde_json::from_str::<Value>(&out.stdout).unwrap(),
        expected
    );
    let source = dir.join("source");
    let bad = source.join("natural-OFF-c3-MAIN/profile");
    fs::create_dir_all(&bad).unwrap();
    fs::write(bad.join("trace_1-summary.json"), "{}").unwrap();
    fs::write(bad.join("trace_1-prefill.json.gz"), "invalid".repeat(10000)).unwrap();
    let dest = dir.join("output");
    let out=run(python().args(["-c","import sys; from pathlib import Path; from scripts import replay_flash_cache53 as m; m.API['validate_summary']=lambda *_:None; m.main(*map(Path,sys.argv[1:]))"]).arg(&source).arg(&dest),10);
    assert!(
        !out.status.success() && out.stderr.contains("BadGzipFile"),
        "{out:?}"
    );
    let path = dest.join("extraction.json");
    assert!(path.metadata().unwrap().len() < 2200);
    assert_eq!(report(&path)["status"], "failed");
    let dest = dir.join("missing-output");
    let mut cmd = python();
    cmd.arg("scripts/replay_flash_cache53.py")
        .arg(dir.join("missing"))
        .arg(&dest);
    let path = dest.join("extraction.json");
    let out = run(&mut cmd, 10);
    assert!(
        !out.status.success() && out.stderr.contains("FileNotFoundError:"),
        "{out:?}"
    );
    let saved = fs::read(&path).unwrap();
    let r = report(&path);
    assert_eq!(r["status"], "failed");
    assert_eq!(r["confirmed_tps_gain"], false);
    let out = run(&mut cmd, 10);
    assert!(!out.status.success() && out.stderr.contains("FileExistsError:"));
    assert_eq!(saved, fs::read(&path).unwrap());
}
