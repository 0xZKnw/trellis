use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
pub(super) fn serve(args: Vec<String>) {
    assert_eq!(args[0], "--registry");
    assert_eq!(args[3], "fixture");
    assert_eq!(env::var("MLXL3_SSD_CACHE_GIB").unwrap(), "3");
    let budget = env::var("MLXL3_FLASH_REQUEST_MIB").unwrap();
    if args[2] == "run" {
        assert_eq!(budget, "10000");
        assert_eq!(args[4..7], ["--prompt", "Bonjour", "--max-tokens"]);
        if args[7] == "0" {
            eprintln!("minimum cache");
            process::exit(1);
        }
        assert_eq!(args[7], "2");
        println!("[2 tokens]");
        return;
    }
    println!("{}", json!({"type":"loading"}));
    if budget != "10000" {
        assert_eq!(args[4..], ["--context-length", "4096"]);
        eprintln!(
            "{}",
            if budget == "1" {
                "too small for expert banks"
            } else {
                "positive integer MiB"
            }
        );
        process::exit(1);
    }
    assert_eq!(args[4..], ["--context-length", "0"]);
    let cancelled = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGUSR1, cancelled.clone()).unwrap();
    let slots = vec![10; 48];
    println!(
        "{}",
        json!({"type":"ready","mtp_supported":false,"dflash_supported":false,
        "flash":{"target_policy":{"native_prepare":true},"memory":{"expert_slots_by_layer":slots,"expert_bank_payload_bytes":599045760}}})
    );
    for line in io::stdin().lines() {
        let req: serde_json::Value = serde_json::from_str(&line.unwrap()).unwrap();
        let id = &req["request_id"];
        let emit = |kind: &str, mut v: serde_json::Value| {
            v["type"] = json!(kind);
            v["request_id"] = id.clone();
            println!("{v}");
        };
        match req["type"].as_str().unwrap() {
            "generate" => {
                assert_eq!(req["top_k"], 1);
                match req["max_tokens"].as_i64().unwrap() {
                    -1 => emit("error", json!({"message":"memory budget"})),
                    128 => {
                        emit("flash_memory_plan", json!({}));
                        let start = std::time::Instant::now();
                        while !cancelled.load(Ordering::SeqCst) {
                            assert!(start.elapsed() < Duration::from_secs(3));
                            thread::sleep(Duration::from_millis(1));
                        }
                        emit("cancelled", json!({}));
                    }
                    17 => {
                        assert_eq!(req["memory_saver"], true);
                        emit("flash_memory_plan", json!({"ar":{"kv_bytes":2555904}}));
                        emit(
                            "flash_memory_end",
                            json!({"positions":103,"ledger":{"program_cache":{"entries":1,"hits":2,"creations":1,"evictions":2},"state_backing_bytes":{"qsa_kv":2600000,"gdn":120000000}}}),
                        );
                        emit(
                            "complete",
                            json!({"token_hash":"4b46ba2824c9f47c","stats":{"generated_tokens":17}}),
                        );
                    }
                    _ => panic!(),
                }
            }
            "ping" => emit("pong", json!({})),
            "flash_memory" => emit(
                "flash_memory",
                json!({"ledger":{"expert_slots_by_layer":slots,"program_cache":{"entries":0,"evictions":3},
                "expert_bank_backing_bytes":100,"fixed_weight_backing_bytes":20,"state_backing_bytes":{"a":1,"b":2},"mlx_active_other_bytes":5,"memory":{"mlx_active_bytes":128}}}),
            ),
            "shutdown" => return,
            _ => panic!(),
        }
    }
    panic!("missing shutdown");
}
