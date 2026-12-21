use super::*;
mod benchmark;
mod calibration;
mod campaigns;
mod capture;
mod cold;
mod drafts;
mod export;
mod modes;
mod pool;
mod profile;
mod reference;
mod request;
mod slotstream;
mod supervisor;
const BYTES: u64 = 1_248_012;

#[test]
fn fixed_width() {
    let mut args = Vec::new();
    for (width, blocks) in [(1, 70), (3, 50), (7, 30)] {
        let data = json!({"generation_mode":{"dflash_active":true,"mtp_active":false,"dflash_proposals":width},
            "stats":{"generated_tokens":128,"decode_tokens":127,"context_limit":4096,"prompt_tokens":64,
                "dflash_proposed_tokens":width*blocks,"dflash_accepted_tokens":126-blocks,"dflash_blocks":blocks,
                "dflash_block_seconds":11.2,"dflash_profile":{"verified_rows":(width+1)*blocks,"draft_seconds":1.0,
                    "verification_seconds":10.0,"commit_cache_seconds":0.1,"expert_demand_bytes":BYTES*100}}});
        args.push(json!([data, width]));
    }
    for (idx, deficit) in [(1, 3), (2, 21)] {
        for n in [deficit, deficit + 1] {
            let mut short = args[idx].clone();
            for ptr in [
                "/0/stats/dflash_proposed_tokens",
                "/0/stats/dflash_profile/verified_rows",
            ] {
                let val = short.pointer_mut(ptr).unwrap();
                *val = json!(val.as_i64().unwrap() - n);
            }
            args.push(short);
        }
    }
    for prompt in [json!(-1), json!(0), json!(4000), json!(true)] {
        args.push(change(&args[2], "/0/stats/prompt_tokens", prompt));
    }
    for (ptr, value) in [
        ("/0/generation_mode/dflash_proposals", json!(2)),
        ("/0/stats/dflash_proposed_tokens", json!(100)),
        ("/0/stats/dflash_proposed_tokens", json!(120)),
        ("/0/stats/dflash_blocks", json!(0)),
        (
            "/0/stats/dflash_profile/verification_seconds",
            json!("__NONFINITE_NAN__"),
        ),
        ("/0/stats/dflash_profile/expert_demand_bytes", json!(1)),
        ("/0/stats/dflash_profile/verified_rows", json!(0)),
        ("/0/generation_mode/dflash_proposals", json!(true)),
    ] {
        args.push(change(&args[1], ptr, value));
    }
    let rows = calls("scripts/check_flash_fixed_width.py", "metrics", &args);
    for (i, row) in rows.iter().enumerate() {
        if matches!(i, 0..=3 | 5) {
            assert_eq!(
                row["ok"]["verified_width"],
                args[i][1].as_i64().unwrap() + 1
            );
            assert_eq!(row["ok"]["verification_ms_per_emitted"], 10000. / 126.);
        } else {
            assert_eq!(row["error"], "AssertionError", "{i} {row}");
        }
    }
}

