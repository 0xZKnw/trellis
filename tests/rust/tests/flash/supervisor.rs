use super::*;

#[test]
fn draft_cleanup() {
    // The archived scripts execute their campaigns on import. Load only their
    // per-child record initializer and finally clause, plus the cleanup helper.
    let script = r#"
import ast,sys,types,subprocess,os,signal,json,time
from pathlib import Path
path,root=map(Path,sys.argv[1:])
tree=ast.parse(path.read_text())
loop=next(node for node in ast.walk(tree) if isinstance(node,ast.For) and ast.unparse(node.target)=='prev')
init=next(node for node in loop.body if isinstance(node,ast.Assign) and any(isinstance(t,ast.Name) and t.id=='r' for t in node.targets))
cleanup=next(node.finalbody for node in loop.body if isinstance(node,ast.Try))
funcs=[node for node in tree.body if isinstance(node,ast.FunctionDef) and node.name=='reap_child']
def load(nodes):
    return compile(ast.Module(body=nodes,type_ignores=[]),str(path),'exec')
for spec in json.load(sys.stdin):
    p=root/spec['mode']
    p.mkdir()
    waits=[]
    signals=[]
    def wait(timeout):
        waits.append(timeout)
        if spec['mode']=='silent': raise subprocess.TimeoutExpired('fixture',timeout)
        return 0
    def send(pid,sig):
        signals.append(sig)
        if spec['mode']=='denied': raise PermissionError('fixture cannot signal')
        if spec['mode']=='vanished':
            os.killpg(pid,sig)
            child.wait(timeout=2)
            raise ProcessLookupError('already exited')
    child=None
    if spec['mode']=='vanished': child=subprocess.Popen(['/bin/sleep','15'],start_new_session=True)
    elif spec['mode']!='none': child=types.SimpleNamespace(pid=123,poll=lambda:spec['exit'],wait=wait)
    try:
        ctx=dict(child=child,p=p,w=p,name='fixture',cmd=['fixture'],limit=1,prev={'env':{},'expected_tests':1},
                 snapshot=dict,t=time.monotonic(),time=time,json=json,signal=signal,subprocess=subprocess,os=types.SimpleNamespace(killpg=send))
        exec(load([init]),ctx)
        r=ctx['r']
        initial=r['reaped']
        r.update(status=spec['status'],error='original failure')
        ctx['records']=[r]
        error=None
        try: exec(load(funcs+cleanup),ctx)
        except Exception as e: error=type(e).__name__
        real=[child.pid,child.returncode] if spec['mode']=='vanished' else None
        print('result:'+json.dumps([initial,error,signals,waits,real]))
    finally:
        if spec['mode']=='vanished':
            if child.poll() is None: os.killpg(child.pid,signal.SIGKILL)
            child.wait(timeout=2)
"#;
    let modes = ["vanished", "denied", "none", "exited", "silent"];
    let cases=modes.map(|mode|json!({"mode":mode,"status":if mode=="vanished"{"failed"}else{"passed"},"exit":if mode=="exited"{Some(0)}else{None}}));
    for source in [
        "drafts",
        "drafts3-quality",
        "drafts3-3g-quality",
        "drafts4-quality",
    ] {
        let tmp = tempdir().unwrap();
        let path=root().join(format!("docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/{source}/quality-supervisor.txt"));
        let out = execute(
            python().args(["-c", script]).arg(path).arg(tmp.path()),
            &serde_json::to_vec(&cases).unwrap(),
            Duration::from_secs(10),
        )
        .unwrap();
        assert!(out.status.success(), "{source} {out:?}");
        let rows: Vec<Value> = out
            .stdout
            .lines()
            .filter_map(|line| line.strip_prefix("result:"))
            .map(|s| serde_json::from_str(s).unwrap())
            .collect();
        assert_eq!(rows.len(), 5);
        for (row, mode) in rows.iter().zip(modes) {
            let r = &report(&tmp.path().join(mode).join("quality.json"))[0];
            assert_eq!(row[0], false);
            assert_eq!(r["reaped"], !matches!(mode, "denied" | "silent"));
            assert_eq!(
                r["status"],
                if matches!(mode, "none" | "exited") {
                    "passed"
                } else {
                    "failed"
                }
            );
            match mode {
                "silent" => {
                    assert_eq!(row[1], "TimeoutError");
                    assert_eq!(row[3], json!([5, 5]));
                }
                "denied" => {
                    assert_eq!(row[1], "PermissionError");
                    assert!(
                        r["cleanup_error"]
                            .as_str()
                            .unwrap()
                            .contains("PermissionError")
                    );
                }
                "vanished" => {
                    assert!(row[1].is_null() && row[4][1].is_i64());
                    gone(&row[4][0]);
                    assert_eq!(r["error"], "original failure");
                }
                _ => assert!(row[1].is_null() && row[2] == json!([])),
            }
        }
    }
}
const MONITOR: &str =
    "docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/speed-heads/bench-supervisor.txt";
