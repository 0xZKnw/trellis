use super::*;
use serde_json::Value;
use sha2::{Digest, Sha256};

pub(super) fn serve(arm: &str, fault: &str, args: Vec<String>) {
    assert_eq!(args.len(), 6);
    assert_eq!(args[0], "--registry");
    assert_eq!(args[2], "bridge");
    assert_eq!(args[4..], ["--context-length", "4096"]);
    for (name, value) in [
        ("QWEN4_PREFIX_STORE", "0"),
        ("MTP_LOOKUP", "0"),
        ("MTP_ADAPTIVE", "0"),
        ("QWEN4_MTP_EVICT", "1"),
        ("QWEN4_MTP_COMPACT", "1"),
    ] {
        assert_eq!(env::var(format!("MLXL3_{name}")).unwrap(), value);
    }
    let dir = std::path::Path::new(&args[1])
        .parent()
        .unwrap()
        .file_name()
        .unwrap()
        .to_str()
        .unwrap();
    let run: usize = dir.split_once('-').unwrap().0.parse().unwrap();
    match fault {
        "silent" => stall(),
        "malformed" => println!("{{"),
        "crash" => process::exit(3),
        _ => (),
    }
    let memory = json!({"mlx_active_bytes":if arm=="A"{100}else{80},"process_footprint_bytes":128,"process_lifetime_peak_bytes":130});
    println!(
        "{}",
        json!({"type":"ready","model":args[3],"runtime_profile":"release","context_limit":4096,
        "mtp_supported":true,"mtp_builtin":true,"mtp_max_depth":3,"mtp_sampling_supported":fault!="ready",
        "dflash_supported":false,"dflash_family":null,"dflash_sampling_supported":false,"dflash_tune_supported":false,"memory":memory})
    );
    let mut loaded = false;
    for (i, line) in io::stdin().lines().enumerate() {
        let r: Value = serde_json::from_str(&line.unwrap()).unwrap();
        if r["type"] == "shutdown" {
            match fault {
                "tail" => println!("{}", json!({"type":"complete"})),
                "exit" => process::exit(4),
                _ => (),
            }
            // End the pipe before exit: the CLI reads it non-blocking after
            // waitpid and requires EOF. Preserve any deliberately extra line.
            io::stdout().flush().unwrap();
            rustix::stdio::dup2_stdout(fs::File::create("/dev/null").unwrap()).unwrap();
            return;
        }
        assert_eq!(r["type"], "generate");
        for key in [
            "dflash2",
            "lookup",
            "reuse_prompt_cache",
            "live_prompt_cache",
            "dspark",
        ] {
            assert_eq!(r[key], false);
        }
        assert_eq!(r["seed"], 20261212);
        assert_eq!(r["reasoning_effort"], "none");
        assert_eq!(r["repetition_penalty"], 1.0);
        assert_eq!(r["presence_penalty"], 0.0);
        let sampled = r["temperature"] == 1.0;
        assert_eq!(
            json!([r["temperature"], r["top_k"], r["top_p"]]),
            if sampled {
                json!([1.0, 20, 0.95])
            } else {
                json!([0.0, 1, 1.0])
            }
        );
        let n = r["max_tokens"].as_u64().unwrap();
        let depth = if r["mtp"] == true {
            r["mtp_depth"].as_u64().unwrap() as usize
        } else {
            0
        };
        let id = if fault == "caller" {
            json!("other")
        } else {
            r["request_id"].clone()
        };
        println!(
            "{}",
            json!({"type":"generation_mode","request_id":id,"mtp_requested":depth>0,"mtp_active":depth>0&&fault!="fallback",
            "mtp_sampling":sampled&&fault!="sampling","mtp_depth":depth,"dflash_requested":false,"dflash_active":fault=="dflash","dflash_mode":0})
        );
        if fault == "waiting" {
            stall()
        }
        if fault == "error" {
            println!(
                "{}",
                json!({"type":"error","request_id":id,"message":"aborted"})
            );
        }
        for _ in 0..match fault {
            "context" => 0,
            "duplicate" => 2,
            _ => 1,
        } {
            println!(
                "{}",
                json!({"type":"context_usage","request_id":id,"context_limit":4096,"used_tokens":30})
            );
        }
        let prompt: String = r["messages"][0]["content"]
            .as_str()
            .unwrap()
            .chars()
            .take(5)
            .collect();
        let mut answer = format!("{n}:{prompt}:{}", if sampled { depth } else { 0 });
        let hash = match fault {
            "greedy" if depth == 3 => "6d3572669b2cde42".to_owned(),
            "sampled" if sampled && depth == 2 => "6d3572669b2cde42".to_owned(),
            "hash" => "cbf29ce484222325".to_owned(),
            "format" => "z".repeat(16),
            _ => format!("{:x}", Sha256::digest(answer.as_bytes()))[..16].to_owned(),
        };
        if fault == "repeat" && i == 3 || fault == "reverse" && run == 2 && sampled {
            answer = "different".into();
        }
        println!(
            "{}",
            json!({"type":"delta","request_id":id,"text":if fault=="empty"{""}else{&answer}})
        );
        let rate = if n == 80 { [20, 40, 20, 10][run] } else { 1 };
        let load = if depth > 0 && !loaded && fault != "load" {
            0.5
        } else {
            0.0
        };
        loaded = depth > 0;
        let mut stats = json!({"prompt_tokens":30,"evaluated_prompt_tokens":30,"cached_prompt_tokens":0,"generated_tokens":n,
            "decode_tokens":n-1,"decode_seconds":(n-1) as f64/rate as f64,"decode_tps":if n>1{rate}else{0},
            "ttft_seconds":1,"elapsed_seconds":4,"prefill_seconds":0.5,"prefill_tps":60,
            "context_limit":4096,"context_used":30+n,"memory":memory,"draft_load_seconds":load});
        if depth > 0 {
            counters(&mut stats, n, depth, sampled, fault);
        }
        match fault {
            "rate" => stats["decode_tps"] = json!(99),
            "cached" => stats["cached_prompt_tokens"] = json!(1),
            "wrong_length" => stats["generated_tokens"] = json!(n - 1),
            "ar_counts" => stats["mtp_blocks"] = json!(0),
            "stats" => stats = Value::Null,
            "short" => return,
            _ => (),
        }
        let response = json!({"type":"complete","request_id":id,"stats":stats,"stop_reason":if fault=="eos"{"eos"}else{"max_tokens"},
            "context_full":false,"cache_context":if fault=="history"{"other"}else{&answer},"token_hash":hash});
        println!("{}", response.to_string().replace("\"BAD_FLOAT\"", "NaN"));
    }
}

