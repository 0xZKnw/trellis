use super::*;
use std::collections::BTreeSet;

fn exercise(phase: &str, fault: &str, reason: &str) -> Value {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    fixture(dir, "A", "qwen", "");
    fixture(dir, "B", "qwen", fault);
    let timeout = if matches!(fault, "waiting" | "silent") {
        "0.5"
    } else {
        "3"
    };
    // Let the CLI wait for real commands, without reading host power state.
    for probe in ["pmset", "sysctl"] {
        std::os::unix::fs::symlink("/usr/bin/true", dir.join(probe)).unwrap();
    }
    let out = run(
        python()
            .current_dir(dir)
            .env("PATH", dir)
            .arg(root().join("benchmarks/qwen4_mtp_compare.py"))
            .args([
                "--baseline",
                "A",
                "--candidate",
                "B",
                "--model",
                ".",
                "--phase",
                phase,
                "--out",
                "results",
                "--timeout",
                timeout,
            ]),
        20,
    );
    let r = report(&dir.join("results/report.json"));
    assert_eq!(out.status.success(), fault.is_empty(), "{fault} {out:?}");
    assert_eq!(r["parity"], fault.is_empty());
    assert_eq!(r["reaped"], true);
    assert_ne!(r["binary_sha256"]["A"], r["binary_sha256"]["B"]);
    let runs = r["runs"].as_array().unwrap();
    let order = if fault == "reverse" {
        "ABB"
    } else if phase == "bench" && fault.is_empty() {
        "ABBA"
    } else {
        "AB"
    };
    assert_eq!(runs.len(), order.len(), "{fault}: {} {out:?}", r["error"]);
    for (row, label) in runs.iter().zip(order.chars()) {
        assert_eq!(row["arm"], label.to_string());
        assert!(row["reaped"] == true && row["exit"].is_i64());
    }
    for arm in ["A", "B"] {
        check_pids(dir, arm, order.matches(arm).count());
    }
    if fault.is_empty() {
        assert_eq!(r["status"], "complete");
    } else {
        assert_eq!(r["status"], "failed");
        assert!(r.get("summary").is_none());
        let error = r["error"].as_str().unwrap();
        assert!(
            error.contains(reason) && out.stderr.contains(error),
            "{fault}: {error} {out:?}"
        );
    }
    r
}

macro_rules! faults {
    ($phase:literal, $($fault:ident: $reason:literal),+ $(,)?) => {$(
        #[test]
        fn $fault(){exercise($phase,stringify!($fault),$reason);}
    )+}
}
faults!("check",
    greedy:"diverged from AR",sampled:"output or counters diverged",repeat:"diverged from AR",
    histogram:"output or counters diverged",history:"output or counters diverged",lookup:"mtp_lookup_blocks",
    depth:"invalid depth counters",shape:"invalid histogram",invalid:"unexpected acceptance bin",
    budget:"invalid MTP output length",nan:"Out of range float",fallback:"mtp_active",caller:"request_id",
    sampling:"mtp_sampling",dflash:"dflash_active",waiting:"TimeoutError",error:"unexpected event",
    context:"invalid prompt",duplicate:"duplicate context",hash:"invalid ordered-token hash",
    format:"invalid ordered-token hash",empty:"empty text or history",rate:"unexpected decode rate",
    cached:"cached_prompt_tokens",wrong_length:"generated_tokens",ar_counts:"unexpected mtp counters",
    stats:"missing completion stats",eos:"stop_reason",
);
faults!("bench",
    silent:"TimeoutError",crash:"before a complete JSON",malformed:"invalid JSON",ready:"mtp_sampling_supported",
    short:"before a complete JSON",tail:"trailing output",exit:"bridge exit failure",
    counts:"output or counters diverged",reverse:"output or counters diverged",memory:"invalid mlx_active_bytes",
    missing:"invalid draft_load_seconds",load:"invalid draft_load_seconds",
);

#[test]
fn boundaries_and_transitions() {
    let r = exercise("check", "", "");
    for arm in r["runs"].as_array().unwrap() {
        let rows = arm["requests"].as_array().unwrap();
        assert_eq!(rows.len(), 35);
        for (i, row) in rows.iter().enumerate() {
            assert_eq!(row["stats"]["generated_tokens"], [1, 2, 3, 17, 64][i / 7]);
            assert_eq!(
                row["mode"],
                ["AR", "MTP1", "MTP2", "MTP1", "MTP3", "MTP1", "MTP2"][i % 7]
            );
            assert_eq!(row["kind"], if i % 7 >= 5 { "sampled" } else { "greedy" });
        }
    }
}

