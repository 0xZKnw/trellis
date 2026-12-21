use super::*;
const SOURCE: &str = "scripts/check_dflash2.py";
#[test]
fn parity() {
    let reference = json!({"token_hash":"0123456789abcdef","cache_context":"nonempty-history","stats":{"generated_tokens":17,"decode_seconds":0.1,"ttft_seconds":0.1,"elapsed_seconds":0.2}});
    let mut args = vec![json!([reference, reference])];
    for (field, v) in [
        ("token_hash", json!("fedcba9876543210")),
        ("token_hash", json!("")),
        ("cache_context", json!("different")),
        ("cache_context", json!("")),
        ("generated_tokens", json!(0)),
        ("generated_tokens", json!(true)),
        ("generated_tokens", json!(18)),
        ("decode_seconds", json!("__NONFINITE_NAN__")),
        ("ttft_seconds", json!("__NONFINITE_INF__")),
        ("elapsed_seconds", json!(-1)),
        ("elapsed_seconds", json!(true)),
    ] {
        let mut candidate = reference.clone();
        if candidate.get(field).is_some() {
            candidate[field] = v;
        } else {
            candidate["stats"][field] = v;
        }
        args.push(json!([reference, candidate]));
    }
    let rows = calls(SOURCE, "equal", &args);
    assert_eq!(rows[0], json!({"ok":null}));
    for r in &rows[1..] {
        assert_eq!(r["error"], "AssertionError");
    }
}

fn command(dir: &Path, fault: &str, budget: &str) -> Command {
    fixture(dir, "engine", "dflash_check", fault);
    let mut cmd = python();
    cmd.current_dir(dir)
        .arg(root().join(SOURCE))
        .arg(dir.join("engine"))
        .args([
            "model",
            "draft",
            "--timeout",
            budget,
            "--skip-tune",
            "--output",
            "report.json",
        ]);
    cmd
}

#[test]
fn bridges() {
    for fault in [
        "valid",
        "flash",
        "cancel_during_write",
        "divergent",
        "empty",
        "nonfinite",
        "unsupported",
        "silent",
        "request_silent",
        "invalid",
        "eof",
    ] {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        let ok = matches!(fault, "valid" | "flash" | "cancel_during_write");
        let mut cmd = command(dir, fault, if ok { "5" } else { "0.5" });
        if ok {
            cmd.args(["--foreign-draft", "foreign"]);
        }
        let out = run(&mut cmd, 10);
        assert_eq!(out.status.success(), ok, "{fault}: {out:?}");
        check_pids(dir, "engine", 1);
        let raw = fs::read_to_string(dir.join("report.json")).unwrap();
        let r: Value = serde_json::from_str(&raw.replace(": NaN", ": \"NaN\"")).unwrap();
        if ok {
            let n = if fault == "flash" { 44 } else { 43 };
            assert_eq!(r["status"], "complete");
            assert_eq!(r["parity"], true);
            assert_eq!(r["checks"], n);
            assert_eq!(r.get("active_request"), Some(&Value::Null));
            let req = r["requests"].as_array().unwrap();
            assert_eq!(req.len(), n);
            assert!(req.iter().all(|v| v["status"] == "complete"));
            assert_eq!(
                r["events"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|v| v["type"] == "cancelled")
                    .count(),
                2
            );
        } else {
            assert_eq!(r["status"], "failed");
            assert_eq!(r.get("parity"), Some(&Value::Null));
            let error = r["error"].as_str().unwrap();
            assert!(
                ["AssertionError:", "RuntimeError:", "TimeoutError:"]
                    .iter()
                    .any(|e| error.starts_with(e)),
                "{fault}: {error}"
            );
        }
    }
}

struct Guard(std::process::Child);
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = kill_process_group(Pid::from_raw(self.0.id() as i32).unwrap(), Signal::KILL);
        let _ = self.0.wait();
    }
}

#[test]
fn interrupted() {
    for fault in ["silent", "request_silent"] {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        let path = dir.join("report.json");
        let log = fs::File::create(dir.join("cli.log")).unwrap();
        let mut child = Guard(
            command(dir, fault, "30")
                .process_group(0)
                .stdout(log.try_clone().unwrap())
                .stderr(log)
                .spawn()
                .unwrap(),
        );
        let start = Instant::now();
        loop {
            if dir.join("engine.pids").exists() && path.exists() {
                let r = report(&path);
                if fault == "silent"
                    || (r["active_request"]["type"] == "generate" && r["checks"] == 1)
                {
                    break;
                }
            }
            assert!(
                child.0.try_wait().unwrap().is_none() && start.elapsed() < Duration::from_secs(10)
            );
            thread::sleep(Duration::from_millis(10));
        }
        rustix::process::kill_process(Pid::from_raw(child.0.id() as i32).unwrap(), Signal::TERM)
            .unwrap();
        let start = Instant::now();
        loop {
            if let Some(status) = child.0.try_wait().unwrap() {
                assert!(!status.success());
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(8));
            thread::sleep(Duration::from_millis(10));
        }
        check_pids(dir, "engine", 1);
        let r = report(&path);
        assert_eq!(r["status"], "failed");
        assert_eq!(r.get("parity"), Some(&Value::Null));
        assert_eq!(r["error"], "RuntimeError: checker interrupted by signal 15");
        if fault == "request_silent" {
            assert_eq!(r["checks"], 1);
            assert_eq!(r["requests"][0]["status"], "complete");
            assert_eq!(r["active_request"]["status"], "failed_or_interrupted");
            assert_eq!(r["active_request"]["type"], "generate");
            assert!(r["active_request"]["started_epoch"].as_f64().unwrap() > 0.);
        }
    }
}
