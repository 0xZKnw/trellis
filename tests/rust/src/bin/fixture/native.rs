use super::*;
use serde_json::Value;

pub(super) fn probe(name: &str, fault: &str, args: Vec<String>) {
    if fault == "slow" {
        let count = fs::read_to_string("probe-count")
            .map(|s| s.parse::<usize>().unwrap())
            .unwrap_or_default();
        fs::write("probe-count", (count + 1).to_string()).unwrap();
        if count >= 3 {
            thread::sleep(Duration::from_secs(10));
        }
    }
    println!("{name} {}", args.join(" "));
}

fn policy(arm: &str, r: &Value) {
    let Some(raw) = env::var_os(format!("EXPECT_{arm}")) else {
        return;
    };
    let expected: Value = serde_json::from_str(raw.to_str().unwrap()).unwrap();
    let dir = env::current_dir().unwrap();
    for (field, flag, mode, path, file) in [
        (
            "mtp",
            "mtp",
            "mtp_depth",
            "mtp_head_path",
            expected["head"].as_str().unwrap(),
        ),
        (
            "dflash",
            "dflash2",
            "dflash_mode",
            "dflash_draft_path",
            "draft",
        ),
    ] {
        if let Some(depth) = expected[field].as_u64() {
            assert_eq!(r[flag], depth > 0);
            assert_eq!(r[mode], depth.max(1));
            assert_eq!(
                r[path],
                if depth == 0 {
                    json!("")
                } else {
                    json!(dir.join(file))
                }
            );
        }
    }
    assert!(!(r["mtp"] == true && r["dflash2"] == true));
}

pub(super) fn serve(arm: &str, fault: &str) {
    match fault {
        "load_error" => {
            println!(
                "{}",
                json!({"type":"error","message":"fixture loading failed"})
            );
            process::exit(1)
        }
        "silent_load" => stall(),
        "delayed_ready" => thread::sleep(Duration::from_secs(3)),
        "partial_ready" => partial("{\"type\":"),
        "closed_stdin" => close_input(),
        _ => (),
    }
    println!("{}", json!({"type":"ready"}));
    if fault == "closed_stdin" {
        stall();
    }
    for (i, line) in io::stdin().lines().enumerate() {
        let r: Value = serde_json::from_str(&line.unwrap()).unwrap();
        if r["type"] == "shutdown" {
            break;
        }
        policy(arm, &r);
        let id = if fault == "wrong_id" {
            json!("unrelated-request")
        } else {
            r["request_id"].clone()
        };
        match fault {
            "silent_request" => stall(),
            "slow_request" => thread::sleep(Duration::from_secs(3)),
            "eof" => {
                thread::sleep(Duration::from_millis(300));
                return;
            }
            "invalid" => {
                println!("invalid JSON");
                continue;
            }
            "partial_complete" => partial("{\"type\":\"complete\""),
            "flood" => loop {
                println!("{}", json!({"type":"delta","request_id":id,"text":""}));
                thread::sleep(Duration::from_millis(5));
            },
            "error_on_third" if i == 2 => {
                println!(
                    "{}",
                    json!({"type":"error","message":"fixture request failed"})
                );
                continue;
            }
            "cancelled" => {
                println!("{}", json!({"type":"cancelled","request_id":id}));
                continue;
            }
            _ => (),
        }
        let speed = if arm == "candidate" { 4 } else { 2 };
        let mut stats = json!({"generated_tokens":r["max_tokens"],"cached_prompt_tokens":0,"decode_tps":speed,
            "decode_seconds":2,"prefill_tps":speed,"prefill_seconds":1,"ttft_seconds":1,"elapsed_seconds":3});
        match fault {
            "empty_tokens" => stats["generated_tokens"] = json!(0),
            "oversize_tokens" => {
                stats["generated_tokens"] = json!(r["max_tokens"].as_u64().unwrap() + 1)
            }
            "bool_tokens" => stats["generated_tokens"] = json!(true),
            "nonfinite_rate" => stats["decode_tps"] = json!("BAD_FLOAT"),
            "negative_time" => stats["ttft_seconds"] = json!(-1),
            "zero_time" => stats["elapsed_seconds"] = json!(0),
            _ => (),
        }
        let hash = match fault {
            "different" => "different",
            "empty_hash" => "",
            _ => "fixture-hash",
        };
        let history = match fault {
            "different_history" => json!("different history"),
            "empty_history" => json!(""),
            "missing_history" => Value::Null,
            "invalid_history" => json!(true),
            _ => json!("same text"),
        };
        println!(
            "{}",
            json!({"type":"delta","request_id":id,"text":if fault=="empty_text"{""}else{"same text"}})
        );
        let event = json!({"type":"complete","request_id":id,"token_hash":hash,"stats":stats,"cache_context":history});
        println!("{}", event.to_string().replace("\"BAD_FLOAT\"", "NaN"));
    }
    match fault {
        "slow_clean_shutdown" => thread::sleep(Duration::from_millis(500)),
        "exit_after_eof" => process::exit(1),
        "stall_after_eof" => stall(),
        _ => (),
    }
}
