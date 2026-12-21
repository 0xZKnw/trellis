use super::*;
use serde_json::Value;
use signal_hook::{
    consts::{SIGINT, SIGTERM},
    iterator::Signals,
};
use std::{
    path::{Path, PathBuf},
    time::Instant,
};

fn wait(path: &Path) {
    let start = Instant::now();
    while !path.exists() {
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "missing {}",
            path.display()
        );
        thread::sleep(Duration::from_millis(5));
    }
}

pub(super) fn decode(fault: &str) {
    match fault {
        "silence" => stall(),
        "native_exit" => process::exit(7),
        _ => (),
    }
    let dir = PathBuf::from(env::var_os("MLXL3_PROFILE_OUTPUT").unwrap());
    let ready = Path::new("plan-capture-1.ready");
    let data: Value = serde_json::from_slice(&fs::read("fixture.json").unwrap()).unwrap();
    let summaries = data["summaries"].as_array().unwrap();
    let write = |name: &str, v: &Value| {
        fs::write(dir.join(name), v.to_string().replace("\"__NAN__\"", "NaN")).unwrap()
    };
    println!("running 1 test");
    if fault != "missing_started" {
        write(
            "started.json",
            &json!({"status":"incomplete","kind":"natural","mtp":false,"prompt":"MAIN","budget":128,"epoch":1.0}),
        );
    }
    for (i, s) in summaries.iter().enumerate() {
        let phase = s["phase"].as_str().unwrap();
        if i == 2 {
            wait(ready);
            if fault == "missing_phase" {
                continue;
            }
        }
        if fault != "missing_file" || i != 1 {
            write(&format!("{phase}-summary.json"), s);
        }
        if s["traced"] == true {
            for part in ["prefill", "decode"] {
                write(&format!("{phase}-{part}.json"), &data["events"]);
            }
        }
        let events =
            s["prefill_event_count"].as_u64().unwrap() + s["decode_event_count"].as_u64().unwrap();
        let marker = json!({"phase":phase,"diagnostic_tps":s["diagnostic_tps"],"decode_seconds":s["decode_seconds"],"events":events,"epoch":1.0});
        if i == 1 && fault == "bad_marker" {
            println!("FLASH_DETAILED_PHASE {{");
        } else {
            println!(
                "FLASH_DETAILED_PHASE {}",
                marker.to_string().replace("\"__NAN__\"", "NaN")
            );
        }
        if i == 1 {
            if fault == "duplicate" {
                println!("FLASH_DETAILED_PHASE {marker}");
            }
            if fault == "hanging_target" {
                stall();
            }
        }
        if i == 2 {
            wait(&ready.with_extension("trace"));
        }
    }
    if fault != "missing_complete" {
        write(
            "complete.json",
            &json!({"status":"complete_diagnostic_internal_full_parity_external_golden_pending","profile_schema_version":1,
            "kind":"natural","mtp":false,"dflash":false,"prompt":"MAIN","load_seconds":0.1,"summaries":summaries}),
        );
    }
    if fault != "missing_final" {
        write("final-snapshot.json", &summaries.last().unwrap()["after"]);
    }
    let zero = fault == "zero_tests";
    println!(
        "test result: ok. {} passed; 0 failed; {} ignored; 0 measured; 0 filtered out",
        usize::from(!zero),
        usize::from(zero)
    );
    if fault == "late_exit" {
        process::exit(3);
    }
}

pub(super) fn tracer(fault: &str, output: PathBuf) {
    if fault == "startup_delay" {
        thread::sleep(Duration::from_millis(400));
    }
    if fault == "early" {
        process::exit(4);
    }
    let mut signals = Signals::new([SIGINT, SIGTERM]).unwrap();
    let mark = |name: &str| fs::write(output.with_extension(name), name).unwrap();
    mark("ready");
    for sig in signals.forever() {
        match (sig, fault) {
            (SIGTERM, "ignore_term" | "ignore_all") => mark("terminating"),
            (SIGTERM, _) => return,
            (SIGINT, "hang" | "ignore_all") => mark("stopping"),
            (SIGINT, _) => {
                if fault == "delayed" {
                    thread::sleep(Duration::from_millis(250));
                }
                fs::create_dir(&output).unwrap();
                if fault != "empty" {
                    fs::write(
                        output.join("record.data"),
                        "synthetic trace; coverage unqualified",
                    )
                    .unwrap();
                }
                if fault == "exit" {
                    process::exit(5);
                }
                return;
            }
            _ => unreachable!(),
        }
    }
}
