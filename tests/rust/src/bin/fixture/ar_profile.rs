use super::*;
use std::path::Path;

fn option<'a>(args: &'a [String], key: &str) -> &'a str {
    &args[args.iter().position(|v| v == key).unwrap() + 1]
}
pub(super) fn target(args: Vec<String>) {
    let mode = args[0].as_str();
    let dir = Path::new(option(&args, "--registry")).parent().unwrap();
    if matches!(
        fs::read_to_string(dir.parent().unwrap().join("tool"))
            .unwrap()
            .as_str(),
        "detach" | "dangling"
    ) {
        rustix::process::setsid().unwrap();
    }
    fs::write(dir.join("target.pid"), process::id().to_string()).unwrap();
    if mode == "silent" {
        thread::sleep(Duration::from_secs(30));
        return;
    }
    let model = option(&args, "bridge");
    let loading = json!({"type":"loading","model":if mode=="loading-wrong"{"wrong"}else{model}});
    if !matches!(mode, "loading-missing" | "loading-late") {
        println!("{loading}");
    }
    if mode == "loading-duplicate" {
        println!("{loading}");
    }
    let ready = json!({"type":"ready","runtime_profile":"release","context_limit":4096,
        "runtime_executable":env::current_exe().unwrap(),"runtime_commit":"fake-source","model_path":model,"backend":if mode=="backend"{"mlx"}else{"direct-metal"}});
    if mode != "ready-late" {
        println!("{ready}");
    }
    if mode == "ready-duplicate" {
        println!("{ready}");
    }
    if mode == "loading-late" {
        println!("{loading}");
    }
    for line in io::stdin().lines() {
        let r: serde_json::Value = serde_json::from_str(&line.unwrap()).unwrap();
        if r["type"] == "shutdown" {
            break;
        }
        let id = &r["request_id"];
        println!(
            "{}",
            json!({"type":"generation_mode","request_id":id,"mtp_active":false,"dflash_active":false})
        );
        if mode == "ready-late" && id == "native-ar-warmup" {
            println!("{ready}");
        }
        let n = r["max_tokens"].as_u64().unwrap();
        let event = json!({"type":"complete","request_id":id,"token_hash":"0123456789abcdef","cache_context":if mode=="diverge"{"wrong fixture"}else{"golden fixture"},
            "stats":{"generated_tokens":n,"decode_tokens":if mode=="counts"{30}else{n-1},"cached_prompt_tokens":0,"context_limit":4096,
                "decode_tps":if mode=="nonfinite"{json!("__nan__")}else{json!(10.)},"decode_seconds":(n-1) as f64/10.,"elapsed_seconds":3.2,"ttft_seconds":0.1,"prefill_tps":1.}});
        if id == "native-ar-measured" {
            if mode == "missing" {
                continue;
            }
            if mode == "truncated" {
                print!("{event}");
                break;
            }
        }
        println!("{}", event.to_string().replace("\"__nan__\"", "NaN"));
        if mode == "duplicate" {
            println!("{event}");
        }
    }
    if mode == "invalid" {
        println!("{{");
    }
    if mode == "exit" {
        process::exit(7);
    }
}

pub(super) fn record(args: Vec<String>) {
    let trace = Path::new(option(&args, "--output"));
    let dir = trace.parent().unwrap();
    let mode = fs::read_to_string(dir.parent().unwrap().join("tool")).unwrap();
    if mode == "denied" {
        eprintln!("Permission denied by fake trace service");
        process::exit(9);
    }
    let command = &args[args.iter().position(|s| s == "--").unwrap() + 1..];
    assert_eq!(Path::new(&command[0]), env::current_exe().unwrap());
    let mut cmd = process::Command::new(&command[0]);
    cmd.args(&command[1..])
        .stdin(fs::File::open(option(&args, "--target-stdin")).unwrap())
        .stdout(fs::File::create(option(&args, "--target-stdout")).unwrap());
    if matches!(mode.as_str(), "detach" | "dangling") {
        // The controller must discover and terminate this separate group.
        // A 30-second fallback bounds the target even if the controller dies.
        #[expect(
            clippy::zombie_processes,
            reason = "recorder must exit first; the outer test checks the detached PID and owns its watchdog"
        )]
        let mut child = cmd.spawn().unwrap();
        fs::write(dir.join("detached.pid"), child.id().to_string()).unwrap();
        let start = std::time::Instant::now();
        while !dir.join("target.pid").exists() {
            if start.elapsed() > Duration::from_secs(1) {
                let _ = child.kill();
                child.wait().unwrap();
                panic!("target did not start");
            }
            thread::sleep(Duration::from_millis(1));
        }
        if mode == "detach" {
            process::exit(8);
        }
    } else {
        let status = cmd.status().unwrap();
        if !status.success() {
            process::exit(status.code().unwrap_or(1));
        }
    }
    fs::create_dir(trace).unwrap();
    if mode != "empty" {
        fs::write(trace.join("fake.data"), "synthetic trace").unwrap();
    }
}