#[test]
fn splash() {
    let mut base = Vec::new();
    for prompt in ["MAIN", "HOLD"] {
        for (i, v) in ["B", "Q", "Q", "B"].iter().enumerate() {
            let tps = if *v == "Q" { 10.2 } else { 10. };
            base.push(json!({"prompt":prompt,"index":i,"variant":v,"binary_sha256":"a".repeat(64),"status":"validated",
                "reaped":true,"reader_joined":true,"peak_bytes":12_000_000_000u64,"swapouts_bytes":0,"tps":tps,
                "seconds":127./tps,"token_hash":"0123456789abcdef","text":"exact output"}));
        }
    }
    let mut args = Vec::new();
    for changes in [
        vec![],
        vec![(2, 10.)],
        vec![(1, 9.), (2, 9.), (5, 9.), (6, 9.)],
        vec![(0, 9.)],
        vec![(1, 11.)],
    ] {
        let mut rows = base.clone();
        for (i, tps) in changes {
            rows[i]["tps"] = json!(tps);
            rows[i]["seconds"] = json!(127. / tps);
        }
        args.push(json!([rows, "B", "Q"]));
    }
    for (key, value) in [
        ("status", json!("failed")),
        ("reaped", json!(false)),
        ("reader_joined", json!(false)),
        ("peak_bytes", json!(12_000_000_001u64)),
        ("peak_bytes", json!(true)),
        ("swapouts_bytes", json!(1)),
        ("swapouts_bytes", json!(false)),
        ("tps", json!("__NONFINITE_NAN__")),
        ("tps", json!(true)),
        ("seconds", json!(0)),
        ("seconds", json!(1)),
        ("token_hash", json!("")),
        ("text", json!("")),
        ("variant", json!("R")),
        ("binary_sha256", json!("b".repeat(64))),
        ("text", json!("wrong")),
    ] {
        args.push(change(&args[0], &format!("/0/1/{key}"), value));
    }
    for rows in [vec![], base[..7].to_vec(), base.into_iter().rev().collect()] {
        args.push(json!([rows, "B", "Q"]));
    }
    let rows = calls(
        "docs/measurements/flash-next-ssd-impl/opt-60-splash-dflash/qualify.py",
        "qualify",
        &args,
    );
    for (i, status) in [
        "validated_gain",
        "rejected_gain",
        "rejected_gain",
        "inconclusive_drift",
        "inconclusive_drift",
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(rows[i]["ok"]["status"], *status, "{}", rows[i]);
        assert_eq!(rows[i]["ok"]["confirmed_gain"], i == 0);
    }
    rejected(&rows[5..], "ValueError");
}

#[test]
fn grouped() {
    let mut records = Vec::new();
    for layer in [0, 23, 47] {
        for rows in [1, 2, 4, 8] {
            for mixed in [false, true] {
                let slots: Vec<_> = (0..if mixed { 5 } else { 10 }).collect();
                let samples:Vec<_>=(0..8).map(|i|json!({"pair":i/2,"candidate":i%2==1,"seconds":if i%2==1 && rows>1{0.98}else{1.0}})).collect();
                records.push(json!({"layer":layer,"rows":rows,"mixed":mixed,"route_ids":(0..10).collect::<Vec<_>>().repeat(rows),
                    "known_slots":slots.repeat(rows),"io_bytes_after_warm":BYTES,"samples":samples}));
            }
        }
    }
    let data = json!({"status":"complete","parity":"byte_exact_independent","no_timed_io":true,"samples_per_cell":8,
        "forwards_per_sample":128,"records":records});
    let mut slow = data.clone();
    for i in [1, 3, 5, 7] {
        slow["records"][2]["samples"][i]["seconds"] = json!(1.02);
    }
    let spike = change(&slow, "/records/2/samples/1/seconds", json!(2.));
    let mut args = vec![json!([data]), json!([slow]), json!([spike])];
    let mut gate = data.clone();
    gate["forwards_per_sample"] = json!(1024);
    for cell in gate["records"].as_array_mut().unwrap() {
        cell["shared_enabled"] =
            json!(cell["known_slots"].as_array().unwrap().len() >= 16 && cell["rows"] != 1);
    }
    for (slots, enabled) in [
        ((0..16).chain(0..4).collect(), true),
        ((0..19).chain([0]).collect(), false),
        (vec![0; 15], false),
        (vec![0; 16], true),
    ] {
        let mut doc = gate.clone();
        let cell = &mut doc["records"][2];
        cell["known_slots"] = json!(slots);
        cell["shared_enabled"] = json!(enabled);
        if !enabled && slots.len() == 20 {
            for s in cell["samples"].as_array_mut().unwrap() {
                s["seconds"] = json!(1.);
            }
        }
        args.push(json!([doc, true]));
    }
    for (ptr, v) in [
        ("/records/0/shared_enabled", json!(true)),
        ("/records/0/shared_enabled", json!(0)),
        ("/forwards_per_sample", json!(128)),
    ] {
        args.push(json!([change(&gate, ptr, v), true]));
    }
    for (ptr, v) in [
        ("/records", json!(records[..23])),
        ("/records/1", records[0].clone()),
        ("/records/0/samples/0/seconds", json!("__NONFINITE_NAN__")),
        ("/records/0/samples/0/seconds", json!(0.)),
        ("/records/0/known_slots/0", json!(53)),
        ("/parity", json!(false)),
        ("/records/0/samples/1", records[0]["samples"][0].clone()),
        ("/records/0/samples/1/candidate", json!(1)),
    ] {
        args.push(json!([change(&data, ptr, v)]));
    }
    let rows = calls(
        "docs/measurements/flash-next-ssd-impl/opt-65-grouped-exl3/qualify.py",
        "qualify",
        &args,
    );
    for (i, status) in [
        "eligible_micro_only",
        "rejected_micro",
        "inconclusive_drift",
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(rows[i]["ok"]["status"], *status, "{}", rows[i]);
    }
    assert_eq!(rows[0]["ok"]["full_model_eligible"], true);
    assert_eq!(rows[0]["ok"]["throughput_gain_confirmed"], false);
    assert_eq!(rows[0]["ok"]["cells"].as_array().unwrap().len(), 24);
    for (row, enabled) in rows[3..7].iter().zip([true, false, false, true]) {
        assert_eq!(row["ok"]["full_model_eligible"], true, "{row}");
        assert_eq!(row["ok"]["cells"][2]["grouped"], enabled);
    }
    rejected(&rows[7..], "AssertionError");
}