#[test]
fn bench_balance_and_cold_load() {
    let r = exercise("bench", "", "");
    let schedule = [
        ("greedy", "fr"),
        ("greedy", "code"),
        ("sampled", "fr"),
        ("sampled", "code"),
    ];
    for (i, arm) in r["runs"].as_array().unwrap().iter().enumerate() {
        assert_eq!(arm["cold"]["draft_load_seconds"], 0.5);
        assert_eq!(
            arm["cold"]["mlx_active_bytes"],
            if arm["arm"] == "A" { 100 } else { 80 }
        );
        assert_eq!(arm["cold"]["process_footprint_bytes"], 128);
        let rows = arm["requests"].as_array().unwrap();
        assert_eq!(rows.len(), 5);
        assert_eq!(rows[0]["kind"], "warmup");
        for (j, row) in rows.iter().enumerate() {
            assert_eq!(row["mode"], "MTP1");
            assert_eq!(
                row["stats"]["generated_tokens"],
                if j == 0 { 8 } else { 80 }
            );
            if j > 0 {
                let (kind, prompt) = schedule[if i < 2 { j - 1 } else { 4 - j }];
                assert_eq!(row["kind"], kind);
                assert_eq!(row["prompt"], prompt);
            }
        }
    }
    for kind in ["greedy", "sampled"] {
        let s = &r["summary"][kind];
        assert_eq!(s["decode_tps"].as_object().unwrap().len(), 2);
        for (arm, expected) in [("A", 40. / 3.), ("B", 80. / 3.)] {
            assert!((s["decode_tps"][arm].as_f64().unwrap() - expected).abs() < 1e-8);
            assert_eq!(s["drift_percent"][arm].as_f64(), Some(-50.));
        }
        assert!((s["change_percent"].as_f64().unwrap() - 100.).abs() < 1e-8);
    }
}

#[test]
fn cycles_against_enumerated_chains() {
    fn visit(left: i32, b: i32, a: i32, out: &mut BTreeSet<(i32, i32, i32)>) {
        if left < 2 {
            out.insert((b, a, left));
            return;
        }
        for accepted in 0..left.min(4) {
            visit(left - 1 - accepted, b + 1, a + accepted, out);
        }
    }
    let mut args = vec![];
    let mut expected = vec![];
    for n in 1..=10 {
        let mut chains = BTreeSet::new();
        visit(n - 1, 0, 0, &mut chains);
        for b in -1..=n {
            for a in -1..=n {
                for s in -1..=2 {
                    args.push(json!([n, b, a, s]));
                    expected.push(json!({"ok":chains.contains(&(b,a,s))}));
                }
            }
        }
    }
    assert_eq!(args.len(), 2580);
    for ((result, oracle), arg) in calls("benchmarks.qwen4_mtp_compare", "valid_cycles", &args)
        .iter()
        .zip(expected)
        .zip(args)
    {
        assert_eq!(result, &oracle, "{arg}");
    }
}

#[test]
fn prefix_store_verdict() {
    let rows = |hits: [i32; 5]| {
        ["A1","B1","A2","C1","A3"].into_iter().enumerate().map(|(i,name)|
        json!({"request":name,"text_sha256":format!("sha-{name}"),"prompt_tokens":3000+i,"cached_prompt_tokens":hits[i]})).collect::<Vec<_>>()
    };
    let a = rows([0; 5]);
    let b = rows([0, 0, 2560, 2048, 3072]);
    let mut cases = vec![
        json!([a, b, 512]),
        json!([a, b[..4], 512]),
        json!([a[..4], b, 512]),
        json!([[], [], 512]),
    ];
    let mut change = |side: usize, i: usize, key: &str, v: Value| {
        let mut case = json!([a, b, 512]);
        case[side][i][key] = v;
        cases.push(case);
    };
    change(1, 2, "text_sha256", json!("other"));
    change(1, 4, "prompt_tokens", json!(3005));
    for i in 2..5 {
        for bad in [json!(0), Value::Null, json!(511), json!(600)] {
            change(1, i, "cached_prompt_tokens", bad);
        }
    }
    change(1, 0, "cached_prompt_tokens", json!(512));
    change(0, 2, "cached_prompt_tokens", json!(2560));
    let results = calls("qwen4_prefix_store", "check", &cases);
    assert_eq!(results[0]["ok"], json!([]));
    for r in &results[1..] {
        assert!(!r["ok"].as_array().unwrap().is_empty());
    }
    assert!(
        results[4]["ok"]
            .as_array()
            .unwrap()
            .contains(&json!("A2: text differs from the reference"))
    );
}
