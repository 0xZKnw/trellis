use serde::Deserialize;
use serde_json::json;
use std::{
    env, fs,
    io::{self, Write},
    process, thread,
    time::Duration,
};
#[path = "fixture/ar_profile.rs"]
mod ar_profile;
#[path = "fixture/benchmark.rs"]
mod benchmark;
#[path = "fixture/capture.rs"]
mod capture;
#[path = "fixture/kani.rs"]
mod kani;
#[path = "fixture/native.rs"]
mod native;
#[path = "fixture/qwen.rs"]
mod qwen;
#[path = "fixture/request.rs"]
mod request;
#[path = "fixture/speculative.rs"]
mod speculative;
#[path = "fixture/studio.rs"]
mod studio;

fn stall() {
    thread::sleep(Duration::from_secs(60));
    panic!("uncollected test process");
}

fn partial(data: &str) -> ! {
    print!("{data}");
    io::stdout().flush().unwrap();
    stall();
    process::exit(2)
}

fn close_input() {
    rustix::stdio::dup2_stdin(fs::File::open("/dev/null").unwrap()).unwrap();
}

fn transport(fault: &str) {
    match fault {
        "invalid" => println!("invalid"),
        "array" => println!("[]"),
        "truncated" => {
            print!("{{\"data\":");
            io::stdout().flush().unwrap();
        }
        "utf8" => io::stdout().write_all(b"{\"data\":\"\xff\"}\n").unwrap(),
        "split" => {
            let mut out = io::stdout().lock();
            out.write_all(b"{\"text\":\"\xc3").unwrap();
            out.flush().unwrap();
            out.write_all(b"\xa9\"}\n{\"second\":2}\n").unwrap();
        }
        "oversized" => partial(&"x".repeat(65)),
        "partial" => partial("{\"data\":"),
        "stream" => loop {
            println!("{{}}");
            thread::sleep(Duration::from_millis(5));
        },
        "stalled" | "closed" | "ignore" => {
            if fault == "closed" {
                close_input();
            }
            println!("{{}}");
            stall();
        }
        _ => panic!("unknown transport fault {fault}"),
    }
}

fn codec(fault: &str) {
    #[derive(Deserialize)]
    struct Request {
        op: String,
        widths: Vec<usize>,
        x: Vec<u16>,
        suh: Vec<u16>,
    }
    match fault {
        "closed_stdin" => {
            close_input();
            stall()
        }
        "slow_invalid" => thread::sleep(Duration::from_millis(400)),
        _ => (),
    }
    for line in io::stdin().lines() {
        let line = line.unwrap();
        match fault {
            "silent" => stall(),
            "partial" => partial("{\"data\":"),
            "eof" => return,
            "invalid" | "slow_invalid" => println!("invalid JSON"),
            "error" => println!("{}", json!({"error":"fixture codec failed"})),
            "missing" => println!("{{}}"),
            "empty" => println!("{{\"data\":[]}}"),
            "" | "nonfinite" | "different" => {
                let req: Request = serde_json::from_str(&line).unwrap();
                let rows =
                    mlxl3_regression::batch(req.x.len(), req.suh.len(), req.widths.len()).unwrap();
                let word: u16 = match fault {
                    "nonfinite" => 0x7c00,
                    "different" => 1,
                    _ => 0,
                };
                let groups: Vec<_> = req.widths.iter().map(|w| vec![word; rows * w]).collect();
                let data = match req.op.as_str() {
                    "mlx-linear" if groups.len() == 1 => serde_json::to_string(&groups[0]),
                    "mlx-group" if groups.len() > 1 => serde_json::to_string(&groups),
                    op => panic!("invalid projection {op}"),
                }
                .unwrap();
                println!("{{\"data\":{data}}}");
            }
            other => panic!("unknown codec fault {other}"),
        }
    }
}

