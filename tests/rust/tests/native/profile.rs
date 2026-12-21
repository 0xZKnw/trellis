use super::*;
use sha2::{Digest, Sha256};
const SOURCE: &str = "scripts/profile_native_ar.py";
const INVOKE: &str = r#"
import sys,os,json,contextlib,time
from pathlib import Path
from unittest.mock import patch
sys.path.insert(0,'scripts')
import profile_native_ar as m
for folder,mode,timeout,fault in json.load(sys.stdin):
    root=Path(folder)
    if timeout=='-inf': timeout=float('-inf')
    with contextlib.ExitStack() as stack:
        if fault=='denied':
            stack.enter_context(patch.object(os,'killpg',side_effect=PermissionError(1,'exiting')))
        cleanup=None
        if fault=='budget':
            stack.enter_context(patch.object(time,'monotonic',side_effect=[100.,200.]))
            stack.enter_context(patch.object(m,'checked_files',side_effect=ValueError('slow preflight')))
            cleanup=stack.enter_context(patch.object(m,'cleanup',return_value=True))
        try: m.run(root/'plan.json',root/'out',mode,timeout)
        except (ValueError,RuntimeError,TimeoutError,OSError) as e: error=[type(e).__name__,str(e)]
        else: error=None
        print(json.dumps([error,cleanup.call_args.args[2] if cleanup else None]))
"#;

fn sha(path: &Path) -> String {
    format!("{:x}", Sha256::digest(fs::read(path).unwrap()))
}
fn setup(dir: &Path, mode: &str, tool: &str, parameters: Value) -> Value {
    prepare_fixture();
    let model = dir.join("model");
    fs::create_dir_all(&model).unwrap();
    let mut meta = json!({});
    for name in [
        "config.json",
        "generation_config.json",
        "model.safetensors.index.json",
        "tokenizer.json",
        "tokenizer_config.json",
    ] {
        let path = model.join(name);
        fs::write(&path, "{}").unwrap();
        meta[path.to_str().unwrap()] = json!(sha(&path));
    }
    let engine = Path::new(env!("CARGO_BIN_EXE_fixture"))
        .canonicalize()
        .unwrap();
    let fingerprint = |p: &Path| json!({"path":p,"sha256":sha(p)});
    let mut sources = json!({});
    for source in [
        SOURCE,
        "scripts/benchmark-flash-bridge.py",
        "scripts/native_json_process.py",
        "tests/rust/src/bin/fixture/ar_profile.rs",
    ] {
        let path = root().join(source);
        sources[path.to_str().unwrap()] = json!(sha(&path));
    }
    fs::write(dir.join("tool"), tool).unwrap();
    let options = dir.join("options.json");
    fs::write(
        &options,
        r#"{"Time Profiler":{"recordWaitingThreads":true}}"#,
    )
    .unwrap();
    let golden = dir.join("golden.json");
    fs::write(
        &golden,
        r#"{"runs":[{"text":"golden fixture","token_hash":"0123456789abcdef"}]}"#,
    )
    .unwrap();
    let mut plan = json!({"engine":fingerprint(&engine),"xctrace":fingerprint(&engine),"golden":fingerprint(&golden),
        "recording_options":fingerprint(&options),"source_files":sources,"model":{"path":model,"metadata":meta}});
    plan["engine"]["arguments"] = json!(["profile", mode]);
    plan.as_object_mut()
        .unwrap()
        .extend(parameters.as_object().unwrap().clone());
    save(dir, &plan);
    plan
}
fn save(dir: &Path, plan: &Value) {
    fs::write(dir.join("plan.json"), plan.to_string()).unwrap();
}
fn gone(pid: u32) {
    assert_eq!(
        test_kill_process(Pid::from_raw(pid as i32).unwrap()),
        Err(rustix::io::Errno::SRCH),
        "pid {pid}"
    );
}
fn outcome(dir: &Path, row: &Value, ok: bool) -> Value {
    let r = report(&dir.join("out/report.json"));
    assert_eq!(row[0].is_null(), ok, "{row} {r}");
    assert_eq!(r["all_children_joined"], true, "{row} {r}");
    if !ok {
        assert_eq!(r["parity"], false);
    }
    if let Some(pid) = r["pid"].as_u64() {
        gone(pid as u32);
    }
    if let Ok(pid) = fs::read_to_string(dir.join("out/target.pid")) {
        gone(pid.parse().unwrap());
    }
    r
}

