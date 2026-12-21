use super::*;
mod analysis;
mod capture;
mod metal;
mod profile;

fn compare(dir: &Path) -> Command {
    let mut cmd = python();
    cmd.current_dir(dir)
        .arg(root().join("benchmarks/compare_native.py"))
        .args([
            "model",
            "--baseline",
            "baseline",
            "--candidate",
            "candidate",
            "--output",
            "results",
            "--tokens",
            "4",
            "--repeats",
            "2",
        ]);
    cmd
}

fn campaign(
    order: &str,
    fault: &str,
    options: &str,
    timeout: u64,
    policies: Option<[(u8, u8); 2]>,
) -> Value {
    let tmp = tempdir().unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    let slow = fault == "slow_probe";
    for probe in ["pmset", "sysctl"] {
        fixture(&dir, probe, "probe", if slow { "slow" } else { "" });
    }
    fixture(&dir, "baseline", "native", "");
    fixture(&dir, "candidate", "native", if slow { "" } else { fault });
    let mut cmd = compare(&dir);
    cmd.env("PATH", &dir)
        .args(["--order", order])
        .args(options.split_whitespace());
    if let Some(policies) = policies {
        for (arm, (mtp, dflash)) in ["baseline", "candidate"].into_iter().zip(policies) {
            let head = if arm == "candidate" && options.contains("head-B") {
                "head-B"
            } else {
                "head"
            };
            cmd.env(
                format!("EXPECT_{arm}"),
                json!({"mtp":mtp,"dflash":dflash,"head":head}).to_string(),
            );
        }
    }
    let out = run(&mut cmd, timeout);
    let results = dir.join("results");
    let r = report(&results.join("results.json"));
    let passes = r["passes"].as_array().unwrap();
    let success =
        matches!(fault, "" | "slow_clean_shutdown") && !options.contains("--settle-seconds");
    assert_eq!(out.status.success(), success, "{fault} {out:?}");
    assert!(!passes.is_empty() && passes.len() <= order.len());
    for (i, p) in passes.iter().enumerate() {
        let label = &order[i..i + 1];
        assert_eq!(p["label"], label);
        assert_eq!(&report(&results.join(format!("{i}-{label}.json"))), p);
        if success {
            assert_eq!(p["exit_code"], 0);
            assert_eq!(p["status"], "complete");
            for (key, probe) in [
                ("power", "pmset -g batt"),
                ("thermal", "pmset -g therm"),
                ("swap", "sysctl vm.swapusage"),
            ] {
                assert_eq!(
                    p["conditions"][key],
                    json!({"returncode":0,"stdout":format!("{probe}\n"),"stderr":""})
                );
            }
            if let Some(modes) = policies {
                let (mtp, dflash) = modes[usize::from(label == "B")];
                assert_eq!(p["mtp_depth"], mtp);
                assert_eq!(p["dflash_mode"], dflash);
                if mtp > 0 {
                    let name = if label == "B" && options.contains("head-B") {
                        "head-B"
                    } else {
                        "head"
                    };
                    assert_eq!(p["mtp_head"], json!(dir.join(name)));
                }
            }
            for prompt in p["prompts"].as_object().unwrap().values() {
                assert_eq!(
                    prompt["warmup"]["stats"]["generated_tokens"],
                    if options.contains("--warmup-tokens") {
                        2
                    } else {
                        4
                    }
                );
                let rows = prompt["runs"].as_array().unwrap();
                assert_eq!(rows.len(), 2);
                assert!(rows.iter().all(|row| row["stats"]["generated_tokens"] == 4));
            }
        }
    }
    if success {
        assert_eq!(r["status"], "complete");
        assert_eq!(r["parity"], true);
        assert_eq!(passes.len(), order.len());
        let rates = &r["summary"]["short"]["decode_tps"];
        assert_eq!(rates.as_object().unwrap().len(), 3);
        for (key, n) in [("A", 2.), ("B", 4.), ("change_percent", 100.)] {
            assert_eq!(rates[key].as_f64(), Some(n));
        }
    } else {
        assert_eq!(r["status"], "failed");
        assert_eq!(
            r.get("parity"),
            Some(&if fault.starts_with("different") {
                json!(false)
            } else {
                Value::Null
            })
        );
        assert!(r.get("summary").is_none());
        assert_eq!(passes.last().unwrap()["status"], "failed");
    }
    let launched = if slow {
        "A"
    } else if options.contains("--settle-seconds") {
        ""
    } else {
        &order[..passes.len()]
    };
    check_pids(&dir, "baseline", launched.matches('A').count());
    check_pids(&dir, "candidate", launched.matches('B').count());
    if options.contains("head-B") {
        assert_eq!(
            r["protocol"]["candidate_mtp_head"],
            json!(dir.join("head-B"))
        );
    }
    r
}