const QUALITY: &str =
    "docs/measurements/flash-next-ssd-impl/opt-45-audit-prerequisites/run-supervisor.txt";
const SAMPLE: &str =
    "docs/measurements/flash-next-ssd-impl/opt-49-variance-diagnostic/sample-system.txt";

fn gone(pid: &Value) {
    let pid = i32::try_from(pid.as_i64().unwrap()).unwrap();
    assert_eq!(
        test_kill_process(Pid::from_raw(pid).unwrap()),
        Err(rustix::io::Errno::SRCH)
    );
}

#[test]
fn deadlines() {
    let args = [
        json!(0),
        json!(-1),
        json!("__NONFINITE_NAN__"),
        json!("__NONFINITE_INF__"),
        json!(true),
        json!(901),
        json!("600"),
    ]
    .map(|s| json!([null,{"timeout_seconds":s},null]));
    rejected(&calls(MONITOR, "monitor", &args), "AssertionError");
    let script = r#"
import runpy,subprocess,sys,json
from unittest.mock import Mock
monitor=runpy.run_path(sys.argv[1])['monitor']
for r in json.load(sys.stdin):
    child=Mock()
    child.wait.return_value=0
    print(json.dumps([monitor(child,r,None),child.wait.call_args.kwargs]))
subprocess.check_output=lambda cmd,**kw:"Now drawing from 'AC Power'\n" if cmd[0]=='pmset' else 'vm'
cmd=['/bin/sleep','30']
child=subprocess.Popen(cmd)
vm={'Swapins':0,'Swapouts':0}
try:
    monitor(child,{'command':cmd,'timeout_seconds':0.02,'before':{'vm_bytes':vm,'pmset -g batt':"Now drawing from 'AC Power'\n"}},lambda _:vm.copy())
except subprocess.TimeoutExpired as e:
    print(json.dumps([e.timeout,child.poll(),child.pid]))
finally:
    child.terminate()
    child.wait(timeout=2)
    print(child.returncode)
"#;
    let out = execute(
        python().args(["-c", script, MONITOR]),
        br#"[{},{"timeout_seconds":600},{"timeout_seconds":900}]"#,
        Duration::from_secs(8),
    )
    .unwrap();
    assert!(out.status.success(), "{out:?}");
    let rows: Vec<Value> = out
        .stdout
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(rows.len(), 5);
    for r in &rows[..3] {
        assert_eq!(r[0], 0);
        let t = r[1]["timeout"].as_f64().unwrap();
        assert!(t > 0. && t <= 2.);
    }
    assert_eq!(rows[3][0], 0.02);
    assert!(rows[3][1].is_null() && rows[4].is_i64());
    gone(&rows[3][2]);
}

