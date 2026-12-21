use super::*;
use sha2::{Digest, Sha256};
const SCRIPT: &str = "docs/measurements/slotstream-20261026/supervisor.py";
const GPU: &str = "docs/measurements/post-sushi-20261028/gpu-runner.py";

#[test]
fn identity() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let mut cases = Vec::new();
    let mut expected = Vec::new();
    for n in [0, 1, (256 << 10) - 1, (256 << 10) + 1, (1 << 20) + 17] {
        let path = dir.join(n.to_string());
        let data: Vec<_> = (0..n).map(|i| i as u8).collect();
        fs::write(&path, &data).unwrap();
        cases.push(json!([GPU, path]));
        expected.push(json!(format!("{:x}", Sha256::digest(data))));
    }
    cases.extend([json!([GPU, dir.join("missing")]), json!([GPU, dir])]);
    expected.extend([json!("FileNotFoundError"), json!("IsADirectoryError")]);
    let rows = memory::batch(
        r#"
import sys,runpy,json
from pathlib import Path
from unittest.mock import patch
for source,path in json.load(sys.stdin):
    digest=runpy.run_path(source)['file_sha']
    with patch.object(Path,'read_bytes',side_effect=AssertionError('unbounded read')):
        try: value=digest(Path(path))
        except (FileNotFoundError,IsADirectoryError) as e: value=type(e).__name__
        print(json.dumps(value))
"#,
        &cases,
    );
    assert_eq!(rows, expected);
    fs::write(
        dir.join("identity.json"),
        r#"{"sources":{"sentinel":"unchanged"}}"#,
    )
    .unwrap();
    fs::write(
        dir.join("anchor.json"),
        r#"{"vm_bytes":{"Swapouts":0,"Swapins":0}}"#,
    )
    .unwrap();
    let rows = memory::batch(
        r#"
import sys,json,runpy
from pathlib import Path
from unittest.mock import Mock
for source,folder in json.load(sys.stdin):
    run=runpy.run_path(source)['run']
    root=Path(folder)
    run.__globals__['file_sha']=mock=Mock(side_effect=OSError('injected read failure'))
    try: run(root/'missing.json',root/'anchor.json',root/'identity.json')
    except OSError as e: print(json.dumps([str(e),mock.call_args_list],default=str))
"#,
        &[json!([GPU, dir])],
    );
    assert_eq!(
        rows[0],
        json!(["injected read failure", [[[root().join("sentinel")], {}]]])
    );
}

#[test]
fn budgets() {
    let mut cases = Vec::new();
    let base = json!({"Swapouts":100,"Swapins":100});
    for key in ["Swapouts", "Swapins"] {
        for value in [
            json!(100),
            json!(101),
            json!(100 + (256 << 20)),
            json!(101 + (256 << 20)),
            json!(99),
            Value::Null,
            json!(true),
        ] {
            let mut now = base.clone();
            now[key] = value;
            cases.push(json!([now, base]));
        }
    }
    for (i, r) in calls(GPU, "check_vm", &cases).iter().enumerate() {
        if matches!(i, 0 | 7 | 8 | 9) {
            assert!(r.get("ok").is_some());
        } else {
            assert_eq!(r["error"], "AssertionError");
        }
    }
    let invalid = [
        "",
        "PID PPID COMM\n",
        "bad header\n",
        "PID PPID COMM\n1 0\n",
        "PID PPID COMM\n0 0 x\n",
        "PID PPID COMM\n1 -1 x\n",
        "PID PPID COMM\nx 0 y\n",
        "PID PPID COMM\n1 0 x\n1 0 y\n",
    ];
    rejected(
        &calls(SCRIPT, "parse_processes", &invalid.map(|s| json!([s]))),
        "ValueError",
    );
    let text = " PID PPID COMM\n1 0 /sbin/launchd\n10 1 /usr/bin/python\n11 10 /bin/zsh\n12 11 /tmp/s4e-engine\n20 1 /tmp/s4e-engine\n30 10 /usr/bin/swift-frontend\n40 1 /tmp/mlxl3-check.A/studio-check\n50 51 /tmp/mlxl3-native\n51 50 /tmp/python\n";
    let rows = memory::batch(
        r#"
import sys,json,runpy
for script,text in json.load(sys.stdin):
    m=runpy.run_path(script)
    rows=m['parse_processes'](text)
    print(json.dumps([[r[0] for r in m['competing_processes'](rows,*args)] for args in [(10,),()]]))
"#,
        &[json!([SCRIPT, text])],
    );
    assert_eq!(rows[0], json!([[20, 30, 40, 50], [12, 20, 30, 40, 50]]));
}