fn routes(rows: usize, hit: bool) -> Value {
    let ids: Vec<_> = (0..10).collect();
    let slots: Vec<_> = ids.iter().map(|id| json!([id, hit])).collect();
    json!({"rows":rows,"ids":ids.repeat(rows),"slots_hit":(0..rows).flat_map(|_|slots.clone()).collect::<Vec<_>>(),
        "hot_rows":if hit{10*rows}else{0},"cold_rows":if hit{0}else{10*rows}})
}

#[test]
fn shared_pool() {
    let mut events =
        vec![json!({"name":"decode","parent":null,"start_ns":0,"end_ns":144,"data":null})];
    for i in 0..48 {
        let parent = events.len();
        events.push(json!({"name":format!("layer_{i}"),"parent":0,"start_ns":3*i,"end_ns":3*i+3,"data":null}));
        let mut data = routes(1, false);
        data["capacity"] = json!(53);
        data["completed_hot"] = json!(false);
        events.push(json!({"name":"moe_forward_rows","parent":parent,"start_ns":3*i+1,"end_ns":3*i+2,"data":data}));
    }
    let mut good = events.clone();
    good[2]["data"]["slots_hit"][0] = json!([52, true]);
    good[2]["data"]["hot_rows"] = json!(1);
    good[2]["data"]["cold_rows"] = json!(9);
    let base = json!([events, 1]);
    let mut args = vec![json!([good, 1]), json!([[], 1]), json!([events[..96], 1])];
    for (ptr, v) in [
        ("/0/1/name", json!("layer_1")),
        ("/0/2/data/rows", json!(2)),
        ("/0/2/data/capacity", json!(54)),
        ("/0/2/data/completed_hot", json!(true)),
        ("/0/2/data/ids/0", json!(512)),
        ("/0/2/data/slots_hit/0", json!([53, false])),
        ("/0/2/parent", json!(2)),
        ("/1", json!(0)),
        ("/1", json!(513)),
        ("/1", json!(true)),
        ("/1", json!(1.5)),
    ] {
        args.push(change(&base, ptr, v));
    }
    let rows = call_batch(
        "docs/measurements/issue58-20261029/extract-current.txt",
        "extract",
        &args,
        true,
    );
    let result = rows[0]["ok"].as_array().unwrap();
    assert_eq!(result.len(), 48);
    for (i, row) in result.iter().enumerate() {
        for k in ["ids", "slots_hit"] {
            assert_eq!(row[k], good[2 * i + 2]["data"][k]);
        }
    }
    rejected(&rows[1..], "AssertionError");
}

