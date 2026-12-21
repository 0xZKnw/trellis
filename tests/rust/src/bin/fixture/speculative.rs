use super::*;

pub(super) fn idle(fault: &str) {
    if fault == "error" {
        eprintln!("fixture stderr");
        println!(r#"{{"type":"error","message":"fixture failure"}}"#);
        return;
    }
    if fault != "saver" {
        eprintln!("pid={}", process::id());
        if fault == "failed" {
            println!(r#"{{"type":"error","message":"fixture failure"}}"#);
            stall();
        }
    }
    let cancelled = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGUSR1, Arc::clone(&cancelled)).unwrap();
    println!(r#"{{"type":"ready","memory_saver_supported":true}}"#);
    if fault == "silent" {
        stall();
    }
    let complete: Value = serde_json::from_slice(&fs::read("completion.json").unwrap()).unwrap();
    let mut wire = fs::File::create("wire.jsonl").unwrap();
    for line in io::stdin().lines() {
        let line = line.unwrap();
        writeln!(wire, "{line}").unwrap();
        let r: Value = serde_json::from_str(&line).unwrap();
        let mut reply = match r["type"].as_str().unwrap() {
            "shutdown" => return,
            "ping" => json!({"type":"pong","memory":{"mlx_cache_bytes":0}}),
            "generate" if r["mtp_depth"] == 4 => json!({"type":"error"}),
            "generate" if r["max_tokens"] == 256 => {
                println!(
                    "{}",
                    json!({"type":"delta","text":"token","request_id":r["request_id"]})
                );
                let start = Instant::now();
                while !cancelled.load(Ordering::SeqCst) {
                    assert!(start.elapsed() < Duration::from_secs(2));
                    thread::sleep(Duration::from_millis(1));
                }
                json!({"type":"cancelled"})
            }
            "generate" => complete.clone(),
            _ => panic!("{r}"),
        };
        reply["request_id"] = r["request_id"].clone();
        println!("{reply}");
    }
}

pub(super) fn dflash(fault: &str) {
    let flag = Arc::new(AtomicBool::new(false));
    let usr = signal_hook::consts::SIGUSR1;
    signal_hook::flag::register(usr, Arc::clone(&flag)).unwrap();
    match fault {
        "silent" => stall(),
        "invalid" => {
            println!("not JSON");
            stall();
        }
        "eof" => return,
        _ => (),
    }
    println!(
        "{}",
        json!({"type":"ready","dflash_supported":fault!="unsupported","dflash_tune_supported":fault!="flash"})
    );
    for line in io::stdin().lines() {
        let r: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let emit = |kind: &str, mut fields: Value| {
            fields["type"] = json!(kind);
            fields["request_id"] = r["request_id"].clone();
            let text = fields.to_string().replace("\"__NAN__\"", "NaN");
            if fault == "cancel_during_write" && kind == "context_usage" {
                let mut output = io::stdout().lock();
                output.write_all(&text.as_bytes()[..1]).unwrap();
                output.flush().unwrap();
                signal_hook::low_level::raise(usr).unwrap();
                writeln!(output, "{}", &text[1..]).unwrap();
            } else {
                println!("{text}");
            }
        };
        match r["type"].as_str().unwrap() {
            "set_dflash" => {
                let path = r["dflash_draft_path"].as_str().unwrap();
                if path.ends_with("missing") || path.ends_with("foreign") {
                    emit("error", json!({"message":"missing draft"}));
                } else {
                    emit("dflash_status", json!({"dflash_active":r["enabled"]}));
                }
                continue;
            }
            "tune_dflash" if fault == "flash" => {
                emit("error", json!({"message":"online verification budget"}));
                continue;
            }
            "generate" => (),
            "shutdown" => return,
            _ => panic!("unexpected request: {r}"),
        }
        if r["dflash2"] == true
            && (!matches!(r["dflash_mode"].as_u64(), Some(1..=3))
                || r["mtp"] == true
                || r["repetition_penalty"] != 1)
        {
            emit("error", json!({"message":"incompatible request"}));
            continue;
        }
        if r["max_tokens"] == 256 {
            flag.store(false, Ordering::SeqCst);
            emit("context_usage", json!({}));
            let wait = |ms| {
                let start = Instant::now();
                while !flag.load(Ordering::SeqCst) && start.elapsed() < Duration::from_millis(ms) {
                    thread::sleep(Duration::from_millis(1));
                }
            };
            wait(50);
            if !flag.load(Ordering::SeqCst) {
                emit("delta", json!({"text":"token"}));
            }
            wait(100);
            if flag.load(Ordering::SeqCst) {
                emit("cancelled", json!({}));
                continue;
            }
        }
        if fault == "request_silent" {
            stall();
        }
        let cache = fault != "flash"
            && r["reuse_prompt_cache"] == true
            && r["memory_saver"] != true
            && r["conversation_id"] == "dflash2-check";
        emit(
            "complete",
            json!({"cache_context":"nonempty-history","token_hash":if fault=="divergent" && r["dflash2"]==true{"fedcba9876543210"}else{"0123456789abcdef"},
            "stats":{"generated_tokens":if fault=="empty"{json!(0)}else{r["max_tokens"].clone()},"decode_seconds":0.1,"ttft_seconds":0.1,
                "elapsed_seconds":if fault=="nonfinite"{json!("__NAN__")}else{json!(0.2)},"cached_prompt_tokens":if cache{256}else{0}}}),
        );
    }
}

pub(super) fn ar(fault: &str, args: Vec<String>) {
    let context = &args[args.iter().position(|v| v == "--context-length").unwrap() + 1];
    fs::write("context", context).unwrap();
    let cancelled = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGUSR1, Arc::clone(&cancelled)).unwrap();
    let wait = || {
        let start = Instant::now();
        while !cancelled.load(Ordering::SeqCst) && start.elapsed() < Duration::from_secs(1) {
            thread::sleep(Duration::from_millis(1));
        }
    };
    let mut corrupt = false;
    eprintln!("dyld[1]: /System/Library/Frameworks/Metal.framework/Metal");
    println!("{{\"type\":\"ready\"}}");
    for line in io::stdin().lines() {
        let r: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let id = &r["request_id"];
        if r["type"] == "shutdown" {
            return;
        }
        if r["type"] == "flash_memory" {
            println!(
                "{}",
                json!({"type":"flash_memory","request_id":id,"ledger":{"expert_slots_by_layer":vec![53;48],"prefetch":{"submitted":1,"published":1}}})
            );
            continue;
        }
        cancelled.store(false, Ordering::SeqCst);
        for key in ["mtp", "dflash2", "reuse_prompt_cache"] {
            assert_eq!(r[key], false);
        }
        match fault {
            "silent" => stall(),
            "endless" => loop {
                println!("{{\"type\":\"heartbeat\"}}");
                thread::sleep(Duration::from_millis(5));
            },
            "invalid" => {
                println!("null");
                continue;
            }
            _ => (),
        }
        if r["messages"] == json!([]) && fault != "accept_invalid" {
            println!(
                "{}",
                json!({"type":"error","request_id":id,"message":"rejected"})
            );
            continue;
        }
        println!(
            "{}",
            json!({"type":"generation_mode","request_id":id,"mtp_active":fault=="mode","dflash_active":false})
        );
        println!("{}", json!({"type":"context_usage","request_id":id}));
        if id == "cancel-context_usage" {
            wait();
        }
        if !cancelled.load(Ordering::SeqCst) {
            println!(
                "{}",
                json!({"type":"delta","request_id":id,"text":if fault=="empty"{""}else{"answer"}})
            );
        }
        if r["max_tokens"] == 128 {
            wait();
        }
        if cancelled.load(Ordering::SeqCst) {
            corrupt = true;
            println!("{}", json!({"type":"cancelled","request_id":id}));
            continue;
        }
        let hash = if fault == "hash" || fault == "corrupt" && corrupt {
            "bad"
        } else {
            "9f850af1cbba074b"
        };
        let event = json!({"type":"complete","request_id":id,"token_hash":hash,"cache_context":"answer",
            "stats":{"generated_tokens":if fault=="count"{0}else{2},"decode_tokens":1,"decode_tps":10,"decode_seconds":0.1,"prefill_tps":10,"ttft_seconds":0.1}});
        let mut line = event.to_string();
        if fault == "nonfinite" {
            line = line.replace("\"decode_tps\":10", "\"decode_tps\":NaN");
        }
        println!("{line}");
    }
}

pub(super) fn switch(fault: &str, args: Vec<String>) {
    let fault = if let Some(name) = fault.strip_prefix("slow_") {
        thread::sleep(Duration::from_millis(600));
        name
    } else {
        fault
    };
    let next = |key: &str| &args[args.iter().position(|v| v == key).unwrap() + 1];
    if args[0] == "mtp-head" {
        if fault == "download_error" {
            process::exit(2);
        }
        let name = if fault == "same_heads" {
            "same"
        } else {
            next("--target")
        };
        println!(
            "{}",
            json!({"type":"installed","path":format!("/heads/{name}")})
        );
        return;
    }
    let head = format!("/heads/{}", next("bridge"));
    let mut active = 100;
    if fault == "silent" {
        stall();
    }
    if fault == "invalid_json" {
        println!("not-json");
        stall();
    }
    println!(
        "{}",
        json!({"type":"ready","mtp_auto_download_supported":true,"mtp_configure_supported":fault!="missing_caps"})
    );
    for line in io::stdin().lines() {
        let r: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let id = &r["request_id"];
        if fault == "stream" {
            loop {
                println!("{}", json!({"type":"progress","request_id":id}));
                thread::sleep(Duration::from_millis(1));
            }
        }
        if r["type"] == "set_mtp" {
            let enabled = r["enabled"].as_bool().unwrap();
            if enabled && r["mtp_head_path"] != head {
                if fault != "retained_failure" {
                    active = 100;
                }
                println!(
                    "{}",
                    json!({"type":"error","request_id":id,"mtp_active":false,"memory":{"mlx_active_bytes":active}})
                );
                continue;
            }
            active = match (fault, active, enabled) {
                ("reuse_growth", 300, true) => 400,
                ("retained_off", 300, false) => 300,
                (_, _, true) => 300,
                _ => 100,
            };
            let mut event = json!({"type":"mtp_status","request_id":id,"mtp_active":enabled,"mtp_head_path":r["mtp_head_path"]});
            if !(fault == "missing_memory" && enabled) {
                event["memory"] = json!({"mlx_active_bytes":active});
            }
            println!("{event}");
        } else if fault == "cancelled" {
            println!("{}", json!({"type":"cancelled","request_id":id}));
        } else {
            let n = if fault == "empty" {
                0
            } else {
                r["max_tokens"].as_u64().unwrap().min(2)
            };
            let hash = if fault == "mismatch" && r["mtp_depth"] == 2 {
                "diverged".to_owned()
            } else {
                format!("hash{n}")
            };
            println!(
                "{}",
                json!({"type":"complete","request_id":id,"token_hash":hash,"cache_context":"history","stats":{"generated_tokens":n}})
            );
        }
    }
}
use serde_json::Value;
use std::{
    collections::BTreeSet,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

pub(super) fn serve(kind: &str, fault: &str) {
    let cancelled = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGUSR1, Arc::clone(&cancelled)).unwrap();
    let mut corrupt = false;
    let mut seen = BTreeSet::new();
    let ordinary = kind == "ordinary";
    let active_key = format!("{kind}_active");
    let mut ready = json!({"type":"ready"});
    if !ordinary {
        ready["mtp_max_depth"] = json!(1);
        ready[format!("{kind}_configure_supported")] = json!(matches!(fault, "ok" | "configure"));
    }
    println!("{ready}");
    for line in io::stdin().lines() {
        let r: Value = serde_json::from_str(&line.unwrap()).unwrap();
        if r["type"] == "shutdown" {
            return;
        }
        cancelled.store(false, Ordering::SeqCst);
        match fault {
            "silent" => stall(),
            "endless" => loop {
                println!("{{\"type\":\"heartbeat\"}}");
                thread::sleep(Duration::from_millis(10));
            },
            "crash" => process::exit(3),
            "invalid" => {
                println!("null");
                continue;
            }
            "malformed" => {
                println!("{{bad");
                continue;
            }
            _ => (),
        }
        let reply = |mut event: Value| {
            event["request_id"] = r["request_id"].clone();
            println!("{event}");
        };
        let mut active = false;
        if ordinary {
            if r["max_tokens"] == 0 {
                reply(json!({"type":"error"}));
                continue;
            }
        } else {
            if !seen.insert(r["request_id"].to_string()) {
                reply(json!({"type":"error","message":"duplicate request ID"}));
                continue;
            }
            if r["type"] == format!("set_{kind}") {
                let enabled = r["enabled"].as_bool().unwrap() ^ (fault == "configure");
                reply(json!({"type":format!("{kind}_status"),(active_key.clone()):enabled}));
                continue;
            }
            let penalty = r["repetition_penalty"].as_f64().unwrap() == 1.;
            let (path, requested, invalid) = if kind == "mtp" {
                (
                    "mtp_head_path",
                    "mtp",
                    r["dflash2"] == true || r.get("mtp_depth").is_some_and(|v| v != 1),
                )
            } else {
                (
                    "dflash_draft_path",
                    "dflash2",
                    r["mtp"] == true
                        || !penalty
                        || r.get("dflash_mode")
                            .is_some_and(|v| !matches!(v.as_u64(), Some(1..=3))),
                )
            };
            if (invalid || matches!(r[path].as_str(), None | Some("" | "/missing-head")))
                && fault != "accept_invalid"
            {
                reply(json!({"type":"error","message":"rejected"}));
                continue;
            }
            active = r[requested] == true && penalty;
            if fault != "mode" {
                reply(json!({"type":"generation_mode",(active_key.clone()):active}));
            }
            reply(json!({"type":"context_usage","used_tokens":3}));
        }
        if !cancelled.load(Ordering::SeqCst) {
            reply(json!({"type":"delta","text":if fault=="empty"{""}else{"answer"}}));
        }
        if r["max_tokens"] == 256 {
            let deadline = Instant::now() + Duration::from_secs(1);
            while !cancelled.load(Ordering::SeqCst) && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(5));
            }
        }
        if cancelled.load(Ordering::SeqCst) {
            corrupt = true;
            reply(json!({"type":"cancelled"}));
            continue;
        }
        let hash = match fault {
            "hash" => "",
            "divergence" if active => "different",
            "cancel_corruption" if corrupt => "different",
            _ => "abc",
        };
        reply(json!({"type":"complete","token_hash":hash,
            "cache_context":if fault=="history" || !ordinary && fault=="empty"{""}else{"answer"},
            "stats":{"generated_tokens":if fault=="count"{json!(0)}else{r["max_tokens"].clone()}}}));
    }
}