#[test]
fn termination() {
    let rows = memory::batch(
        r#"
import runpy,subprocess,sys,os,json,signal
from unittest.mock import patch,Mock
for source,kind in json.load(sys.stdin):
    stop=runpy.run_path(source)['stop']
    stale=kind in ('gone','exited')
    p=subprocess.Popen(['/usr/bin/true'] if stale else ['/bin/sleep','30'],start_new_session=True)
    try:
        if stale: p.wait(timeout=5)
        wrapper=Mock(pid=p.pid,poll=Mock(side_effect=[None,p.returncode]),wait=Mock(wraps=p.wait)) if stale else p
        try:
            if kind=='live': stop(p)
            else:
                error=ProcessLookupError if kind=='gone' else PermissionError
                with patch.object(os,'killpg',side_effect=error('signal denied')): stop(wrapper)
        except PermissionError as e: failure=str(e)
        else: failure=None
        print(json.dumps([failure,p.poll(),wrapper.wait.call_args_list if stale else None,p.pid]))
    finally:
        if p.poll() is None: os.killpg(p.pid,signal.SIGKILL)
        p.wait(timeout=5)
"#,
        &["gone", "exited", "live", "denied"].map(|fault| json!([SCRIPT, fault])),
    );
    for (i, r) in rows.iter().enumerate() {
        assert_eq!(
            test_kill_process(Pid::from_raw(r[3].as_i64().unwrap() as i32).unwrap()),
            Err(rustix::io::Errno::SRCH)
        );
        if i < 2 {
            assert!(r[0].is_null() && r[1] == 0);
            assert_eq!(r[2], json!([[[],{"timeout":5}]]));
        } else if i == 2 {
            assert!(r[0].is_null() && r[1] == -15);
        } else {
            assert!(r[0] == "signal denied" && r[1].is_null());
        }
    }
}