fn cache(split: bool, tail: bool) -> Value {
    let mut events = vec![
        json!({"name":"decode","parent":null,"data":null}),
        json!({"name":"verify_draft","parent":0,"data":{"rows":2}}),
    ];
    for step in 0..=usize::from(tail) {
        if step == 1 {
            events.push(json!({"name":"output_step","parent":0,"data":null}));
        }
        let parent = events.len() - 1;
        for layer in 0..48 {
            let layer_id = events.len();
            events.push(json!({"name":format!("layer_{layer}"),"parent":parent,"data":null}));
            for cohort in 0..=usize::from(split && step == 0) {
                let hit = cohort == 1 || step == 1;
                let data = routes(if split || step == 1 { 1 } else { 2 }, hit);
                let moe = events.len();
                events.push(json!({"name":"moe_forward_rows","parent":layer_id,"data":data}));
                if !hit {
                    let jobs: Vec<_> = (0..10).map(|i| [i, i]).collect();
                    events.push(json!({"name":"disk_read_batch","parent":moe,"data":{"ok":true,"jobs":jobs}}));
                }
            }
        }
    }
    let hits = u64::from(split) * 10;
    json!([
        events,
        vec![[hits + 10 * u64::from(tail), 20 - hits, BYTES * 10]; 48],
        if tail { 3 } else { 2 }
    ])
}

#[test]
fn cache_width() {
    let base = cache(false, false);
    let mut args = vec![base.clone(), cache(true, false), cache(false, true)];
    for (ptr, val) in [
        ("/1/0/2", json!(BYTES * 10 + 1)),
        ("/0/3/name", json!("missing_route")),
        ("/0/1/data/rows", json!(9)),
        ("/0/3/parent", json!(base[0].as_array().unwrap().len())),
        ("/0/3/data/slots_hit/0/1", json!("false")),
        ("/0/4/data/jobs/1/1", json!(0)),
        ("/2", json!(0)),
    ] {
        args.push(change(&base, ptr, val));
    }
    args.push(json!([[], vec![[0, 0, 0]; 48], 1]));
    let rows = calls("scripts.analyze_flash_cache_width", "summarize", &args);
    for (row, (hits, misses, per_token)) in
        rows.iter()
            .zip([(0, 960, 240), (480, 480, 240), (480, 960, 160)])
    {
        let r = &row["ok"];
        assert_eq!(r["verified_windows_by_rows"], json!({"2":1}), "{row}");
        assert_eq!(r["logical_hits"], hits);
        assert_eq!(r["logical_misses"], misses);
        assert_eq!(r["requested_record_bytes"], 480 * BYTES);
        assert_eq!(
            r["requested_bytes_per_token"].as_f64(),
            Some((per_token * BYTES) as f64)
        );
    }
    assert_eq!(
        rows[0]["ok"]["expert_multiplicity_per_window_layer"],
        json!({"2":480})
    );
    assert_eq!(
        rows[0]["ok"]["expert_multiplicity_per_moe_cohort"],
        json!({"2":480})
    );
    assert_eq!(
        rows[1]["ok"]["expert_multiplicity_per_moe_cohort"],
        json!({"1":960})
    );
    let tail = &rows[2]["ok"];
    assert_eq!(tail["ordinary_target_steps"], 1);
    assert_eq!(tail["target_rows"], 3);
    assert_eq!(
        tail["by_target_width_hits_misses_bytes"]["1"],
        json!([480, 0, 0])
    );
    rejected(&rows[3..], "AssertionError");
}
