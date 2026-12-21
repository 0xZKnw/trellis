use super::export::event;
use super::*;
mod guards;
pub(super) const API: &str = "scripts/profile_flash.py";
pub(super) fn summary() -> Value {
    let vm = "Mach Virtual Memory Statistics: (page size of 16384 bytes)\nCompressions: 7.\nDecompressions: 7.\nSwapins: 7.\nSwapouts: 7.\nPages occupied by compressor: 7.";
    let snap = json!({"memory":{"process_footprint_bytes":12000000000u64,"process_lifetime_peak_bytes":12000000000u64},"vm_stat":vm});
    json!({"full_logits_target_head_states_byte_exact":true,"logit_count":248320,"tokens":vec![0;17],"token_hash":"e7d16c6b24f5c8f5","text":"known prefix",
        "steps":steps(17),"prefill_seconds":1.,"decode_seconds":2.,"diagnostic_tps":8.,
        "before_counts":vec![[0,0,0];48],"prefill_counts":vec![[10,0,0];48],"after_counts":vec![[170,0,0];48],
        "before":snap,"prefill_boundary":snap,"after":snap})
}
fn steps(n: usize) -> Vec<Value> {
    (1..n)
        .map(|i| json!({"step":i,"token":0,"seconds":0.1}))
        .collect()
}
pub(super) fn extend(value: &mut Value, fields: Value) {
    let Value::Object(map) = fields else {
        panic!("expected object")
    };
    value.as_object_mut().unwrap().extend(map);
}
pub(super) fn invalid(rows: &[Value]) {
    assert!(!rows.is_empty());
    for (i, r) in rows.iter().enumerate() {
        assert!(
            matches!(r["error"].as_str(), Some("AssertionError" | "KeyError")),
            "{i} {r}"
        );
    }
}
const TIMINGS: &str = "timings_job_worker_start_end_bytes_failed";
fn trace(cold: bool) -> Value {
    let mut route = routes(1, false);
    route["capacity"] = json!(53);
    let jobs: Vec<_> = (0..10).map(|i| [i, i]).collect();
    let mut data = if cold {
        json!({"jobs":10,"jobs_mapping":jobs,"io_ok":true,"status":"finished"})
    } else {
        json!({"jobs":jobs,"ok":true})
    };
    data["workers"] = json!(4);
    data[TIMINGS] = json!(
        (0..10)
            .map(|i| [i, i % 4, i / 4 * 20, i / 4 * 20 + 10, BYTES, 0])
            .collect::<Vec<_>>()
    );
    json!([
        event("decode", None, 0, 1000, Value::Null),
        event("layer_0", Some(0), 1, 999, Value::Null),
        event("moe_forward_rows", Some(1), 2, 998, route),
        event(
            if cold {
                "cold_ready_batch"
            } else {
                "disk_read_batch"
            },
            Some(2),
            3,
            900,
            data
        )
    ])
}
fn validate(cases: &[Value]) -> Vec<Value> {
    memory::batch(
        r#"
import sys,json
from scripts.profile_flash import validate_events
for events in json.load(sys.stdin):
    try: result={'ok':validate_events(events)}
    except (AssertionError,KeyError,ValueError,TypeError) as e: result={'error':type(e).__name__,'message':str(e)}
    print(json.dumps(result,allow_nan=False))
"#,
        cases,
    )
}

