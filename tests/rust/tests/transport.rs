use super::*;

#[test]
fn finite_positive_durations() {
    let args = [
        "0", "-1", "nan", "NaN", "inf", "-inf", "1e400", "", "word", "0.001", "600", "1e3",
    ]
    .map(|v| json!([v]));
    let results = calls("scripts.native_json_process", "positive_seconds", &args);
    for r in &results[..9] {
        assert_eq!(r["error"], "ArgumentTypeError");
        assert!(
            r["message"]
                .as_str()
                .unwrap()
                .contains("positive and finite")
        );
    }
    for (r, expected) in results[9..].iter().zip([0.001, 600., 1000.]) {
        assert_eq!(r["ok"].as_f64(), Some(expected));
    }
}

// Expose the context manager's state and method results across the
// interpreter boundary. The cases, fault injection and verdicts are Rust.
fn exchange(fault: &str, steps: Value, kind: &str, message: &str) -> Value {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    fixture(dir, "child", "transport", fault);
    let script = r#"
import contextlib, json, os, sys, time
from scripts import native_json_process as p
os.chdir(sys.argv[1])
if sys.argv[2]:
    p.MAX_JSON_LINE=int(sys.argv[2])
result={'events':[], 'count':0, 'error':'', 'message':''}
with contextlib.ExitStack() as stack:
    child=stack.enter_context(p.JsonProcess(['./child']))
    try:
        for op, seconds in json.load(sys.stdin):
            deadline=time.monotonic()+seconds
            if op=='receive':
                result['events'].append(child.receive(deadline))
            elif op=='stream':
                while True:
                    child.receive(deadline)
                    result['count']+=1
            elif op=='send':
                child.send(json.load(open('payload')),deadline)
            elif op=='start':
                stack.enter_context(p.JsonProcess(['./absent-codec']))
            elif op=='interrupt':
                raise KeyboardInterrupt('fixture interruption')
            elif op=='raise':
                raise RuntimeError('fixture interruption')
            else:
                raise ValueError(op)
    except BaseException as e:
        result.update(error=type(e).__name__,message=str(e))
        stack.__exit__(*sys.exc_info())
result.update(exit=child.process.returncode,pid=child.process.pid)
print(json.dumps(result))
"#;
    let data = if fault == "closed" {
        json!({"request":1})
    } else if steps.as_array().unwrap().iter().any(|s| s[0] == "send") {
        json!({"payload":"x".repeat(4*1024*1024)})
    } else {
        Value::Null
    };
    fs::write(dir.join("payload"), serde_json::to_vec(&data).unwrap()).unwrap();
    let out = execute(
        python()
            .args(["-c", script])
            .arg(dir)
            .arg(if fault == "oversized" { "64" } else { "" }),
        &serde_json::to_vec(&steps).unwrap(),
        Duration::from_secs(10),
    )
    .unwrap();
    assert!(out.status.success(), "{out:?}");
    let r: Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(r["error"], kind, "{r}");
    assert!(r["message"].as_str().unwrap().contains(message), "{r}");
    assert!(r["exit"].is_i64());
    check_pids(dir, "child", 1);
    assert_eq!(
        r["pid"].to_string(),
        fs::read_to_string(dir.join("child.pids")).unwrap().trim()
    );
    r
}

#[test]
fn framing() {
    for (fault, msg) in [
        ("invalid", "invalid JSON"),
        ("array", "must be an object"),
        ("truncated", "complete JSON"),
        ("utf8", "invalid JSON"),
        ("oversized", "size limit"),
    ] {
        exchange(fault, json!([["receive", 3]]), "RuntimeError", msg);
    }
    let r = exchange(
        "split",
        json!([["receive", 3], ["receive", 3], ["receive", 3]]),
        "RuntimeError",
        "complete JSON",
    );
    assert_eq!(r["events"], json!([{"text":"é"},{"second":2}]));
}

#[test]
fn read_deadlines() {
    let msg = "waiting for JSON";
    exchange("partial", json!([["receive", 0.3]]), "TimeoutError", msg);
    for (fault, op) in [("stream", "stream"), ("stalled", "receive")] {
        let r = exchange(
            fault,
            json!([["receive", 3], [op, 0.15]]),
            "TimeoutError",
            msg,
        );
        assert_eq!(r["events"], json!([{}]));
        if op == "stream" {
            assert!(r["count"].as_u64().unwrap() > 0);
        }
    }
}

#[test]
fn write_deadlines() {
    for (fault, timeout, kind, msg) in [
        ("stalled", 0.15, "TimeoutError", "writing request"),
        ("closed", 1.0, "RuntimeError", "closed stdin"),
    ] {
        let r = exchange(fault, json!([["receive", 3], ["send", timeout]]), kind, msg);
        assert_eq!(r["events"], json!([{}]));
    }
}

#[test]
fn interrupt_cleanup() {
    for (op, kind) in [
        ("interrupt", "KeyboardInterrupt"),
        ("raise", "RuntimeError"),
        ("start", "FileNotFoundError"),
    ] {
        let r = exchange(
            "stalled",
            json!([["receive", 3], [op, 0]]),
            kind,
            if op == "start" {
                "absent-codec"
            } else {
                "fixture interruption"
            },
        );
        assert_eq!(r["events"], json!([{}]));
    }
}

#[test]
fn forced_kill() {
    let r = exchange("ignore", json!([["receive", 3]]), "", "");
    assert_eq!(r["events"], json!([{}]));
    assert_eq!(r["exit"], -9);
}
