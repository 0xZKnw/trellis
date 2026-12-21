use super::*;
fn success(name: &str, n: usize) -> String {
    format!("Checking harness {name}...\n ** 1 of 1 cover properties satisfied\nVERIFICATION:- SUCCESSFUL\n").repeat(n)
        +&format!("Complete - {n} successfully verified harnesses, 0 failures, {n} total.\n")
}
#[test]
fn verdicts() {
    let name = "core::proof";
    let ok = success(name, 1);
    let mut cases = Vec::new();
    let mut expected = Vec::new();
    let mut add = |s: String, name: &str, n: usize, pass: bool| {
        cases.push(json!([s, name, n]));
        expected.push(pass);
    };
    for bad in [
        String::new(),
        "Complete - 0 successfully verified harnesses, 0 failures, 0 total.".into(),
        success("other::proof", 1),
        ok.repeat(2),
        ok.replace("1 of 1", "0 of 1"),
        ok.replace("SUCCESSFUL", "FAILED"),
        ok.replace("0 failures", "1 failures"),
        format!(
            "file native/src/flash_support.rs line 183: call to Iterator::next: not enough arguments, inserting non-deterministic value\n{ok}"
        ),
    ] {
        add(bad, name, 1, false);
    }
    add(format!("warning: unused import\n{ok}"), name, 1, true);
    add(
        format!("{ok} ** 0 of 10 failed (2 unreachable)\n"),
        name,
        1,
        true,
    );
    for n in 1..=2 {
        for m in 1..=2 {
            add(success(API, n), API, m, n == m);
        }
    }
    for (h, stub) in [
        (BUDGET, "allocate_valid_levels -> reject_unreachable_dp"),
        (
            PARSER,
            "super :: parse_slot_capacity -> proof_two_byte_capacity",
        ),
        (
            FILL,
            "super :: slru :: Slru :: clear -> reject_unreachable_slru_clear",
        ),
    ] {
        for n in 0..=2 {
            add(
                success(h, 1) + &format!("  - Stub: {stub}\n").repeat(n),
                h,
                1,
                n == 1,
            );
        }
        add(format!("{ok}  - Stub: {stub}\n"), name, 1, false);
    }
    for ((arg, row), want) in cases
        .iter()
        .zip(calls(CI, "check_verdict", &cases))
        .zip(expected)
    {
        assert_eq!(row["ok"], want, "{arg}");
    }
}
#[test]
fn diagnostics() {
    let cases = [
        ("success", "Status: SUCCESS", "verified"),
        ("timeout", "VERIFICATION:- FAILED", "timeout"),
        ("budget_exhausted", "", "budget_exhausted"),
        ("process_error", "CBMC std::bad_alloc", "out_of_memory"),
        (
            "process_error",
            "error: internal compiler error",
            "compiler_internal_error",
        ),
        (
            "process_error",
            "[f.unwind.1] unwinding assertion loop: FAILURE",
            "unwinding_incomplete",
        ),
        (
            "process_error",
            "[f.assertion.1] valid state: FAILURE",
            "property_failure_reported",
        ),
        (
            "process_error",
            "dead object\nStatus: SUCCESS\nVERIFICATION:- FAILED",
            "unclassified_tool_or_verdict_failure",
        ),
        ("signal", "killed", "unclassified_tool_or_verdict_failure"),
    ];
    let rows = calls(
        CI,
        "failure_diagnostic",
        &cases.map(|(a, b, _)| json!([a, b])),
    );
    for ((_, _, want), row) in cases.into_iter().zip(rows) {
        assert_eq!(row["ok"], want);
    }
}
pub(super) fn loops() -> String {
    let mut out = format!("Checking harness {PARSER}...\n");
    for (symbol, func, count) in [
        (
            "rust_utf8",
            "core::str::validations::run_utf8_validation",
            3,
        ),
        ("rust_parser", "flash_support::parse_layer_slots", 2),
    ] {
        for i in 0..count {
            out +=
                &format!("Loop {symbol}.{i}:\n  file source.rs line 1 column 1 function {func}\n");
        }
    }
    out
}
#[test]
fn discovery() {
    let valid = loops();
    let rows = calls(
        CI,
        "parser_loop_bounds",
        &[
            valid.clone(),
            String::new(),
            format!("{valid}{}", &valid[valid.find("Loop ").unwrap()..]),
            valid.replace(PARSER, "foreign::proof"),
            valid.replace("run_utf8_validation", "different_function"),
        ]
        .map(|s| json!([s])),
    );
    let bounds = "rust_utf8.0:10,rust_utf8.1:17,rust_utf8.2:4,rust_parser.0:4";
    assert_eq!(rows[0]["ok"], bounds);
    rejected(&rows[1..], "ValueError");
    let tmp = tempdir().unwrap();
    let worker = json!({"CARGO_TARGET_DIR":tmp.path().join("worker")});
    let record = json!({"name":PARSER,"command":["cargo","--output-format","regular"]});
    let rows = memory::batch(
        r#"
import sys,json
from pathlib import Path
from scripts import kani_ci as c
for folder,worker,record,loops,ok in json.load(sys.stdin):
    seen=[]
    def run(command,log,timeout,env=None,on_start=None):
        seen.append([timeout,env])
        log.write_text(loops if '--show-loops' in command else ok)
        return dict(status='completed',seconds=2,returncode=0)
    c.time.monotonic=lambda:2*len(seen)
    c.run_process=run
    result=c.execute_proof(record,Path(folder)/'proof.log',10,7,env=worker)
    print(json.dumps([result,record,seen]))
"#,
        &[json!([
            tmp.path(),
            worker,
            record,
            valid,
            success(PARSER, 1)
        ])],
    );
    let r = &rows[0];
    assert_eq!(r[0]["status"], "completed");
    assert_eq!(r[1]["loop_inventory"]["status"], "completed");
    let command = strings(&r[1]["command"]);
    assert_eq!(command[command.len() - 2], "--unwindset");
    assert_eq!(command.last().unwrap(), bounds);
    assert_eq!(r[2], json!([[7, worker], [5, worker]]));
}