#[test]
fn workers() {
    let mut cases = vec![trace(false), trace(true)];
    let mut bad = Vec::new();
    for (cold, workers) in [(false, 1), (true, 1), (false, 2)] {
        let mut v = trace(cold);
        let data = &mut v[3]["data"];
        data["schedule"] = json!("dynamic");
        data[TIMINGS] = json!(
            (0..10)
                .map(|i| {
                    let t = i / workers * workers * 10;
                    [
                        i,
                        if workers == 1 { 1 } else { 2 * (i % 2) },
                        t,
                        t + 10,
                        BYTES,
                        0,
                    ]
                })
                .collect::<Vec<_>>()
        );
        cases.push(v.clone());
        v[3]["data"]["schedule"] = json!("static");
        bad.push(v.clone());
        v[3]["data"].as_object_mut().unwrap().remove("schedule");
        bad.push(v);
    }
    let rows = validate(&cases);
    for (i, row) in rows.iter().enumerate() {
        let out = &row["ok"];
        let jobs = out["disk_jobs"].as_array().unwrap();
        assert_eq!(jobs.len(), 10);
        assert_eq!(
            jobs.iter()
                .map(|j| j["bytes"].as_u64().unwrap())
                .sum::<u64>(),
            12480120
        );
        assert_eq!(out["disk_batches"].as_array().unwrap().len(), 1);
        let b = &out["disk_batches"][0];
        assert_eq!(b["last_completion_ns"], [50, 50, 100, 100, 90][i]);
        assert_eq!(b["worker_finish_spread_ns"], if i < 2 { 20 } else { 0 });
        assert_eq!(b["schedule"], if i < 2 { "static" } else { "dynamic" });
        if matches!(i, 1 | 3) {
            assert_eq!(b["operation"], "cold_ready_batch");
        }
        if i >= 2 {
            assert_eq!(b["jobs"], 10);
            let mut ids: Vec<_> = jobs.iter().map(|j| j["worker"].as_u64().unwrap()).collect();
            ids.sort_unstable();
            ids.dedup();
            assert_eq!(ids, if i == 4 { vec![0, 2] } else { vec![1] });
        }
    }
    let out = &rows[0]["ok"];
    let d = out["components"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["component"] == "decode")
        .unwrap();
    assert!(d["wall_ns"]["total"] == 1000 && d["host_self_ns"]["total"] == 2);
    assert!(
        out["limits"]
            .as_str()
            .unwrap()
            .contains("not exclusive GPU")
    );
    let mut base = trace(false);
    base[3]["data"]["schedule"] = json!("dynamic");
    for s in [json!("future"), Value::Null, json!(1)] {
        bad.push(change(&base, "/3/data/schedule", s));
    }
    for n in [0, 5] {
        bad.push(change(&base, "/3/data/workers", json!(n)));
    }
    for (row, key, v) in [
        (0, 1, 4i64),
        (0, 1, -1),
        (4, 2, 0),
        (0, 5, 1),
        (0, 0, 1),
        (1, 0, 0),
        (0, 4, 1248011),
        (4, 3, 19),
    ] {
        bad.push(change(
            &base,
            &format!("/3/data/{TIMINGS}/{row}/{key}"),
            json!(v),
        ));
    }
    let mut small = base.clone();
    for k in ["jobs", TIMINGS] {
        small[3]["data"][k].as_array_mut().unwrap().truncate(2);
    }
    small[3]["data"][TIMINGS][0][1] = json!(2);
    bad.push(small);
    let mut swapped = base.clone();
    swapped[3]["data"][TIMINGS]
        .as_array_mut()
        .unwrap()
        .swap(0, 1);
    bad.push(swapped);
    base[3]["data"][TIMINGS].as_array_mut().unwrap().pop();
    bad.push(base);
    rejected(&validate(&bad), "AssertionError");
    let base = trace(true);
    let mut missing = base.clone();
    missing[3]["data"]
        .as_object_mut()
        .unwrap()
        .remove("jobs_mapping");
    let mut short = base.clone();
    short[3]["data"][TIMINGS].as_array_mut().unwrap().pop();
    invalid(&validate(&[
        missing,
        short,
        change(&base, "/3/data/jobs", json!(9)),
        change(&base, "/3/data/io_ok", json!(false)),
        change(&base, &format!("/3/data/{TIMINGS}/0/4"), json!(BYTES - 1)),
    ]));
}