#[test]
fn supervised() {
    let tmp = tempdir().unwrap();
    let name = "linear::banked_scales::tests::fixture";
    let good = format!(
        "running 1 test\ntest {name} ... ok\ntest result: ok. 1 passed; 0 failed\nEXACT_FINITE"
    );
    let faults = [
        "ok",
        "wrong",
        "zero",
        "ignored",
        "truncated",
        "missing",
        "exit",
        "monitor",
        "before",
        "during",
    ];
    let mut args = Vec::new();
    for fault in faults {
        let dir = tmp.path().join(fault);
        fs::create_dir(&dir).unwrap();
        let text = match fault {
            "wrong" => good.replace(name, "unrelated::case"),
            "zero" => {
                "running 0 tests\ntest result: ok. 0 passed; 0 failed\nEXACT_FINITE".to_string()
            }
            "ignored" => format!(
                "running 1 test\ntest {name} ... ignored\ntest result: ok. 0 passed; 0 failed; 1 ignored\nEXACT_FINITE"
            ),
            "truncated" => format!("running 1 test\ntest {name} ... EXACT_FINITE"),
            "missing" => good.replace("EXACT_FINITE", ""),
            _ => good.clone(),
        };
        let mut plan = json!({"name":"quality","env":{},"expected_exit":0});
        match fault {
            "monitor" => plan["command"] = json!(["/bin/sleep", "30"]),
            "before" | "during" => {
                plan["require_quiet"] = json!(true);
                // Keep the process alive until the second quiet check. The
                // separate termination test covers exit during signal delivery.
                plan["command"] = if fault == "before" {
                    json!(["/usr/bin/touch", dir.join("launched")])
                } else {
                    json!(["/bin/sleep", "30"])
                };
            }
            _ => {
                plan["command"] = json!([
                    "/bin/sh",
                    "-c",
                    "echo \"$1\"; exit \"$2\"",
                    "sh",
                    text,
                    if fault == "exit" { "1" } else { "0" }
                ]);
                plan["native_test"] = json!(name);
                plan["required_text"] = json!(["EXACT_FINITE"]);
            }
        }
        fs::write(dir.join("quality.json"), json!([plan]).to_string()).unwrap();
        args.push(json!([root().join(SCRIPT), dir, fault]));
    }
    let rows = memory::batch(
        r#"
import sys,json,runpy,os,resource,subprocess,types,io,contextlib
from pathlib import Path
from unittest.mock import patch
for source,folder,fault in json.load(sys.stdin):
    main=runpy.run_path(source)['main']
    os.chdir(folder)
    calls=[]
    def ps(cmd,**kw):
        calls.append(cmd)
        return 'PID PPID COMM\n1 0 /sbin/launchd\n'+('42 1 /usr/bin/swift-frontend\n' if fault=='before' or len(calls)>1 else '')
    def monitor(p,r,parser):
        if fault=='monitor': raise RuntimeError('fixture memory guard')
        if fault in ('before','during'): parser('')
        return p.wait(timeout=5)
    snap={'pmset -g batt':"Now drawing from 'AC Power'\n",'vm_bytes':{'Swapins':0,'Swapouts':0}}
    previous={'snapshot':lambda _:snap,'monitor':monitor}
    main.__globals__['runpy']=types.SimpleNamespace(run_path=lambda p:previous if str(p).endswith('bench-supervisor.txt') else {'parse_vm':lambda _:snap['vm_bytes']})
    with patch.object(resource,'getrusage',return_value=types.SimpleNamespace(ru_maxrss=65536)),patch.object(subprocess,'check_output',ps),contextlib.redirect_stdout(io.StringIO()):
        try: main(Path(folder)/'quality.json')
        except (AssertionError,RuntimeError) as e: failure=[type(e).__name__,str(e)]
        else: failure=None
    print(json.dumps([failure,calls]))
"#,
        &args,
    );
    for (fault, row) in faults.into_iter().zip(rows) {
        let dir = tmp.path().join(fault);
        let r = report(&dir.join("quality-result.json"));
        assert_eq!(row[0].is_null(), fault == "ok", "{fault} {row}");
        assert_eq!(
            r["status"],
            if fault == "ok" {
                "completed_expected_outcomes_not_speed"
            } else {
                "failed_or_interrupted"
            }
        );
        let cmd = &r["commands"][0];
        assert_eq!(cmd["reaped"], true);
        if fault != "before" {
            assert_eq!(
                test_kill_process(Pid::from_raw(cmd["pid"].as_i64().unwrap() as i32).unwrap()),
                Err(rustix::io::Errno::SRCH)
            );
        }
        match fault {
            "before" | "during" => {
                assert_eq!(cmd["status"], "failed_or_interrupted");
                assert!(
                    row[0][0] == "RuntimeError"
                        && row[0][1].as_str().unwrap().contains("concurrent build")
                );
                assert_eq!(
                    cmd["competing_processes"],
                    json!([[42, 1, "/usr/bin/swift-frontend"]])
                );
                assert_eq!(
                    row[1],
                    json!(vec![
                        json!(["ps", "-axo", "pid,ppid,comm"]);
                        if fault == "before" { 1 } else { 2 }
                    ])
                );
                if fault == "before" {
                    assert!(!dir.join("launched").exists() && cmd.get("pid").is_none());
                } else {
                    assert_eq!(cmd["quiet_checks"], 2);
                    assert_eq!(cmd["exit_code"], -15);
                }
            }
            "monitor" => {
                assert_eq!(cmd["status"], "failed_or_interrupted");
                assert_eq!(cmd["exit_code"], -15);
                assert!(
                    row[0][0] == "RuntimeError"
                        && cmd["error"]
                            .as_str()
                            .unwrap()
                            .contains("fixture memory guard")
                );
                assert!(
                    fs::read_to_string(dir.join("opti.md"))
                        .unwrap()
                        .contains("failed_or_interrupted")
                );
            }
            _ => {
                if fault != "ok" {
                    assert_eq!(row[0][0], "AssertionError");
                }
                assert_eq!(cmd["exit_code"], usize::from(fault == "exit"));
            }
        }
    }
}