fn counters(stats: &mut Value, n: u64, depth: usize, sampled: bool, fault: &str) {
    let mut blocks = (n - 1) / 2;
    let mut accepted = blocks;
    let singles = (n - 1) % 2;
    let width = if depth == 2 && n == 17 { 2 } else { 1 };
    let mut hist = [[0; 4]; 4];
    hist[0][0] = singles;
    hist[width][1] = blocks;
    if fault == "histogram" && sampled && depth == 2 && n == 17 {
        hist[2] = [4, 0, 4, 0];
    }
    if fault == "counts" && sampled && n == 80 {
        blocks += 1;
        accepted -= 1;
        hist[1] = [2, accepted, 0, 0];
    }
    let mut depths = [0; 4];
    depths[depth] = blocks + singles;
    stats["mtp_blocks"] = json!(blocks);
    stats["mtp_proposed_tokens"] = json!(width as u64 * blocks);
    stats["mtp_accepted_tokens"] = json!(accepted);
    stats["mtp_lookup_blocks"] = json!(0);
    stats["mtp_depth_blocks"] = json!(depths);
    stats["mtp_accept_histogram"] = json!(hist);
    stats["mtp_lookup_accept_histogram"] = Value::from([[0; 4]; 4]);
    match fault {
        "lookup" => stats["mtp_lookup_blocks"] = json!(true),
        "depth" => stats["mtp_depth_blocks"][0] = json!(1),
        "shape" => {
            stats["mtp_accept_histogram"].as_array_mut().unwrap().pop();
        }
        "invalid" => stats["mtp_accept_histogram"][3][0] = json!(1),
        "budget" => stats["mtp_blocks"] = json!(blocks + 1),
        "memory" => stats["memory"]["mlx_active_bytes"] = json!(false),
        "nan" => stats["decode_tps"] = json!("BAD_FLOAT"),
        "missing" => {
            stats.as_object_mut().unwrap().remove("draft_load_seconds");
        }
        _ => (),
    }
}