#[test]
fn protocol() {
    let mut args = vec![];
    let tmp = tempdir().unwrap();
    let mut add = |fault: &str, options: Value, timeout: f64| {
        let dir = tmp.path().join(args.len().to_string());
        setup(&dir, fault, "success", options);
        args.push(json!([dir, "control", timeout, ""]));
    };
    add("success", json!({}), 2.);
    add("success", json!({"tokens":128}), 2.);
    add("success", json!({"tokens":128,"warmup":false}), 2.);
    add("success", json!({}), 300.);
    for mode in [
        "missing",
        "duplicate",
        "invalid",
        "nonfinite",
        "truncated",
        "backend",
        "counts",
        "diverge",
        "exit",
        "loading-missing",
        "loading-duplicate",
        "loading-late",
        "loading-wrong",
        "ready-duplicate",
        "ready-late",
    ] {
        add(mode, json!({}), 2.);
    }
    add("counts", json!({"tokens":128}), 2.);
    for mode in ["counts", "missing"] {
        add(mode, json!({"tokens":128,"warmup":false}), 2.);
    }
    let rows = memory::batch(INVOKE, &args);
    for (i, row) in rows.iter().enumerate() {
        let dir = tmp.path().join(i.to_string());
        let r = outcome(&dir, row, i < 4);
        assert!(dir.join("out/target.pid").exists());
        assert_eq!(r["numeric_parity"], i < 4);
        if i < 4 {
            assert!(r["parity"] == true && r["status"] == "validated_control");
            let n = if matches!(i, 1 | 2) { 128 } else { 32 };
            assert_eq!(r["generated_tokens"], n);
            let complete = r["evidence"]["complete"].as_array().unwrap();
            assert_eq!(complete.len(), if i == 2 { 1 } else { 2 });
            let stats = &complete.last().unwrap()["stats"];
            assert_eq!(stats["generated_tokens"], n);
            assert_eq!(stats["decode_tokens"], n - 1);
        }
    }
}
#[test]
fn recorder() {
    let tmp = tempdir().unwrap();
    let options = [
        json!({}),
        json!({"template":"Time Profiler","instruments":[]}),
        json!({"instruments":[]}),
        json!({"recording_window_seconds":1}),
        json!({"recording_window_seconds":10}),
        json!({"recording_window_seconds":30}),
        json!({}),
        json!({}),
    ];
    let mut cases = Vec::new();
    for (i, opts) in options.into_iter().enumerate() {
        let dir = tmp.path().join(i.to_string());
        setup(
            &dir,
            "success",
            match i {
                6 => "denied",
                7 => "empty",
                _ => "success",
            },
            opts,
        );
        cases.push(json!([dir, "trace", 2., ""]));
    }
    for (i, row) in memory::batch(INVOKE, &cases).iter().enumerate() {
        let dir = tmp.path().join(i.to_string());
        let r = outcome(&dir, row, i < 6);
        assert!(r["parity"] == false && r["coverage_validated"] == false);
        if i == 6 {
            assert_eq!(r["status"], "permission_denied");
            continue;
        }
        assert_eq!(r["numeric_parity"], true);
        if i == 7 {
            assert_eq!(r["capture_status"], "incomplete");
            continue;
        }
        assert_eq!(r["status"], "captured_pending_export");
        let cmd = r["trace_command"].as_array().unwrap();
        let arg = |key: &str| {
            cmd.iter()
                .position(|s| s == key)
                .map(|p| cmd[p + 1].as_str().unwrap())
        };
        assert_eq!(cmd[1], "record");
        assert_eq!(arg("--time-limit"), Some("180s"));
        assert_eq!(
            arg("--template"),
            Some(if i == 1 {
                "Time Profiler"
            } else {
                "Metal System Trace"
            })
        );
        assert!(cmd.iter().any(|s| s == "--no-prompt"));
        assert_eq!(
            arg("--recording-options"),
            dir.join("options.json").to_str()
        );
        let mut names: Vec<_> = cmd
            .windows(2)
            .filter(|p| p[0] == "--instrument")
            .map(|p| p[1].as_str().unwrap())
            .collect();
        names.sort_unstable();
        if matches!(i, 1 | 2) {
            assert!(names.is_empty() && r["instruments"] == json!([]));
        } else {
            assert_eq!(
                names,
                [
                    "Filesystem Activity",
                    "System Call Trace",
                    "Thread Activity"
                ]
            );
        }
        if i < 3 {
            assert!(arg("--window").is_none());
            assert_eq!(r.get("recording_window_seconds"), Some(&Value::Null));
        } else {
            let n = [1, 10, 30][i - 3];
            assert_eq!(arg("--window").unwrap(), format!("{n}s"));
            assert_eq!(r["recording_window_seconds"], n);
        }
    }
}
#[test]
fn preflight() {
    let tmp = tempdir().unwrap();
    let mut args = Vec::new();
    for (key, values) in [
        ("template", json!(["unrecognized"])),
        (
            "instruments",
            json!([
                null,
                {},
                "Thread Activity",
                [1],
                ["unknown"],
                ["Thread Activity", "Thread Activity"]
            ]),
        ),
        (
            "recording_window_seconds",
            json!([null, false, true, 0, -1, 1., 1.5, 31, "10", [], {}]),
        ),
        (
            "timeout",
            json!([0, -1, 300.01, "__INF__", "-inf", "__NAN__"]),
        ),
        ("fault", json!(["source", "options", "deleted", "budget"])),
    ] {
        for value in values.as_array().unwrap() {
            let dir = tmp.path().join(args.len().to_string());
            let mut plan = setup(&dir, "success", "success", json!({}));
            let mut timeout = json!(2);
            let mut fault = "";
            match key {
                "timeout" => timeout = value.clone(),
                "fault" => match value.as_str().unwrap() {
                    "source" => {
                        plan["source_files"][root()
                            .join("tests/rust/src/bin/fixture/ar_profile.rs")
                            .to_str()
                            .unwrap()] = json!("0".repeat(64))
                    }
                    "options" => plan["recording_options"]["sha256"] = json!("0".repeat(64)),
                    "deleted" => fs::remove_file(dir.join("options.json")).unwrap(),
                    "budget" => {
                        timeout = json!(0.6);
                        fault = "budget";
                    }
                    _ => unreachable!(),
                },
                _ => plan[key] = value.clone(),
            }
            save(&dir, &plan);
            args.push(json!([
                dir,
                if key == "timeout" || fault == "budget" || value == "source" {
                    "control"
                } else {
                    "trace"
                },
                timeout,
                fault
            ]));
        }
    }
    let rows = memory::batch(INVOKE, &args);
    for (i, row) in rows.iter().enumerate() {
        let r = outcome(&tmp.path().join(i.to_string()), row, false);
        assert!(r.get("pid").is_none());
    }
    // The failed preflight consumes the run deadline, but cleanup gets its own second.
    assert_eq!(rows.last().unwrap()[1], 201.);
}

