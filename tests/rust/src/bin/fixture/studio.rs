use super::*;
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

pub(super) fn convert(dir: &Path, args: Vec<String>) {
    let mode = env::var("FAKE_MODE").unwrap();
    let command = &args[0];
    let source = Path::new(&args[1]);
    let mut log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("calls"))
        .unwrap();
    writeln!(
        log,
        "{}",
        json!({"argv":args,"offline":env::var("HF_HUB_OFFLINE").ok()})
    )
    .unwrap();
    let config = || {
        serde_json::from_slice::<serde_json::Value>(&fs::read(source.join("config.json")).unwrap())
            .unwrap()
    };
    if command == "capture-calibration"
        && matches!(
            mode.as_str(),
            "fail-capture-calibration" | "hang-capture-calibration"
        )
    {
        fs::write(
            Path::new(&args[2]).with_file_name(".fake-native-tmp"),
            "partial",
        )
        .unwrap();
    }
    if mode == format!("hang-{command}") {
        let term = Arc::new(AtomicBool::new(false));
        signal_hook::flag::register(signal_hook::consts::SIGTERM, term.clone()).unwrap();
        let stage = dir.join(".fake-native-stage");
        if command == "capture-calibration" {
            fs::write(
                Path::new(&args[2]).with_file_name(".tmp-native-capture"),
                "partial",
            )
            .unwrap();
        }
        if command == "convert-model" && config()["model_type"] == "qwen4_exp" {
            fs::create_dir(&stage).unwrap();
        }
        fs::write(dir.join("child.tmp"), process::id().to_string()).unwrap();
        fs::rename(dir.join("child.tmp"), dir.join("child.pid")).unwrap();
        eprintln!("silent start");
        let start = std::time::Instant::now();
        while !term.load(Ordering::SeqCst) {
            assert!(start.elapsed() < Duration::from_secs(60));
            thread::sleep(Duration::from_millis(5));
        }
        if stage.exists() {
            fs::remove_dir(stage).unwrap();
        }
        process::exit(1)
    }
    if mode == format!("fail-{command}") {
        eprintln!("boom: converter refused");
        process::exit(3)
    }
    let mut kind = config()["model_type"].clone();
    let result = match command.as_str() {
        "capture-calibration" => {
            let label = if kind == "inkling2_loop" {
                "Inkling sequence"
            } else {
                "sequence"
            };
            for n in 1..=2 {
                eprintln!("capture: {label} {n}/2, 1 modules");
            }
            fs::write(&args[2], "calibration").unwrap();
            json!({"modules":["m"],"tokens":2048,"seqs_run":2})
        }
        "convert-model" => {
            let output = Path::new(&args[2]);
            let path = &args[args.iter().position(|v| v == "--calibration").unwrap() + 1];
            assert_eq!(fs::read(path).unwrap(), b"calibration");
            fs::create_dir(output).unwrap();
            for n in 1..=2 {
                eprintln!("[convert] {n}/2 m K=4 output_rel_rms=0.01");
            }
            if mode == "wrong-type" {
                kind = json!("gemma4");
            }
            fs::write(
                output.join("config.json"),
                json!({"model_type":kind}).to_string(),
            )
            .unwrap();
            json!({"status":"complete","modules":1,"average_bits":4.0})
        }
        "inspect" if args.iter().any(|a| a == "--summary") => {
            json!({"model_type":kind,"module_count":if kind=="qwen4_exp" && mode!="incomplete"{12}else{1}})
        }
        "inspect" => json!({"model_type":kind,"modules":["m"]}),
        _ => panic!("{command}"),
    };
    println!("{result:#}");
}
