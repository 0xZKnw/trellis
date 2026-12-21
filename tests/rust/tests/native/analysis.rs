use super::*;
const SOURCE: &str = "scripts/analyze_native_ar_profile.py";
const PROCESS: &str = "<process><pid>7</pid></process>";
const FRAMES: &str = r#"<frame name="pread"/><frame name="caller"/><frame name="caller"/>"#;

pub(super) fn table(name: &str, columns: &str, rows: &[String]) -> String {
    let mut xml = format!(r#"<trace-query-result><node><schema name="{name}">"#);
    for pair in columns.split_whitespace() {
        let (key, ty) = pair.split_once(':').unwrap_or((pair, pair));
        xml.push_str(&format!(
            "<col><mnemonic>{key}</mnemonic><engineering-type>{ty}</engineering-type></col>"
        ));
    }
    xml.push_str("</schema>");
    for row in rows {
        xml.push_str(&format!("<row>{row}</row>"));
    }
    xml.push_str("</node></trace-query-result>");
    xml
}

fn fixtures(dir: &Path, fault: &str) {
    let thread = format!("<thread><tid>11</tid>{PROCESS}</thread>");
    let stack = if fault == "empty" { "" } else { FRAMES };
    let mut samples = vec![format!(
        "<sample-time>100</sample-time>{thread}{PROCESS}<thread-state>Running</thread-state><weight>1000000</weight><tagged-backtrace>{stack}</tagged-backtrace>"
    )];
    if fault == "missing" {
        samples.push(format!("<sample-time>200</sample-time>{thread}{PROCESS}<thread-state>Running</thread-state><weight>2000000</weight><sentinel/>"));
    }
    let prefix = format!("<start-time>200</start-time><duration>1000</duration>{PROCESS}");
    let times = if fault == "unknown" {
        "<sentinel/><sentinel/>"
    } else {
        "<duration-on-core>400</duration-on-core><duration-waiting>600</duration-waiting>"
    };
    for (name, cols, rows) in [
        (
            "time-profile",
            "time:sample-time thread process thread-state weight stack:tagged-backtrace",
            samples,
        ),
        (
            "syscall",
            "start:start-time duration process thread call:syscall cputime:duration-on-core waittime:duration-waiting arg1:syscall-arg arg4:syscall-arg return:syscall-return errno:syscall-return",
            vec![format!(
                "{prefix}{thread}<syscall>BSC_preadv</syscall>{times}<syscall-arg>4</syscall-arg><syscall-arg>128</syscall-arg><syscall-return>1248012</syscall-return><syscall-return>0</syscall-return>"
            )],
        ),
        (
            "FsSyscall",
            "start:start-time duration process syscall type:string return:syscall-return bytes:size-in-bytes errno:syscall-return",
            vec![format!(
                "{prefix}<syscall>BSC_preadv</syscall><string>Read</string><syscall-return>1248012</syscall-return><size-in-bytes>1248012</size-in-bytes><syscall-return>0</syscall-return>"
            )],
        ),
        (
            "thread-state",
            "start:start-time duration process thread state:thread-state cputime:duration-on-core waittime:duration-waiting thermal-throttled:boolean",
            vec![
                format!(
                    "<start-time>0</start-time><duration>200</duration>{PROCESS}{thread}<thread-state>Unknown</thread-state><sentinel/><sentinel/><sentinel/>"
                ),
                format!(
                    "{prefix}{thread}<thread-state>Waiting</thread-state>{times}<boolean>0</boolean>"
                ),
            ],
        ),
    ] {
        let mut xml = table(name, cols, &rows);
        if fault == "truncated" && name == "syscall" {
            xml.truncate(xml.len() - 20);
        }
        fs::write(dir.join(format!("{name}.xml")), xml).unwrap();
    }
}

#[test]
fn summaries() {
    for (fault, reason) in [
        ("valid", ""),
        ("missing", ""),
        ("unknown", ""),
        ("wrong", "empty target"),
        ("empty", "empty running"),
        ("truncated", "ParseError"),
    ] {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        fixtures(dir, fault);
        let out = run(
            python().current_dir(dir).arg(root().join(SOURCE)).args([
                "--directory",
                ".",
                "--out",
                "out",
                "--pid",
                if fault == "wrong" { "8" } else { "7" },
            ]),
            10,
        );
        let status = report(&dir.join("out/analysis-status.json"));
        let summary = dir.join("out/cpu-summary.json");
        assert_eq!(out.status.success(), reason.is_empty(), "{fault} {out:?}");
        if !reason.is_empty() {
            assert_eq!(status["status"], "failed");
            assert!(
                status["error"].as_str().unwrap().contains(reason),
                "{status}"
            );
            assert!(!summary.exists());
            continue;
        }
        assert_eq!(status["status"], "validated_target_tables_partial_window");
        let r = report(&summary);
        let s = &r["samples"];
        let syscall = &r["syscalls"][0];
        let sched = &r["scheduler"];
        assert_eq!(syscall["read_return_bytes"], 1248012);
        assert_eq!(r["filesystem"]["interval_union_ns"], 1000);
        assert_eq!(sched["known_state_thread_ns"], json!({"Waiting":1000}));
        if fault == "unknown" {
            assert_eq!(syscall.get("cpu_ns_known"), Some(&Value::Null));
            assert_eq!(syscall["cpu_duration_cells"], 0);
            assert_eq!(
                sched["oncore_ns_known_by_thread"].get("11"),
                Some(&Value::Null)
            );
            assert_eq!(
                sched["state_duration_ns_by_thread"]["11"],
                json!({"Waiting":1000})
            );
            assert_eq!(sched["thread_interval_overlap_ns"]["11"], 0);
        } else {
            assert_eq!(syscall["cpu_ns_known"], 400);
            assert_eq!(syscall["wait_ns_known"], 600);
        }
        if fault == "missing" {
            assert_eq!(s["unattributed_running_weight_ns"], 2000000);
            assert_eq!(s["weight_ns_by_state"]["Running"], 3000000);
            assert!(
                s["leaf_running_weight_ns"]
                    .as_array()
                    .unwrap()
                    .contains(&json!(["<unavailable backtrace>", 2000000]))
            );
        } else {
            assert_eq!(s["rows"], 1);
            assert_eq!(s["leaf_running_weight_ns"], json!([["pread", 1000000]]));
            assert!(
                s["inclusive_running_weight_ns"]
                    .as_array()
                    .unwrap()
                    .contains(&json!(["caller", 1000000]))
            );
        }
    }
}

#[test]
fn references() {
    let tmp = tempdir().unwrap();
    let xml = table(
        "toy",
        "start:start-time process",
        &[
            r#"<start-time>-1</start-time><process id="1"><pid>7</pid></process>"#.into(),
            r#"<start-time>2</start-time><process ref="1"/>"#.into(),
        ],
    );
    let sibling=table("toy","process thread",&[r#"<process id="1"><pid>7</pid></process><thread id="2"><tid>11</tid><process ref="1"/></thread>"#.into(),r#"<process ref="1"/><thread ref="2"/>"#.into()]);
    let mut cases = Vec::new();
    for (i, text) in [
        xml.clone(),
        sibling,
        xml.replace("ref=\"1\"", "ref=\"999\""),
        xml.replace("<start-time>2</start-time>", "<string>2</string>"),
        xml.replace("<engineering-type>start-time", "<engineering-type>duration"),
        xml.replace("name=\"toy\"", "name=\"wrong\""),
        xml.replace("<start-time>2</start-time>", ""),
        xml[..xml.len() - 10].into(),
        xml.replace("<trace-query-result>", "<trace-query-result><!DOCTYPE x>"),
        xml.replace(
            "<process ref=",
            r#"<process id="1"><pid>7</pid></process><process ref="#,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let path = tmp.path().join(format!("{i}.xml"));
        fs::write(&path, text).unwrap();
        cases.push(json!([path, if i == 1 { "thread" } else { "start" }]));
    }
    let rows = memory::batch(
        r#"
import sys,json
sys.path.insert(0,'scripts')
import analyze_native_ar_profile as a
from pathlib import Path
for path,key in json.load(sys.stdin):
    try:
        rows=list(a.table_rows(Path(path),'toy',{key,'process'}))
    except (ValueError,a.ET.ParseError): print('null')
    else: print(json.dumps([[r['process']['pid'],a.number(r[key],signed=True) if key=='start' else r[key]['pid']] for r in rows]))
"#,
        &cases,
    );
    assert_eq!(rows[0], json!([[7, -1], [7, 2]]));
    assert_eq!(rows[1], json!([[7, 7], [7, 7]]));
    assert!(rows[2..].iter().all(Value::is_null));
}