#[test]
fn quality() {
    let script = r#"
import sys,os,runpy,resource,json
from pathlib import Path
from types import SimpleNamespace
main=runpy.run_path(str(Path(sys.argv[1]).resolve()))['main']
os.chdir(sys.argv[2])
snapshots,rss,interrupt=json.load(sys.stdin)
resource.getrusage=lambda _:SimpleNamespace(ru_maxrss=rss)
def monitor(child,*args):
    if interrupt: raise KeyboardInterrupt
    return child.wait(timeout=0.5)
runpy.run_path=lambda path: {'snapshot':lambda _:snapshots.pop(0),'monitor':monitor,'parse_vm':None}
for _ in range(2):
    try:
        main(Path.cwd()/'matrix.json')
        print('result:null')
    except BaseException as e: print('result:'+json.dumps([type(e).__name__,str(e)]))
"#;
    for case in [
        "ok",
        "expected_failure",
        "interleaved",
        "silent",
        "interrupt",
        "bad_exit",
        "zero_tests",
        "power",
        "swap",
        "backward",
        "memory",
        "missing_head",
        "failed_head",
        "empty_head",
        "valid_head",
    ] {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        let before = json!({"pmset -g batt":"Now drawing from 'AC Power'\n","vm_bytes":{"Swapins":0,"Swapouts":0}});
        let mut after = before.clone();
        match case {
            "power" => after["pmset -g batt"] = json!("Now drawing from 'Battery Power'\n"),
            "swap" => after["vm_bytes"]["Swapouts"] = json!((256 << 20) + 1),
            "backward" => after["vm_bytes"]["Swapouts"] = json!(-1),
            _ => (),
        }
        let text = match case {
            "expected_failure" => {
                "running 1 test\ntest fake::case ... FAILED\ntest result: FAILED. 0 passed; 1 failed\nreason"
            }
            "zero_tests" => "running 0 tests\ntest result: ok. 0 passed; 0 failed",
            "interleaved" => {
                "running 1 test\ntest fake::case ... DIAGNOSTIC\nok\ntest result: ok. 1 passed; 0 failed"
            }
            _ => "running 1 test\ntest fake::case ... ok\ntest result: ok. 1 passed; 0 failed",
        };
        let negative = case == "expected_failure";
        let command = if matches!(case, "silent" | "interrupt") {
            json!(["/bin/sleep", "15"])
        } else {
            json!([
                "/bin/sh",
                "-c",
                "echo \"$1\"; exit \"$2\"",
                "probe",
                text,
                if negative || case == "bad_exit" {
                    "101"
                } else {
                    "0"
                }
            ])
        };
        let mut item = json!({"name":"probe","command":command,"env":{},"expected_exit":if negative{101}else{0},
            "native_test":"fake::case","required_text":if negative{json!(["reason"])}else{json!([])}});
        if case.ends_with("_head") {
            let path = dir.join("head.json");
            item["native_head_reference"] = json!(path);
            if case != "missing_head" {
                let n = if case == "valid_head" { 248320 } else { 0 };
                fs::write(path,json!({"status":if case=="failed_head"{"failed"}else{"complete"},"native_chain":{"status":"passed_native_chain","logit_count":n},"draft_head":{"logits":{"count":n}}}).to_string()).unwrap();
            }
        }
        fs::write(dir.join("matrix.json"), json!([item]).to_string()).unwrap();
        let rss = if case == "memory" {
            11u64 << 30
        } else {
            64 << 10
        };
        let data = json!([[before, after], rss, case == "interrupt"]);
        let out = execute(
            python().args(["-c", script, QUALITY]).arg(dir),
            &serde_json::to_vec(&data).unwrap(),
            Duration::from_secs(13),
        )
        .unwrap();
        assert!(out.status.success(), "{case} {out:?}");
        let rows: Vec<Value> = out
            .stdout
            .lines()
            .filter_map(|s| s.strip_prefix("result:"))
            .map(|s| serde_json::from_str(s).unwrap())
            .collect();
        assert_eq!(rows.len(), 2, "{case} {out:?}");
        let result = report(&dir.join("matrix-result.json"));
        let command = &result["commands"][0];
        assert_eq!(command["reaped"], true, "{case}: {result}");
        gone(&command["pid"]);
        let ok = matches!(
            case,
            "ok" | "expected_failure" | "interleaved" | "valid_head"
        );
        assert_eq!(rows[0].is_null(), ok, "{case} {rows:?}");
        if !ok {
            assert_eq!(
                rows[0][0],
                match case {
                    "silent" => "TimeoutExpired",
                    "interrupt" => "KeyboardInterrupt",
                    "missing_head" => "FileNotFoundError",
                    _ => "AssertionError",
                },
                "{case}"
            );
        }
        assert_eq!(
            result["status"],
            if ok {
                "completed_expected_outcomes_not_speed"
            } else {
                "failed_or_interrupted"
            }
        );
        assert!(
            rows[1][0] == "AssertionError" && rows[1][1].as_str().unwrap().contains("overwrite")
        );
    }
}