struct Child(std::process::Child);
impl Drop for Child {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
struct Target(PathBuf);
impl Drop for Target {
    fn drop(&mut self) {
        let Ok(raw) = fs::read_to_string(self.0.join("target.pid")) else {
            return;
        };
        let Some(pid) = raw.parse().ok().and_then(Pid::from_raw) else {
            return;
        };
        if test_kill_process(pid).is_err() {
            return;
        }
        let Ok(ps) = Command::new("/bin/ps")
            .args(["-ww", "-p", &raw, "-o", "args="])
            .output()
        else {
            return;
        };
        let command = String::from_utf8_lossy(&ps.stdout);
        let registry = self.0.join("registry.json");
        if command.contains(env!("CARGO_BIN_EXE_fixture"))
            && command.contains(registry.to_str().unwrap())
        {
            let _ = rustix::process::kill_process(pid, Signal::KILL);
        }
    }
}
#[test]
fn detached() {
    let mut witness = Child(
        Command::new("/bin/sleep")
            .arg("30")
            .process_group(0)
            .spawn()
            .unwrap(),
    );
    for tool in ["detach", "dangling"] {
        let tmp = tempdir().unwrap();
        let dir = tmp.path().canonicalize().unwrap();
        setup(&dir, "silent", tool, json!({}));
        let _guard = Target(dir.join("out"));
        let rows = memory::batch(INVOKE, &[json!([dir, "trace", 2., ""])]);
        let r = outcome(&dir, &rows[0], false);
        assert!(witness.0.try_wait().unwrap().is_none());
        let pid = fs::read_to_string(dir.join("out/detached.pid")).unwrap();
        assert_eq!(pid, fs::read_to_string(dir.join("out/target.pid")).unwrap());
        assert_ne!(r["pid"], pid.parse::<u32>().unwrap());
        assert!(
            rows[0][0][1]
                .as_str()
                .unwrap()
                .contains(if tool == "detach" {
                    "exited 8"
                } else {
                    "descendant"
                })
        );
    }
}
#[test]
fn silence() {
    for fault in ["", "denied"] {
        let tmp = tempdir().unwrap();
        let dir = tmp.path().canonicalize().unwrap();
        setup(&dir, "silent", "success", json!({}));
        let _guard = Target(dir.join("out"));
        let start = Instant::now();
        let rows = memory::batch(INVOKE, &[json!([dir, "control", 0.6, fault])]);
        assert!(start.elapsed() < Duration::from_secs(2));
        assert_eq!(rows[0][0][0], "TimeoutError");
        let r = outcome(&dir, &rows[0], false);
        assert_eq!(r["status"], "failed");
        assert!(dir.join("out/target.pid").exists());
    }
}
#[test]
fn interrupt() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    setup(&dir, "silent", "success", json!({}));
    let _guard = Target(dir.join("out"));
    let mut controller = Child(
        python()
            .current_dir(&dir)
            .arg(root().join(SOURCE))
            .args([
                "--plan",
                "plan.json",
                "--out",
                "out",
                "--mode",
                "control",
                "--timeout",
                "5",
                "--run-after-root-grant",
            ])
            .stderr(fs::File::create(dir.join("controller.log")).unwrap())
            .spawn()
            .unwrap(),
    );
    let start = Instant::now();
    let path = dir.join("out/report.json");
    while !(path.exists()
        && report(&path).get("pid").is_some()
        && dir.join("out/target.pid").exists())
    {
        assert!(
            start.elapsed() < Duration::from_secs(3) && controller.0.try_wait().unwrap().is_none()
        );
        thread::sleep(Duration::from_millis(10));
    }
    rustix::process::kill_process(
        Pid::from_raw(controller.0.id() as i32).unwrap(),
        Signal::TERM,
    )
    .unwrap();
    let start = Instant::now();
    loop {
        if let Some(status) = controller.0.try_wait().unwrap() {
            assert!(!status.success());
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(3));
        thread::sleep(Duration::from_millis(10));
    }
    let r = outcome(&dir, &json!(["interrupt"]), false);
    assert!(r["error"].as_str().unwrap().contains("SIGTERM"));
}