#[test]
fn modes_and_short_warmup() {
    for n in 0..=3 {
        let head = if n > 0 { "--mtp-head head" } else { "" };
        let r = campaign(
            "ABBA",
            "",
            &format!("--mtp-depth {n} --warmup-tokens 2 {head}"),
            30,
            Some([(n, 0); 2]),
        );
        assert_eq!(r["protocol"]["mtp_depth"], n);
        assert_eq!(r["protocol"]["candidate_mtp_depth"], n);
        assert_eq!(r["protocol"]["warmup_tokens"], 2);
        let draft = if n > 0 { "--dflash-draft draft" } else { "" };
        let r = campaign(
            "ABBA",
            "",
            &format!("--dflash-mode {n} {draft}"),
            30,
            Some([(0, n); 2]),
        );
        assert_eq!(r["protocol"]["dflash_mode"], n);
    }
}

#[test]
fn independent_heads_and_depths() {
    campaign(
        "ABBA",
        "",
        "--mtp-depth 1 --mtp-head head --candidate-mtp-head head-B",
        30,
        Some([(1, 0); 2]),
    );
    for (a, b) in [(1, 2), (1, 3), (3, 1), (2, 2)] {
        let options =
            format!("--mtp-depth {a} --mtp-head head --candidate-mtp-depth {b} --warmup-tokens 2");
        let r = campaign("ABBAAB", "", &options, 30, Some([(a, 0), (b, 0)]));
        assert_eq!(r["protocol"]["mtp_depth"], a);
        assert_eq!(r["protocol"]["candidate_mtp_depth"], b);
    }
}

#[test]
fn direct_comparison() {
    for (a, b) in [(1, 1), (2, 3), (3, 2), (0, 2), (1, 0), (0, 0)] {
        let options = format!(
            "--compare-mtp-dflash --mtp-depth {a} --mtp-head head --dflash-mode {b} --dflash-draft draft"
        );
        let r = campaign("ABBA", "", &options, 30, Some([(a, 0), (0, b)]));
        assert_eq!(r["protocol"]["compare_mtp_dflash"], true);
    }
}

#[test]
fn invalid_options_never_launch() {
    let both = "requires MTP in both arms";
    for (args, message) in [
        ("--candidate-mtp-depth 2", both),
        ("--mtp-depth 0 --candidate-mtp-depth 2", both),
        (
            "--mtp-depth 1 --mtp-head head --candidate-mtp-depth 0",
            "invalid choice",
        ),
        (
            "--mtp-depth 1 --mtp-head head --candidate-mtp-depth 4",
            "invalid choice",
        ),
        (
            "--mtp-depth 1 --mtp-head head --candidate-mtp-depth x",
            "invalid int value",
        ),
        (
            "--mtp-depth 1 --mtp-head head --dflash-mode 1 --dflash-draft draft --compare-mtp-dflash --candidate-mtp-depth 2",
            both,
        ),
        ("--candidate-mtp-head head-B", both),
        ("--mtp-depth 1", "--mtp-head is required"),
        ("--dflash-mode 1", "--dflash-draft is required"),
        ("--dflash-mode 4", "invalid choice"),
        (
            "--dflash-mode 1 --dflash-draft draft --mtp-depth 1 --mtp-head head",
            "cannot be enabled together",
        ),
        ("--campaign-timeout 0", "positive and finite"),
        ("--campaign-timeout -1", "positive and finite"),
        ("--campaign-timeout nan", "positive and finite"),
        ("--campaign-timeout inf", "positive and finite"),
    ] {
        let tmp = tempdir().unwrap();
        let out = run(compare(tmp.path()).args(args.split_whitespace()), 10);
        assert!(
            out.status.code() == Some(2) && out.stderr.contains(message),
            "{args} {out:?}"
        );
        assert!(tmp.path().read_dir().unwrap().next().is_none());
    }
}

#[test]
fn invalid_measurements() {
    for (fault, msg) in [
        ("empty_hash", "nonempty token hash"),
        ("empty_tokens", "invalid generated token count"),
        ("oversize_tokens", "invalid generated token count"),
        ("bool_tokens", "invalid generated token count"),
        ("nonfinite_rate", "invalid decode_tps"),
        ("negative_time", "invalid ttft_seconds"),
        ("zero_time", "invalid elapsed_seconds"),
        ("empty_text", "empty text"),
        ("empty_history", "invalid chat history"),
        ("missing_history", "invalid chat history"),
        ("invalid_history", "invalid chat history"),
    ] {
        let r = campaign("BAAB", fault, "", 30, None);
        assert_eq!(r["error"]["type"], "RuntimeError");
        assert!(
            r["error"]["message"].as_str().unwrap().contains(msg),
            "{fault}: {r}"
        );
    }
}