#[test]
fn routing() {
    let base = trace(false);
    let mut shared = base.clone();
    shared[2]["data"]["capacity"] = json!(2544);
    shared[2]["data"]["slots_hit"] =
        json!((2534..2544).map(|s| json!([s, false])).collect::<Vec<_>>());
    let mut cases = vec![shared.clone()];
    for n in 1..=8 {
        let mut v = routes(n, false);
        v["capacity"] = json!(53);
        cases.push(change(&base, "/2/data", v));
    }
    let rows = validate(&cases);
    assert_eq!(rows[0]["ok"]["routes"][0]["capacity"], 2544);
    for (i, r) in rows[1..].iter().enumerate() {
        let route = &r["ok"]["routes"][0];
        assert!(route["pairs"] == 10 * i && route["unique"] == 10);
    }
    let mut bad = vec![
        change(&shared, "/2/data/capacity", json!(2545)),
        change(&shared, "/2/data/ids/0", json!(512)),
        change(&shared, "/2/data/slots_hit/0/0", json!(2544)),
    ];
    for n in [json!(0), json!(9), json!(true), json!(-1)] {
        bad.push(change(&base, "/2/data/rows", n));
    }
    rejected(&validate(&bad), "AssertionError");
    let mut overlap = base.clone();
    overlap
        .as_array_mut()
        .unwrap()
        .push(event("overlap", Some(0), 500, 800, Value::Null));
    let mut short = base.clone();
    short[3]["data"][TIMINGS].as_array_mut().unwrap().pop();
    let mut bad = vec![json!([]), overlap, short];
    for (ptr, v) in [
        ("/0/start_ns", json!(-1)),
        ("/0/end_ns", json!(-1)),
        ("/1/parent", json!(1)),
        ("/2/end_ns", json!(1001)),
        ("/0/start_ns", json!(false)),
        ("/2/data/ids", json!([])),
        ("/2/data/ids/0", json!(1)),
        ("/2/data/slots_hit/0/0", json!(53)),
        ("/2/data/hot_rows", json!(1)),
    ] {
        bad.push(change(&base, ptr, v));
    }
    for (row, key, v) in [(0, 4, 0), (0, 5, 1), (0, 1, 1), (0, 0, 1), (4, 2, 0)] {
        bad.push(change(
            &base,
            &format!("/3/data/{TIMINGS}/{row}/{key}"),
            json!(v),
        ));
    }
    for r in validate(&bad) {
        assert!(
            matches!(
                r["error"].as_str(),
                Some("AssertionError" | "ValueError" | "TypeError")
            ),
            "{r}"
        );
    }
}

#[test]
fn readbacks() {
    let mut base = trace(false);
    let signature = json!({"id":0,"stable":false,"key":["name","header","source"]});
    base.as_array_mut().unwrap().extend([
        event("expert_kernel_signature",Some(2),901,902,signature.clone()),
        event("expert_kernel_request",Some(2),903,904,json!({"signature":0})),
        event("expert_kernel_request",Some(2),905,906,json!({"signature":0})),
        event("host_readback",Some(2),910,990,json!({"shape":[10],"dtype":"UInt32","sample":{"wait_ns":10,"copy_ns":5,"contiguous_build_ns":0,"bytes":40,"ready_before":false,"direct":true,"total_ns":40}}))
    ]);
    let mut absent = base.clone();
    absent.as_array_mut().unwrap().drain(5..7);
    let mut missing = base.clone();
    missing[7]["data"]["sample"]
        .as_object_mut()
        .unwrap()
        .remove("copy_ns");
    let mut cases = vec![base.clone(), absent, missing];
    for id in [0, 1] {
        cases.push(change(
            &base,
            "/5",
            event(
                "expert_kernel_signature",
                Some(2),
                903,
                904,
                change(&signature, "/id", json!(id)),
            ),
        ));
    }
    for (ptr, v) in [
        ("/5/data/signature", json!(1)),
        ("/4/data/id", json!(false)),
        ("/7/data/shape", json!([true])),
        ("/7/data/dtype", json!("unknown")),
        ("/7/data/sample/total_ns", json!("__U64_PLUS_ONE__")),
        ("/7/data/sample/total_ns", json!(14)),
        ("/7/data/sample/total_ns", json!(81)),
        ("/7/data/sample/contiguous_build_ns", json!(1)),
        ("/7/data/sample/bytes", json!(44)),
        ("/7/data/sample/ready_before", json!(0)),
    ] {
        cases.push(change(&base, ptr, v));
    }
    let rows = validate(&cases);
    let out = &rows[0]["ok"];
    assert_eq!(out["kernel_signatures"].as_array().unwrap().len(), 1);
    assert_eq!(out["kernel_signatures"][0]["source_bytes"], 6);
    assert_eq!(out["kernel_requests"].as_array().unwrap().len(), 2);
    let s = &out["readbacks"][0];
    assert!(
        s["layer"] == 0
            && s["bytes"] == 40
            && s["wait_ns"] == 10
            && s["copy_ns"] == 5
            && s["ready_before"] == false
    );
    invalid(&rows[1..]);
}