#[test]
fn ownership() {
    let faults = [
        "discovery",
        "exited",
        "exiting",
        "descendant",
        "denied",
        "reused",
        "recorder",
        "foreign",
        "expired",
    ];
    let args = faults.map(|fault| {
        json!([
            fault,
            if matches!(fault, "discovery" | "exiting" | "reused") {
                1.
            } else {
                0.05
            }
        ])
    });
    let rows = memory::batch(
        r#"
import sys,subprocess,json
from unittest.mock import Mock,patch
from types import SimpleNamespace
sys.path.insert(0,'scripts')
import profile_native_ar as m
target='/engine --registry /unique/registry.json bridge /model --context-length 4096'
for fault,deadline in json.load(sys.stdin):
    alive=fault in ('discovery','exiting','denied')
    waits=[]
    times=[]
    def wait(*,timeout):
        global alive
        waits.append(timeout)
        if fault=='denied': raise subprocess.TimeoutExpired('child',timeout)
        alive=False
        return 0
    child=SimpleNamespace(pid=123,poll=lambda:None if alive else 0,wait=wait)
    def snapshot(*,timeout):
        times.append(timeout)
        if fault=='discovery': raise OSError('ps unavailable')
        if fault=='reused': return {456:(1,456,target if len(times)==1 else '/unrelated witness')}
        if fault=='recorder': return {123:(1,123,'/unrelated witness')}
        if fault=='foreign': return {456:(1,456,target.replace('/engine','/different'))}
        if fault=='descendant': return {456:(1,456,target)}
        if fault=='denied': return {123:(1,123,target)}
        return {}
    now=0.
    def sleep(delta):
        global now
        now+=delta
    clock=SimpleNamespace(monotonic=Mock(return_value=0.,side_effect=[0.,0.,0.,0.,0.,deadline] if fault=='expired' else lambda:now),sleep=sleep)
    deny=PermissionError(1,'denied')
    with patch.object(m,'time',clock),patch.object(m,'process_rows',snapshot),patch.object(m.os,'kill',side_effect=deny) as kill,patch.object(m.os,'killpg',side_effect=deny if fault in ('exiting','denied') else None) as group:
        try: result=m.cleanup(child,target,deadline)
        except (RuntimeError,OSError) as e: result=type(e).__name__
    print(json.dumps([result,alive,waits,times,kill.call_args_list,group.call_args_list]))
"#,
        &args,
    );
    for ((fault, case), r) in faults.into_iter().zip(&args).zip(rows) {
        let (waits, times) = (r[2].as_array().unwrap(), r[3].as_array().unwrap());
        let limit = case[1].as_f64().unwrap();
        for t in waits.iter().chain(times) {
            let n = t.as_f64().unwrap();
            assert!(n > 0. && n <= limit);
        }
        assert_eq!(waits.len(), 2);
        assert_eq!(r[1], fault == "denied");
        assert_eq!(
            r[0],
            match fault {
                "discovery" => json!("OSError"),
                "expired" => json!("TimeoutError"),
                "descendant" | "denied" => json!("RuntimeError"),
                "recorder" | "foreign" => json!(false),
                _ => json!(true),
            },
            "{fault} {r}"
        );
        if matches!(fault, "exiting" | "discovery") {
            assert_eq!(r[5], json!([[[123, 15], {}]]));
        } else if fault != "denied" {
            assert_eq!(r[5], json!([]));
        }
        if matches!(fault, "descendant" | "denied") {
            assert_eq!(r[4].as_array().unwrap().len(), 2);
        } else {
            assert_eq!(r[4], json!([]));
        }
        if fault == "exited" {
            assert!(times.len() >= 3);
        }
    }
}

