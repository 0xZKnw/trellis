use mlxl3_checks::{Totals, check_counts, proof_verified};
use std::process::Command;

#[cfg(unix)]
#[test]
fn mutation_cli_rejects_missing_interrupted_and_silent_verifiers() {
    use std::{fs, os::unix::fs::PermissionsExt};
    let dir = std::env::temp_dir().join(format!("mutation-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let probe_dir = dir.join("probes");
    fs::create_dir(&probe_dir).unwrap();
    let executable = dir.join("timeout");
    for code in [None, Some(124), Some(0)] {
        if let Some(code) = code {
            fs::write(&executable, format!("#!/bin/sh\nexit {code}\n")).unwrap();
            fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();
        }
        let output = Command::new(env!("CARGO_BIN_EXE_kani-mutations"))
            .env("TMPDIR", &probe_dir)
            .env("PATH", &dir)
            .output()
            .unwrap();
        assert!(!output.status.success());
        if let Some(code) = code {
            assert!(
                String::from_utf8_lossy(&output.stderr).contains(&format!("exit status: {code}"))
            );
        }
        assert_eq!(fs::read_dir(&probe_dir).unwrap().count(), 0);
    }
    fs::remove_dir_all(dir).unwrap();
}

fn line(status: &str, passed: u64, failed: u64, ignored: u64, filtered: u64) -> String {
    format!(
        "test result: {status}. {passed} passed; {failed} failed; {ignored} ignored; 0 measured; {filtered} filtered out; finished in 0.01s\n"
    )
}

#[test]
fn ignores_only_filtered_child_summaries() {
    let child = line("ok", 1, 0, 0, 1332);
    let log = format!(
        "Running unittests\n{child}{child}{}{}",
        line("ok", 855, 0, 478, 0),
        line("ok", 113, 0, 19, 0)
    );
    assert_eq!(
        check_counts(&log, 2, 900),
        Ok(Totals {
            suites: 2,
            passed: 968,
            ignored: 497
        })
    );
    assert!(check_counts(&child, 1, 0).is_err());
    assert!(check_counts(&log, 1, 0).is_err());
    assert!(check_counts(&log, 3, 0).is_err());
    assert!(check_counts("test result: ok. 1 passed; 0 failed", 1, 1).is_err());
    assert!(check_counts("", 1, 0).is_err());
    for (passed, ignored) in [(u64::MAX, 0), (1, u64::MAX)] {
        let report = line("ok", passed, 0, ignored, 0) + &line("ok", 1, 0, 1, 0);
        assert!(check_counts(&report, 2, 0).is_err());
    }
}

#[test]
fn paired_suite_outcomes_match_independent_oracle() {
    let mut cases = Vec::new();
    for status in ["ok", "FAILED"] {
        for passed in [0, 1, 4] {
            for failed in [0, 1] {
                let accepted = status == "ok" && passed > 0 && failed == 0;
                cases.push((
                    line(status, passed, failed, 1, 0),
                    accepted.then_some(passed),
                ));
            }
        }
    }
    for (left, a) in &cases {
        for (right, b) in &cases {
            for minimum in [0, 1, 5, 9] {
                let expected = a.zip(*b).is_some_and(|(x, y)| x + y >= minimum);
                assert_eq!(
                    check_counts(&format!("{left}{right}"), 2, minimum).is_ok(),
                    expected
                );
            }
        }
    }
}

#[test]
fn cli_exit_status_and_messages() {
    let path = std::env::temp_dir().join(format!("mlxl3-check-{}.log", std::process::id()));
    let run = |suites: &str, minimum: &str| {
        Command::new(env!("CARGO_BIN_EXE_check-test-counts"))
            .arg(&path)
            .args(["--suites", suites, "--min-passed", minimum])
            .output()
            .unwrap()
    };
    let mut log = std::fs::File::create_new(&path).unwrap();
    use std::io::Write;
    write!(log, "{}{}", line("ok", 5, 0, 1, 0), line("ok", 4, 0, 1, 0)).unwrap();
    drop(log);
    let good = run("2", "9");
    let short = run("2", "10");
    std::fs::remove_file(path.as_path()).unwrap();
    assert!(good.status.success());
    assert_eq!(good.stdout, b"2 suites, 9 passed, 2 ignored\n");
    assert_eq!(short.status.code(), Some(1));
    assert_eq!(
        short.stderr,
        b"error: 9 tests passed, expected at least 10\n"
    );
    assert_eq!(run("0", "1").status.code(), Some(2));
    assert_eq!(run("1", "-1").status.code(), Some(2));
    assert_eq!(run("1", "1").status.code(), Some(1));
}

#[test]
fn incomplete_wrong_or_interrupted_proofs_fail_closed() {
    let good = "Checking harness demo...\n ** 0 of 3 failed\n ** 2 of 2 cover properties satisfied\nVERIFICATION:- SUCCESSFUL\nComplete - 1 successfully verified harnesses, 0 failures, 1 total.";
    let bad = "Checking harness demo...\n ** 1 of 3 failed\nFailed Checks: assertion failed: exact\nVERIFICATION:- FAILED\nComplete - 0 successfully verified harnesses, 1 failures, 1 total.";
    assert!(proof_verified(Some(0), good, "demo", None));
    assert!(proof_verified(Some(1), bad, "demo", Some("exact")));
    for text in [
        String::new(),
        good.replace("2 of 2", "1 of 2"),
        good.replace("0 of 3", "0 of 0"),
        format!("{good}{good}"),
    ] {
        assert!(!proof_verified(Some(0), &text, "demo", None));
    }
    for text in [
        bad.replace("exact", "other"),
        bad.replace("demo", "other"),
        bad.replace("1 of 3", "2 of 3"),
        format!("{good}\n{bad}"),
    ] {
        assert!(!proof_verified(Some(1), &text, "demo", Some("exact")));
    }
    for len in 0..bad.len() {
        assert!(!proof_verified(Some(1), &bad[..len], "demo", Some("exact")));
    }
    for code in [None, Some(0), Some(2), Some(124), Some(137)] {
        assert!(!proof_verified(code, bad, "demo", Some("exact")));
    }
}