#[test]
fn samples() {
    let script = r#"
import json,sys,runpy,subprocess
snapshot=runpy.run_path(sys.argv[1])['snapshot']
for responses in json.load(sys.stdin):
    calls=[]
    def read(cmd,**kw):
        calls.append(kw)
        if responses is None: raise subprocess.TimeoutExpired(cmd,5)
        return responses[cmd[0]]
    print(json.dumps([snapshot(read),calls]))
"#;
    let data = json!({"ps":"12 18.5 1234 /Applications/Test.app/Test\n","iostat":"disk0\nKB/t xfrs MB\n12.5 100 240.75\n",
        "ioreg":"\"Device Utilization %\"=63,\"Renderer Utilization %\"=43,\"Tiler Utilization %\"=25"});
    let mut cases = vec![data.clone()];
    for key in ["ps", "iostat", "ioreg"] {
        let mut bad = data.clone();
        bad[key] = json!("invalid");
        cases.push(bad);
    }
    cases.push(Value::Null);
    let out = execute(
        python().args(["-c", script, SAMPLE]),
        &serde_json::to_vec(&cases).unwrap(),
        Duration::from_secs(10),
    )
    .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert_eq!(out.stdout.lines().count(), 5);
    for (i, line) in out.stdout.lines().enumerate() {
        let row: Value = serde_json::from_str(line).unwrap();
        assert_eq!(row[1], json!(vec![json!({"text":true,"timeout":5}); 3]));
        let s = &row[0];
        assert_eq!(s["errors"].as_array().unwrap().len(), [0, 1, 1, 1, 3][i]);
        assert_eq!(s.get("gpu").unwrap().is_null(), i >= 3);
        if i == 0 {
            assert_eq!(
                s["cpu"],
                json!([{"pid":12,"cpu_percent":18.5,"rss_kib":1234,"name":"Test"}])
            );
            assert_eq!(s["disk"]["mb_total"], 240.75);
            assert_eq!(s["gpu"]["Device Utilization %"], 63);
        }
    }
}

#[test]
fn observer() {
    let script = r#"
import json,sys,runpy
from types import SimpleNamespace
from pathlib import Path
from unittest.mock import Mock
main=runpy.run_path(sys.argv[1])['main']
g=main.__globals__
root=Path(sys.argv[2])
worker=Mock()
worker.is_alive.return_value=sys.argv[3]=='join'
event=Mock()
thread=Mock(return_value=worker)
g['threading']=SimpleNamespace(Event=lambda:event,Thread=thread)
supervisor=Mock(side_effect=RuntimeError('interrupted') if sys.argv[3]=='supervisor' else None)
g['runpy']=SimpleNamespace(run_path=lambda _:{'main':supervisor})
for _ in range(2):
    try:
        main(root/'plan.json',journal=root/'flash-profilage.md')
        print('null')
    except Exception as e: print(json.dumps([type(e).__name__,str(e)]))
print(json.dumps([thread.call_args.kwargs['daemon'],worker.start.call_count,event.set.call_count,worker.join.call_args_list,supervisor.call_args_list],default=str))
"#;
    for (fault, status) in [
        ("ok", "completed_observations_not_attribution"),
        ("supervisor", "failed_or_interrupted"),
        ("join", "failed_sampler_join"),
    ] {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        let out = run(
            python().args(["-c", script, SAMPLE]).arg(dir).arg(fault),
            10,
        );
        assert!(out.status.success(), "{out:?}");
        let rows: Vec<Value> = out
            .stdout
            .lines()
            .map(|s| serde_json::from_str(s).unwrap())
            .collect();
        assert_eq!(rows.len(), 3);
        assert_eq!(report(&dir.join("system-samples.json"))["status"], status);
        if fault == "ok" {
            assert!(rows[0].is_null());
        } else {
            assert!(matches!(
                rows[0][0].as_str(),
                Some("RuntimeError" | "AssertionError")
            ));
        }
        assert!(
            rows[1][0] == "AssertionError" && rows[1][1].as_str().unwrap().contains("overwrite")
        );
        assert_eq!(
            rows[2],
            json!([true,1,1,[[[],{"timeout":20}]],[[[dir.join("plan.json")],{"journal":dir.join("flash-profilage.md")}]]])
        );
    }
}