#[test]
fn distributions() {
    let r = calls(
        API,
        "distribution",
        &[
            json!([[0, 1, 2, 3, 100]]),
            json!([[0, 1]]),
            json!([[]]),
            json!([["__NONFINITE_NAN__"]]),
            json!([[-1]]),
            json!([["__NONFINITE_INF__"]]),
        ],
    );
    assert_eq!(r[0]["ok"]["p99"], 100);
    assert_eq!(r[1]["ok"]["min"], 0);
    rejected(&r[2..], "AssertionError");
    let raw = summary()["before"]["vm_stat"].as_str().unwrap().to_owned();
    let r = calls(
        API,
        "vm_counts",
        &[
            json!([raw]),
            json!([""]),
            json!([format!("{raw}\nCompressions: 8.")]),
            json!([raw.replace("Swapouts:", "missing:")]),
        ],
    );
    assert_eq!(r[0]["ok"]["Compressions"], 7);
    rejected(&r[1..], "AssertionError");
}

#[test]
fn compression() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let raw = br#"[{"name":"decode"}]"#;
    let files = ["a", "b"].map(|s| dir.join(s));
    for p in &files {
        fs::write(p, raw).unwrap();
    }
    let compress = |paths: &[PathBuf]| {
        memory::batch(
            r#"
import sys,json
from pathlib import Path
from scripts.profile_flash import compress
for path in json.load(sys.stdin):
    try: compress(Path(path))
    except AssertionError: print('false')
    else: print('true')
"#,
            &paths.iter().map(|p| json!(p)).collect::<Vec<_>>(),
        )
    };
    assert_eq!(compress(&files), vec![json!(true); 2]);
    assert!(files.iter().all(|p| !p.exists()));
    let original = fs::read(dir.join("a.gz")).unwrap();
    assert_eq!(original, fs::read(dir.join("b.gz")).unwrap());
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(original.as_slice())
        .read_to_end(&mut bytes)
        .unwrap();
    assert_eq!(bytes, raw);
    fs::write(&files[0], "other").unwrap();
    assert_eq!(compress(&files[..1]), vec![json!(false)]);
    assert_eq!(fs::read(dir.join("a.gz")).unwrap(), original);
    assert_eq!(fs::read(&files[0]).unwrap(), b"other");
}
#[test]
fn summaries() {
    let base = summary();
    let golden = json!({"cache_context":"known prefix continued"});
    let mut context = base.clone();
    let hash = (0..512).fold(0xcbf29ce484222325u64, |h, _| h.wrapping_mul(0x100000001b3));
    extend(
        &mut context,
        json!({"token_hash":format!("{hash:016x}"),"steps":steps(128),"tokens":vec![0;128],"diagnostic_tps":63.5}),
    );
    let long = json!({"cache_context":"known prefix","token_hash":context["token_hash"]});
    let mut cases = vec![
        json!([base, "quality", golden, vec![0; 128]]),
        json!([context, "context", long, vec![0; 128]]),
        json!([context, "context", long, vec![1; 128]]),
        json!([base, "context", golden]),
        json!([base, "quality", golden, vec![1; 128]]),
    ];
    for (ptr, v) in [
        ("/tokens", json!([])),
        ("/tokens/0", json!(248320)),
        ("/token_hash", json!("0".repeat(16))),
        ("/text", json!("wrong")),
        ("/full_logits_target_head_states_byte_exact", json!(false)),
        ("/logit_count", json!(0)),
        ("/steps", json!(steps(16))),
        ("/steps/0/token", json!(1)),
        ("/decode_seconds", json!("__NONFINITE_NAN__")),
        ("/diagnostic_tps", json!(0)),
        ("/after_counts/0", json!([1, 0, 0])),
        ("/prefill_counts", json!(vec![[10, 0, 0]; 47])),
        (
            "/after/memory/process_lifetime_peak_bytes",
            json!(12000000001u64),
        ),
        ("/after/memory/process_footprint_bytes", json!(0)),
        ("/after/vm_stat", json!("invalid")),
    ] {
        cases.push(json!([change(&base, ptr, v), "quality", golden]));
    }
    let rows = calls(API, "validate_summary", &cases);
    assert_eq!(
        rows[0]["ok"]["decode_vm_counter_pages_delta"]["Compressions"],
        0
    );
    assert!(
        rows[0]["ok"]["limits"]
            .as_str()
            .unwrap()
            .contains("not model-exclusive")
    );
    assert!(rows[1]["ok"].is_object());
    rejected(&rows[2..], "AssertionError");
    let mut draft = base;
    extend(
        &mut draft,
        json!({"mtp":false,"dflash":true,"full_draft_states_byte_exact":true,"dflash_stats":[8,8,8,1.5],
        "dflash_profile":{"draft_seconds":0.1,"verification_seconds":1.2,"commit_cache_seconds":0.1,"verified_rows":16,"drafted_rows":16,"expert_demand_bytes":0,
            "verified_widths":[0,8,0,0,0,0,0,0],"drafted_widths":[0,8,0,0,0,0,0,0]}}),
    );
    for (i, row) in draft["steps"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        let b = 1 - i % 2;
        extend(
            row,
            json!({"mtp_proposed":0,"mtp_accepted":0,"mtp_blocks":0,"dflash":{"proposed":b,"accepted":b,"blocks":b,"verified_rows":2*b,"drafted_rows":2*b,"expert_demand_bytes":0}}),
        );
    }
    let mut missing = draft.clone();
    missing["steps"][0]
        .as_object_mut()
        .unwrap()
        .remove("dflash");
    let mut cases = vec![
        json!([draft, "quality", golden]),
        json!([missing, "quality", golden]),
    ];
    for (ptr, v) in [
        ("/full_draft_states_byte_exact", json!(false)),
        ("/steps/0/dflash/accepted", json!(2)),
        ("/dflash_profile/verified_rows", json!(15)),
        ("/dflash_profile/verified_widths/1", json!(7)),
        ("/dflash_profile/drafted_widths/0", json!(1)),
        ("/steps/0/dflash/expert_demand_bytes", json!(1)),
        ("/steps/0/mtp_proposed", json!(false)),
        ("/dflash_profile/verification_seconds", json!(2.)),
        ("/dflash_stats/3", json!("__NONFINITE_NAN__")),
        ("/mtp", json!(true)),
    ] {
        cases.push(json!([change(&draft, ptr, v), "quality", golden]));
    }
    let rows = calls(API, "validate_summary", &cases);
    assert!(rows[0]["ok"].is_object());
    invalid(&rows[1..]);
}