#[test]
fn divergence() {
    for fault in ["different", "different_history"] {
        let r = campaign("ABBA", fault, "", 30, None);
        let p = r["passes"].as_array().unwrap();
        assert_eq!(p.len(), 2);
        let a = &p[0]["prompts"]["short"]["warmup"];
        let b = &p[1]["prompts"]["short"]["warmup"];
        assert!(
            p[1]["error"]["message"]
                .as_str()
                .unwrap()
                .contains("divergence")
        );
        if fault == "different" {
            assert_eq!(b["token_hash"], "different");
        } else {
            for key in ["token_hash", "text_sha256"] {
                assert_eq!(a[key], b[key]);
            }
            assert_ne!(a["history_sha256"], b["history_sha256"]);
        }
    }
}

#[test]
fn complete_campaigns() {
    for order in ["ABBA", "BAAB", "ABBAAB", "BAABBA"] {
        let long = order.len() == 6;
        let r = campaign(
            order,
            "",
            if long { "--campaign-timeout 15" } else { "" },
            30,
            None,
        );
        let timeout = &r["protocol"]["campaign_timeout"];
        if long {
            assert_eq!(timeout.as_f64(), Some(15.));
        } else {
            assert!(timeout.is_null());
        }
    }
}

#[test]
fn interrupted_passes() {
    let r = campaign("ABBA", "error_on_third", "", 30, None);
    let p = r["passes"].as_array().unwrap();
    assert_eq!(p.len(), 2);
    assert_eq!(
        p[1]["prompts"]["short"]["runs"].as_array().unwrap().len(),
        1
    );
    assert_eq!(p[1]["error"]["message"], "fixture request failed");
    let r = campaign("BAAB", "load_error", "", 30, None);
    assert_eq!(r["passes"].as_array().unwrap().len(), 1);
    assert_eq!(r["passes"][0]["prompts"], json!({}));
    assert_eq!(r["passes"][0]["error"]["message"], "fixture loading failed");
    let r = campaign("ABBA", "cancelled", "", 3, None);
    assert!(
        r["error"]["message"]
            .as_str()
            .unwrap()
            .contains("cancelled")
    );
}

macro_rules! protocol_errors {
    ($($fault:ident:$msg:literal),+) => {$(
        #[test]
        fn $fault(){
            let fault=stringify!($fault);
            let load=if matches!(fault,"silent_load"|"partial_ready"){"0.5"}else{"3"};
            let req=if $msg=="timed out"{"0.15"}else{"3"};
            let r=campaign("BAAB",fault,&format!("--load-timeout {load} --request-timeout {req}"),10,None);
            assert_eq!(r["passes"].as_array().unwrap().len(),1);
            assert!(r["error"]["message"].as_str().unwrap().contains($msg),"{r}");
        }
    )+}
}
protocol_errors!(silent_load:"timed out",partial_ready:"timed out",silent_request:"timed out",
    partial_complete:"timed out",flood:"timed out",wrong_id:"timed out",eof:"complete JSON",
    invalid:"invalid JSON",closed_stdin:"closed stdin");

fn deadline(fault: &str) {
    let start = Instant::now();
    let probes = fault == "slow_probe";
    let mut options = format!(
        "--campaign-timeout {} --load-timeout 5 --request-timeout 5",
        if probes { 3 } else { 2 }
    );
    if fault.is_empty() {
        options.push_str(" --settle-seconds 4");
    }
    let r = campaign(
        if probes { "ABBAAB" } else { "BAAB" },
        fault,
        &options,
        8,
        None,
    );
    assert!(start.elapsed() < Duration::from_secs(5));
    assert_eq!(r["error"]["type"], "TimeoutError");
    let passes = r["passes"].as_array().unwrap();
    assert_eq!(passes.len(), if probes { 2 } else { 1 });
    match fault {
        "slow_probe" => assert_eq!(passes[0]["status"], "complete"),
        "delayed_ready" => assert!(passes[0].get("ready").is_none()),
        "slow_request" | "flood" => {
            assert!(passes[0].get("ready").is_some());
            assert!(passes[0]["prompts"]["short"].get("warmup").is_none());
        }
        _ => (),
    }
}
#[test]
fn deadline_probes() {
    deadline("slow_probe")
}
#[test]
fn deadline_load() {
    deadline("delayed_ready")
}
#[test]
fn deadline_request() {
    deadline("slow_request")
}
#[test]
fn deadline_flood() {
    deadline("flood")
}
#[test]
fn deadline_settle() {
    deadline("")
}
#[test]
fn clean_slow_shutdown() {
    campaign("BAAB", "slow_clean_shutdown", "", 10, None);
}

