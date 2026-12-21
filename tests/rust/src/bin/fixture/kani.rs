use super::*;
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

fn append(path: &str, s: String) {
    fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(path)
        .unwrap()
        .write_all(s.as_bytes())
        .unwrap();
}

pub(super) fn cargo(args: Vec<String>) {
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let mode = env::var("KANI_FAULT").unwrap();
    if let Some(i) = args.iter().position(|a| a == "list") {
        assert!(args[i + 1..].iter().any(|a| a == "-Z"));
        if mode != "stale" {
            fs::copy("inventory.json", "kani-list.json").unwrap();
        }
        return;
    }
    let name = &args[args.iter().position(|s| s == "--harness").unwrap() + 1];
    let now = || {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    };
    let start = now();
    if mode == "overlap" {
        thread::sleep(Duration::from_millis(20));
    }
    let target = env::var("CARGO_TARGET_DIR").unwrap_or_default();
    let copied = !target.is_empty() && Path::new(&target).join("kani/marker").is_file();
    append(
        "calls.log",
        format!("{name}\t{target}\t{copied}\t{start}\t{}\n", now()),
    );
    if has("--show-loops") {
        println!("{}", fs::read_to_string("loops").unwrap());
        return;
    }
    if name.ends_with("tuning_never_selects_missing_or_slower_candidate") && has("--verbose")
        || has("--tests") && !has("--lib") && !has("--bin")
    {
        process::exit(101);
    }
    if mode == "sleep" {
        append("started.pids", format!("{}\n", process::id()));
        thread::sleep(Duration::from_secs(30));
        process::exit(23);
    }
    let broken = env::var("KANI_BROKEN").unwrap() == *name;
    if broken && mode == "empty" {
        return;
    }
    if broken && mode == "ice" {
        println!("error: internal compiler error: Kani unexpectedly panicked");
        process::exit(1);
    }
    if let Some(stub) =
        serde_json::from_slice::<serde_json::Value>(&fs::read("stubs.json").unwrap()).unwrap()[name]
            .as_str()
    {
        println!("  - Stub: {stub}");
    }
    let n = if broken && mode == "duplicate" { 2 } else { 1 };
    for _ in 0..n {
        println!("Checking harness {name}...\nVERIFICATION:- SUCCESSFUL");
    }
    println!("Complete - {n} successfully verified harnesses, 0 failures, {n} total.");
    if broken && mode == "fail" {
        process::exit(23);
    }
}