#[test]
fn strict() {
    let bad = [
        json!(0),
        json!(31),
        json!(33),
        json!(127),
        json!(129),
        json!(true),
        json!(128.),
        json!("128"),
        Value::Null,
    ];
    rejected(
        &calls(
            "profile_native_ar",
            "token_budget",
            &bad.map(|v| json!([v])),
        ),
        "ValueError",
    );
    let texts = [
        r#"{"a":1,"a":2}"#,
        r#"{"x":NaN}"#,
        r#"{"x":1e999}"#,
        r#"{"x":Infinity}"#,
    ];
    rejected(
        &calls("profile_native_ar", "strict", &texts.map(|s| json!([s]))),
        "ValueError",
    );
    let rows = memory::batch(
        r#"
import sys,os,json
sys.path.insert(0,'scripts')
import profile_native_ar as m
os.environ.update(MLXL3_NATIVE_DEVICE_GREEDY='1',DYLD_INSERT_LIBRARIES='bad')
env=m.environment()
for n,warmup in json.load(sys.stdin):
    try: requests=m.requests(n,warmup=warmup)
    except ValueError: print('null')
    else: print(json.dumps([requests,[env[k] for k in m.ACCEPTED],[env[k] for k in m.EXPERIMENTS],'DYLD_INSERT_LIBRARIES' in env]))
"#,
        &[
            json!([32, true]),
            json!([128, true]),
            json!([128, false]),
            json!([128, 0]),
            json!([128, 1]),
            json!([128, "false"]),
            json!([128, null]),
            json!([128, []]),
            json!([128, {}]),
        ],
    );
    for (i, row) in rows[..3].iter().enumerate() {
        let requests = row[0].as_array().unwrap();
        assert_eq!(requests.len(), if i == 2 { 2 } else { 3 });
        assert_eq!(requests[0]["max_tokens"], if i == 0 { 32 } else { 128 });
        if i != 2 {
            assert_eq!(requests[0]["request_id"], "native-ar-warmup");
        }
        assert_eq!(
            requests[requests.len() - 2]["request_id"],
            "native-ar-measured"
        );
        assert_eq!(row[1], json!(vec!["1"; 13]));
        let experiments = row[2].as_array().unwrap();
        assert!(!experiments.is_empty() && experiments.iter().all(|v| v == "0"));
        assert_eq!(row[3], false);
    }
    assert!(rows[3..].iter().all(Value::is_null));
}