fn main() {
    if let Some(dir) = env::var_os("MLXL3_STUDIO_FIXTURE") {
        return studio::convert(std::path::Path::new(&dir), env::args().skip(1).collect());
    }
    let mut args = env::args().skip(1);
    let mut kind = args.next().unwrap();
    if kind == "request" {
        return request::serve(args.collect());
    }
    if kind == "kani" {
        return kani::cargo(args.collect());
    }
    if kind == "ping" {
        println!("ready");
        return;
    }
    if kind == "record" {
        return ar_profile::record(args.collect());
    }
    if kind == "profile" {
        return ar_profile::target(args.collect());
    }
    if kind == "cargo" {
        use std::os::unix::process::CommandExt;
        let args: Vec<_> = args.collect();
        if args[0] == "run" {
            let path = &args[args.iter().position(|s| s == "--manifest-path").unwrap() + 1];
            assert!(std::path::Path::new(path).ends_with("scripts/packaging/Cargo.toml"));
            let first = args.iter().position(|s| s == "--").unwrap() + 1;
            panic!(
                "{}",
                process::Command::new(env::var_os("FIXTURE_PACKAGER").unwrap())
                    .args(&args[first..])
                    .exec()
            );
        }
        fs::write("cargo.json", serde_json::to_vec(&args).unwrap()).unwrap();
        return;
    }
    let (arm, fault) = if kind == "--registry" {
        // The speculative checker starts its engine directly and uses a
        // short readiness deadline. Avoid a shell launch on this path.
        kind = env::var("FIXTURE_MODE").unwrap();
        ("engine".to_owned(), env::var("FIXTURE_FAULT").unwrap())
    } else {
        (args.next().unwrap(), args.next().unwrap())
    };
    if kind == "probe" {
        return native::probe(&arm, &fault, args.collect());
    }
    if kind == "decode" || kind == "tracer" {
        env::set_current_dir(env::var_os("CAPTURE_TMP").unwrap()).unwrap();
    }
    let mut pids = fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(format!("{arm}.pids"))
        .unwrap();
    pids.write_all(format!("{}\n", process::id()).as_bytes())
        .unwrap();
    match kind.as_str() {
        "decode" => capture::decode(&fault),
        "idle" => speculative::idle(&fault),
        "tracer" => capture::tracer(&fault, args.next().unwrap().into()),
        "quality" => {
            eprintln!("{}", process::id());
            assert_eq!(args.next().as_deref(), Some("forward"));
            args.next().unwrap();
            assert_eq!(args.next().as_deref(), Some("--tokens"));
            let mut tokens: Vec<u32> = args
                .next()
                .unwrap()
                .split(',')
                .map(|s| s.parse().unwrap())
                .collect();
            match fault.as_str() {
                "silent" => stall(),
                "short" => {
                    tokens.pop().unwrap();
                }
                "extra" => tokens.push(*tokens.last().unwrap()),
                "malformed" => {
                    println!("bad JSON");
                    return;
                }
                "ok" | "nonfinite" | "first_nonfinite" | "boolean" | "wrong_token"
                | "exit_error" => (),
                _ => panic!("unknown fault"),
            }
            for token in tokens {
                let bits = match fault.as_str() {
                    "nonfinite" => json!([0x7e00, 0]),
                    "first_nonfinite" if token == 0 => json!([0x7e00, 0]),
                    "boolean" => json!([true, 0]),
                    _ => json!([0, 0]),
                };
                println!(
                    "{}",
                    json!({"token":if fault=="wrong_token"{999}else{token},"logits":bits})
                );
            }
            if fault == "exit_error" {
                process::exit(2);
            }
        }
        "conversion" => {
            println!("{{\"type\":\"loading\"}}\n{{\"type\":\"ready\"}}");
            let line = io::stdin().lines().next().unwrap().unwrap();
            let req: serde_json::Value = serde_json::from_str(&line).unwrap();
            fs::write(format!("{arm}.request"), line).unwrap();
            if fault == "truncated" {
                return;
            }
            let ink = arm == "inkling";
            let mut answer = json!({"type":"complete","request_id":req["request_id"],
                "stats":{"generated_tokens":1,"prompt_tokens":if ink{2}else{40}},
                "token_hash":if ink{"4d25767f9dce13f5"}else{"ad2aca7747985764"}});
            match fault.as_str() {
                "wrong_request" => answer["request_id"] = json!("incorrect"),
                "wrong_token" => answer["token_hash"] = json!("9".repeat(16)),
                "extra" => answer["stats"]["generated_tokens"] = json!(2),
                "ok" => (),
                _ => panic!("unknown conversion fault"),
            }
            println!("{answer}");
        }
        "pool" => {
            let mut event: serde_json::Value =
                serde_json::from_slice(&fs::read("reply.json").unwrap()).unwrap();
            println!("{}", json!({"type":"ready","pid":process::id()}));
            for line in io::stdin().lines() {
                let r: serde_json::Value = serde_json::from_str(&line.unwrap()).unwrap();
                if r["type"] == "shutdown" {
                    return;
                }
                match fault.as_str() {
                    "silent" => stall(),
                    "crash" => process::exit(3),
                    _ => (),
                }
                println!(
                    "{}",
                    json!({"type":"generation_mode","request_id":r["request_id"],"mtp_active":false,"dflash_active":false})
                );
                event["type"] = json!("complete");
                event["request_id"] = r["request_id"].clone();
                println!("{event}");
            }
        }
        "memory" => memory(&fault),
        "ar" => speculative::ar(&fault, args.collect()),
        "dflash_check" => speculative::dflash(&fault),
        "benchmark" => benchmark::serve(&fault),
        "smallm" => benchmark::smallm(&fault),
        "modes" => benchmark::modes(),
        "ops" => {
            if fault == "timeout" {
                stall();
            }
            println!(
                "test result: ok. {} passed; 0 failed; 0 ignored;",
                usize::from(fault != "zero")
            );
            println!("model-ops checked 20 finite words");
            for i in 0..20 {
                println!(
                    "model-op {i}: words=1, unequal={}",
                    usize::from(fault == "mismatch")
                );
            }
            if fault == "mlx" {
                println!("dyld: /unexpected/libmlx.dylib");
            }
            if fault == "fail" {
                process::exit(2);
            }
        }
        "codec" => {
            assert_eq!(args.next().as_deref(), Some("codec"));
            codec(&fault)
        }
        "qwen" => qwen::serve(&arm, &fault, args.collect()),
        "native" => native::serve(&arm, &fault),
        "switch" => speculative::switch(&fault, args.collect()),
        "transport" => transport(&fault),
        "mtp" | "dflash" | "ordinary" => speculative::serve(&kind, &fault),
        _ => panic!("unknown fixture {kind}"),
    }
}