#[test]
fn abnormal_shutdown() {
    for fault in ["exit_after_eof", "stall_after_eof"] {
        let r = campaign("BAAB", fault, "--shutdown-timeout 0.4", 10, None);
        assert_eq!(r["passes"].as_array().unwrap().len(), 1);
        let p = &r["passes"][0];
        assert_eq!(p["prompts"]["short"]["runs"].as_array().unwrap().len(), 2);
        let message = p["error"]["message"].as_str().unwrap();
        if fault == "stall_after_eof" {
            assert_eq!(p["exit_code"], -15);
            assert_eq!(p["shutdown_timed_out"], true);
            assert!(message.contains("timed out shutting down"));
        } else {
            assert_eq!(p["exit_code"], 1);
            assert!(message.contains("native bridge exited abnormally"));
        }
    }
}

#[test]
fn snapshots() {
    for (fault, status, count) in [
        ("", "complete", 4),
        ("error_on_third", "failed", 2),
        ("nonfinite_rate", "failed", 0),
    ] {
        let tmp = tempdir().unwrap();
        let dir = tmp.path().canonicalize().unwrap();
        fixture(&dir, "bridge", "native", fault);
        fs::write(dir.join("prompt.txt"), "A deterministic prompt").unwrap();
        let out = run(
            python()
                .current_dir(&dir)
                .arg(root().join("benchmarks/v2_snapshot.py"))
                .arg(dir.join("bridge"))
                .arg(&dir)
                .args(["prompt.txt", "result.json"]),
            30,
        );
        let path = dir.join("result.json");
        let r = report(&path);
        assert_eq!(out.status.success(), fault.is_empty(), "{out:?}");
        assert_eq!(r["status"], status);
        let rows = r["runs"].as_array().unwrap();
        assert_eq!(rows.len(), count);
        assert!(
            !fs::read_to_string(path)
                .unwrap()
                .contains(dir.to_str().unwrap())
        );
        if fault.is_empty() {
            let rates = &r["summary"]["decode_tps"];
            assert_eq!(rates.as_object().unwrap().len(), 3);
            for k in ["median", "min", "max"] {
                assert_eq!(rates[k].as_f64(), Some(2.));
            }
            assert!(
                rows.iter()
                    .all(|row| row["stats"]["generated_tokens"] == 128)
            );
        }
    }
}

#[test]
fn published_summaries() {
    for name in [
        "lfm3-original",
        "lfm3-heretic",
        "lfm3-vl",
        "qwen-27b",
        "qwen-35b-a3b",
        "flash-next",
    ] {
        let path = root().join(format!("docs/measurements/v2-models-20261111/{name}.json"));
        let raw = fs::read_to_string(&path).unwrap();
        assert!(!raw.contains("/Users/") && !raw.contains("/var/folders/"));
        let r = report(&path);
        assert_eq!(r["status"], "complete");
        assert_eq!(
            r["engine_sha256"],
            "7f5ea49e6768ffddf0ad10e39dfb2cae48410789ce92842d4d1a42e7660338a0"
        );
        assert_eq!(
            r["prompt_sha256"],
            "7447c24f4d66adca67c19034f192b182d5f8a4d680489adcaec41e5de7a16e13"
        );
        let rows = r["runs"].as_array().unwrap();
        assert_eq!(rows.len(), 4);
        for row in rows {
            assert_eq!(row["token_hash"].as_str().unwrap(), rows[0]["token_hash"]);
            assert_eq!(row["stats"]["generated_tokens"], 128);
            assert_eq!(row["stats"]["cached_prompt_tokens"], 0);
        }
        let summary = r["summary"].as_object().unwrap();
        assert!(!summary.is_empty());
        for (metric, s) in summary {
            let mut values: Vec<_> = rows[1..]
                .iter()
                .map(|row| row["stats"][metric].as_f64().unwrap())
                .collect();
            assert!(values.iter().all(|v| v.is_finite() && *v > 0.));
            values.sort_by(f64::total_cmp);
            assert_eq!(s.as_object().unwrap().len(), 3);
            for (k, v) in ["min", "median", "max"].into_iter().zip(values) {
                assert_eq!(s[k].as_f64(), Some(v));
            }
        }
    }
}
