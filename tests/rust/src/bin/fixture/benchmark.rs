use super::*;

pub(super) fn smallm(fault: &str) {
    println!(r#"{{"type":"ready"}}"#);
    for line in io::stdin().lines() {
        let r: Value = serde_json::from_str(&line.unwrap()).unwrap();
        if r["type"] == "shutdown" {
            return;
        }
        match fault {
            "invalid" => {
                println!("invalid JSON");
                continue;
            }
            "eof" => return,
            "silent" => stall(),
            _ => (),
        }
        let n = r["max_tokens"].as_u64().unwrap();
        let mut stats = json!({"generated_tokens":n,"decode_tps":8.,"decode_seconds":n as f64/8.,
            "mtp_accepted_tokens":n/2,"mtp_proposed_tokens":n,"mtp_blocks":n/2});
        if fault.starts_with("mtp_") && env::var("MLXL3_EXPERIMENTAL_GROUPED_MB3").unwrap() == "1" {
            stats[fault] = json!(stats[fault].as_u64().unwrap() + 1);
        }
        let id = &r["request_id"];
        println!(
            "{}",
            json!({"type":"delta","text":"target","request_id":id})
        );
        println!(
            "{}",
            json!({"type":"complete","token_hash":"stable","cache_context":"stable history","stats":stats,"request_id":id})
        );
    }
}
use serde_json::Value;
use sha2::{Digest, Sha256};

pub(super) fn modes() {
    let default = if env::var("MLXL3_FLASH_DRAFT_PRECAP").as_deref() == Ok("1") {
        3
    } else {
        7
    };
    let width: usize = env::var("MLXL3_FLASH_DRAFT_WIDTH")
        .map(|v| v.parse().unwrap())
        .unwrap_or(default);
    let stats: Value =
        serde_json::from_slice(&fs::read(format!("stats-{width}.json")).unwrap()).unwrap();
    println!(r#"{{"type":"ready"}}"#);
    for line in io::stdin().lines() {
        let r: Value = serde_json::from_str(&line.unwrap()).unwrap();
        if r["type"] == "shutdown" {
            return;
        }
        let text = r["messages"][0]["content"].as_str().unwrap();
        let id = &r["request_id"];
        println!(
            "{}",
            json!({"type":"generation_mode","request_id":id,"mtp_active":r["mtp"],"dflash_active":r["dflash2"],"dflash_proposals":if r["dflash2"]==true{width}else{0}})
        );
        println!(
            "{}",
            json!({"type":"complete","request_id":id,"token_hash":format!("{:x}",Sha256::digest(text)),"cache_context":text,"stats":stats})
        );
    }
}

fn shutdown(fault: &str) {
    let tail = match fault {
        "late_error" => r#"{"type":"error","message":"late SSD read failure"}"#,
        "late_invalid" => "invalid json",
        "late_null" => "null",
        "late_missing_type" => "{}",
        "late_bad_type" => r#"{"type":null}"#,
        "late_empty_type" => r#"{"type":""}"#,
        "late_array" => "[]",
        "late_status" => r#"{"type":"status","message":"closed"}"#,
        "late_nonzero" => process::exit(7),
        _ => return,
    };
    println!("{tail}");
}

pub(super) fn serve(fault: &str) {
    let fault = fault.strip_prefix("df_").unwrap_or(fault);
    let fault = if fault.starts_with("compare_late_") {
        &fault[8..]
    } else {
        fault
    };
    println!(
        "{}",
        json!({"type":"ready","expert_cache":env::var("MLXL3_SSD_CACHE_GIB").ok()})
    );
    for (i, line) in io::stdin().lines().enumerate() {
        let r: Value = serde_json::from_str(&line.unwrap()).unwrap();
        if r["type"] == "shutdown" {
            return shutdown(fault);
        }
        match fault {
            "custom_prompts" => assert_eq!(
                r["messages"],
                json!([{"role":"user","content":"Long context fixture"}])
            ),
            "silent" => stall(),
            "crash" => process::exit(3),
            "eof" => return,
            "error" => {
                println!(r#"{{"type":"error","message":"read failed"}}"#);
                continue;
            }
            "malformed" => {
                println!("invalid json");
                continue;
            }
            "invalid" => {
                println!("null");
                continue;
            }
            _ => (),
        }
        let mtp = r["mtp"].as_bool().unwrap();
        let df = r["dflash2"] == true;
        if fault != "mode" {
            println!(
                "{}",
                json!({"type":"generation_mode","request_id":r["request_id"],"mtp_active":mtp,"dflash_active":df})
            );
        }
        let tokens = r["max_tokens"].as_u64().unwrap();
        let mut e = json!({"type":"complete","request_id":r["request_id"],"token_hash":"abc","cache_context":"answer",
            "stats":{"generated_tokens":tokens,"decode_tokens":tokens-1,"decode_seconds":(tokens-1) as f64/10.,"decode_tps":10,"ttft_seconds":0.1,"prefill_tps":100}});
        match fault {
            "hash" => {
                e.as_object_mut().unwrap().remove("token_hash");
            }
            "empty" => e["cache_context"] = json!(""),
            "timing" => e["stats"]["decode_tps"] = json!("__NAN__"),
            "short" => e["stats"]["generated_tokens"] = json!(1),
            "drift" if i >= 2 => e["token_hash"] = json!("different"),
            "compare_drift" if mtp => e["token_hash"] = json!("different"),
            _ => (),
        }
        if df {
            assert!(!mtp && r["dflash_mode"] == 1);
            assert!(std::path::Path::new(r["dflash_draft_path"].as_str().unwrap()).is_dir());
        }
        if mtp || df {
            let prefix = if df { "dflash" } else { "mtp" };
            let stats = &mut e["stats"];
            stats[format!("{prefix}_proposed_tokens")] = json!(if df { 7 } else { 0 });
            stats[format!("{prefix}_accepted_tokens")] = json!(match (df, fault) {
                (true, "counter_range") => 8,
                (false, "counter_range") => 1,
                (true, _) => 6,
                _ => 0,
            });
            if fault != "missing_counter" {
                stats[format!("{prefix}_blocks")] = match fault {
                    "counter_type" => json!(true),
                    "negative_counter" => json!(-1),
                    _ => json!(usize::from(df)),
                };
            }
        }
        println!("{}", e.to_string().replace("\"__NAN__\"", "NaN"));
    }
}