fn memory(fault: &str) {
    let mem = json!({"mlx_active_bytes":100,"mlx_peak_bytes":120,"mlx_cache_bytes":0,"process_footprint_bytes":130});
    println!("{{\"type\":\"ready\"}}");
    for line in io::stdin().lines() {
        let r: serde_json::Value = serde_json::from_str(&line.unwrap()).unwrap();
        let id = &r["request_id"];
        match fault {
            "silent" => stall(),
            "crash" => process::exit(3),
            "invalid" => {
                println!("null");
                continue;
            }
            _ => (),
        }
        if r["type"] == "ping" {
            println!("{}", json!({"type":"pong","request_id":id,"memory":mem}));
            continue;
        }
        if fault != "mode" {
            println!(
                "{}",
                json!({"type":"generation_mode","request_id":id,"mtp_active":r["mtp"],"dflash_active":false})
            );
        }
        let mut stats = json!({"generated_tokens":2,"decode_tokens":1,"decode_seconds":0.1,"decode_tps":10,"ttft_seconds":0.1,"prefill_tps":100,"memory":mem});
        if r["mtp"] == true {
            for key in ["mtp_proposed_tokens", "mtp_accepted_tokens", "mtp_blocks"] {
                stats[key] = json!(0);
            }
        }
        if fault == "short" {
            stats["generated_tokens"] = json!(1);
        }
        if fault == "memory" {
            stats["memory"] = json!({});
        }
        let mut reply = json!({"type":"complete","request_id":id,"token_hash":"abc","cache_context":"answer","stats":stats});
        match fault {
            "identity" => reply["request_id"] = json!("wrong"),
            "empty" => reply["cache_context"] = json!(""),
            "drift" if r["mtp"] == true => reply["token_hash"] = json!("different"),
            _ => (),
        }
        println!("{reply}");
    }
    if fault == "exit" {
        process::exit(3);
    }
}
