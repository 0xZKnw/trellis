use super::*;
use std::{
    io::{BufRead, BufReader},
    process::Stdio,
    sync::mpsc,
};

struct Bridge(std::process::Child);
impl Drop for Bridge {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = kill_process_group(Pid::from_raw(self.0.id() as i32).unwrap(), Signal::KILL);
            let _ = self.0.kill();
        }
        let _ = self.0.wait();
    }
}
fn accounted(live: &Value) -> bool {
    let Some(state) = live["state_backing_bytes"].as_object() else {
        return false;
    };
    let total = state
        .values()
        .chain(
            [
                "expert_bank_backing_bytes",
                "fixed_weight_backing_bytes",
                "mlx_active_other_bytes",
            ]
            .map(|k| &live[k]),
        )
        .try_fold(0u64, |sum, n| sum.checked_add(n.as_u64()?));
    total.is_some() && total == live["memory"]["mlx_active_bytes"].as_u64()
}
fn exercise(engine: &Path, model: &Path, synthetic: bool) {
    let tmp = tempdir().unwrap();
    let command = |mode: &str, budget: &str| {
        let mut cmd = Command::new(engine);
        cmd.current_dir(root());
        if synthetic {
            cmd.arg("request");
        }
        cmd.env("MLXL3_FLASH_REQUEST_MIB", budget)
            .env("MLXL3_SSD_CACHE_GIB", "3")
            .arg("--registry")
            .arg(tmp.path().join(format!("{mode}-{budget}.json")))
            .arg(mode)
            .arg(model);
        cmd
    };
    for limit in ["0", "-1", "18446744073709551615", "1"] {
        let out = run(
            command("bridge", limit).args(["--context-length", "4096"]),
            30,
        );
        let message = if limit == "1" {
            "too small for expert banks"
        } else {
            "positive integer MiB"
        };
        assert!(
            !out.status.success()
                && out.stderr.contains(message)
                && !out.stderr.contains("loading layer"),
            "{out:?}"
        );
        assert_eq!(out.stdout.lines().count(), 1);
        assert_eq!(
            serde_json::from_str::<Value>(&out.stdout).unwrap()["type"],
            "loading"
        );
    }
    for n in ["0", "2"] {
        let out = run(
            command("run", "10000").args(["--prompt", "Bonjour", "--max-tokens", n]),
            75,
        );
        if n == "0" {
            assert!(
                !out.status.success() && out.stderr.contains("minimum cache"),
                "{out:?}"
            );
        } else {
            assert!(
                out.status.success() && out.stdout.contains("2 tokens]"),
                "{out:?}"
            );
        }
    }
    let mut child = Bridge(
        command("bridge", "10000")
            .args(["--context-length", "0"])
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let start = Instant::now();
    let remaining = || {
        Duration::from_secs(180)
            .checked_sub(start.elapsed())
            .expect("Flash timeout")
    };
    let mut input = child.0.stdin.take().unwrap();
    let stdout = child.0.stdout.take().unwrap();
    let (tx, rx) = mpsc::sync_channel(16);
    let reader = thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let until = |kind: &str, id: &str| loop {
        let line = rx
            .recv_timeout(remaining())
            .unwrap_or_else(|e| panic!("{id}/{kind}: {e}"))
            .unwrap();
        let event: Value = serde_json::from_str(&line).unwrap();
        let tag = event["type"].as_str().unwrap();
        if event.get("request_id").map_or(!id.is_empty(), |s| s != id) {
            continue;
        }
        if tag == kind {
            break event;
        }
        assert!(
            !matches!(tag, "error" | "cancelled" | "complete"),
            "{event}"
        );
    };
    let mut send = |kind: &str, id: &str, n: i32| {
        let mut v = json!({"type":kind,"request_id":id});
        if kind == "generate" {
            v["messages"] = json!([{"role":"user","content":"Explique en français, avec un exemple concret, comment un cache LFU évite les lectures SSD inutiles pendant l’inférence d’un modèle MoE."}]);
            v["max_tokens"] = json!(n);
            v["top_k"] = json!(1);
            if id == "short" {
                v["memory_saver"] = json!(true);
            }
        }
        writeln!(input, "{v}").unwrap();
    };
    let ready = until("ready", "");
    assert!(ready["mtp_supported"] == false && ready["dflash_supported"] == false);
    let initial = &ready["flash"]["memory"];
    let slots = &initial["expert_slots_by_layer"];
    let counts: [u64; 48] = slots
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_u64().unwrap())
        .collect::<Vec<_>>()
        .try_into()
        .unwrap();
    assert!(counts.iter().all(|n| *n >= 10));
    assert_eq!(
        initial["expert_bank_payload_bytes"],
        counts.iter().sum::<u64>() * 1_248_012
    );
    send("generate", "large", -1);
    assert!(
        until("error", "large")["message"]
            .as_str()
            .unwrap()
            .contains("memory budget")
    );
    send("generate", "stop", 128);
    until("flash_memory_plan", "stop");
    rustix::process::kill_process(Pid::from_raw(child.0.id() as i32).unwrap(), Signal::USR1)
        .unwrap();
    until("cancelled", "stop");
    send("generate", "short", 17);
    assert_eq!(
        until("flash_memory_plan", "short")["ar"]["kv_bytes"],
        104 * 24576
    );
    let end = until("flash_memory_end", "short");
    assert_eq!(end["positions"], 103);
    let program = &end["ledger"]["program_cache"];
    if ready["flash"]["target_policy"]["native_prepare"]
        .as_bool()
        .unwrap()
    {
        assert_eq!(program["entries"], 1);
        for key in ["creations", "hits"] {
            assert!(program[key].as_u64().unwrap() > 0);
        }
    }
    let state = &end["ledger"]["state_backing_bytes"];
    assert!(state["qsa_kv"].as_u64().unwrap() >= 103 * 24576);
    assert!(state["gdn"].as_u64().unwrap() >= 36 * 48 * 128 * 128 * 4);
    let done = until("complete", "short");
    assert!(done["token_hash"] == "4b46ba2824c9f47c" && done["stats"]["generated_tokens"] == 17);
    let mut readings = json!({"ping":[],"flash_memory":[]});
    for (i, c) in "ABBABAAB".chars().enumerate() {
        let (probe, expected) = if c == 'A' {
            ("ping", "pong")
        } else {
            ("flash_memory", "flash_memory")
        };
        let id = format!("probe-{i}");
        let t = Instant::now();
        send(probe, &id, 0);
        let response = until(expected, &id);
        readings[probe]
            .as_array_mut()
            .unwrap()
            .push(json!(t.elapsed().as_secs_f64() * 1000.));
        if c == 'B' {
            let live = &response["ledger"];
            assert_eq!(live["expert_slots_by_layer"], *slots);
            assert_eq!(live["program_cache"]["entries"], 0);
            assert_eq!(
                live["program_cache"]["evictions"],
                program["evictions"].as_u64().unwrap() + program["entries"].as_u64().unwrap()
            );
            assert!(live["fixed_weight_backing_bytes"].as_u64().unwrap() > 0 && accounted(live));
            if synthetic {
                assert!(!accounted(&change(
                    live,
                    "/memory/mlx_active_bytes",
                    json!(0)
                )));
            }
        }
    }
    if !synthetic {
        println!("FLASH_OBSERVER_MILLISECONDS {readings}");
    }
    send("shutdown", "end", 0);
    loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            assert!(status.success());
            break;
        }
        thread::sleep(remaining().min(Duration::from_millis(5)));
    }
    drop(rx);
    while !reader.is_finished() {
        thread::sleep(remaining().min(Duration::from_millis(5)));
    }
    reader.join().unwrap();
}
#[test]
fn protocol() {
    prepare_fixture();
    exercise(
        Path::new(env!("CARGO_BIN_EXE_fixture")),
        Path::new("fixture"),
        true,
    );
}
#[test]
#[ignore = "requires guarded physical Flash engine and checkpoint"]
fn physical_budget() {
    let engine = env::var_os("MLXL3_FLASH_ENGINE").unwrap();
    let model = env::var_os("MLXL3_FLASH_MODEL").unwrap();
    exercise(Path::new(&engine), Path::new(&model), false);
}
