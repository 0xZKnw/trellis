use super::*;
use sha2::{Digest, Sha256};
use std::process::Child;

const SOURCE: &str = "docs/measurements/decode-profile-20261031/capture.py";
const PHASES: [&str; 6] = [
    "warmup",
    "control_before",
    "trace_1",
    "trace_2",
    "trace_3",
    "control_after",
];

fn data() -> Value {
    let mut events =
        vec![json!({"name":"decode","parent":null,"start_ns":0,"end_ns":1000,"data":null})];
    for i in 0..48 {
        let start = 10 * i;
        let parent = events.len();
        events.push(json!({"name":format!("layer_{i}"),"parent":0,"start_ns":start,"end_ns":start+9,"data":null}));
        events.push(json!({"name":"moe_forward_rows","parent":parent,"start_ns":start+1,"end_ns":start+8,
            "data":{"rows":1,"capacity":53,"ids":(0..10).collect::<Vec<_>>(),"slots_hit":(0..10).map(|id|(id,true)).collect::<Vec<_>>(),"hot_rows":10,"cold_rows":0}}));
    }
    let vm = "Mach Virtual Memory Statistics: (page size of 16384 bytes)\nCompressions: 7.\nDecompressions: 7.\nSwapins: 7.\nSwapouts: 7.\nPages occupied by compressor: 7.";
    let snap = json!({"memory":{"process_footprint_bytes":12_000_000_000u64,"process_lifetime_peak_bytes":12_000_000_000u64},"vm_stat":vm});
    let tokens: Vec<_> = (0..128u32).collect();
    let hash = tokens
        .iter()
        .flat_map(|t| t.to_le_bytes())
        .fold(0xcbf29ce484222325u64, |h, x| {
            (h ^ u64::from(x)).wrapping_mul(0x100000001b3)
        });
    let steps: Vec<_> = (1..128)
        .map(|i| json!({"step":i,"token":i,"seconds":0.01,"target_rows":1}))
        .collect();
    let summaries=PHASES.map(|phase|{
        let traced=phase.starts_with("trace_");
        let count=if traced{events.len()}else{0};
        json!({"phase":phase,"traced":traced,"test_stage_retention":phase=="warmup","test_stage_count":usize::from(phase=="warmup"),
            "prefill_event_count":count,"decode_event_count":count,"full_logits_target_head_states_byte_exact":true,"logit_count":248320,
            "tokens":tokens,"token_hash":format!("{hash:016x}"),"text":"known prefix","steps":steps,"prefill_seconds":1.,"decode_seconds":2.,"diagnostic_tps":63.5,
            "before_counts":vec![[0,0,0];48],"prefill_counts":vec![[10,0,0];48],"after_counts":vec![[20,0,0];48],
            "before":snap,"prefill_boundary":snap,"after":snap,"mtp":false,"dflash":false,"full_draft_states_byte_exact":null,
            "dflash_stats":null,"dflash_profile":null,"prompt":"MAIN","fenced":false})
    });
    json!({"events":events,"summaries":summaries})
}

fn save(dir: &Path, name: &str, v: Value) -> String {
    let bytes = serde_json::to_vec(&v).unwrap();
    fs::write(dir.join(name), &bytes).unwrap();
    format!("{:x}", Sha256::digest(bytes))
}

// Only replace external equipment, the VM sampler and explicitly injected
// faults. The controller still owns the two sessions and writes its receipt.
const CONTROL: &str = r#"
import sys,signal,json,runpy,subprocess
from pathlib import Path
source,folder,fault=sys.argv[1:]
root=Path(folder)
if fault=='int_int':
    # Background launchers may inherit SIG_IGN. Exercise the interactive
    # Python handler explicitly, including its restoration after cleanup.
    signal.signal(signal.SIGINT,signal.default_int_handler)
api=runpy.run_path(source)
run=api['run']
ns=run.__globals__
if fault in ('term','term_int'):
    # selectors catches InterruptedError inside select(). Deliver SIGTERM at
    # a known boundary after attach, outside the platform wait.
    import time
    selector=ns['selectors'].DefaultSelector()
    select=selector.select
    def between_waits(*args,**kwargs):
        if (root/'plan-capture-1.ready').exists():
            (root/'between').touch()
            time.sleep(2)
        return select(*args,**kwargs)
    selector.select=between_waits
    ns['selectors'].DefaultSelector=lambda:selector
observed={'visits':[],'exits':[],'attempts':[],'join':ns['TRACER_JOIN_SECONDS']}
def guard(record,baseline,minimum,pids,admission=False):
    if fault=='guard' and len(pids)==2: raise RuntimeError('injected VM guard failure')
ns.update(guard=guard,tracer_command=lambda kind,pid,out,options:[str(root/'tracer'),str(out)])
if fault in ('fast','slow','ignore_all'):
    ns['TRACER_JOIN_SECONDS']={'fast':0.1,'slow':0.8,'ignore_all':0.2}[fault]
original=ns['PROFILE']['validate_summary']
def check(*args):
    observed['visits'].append(args[0]['phase'])
    return original(*args)
ns['PROFILE']['validate_summary']=check
if fault=='interrupt':
    def interrupt(marker,index,*args):
        if index==2: raise KeyboardInterrupt
        return api['validate_phase'](marker,index,*args)
    ns['validate_phase']=interrupt
if fault in ('identity','custom'):
    def custom(*args): raise RuntimeError('unexpected signal')
    for s in (signal.SIGINT,signal.SIGTERM): signal.signal(s,custom)
stop=ns['STOP']
owned=[]
def stopped(child):
    if fault.startswith('denied'):
        original_wait=child.wait
        owned.append((child,original_wait))
        def wait(timeout):
            observed['attempts'].append([child.pid,timeout])
            if fault=='denied_timeout': raise subprocess.TimeoutExpired(child.args,timeout)
            if fault=='denied_error': raise OSError('injected join failure')
            return original_wait(timeout=timeout)
        child.wait=wait
        if fault=='denied': child.terminate()
        raise PermissionError(1,'injected exit-time EPERM')
    stop(child)
    observed['exits'].append(child.returncode)
ns['STOP']=stopped
def handlers(): return tuple(signal.getsignal(s) for s in (signal.SIGTERM,signal.SIGINT))
before=handlers()
try: run(root/'plan.json',root/'anchor.json',root/'identity.json')
except BaseException as e:
    observed['error']=[type(e).__name__,str(e)]
    raise
finally:
    observed['restored']=before==handlers()
    for child,wait in owned:
        child.wait=wait
        stop(child)
    (root/'observed.json').write_text(json.dumps(observed))
"#;

struct Trial {
    tmp: tempfile::TempDir,
    plan: Value,
    data: Value,
    options: Value,
}
impl Trial {
    fn new(kind: &str, native: &str, tracer: &str) -> Self {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        fixture(dir, "native", "decode", native);
        fixture(dir, "tracer", "tracer", tracer);
        let data = data();
        let golden = save(
            dir,
            "golden.json",
            json!({"cache_context":"known prefix","token_hash":data["summaries"][0]["token_hash"]}),
        );
        let fine = kind == "cpu";
        let options = json!({"Time Profiler":{"contextSwitchSampling":fine,"highFrequencySampling":fine,"recordKernelStacks":fine,"recordWaitingThreads":false}});
        let plan = json!({"command":[dir.join("native"),"qwen4::profile::flash_detailed_profile_preserves_full_outputs_and_states","--exact","--ignored","--nocapture","--test-threads=1"],
            "env":{"MLXL3_PROFILE_OUTPUT":dir.join("profile"),"MLXL3_FLASH_PROFILE_PROMPT":"MAIN","MLXL3_FLASH_PROFILE_MTP":"0","CAPTURE_TMP":dir,
                "MLXL3_ALLOCATOR_CACHE_MIB":"64","MLXL3_PROFILE_KIND":"natural","MLXL3_SSD_GPU_HOT":"1","MLXL3_SSD_GPU_HOT_WIDE":"1",
                "MLXL3_FLASH_MULTI_TOKEN":"1","MLXL3_SSD_UNIQUE_COHORT":"1","MLXL3_SSD_OVERLAP":"1","MLXL3_SSD_SHARED_EXL3":"0",
                "MLXL3_SSD_CACHE_POLICY":"auto","MLX_MAX_OPS_PER_BUFFER":"40","MLX_MAX_MB_PER_BUFFER":"40","MLXL3_SSD_CACHE_GIB":"3",
                "MLXL3_SSD_READERS":"4","MLXL3_SSD_DYNAMIC_READERS":"0","MLXL3_SSD_WEIGHTED_EPILOGUE":"0","MLXL3_FLASH_GDN_EPILOGUE":"0",
                "MLXL3_FLASH_SWIGLU_DOWN":"0","MLXL3_SSD_LOOKAHEAD_DEPTH":"0"},
            "profile_directory":dir.join("profile"),"golden":dir.join("golden.json"),"golden_sha256":golden,"mode":"AR","prompt":"MAIN",
            "captures":[kind],"recording_options":dir.join("options.json"),"require_quiet":true,"minimum_available_bytes":10_500_000_000u64,
            "timeout_seconds":8,"silence_seconds":2});
        save(
            dir,
            "anchor.json",
            json!({"vm_bytes":{"Swapins":0,"Swapouts":0}}),
        );
        Self {
            tmp,
            plan,
            data,
            options,
        }
    }
    fn basic() -> Self {
        Self::new("combined", "ok", "ok")
    }
    fn prepare(&mut self, fault: &str) -> Command {
        let dir = self.tmp.path();
        let binary = dir.join("native");
        let hash = if fault == "identity" {
            "0".repeat(64)
        } else {
            format!("{:x}", Sha256::digest(fs::read(&binary).unwrap()))
        };
        save(
            dir,
            "identity.json",
            json!({"sources":{},"binaries":{"native":{"path":binary,"sha256":hash}}}),
        );
        self.plan["recording_options_sha256"] =
            json!(save(dir, "options.json", self.options.take()));
        save(dir, "plan.json", self.plan.take());
        save(dir, "fixture.json", self.data.take());
        let mut cmd = python();
        cmd.args(["-c", CONTROL, SOURCE]).arg(dir).arg(fault);
        cmd
    }
    fn check(&self, ok: bool, fault: &str) -> (Value, Value) {
        let dir = self.tmp.path();
        let observed = report(&dir.join("observed.json"));
        assert_eq!(observed["restored"], true);
        let r = report(&dir.join("plan-result.json"));
        assert_eq!(r["parity"], ok, "{fault} {observed}");
        assert_eq!(
            r["status"],
            if ok {
                "native_validated_captures_pending_inspection"
            } else {
                "failed_or_interrupted"
            }
        );
        let reaped = !fault.starts_with("denied_");
        let captures = r["captures"].as_array().unwrap();
        if r.get("target_pid").is_some() {
            assert_eq!(r["target_reaped"].as_bool().unwrap_or(false), reaped);
            gone(&r["target_pid"]);
        }
        for c in captures {
            assert_eq!(c["reaped"], reaped);
            gone(&c["pid"]);
            assert_eq!(c["command"][0], json!(dir.join("tracer")));
        }
        if ok {
            let names: Vec<_> = r["phases"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| p["phase"].as_str().unwrap())
                .collect();
            assert_eq!(names, PHASES);
            assert_eq!(captures.len(), 1);
            assert_eq!(captures[0]["exit"], 0);
            assert!(
                r["trace_coverage"]
                    .as_str()
                    .unwrap()
                    .starts_with("pending_")
            );
            assert!(dir.join("profile/analysis.json").is_file());
            assert_eq!(r["target_reaped"], true);
        }
        (r, observed)
    }
    fn invoke(mut self, fault: &str, errors: &[&str], reason: &str) -> (Value, Value) {
        let mut cmd = self.prepare(fault);
        let out = run(&mut cmd, 18);
        let ok = errors.is_empty();
        assert_eq!(out.status.success(), ok, "{fault}: {out:?}");
        let (r, observed) = self.check(ok, fault);
        if !ok {
            let e = &observed["error"];
            assert!(
                errors.contains(&e[0].as_str().unwrap()) && e[1].as_str().unwrap().contains(reason),
                "{fault}: {e}"
            );
        } else if fault == "ok" {
            let path = self.tmp.path().join("plan-result.json");
            let original = fs::read(&path).unwrap();
            let out = run(&mut cmd, 8);
            assert!(!out.status.success() && out.stderr.contains("FileExistsError"));
            assert_eq!(fs::read(path).unwrap(), original);
        }
        (r, observed)
    }
}

fn pid(v: &Value) -> Pid {
    Pid::from_raw(i32::try_from(v.as_i64().unwrap()).unwrap()).unwrap()
}
fn gone(v: &Value) {
    let start = Instant::now();
    while test_kill_process_group(pid(v)) != Err(rustix::io::Errno::SRCH) {
        assert!(
            start.elapsed() < Duration::from_millis(200),
            "group {v} survived"
        );
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(test_kill_process(pid(v)), Err(rustix::io::Errno::SRCH));
}
impl Drop for Trial {
    fn drop(&mut self) {
        // The controller starts both children in new sessions. Also clean them
        // on a failed assertion or an outer watchdog timeout.
        for name in ["native.pids", "tracer.pids"] {
            if let Ok(pids) = fs::read_to_string(self.tmp.path().join(name)) {
                for id in pids
                    .lines()
                    .filter_map(|line| line.parse().ok())
                    .filter_map(Pid::from_raw)
                {
                    if test_kill_process_group(id).is_ok() {
                        let _ = kill_process_group(id, Signal::KILL);
                    }
                }
            }
        }
    }
}

#[test]
fn complete() {
    for kind in ["cpu", "combined"] {
        Trial::new(kind, "ok", "ok").invoke("ok", &[], "");
    }
    Trial::basic().invoke("custom", &[], "");
    Trial::new("combined", "ok", "startup_delay").invoke("delay", &[], "");
}

#[test]
fn target_failures() {
    for fault in [
        "silence",
        "native_exit",
        "missing_phase",
        "missing_started",
        "missing_final",
        "missing_file",
        "bad_marker",
        "duplicate",
        "missing_complete",
        "zero_tests",
        "late_exit",
        "hanging_target",
    ] {
        let mut t = Trial::new("combined", fault, "ok");
        if matches!(fault, "silence" | "hanging_target") {
            t.plan["silence_seconds"] = json!(0.35);
        }
        let (r, _) = t.invoke(
            fault,
            &[
                "AssertionError",
                "FileNotFoundError",
                "ValueError",
                "JSONDecodeError",
            ],
            "",
        );
        assert_eq!(r["target_reaped"], true);
    }
}

#[test]
fn summary() {
    for (key, value) in [
        ("token_hash", json!("0".repeat(16))),
        ("logit_count", json!(0)),
        ("decode_seconds", json!("__NAN__")),
        ("mtp", json!(true)),
        ("tokens", json!(248320)),
        ("decode_event_count", json!(1)),
        ("fenced", json!(true)),
    ] {
        let mut t = Trial::basic();
        let s = &mut t.data["summaries"][1];
        if key == "tokens" {
            s[key][0] = value;
        } else {
            s[key] = value;
        }
        let (r, _) = t.invoke(key, &["AssertionError", "ValueError"], "");
        assert_eq!(r["captures"], json!([]));
    }
}

#[test]
fn retention() {
    for i in 0..=1 {
        let warm = i == 0;
        let n = usize::from(warm);
        for (field, v) in [
            ("retention", None),
            ("count", None),
            ("retention", Some(json!(n))),
            ("retention", Some(Value::Null)),
            (
                "retention",
                Some(json!(if warm { "True" } else { "False" })),
            ),
            ("count", Some(json!(warm))),
            ("count", Some(json!(n as f64))),
            ("count", Some(json!(n.to_string()))),
            ("count", Some(Value::Null)),
            ("count", Some(json!(-1))),
            ("retention", Some(json!(!warm))),
            ("count", Some(json!(1 - n))),
        ] {
            let mut t = Trial::basic();
            let key = format!("test_stage_{field}");
            let s = t.data["summaries"][i].as_object_mut().unwrap();
            if let Some(value) = v {
                s.insert(key, value);
            } else {
                s.remove(&key).unwrap();
            }
            let (r, observed) = t.invoke(field, &["AssertionError", "KeyError"], "");
            assert_eq!(observed["visits"], json!(PHASES[..i]));
            assert_eq!(r["captures"], json!([]));
        }
    }
    for i in 2..6 {
        let mut t = Trial::basic();
        t.data["summaries"][i]["test_stage_count"] = json!(1);
        t.invoke("residual", &["AssertionError"], "retention count");
    }
}

#[test]
fn preflight() {
    for kind in ["cpu", "combined"] {
        for key in [
            "contextSwitchSampling",
            "highFrequencySampling",
            "recordKernelStacks",
            "recordWaitingThreads",
            "missing",
            "extra",
            "integer",
            "outer",
        ] {
            let mut t = Trial::new(kind, "ok", "ok");
            let values = &mut t.options["Time Profiler"];
            match key {
                "missing" => {
                    values
                        .as_object_mut()
                        .unwrap()
                        .remove("recordKernelStacks")
                        .unwrap();
                }
                "extra" => values[key] = json!(false),
                "integer" => values["highFrequencySampling"] = json!(usize::from(kind == "cpu")),
                "outer" => t.options[key] = json!({}),
                _ => values[key] = json!(!values[key].as_bool().unwrap()),
            }
            let (r, _) = t.invoke(key, &["AssertionError"], "recording options");
            assert!(r.get("target_pid").is_none());
        }
    }
    for (fault, reason) in [
        ("identity", "binary identity"),
        ("minimum", ""),
        ("two", "one capture per process"),
    ] {
        let mut t = Trial::basic();
        if fault == "minimum" {
            t.plan["minimum_available_bytes"] = json!(10_499_999_999u64);
        }
        if fault == "two" {
            t.plan["captures"] = json!(["combined", "cpu"]);
        }
        let (r, _) = t.invoke(fault, &["AssertionError"], reason);
        assert!(r.get("target_pid").is_none());
    }
}

#[test]
fn attach() {
    for fault in ["early", "empty", "exit"] {
        Trial::new("combined", "ok", fault).invoke(fault, &["AssertionError"], "");
    }
    Trial::basic().invoke("interrupt", &["KeyboardInterrupt"], "");
    Trial::new("combined", "ok", "delayed").invoke("guard", &["RuntimeError"], "VM guard failure");
    let mut t = Trial::new("combined", "hanging_target", "ok");
    t.plan["timeout_seconds"] = json!(0.5);
    t.invoke("timeout", &["AssertionError"], "target timeout");
    for fault in ["fast", "slow"] {
        let (errors, msg): (&[&str], _) = if fault == "slow" {
            (&[], "")
        } else {
            (&["AssertionError"], "tracer join timeout")
        };
        let (_, v) = Trial::new("cpu", "ok", "delayed").invoke(fault, errors, msg);
        assert_eq!(v["join"], 60);
    }
}

#[test]
fn ignored_signals() {
    let (_, observed) = Trial::new("combined", "ok", "ignore_all").invoke(
        "ignore_all",
        &["AssertionError"],
        "tracer join timeout",
    );
    assert_eq!(observed["exits"][0], -9);
}

#[test]
fn permissions() {
    for fault in ["denied", "denied_timeout", "denied_error"] {
        let mut t = Trial::basic();
        t.data["summaries"][2]["logit_count"] = json!(0);
        let (error, reason) = if fault == "denied" {
            ("AssertionError", "")
        } else {
            ("RuntimeError", "process cleanup failed")
        };
        let (r, v) = t.invoke(fault, &[error], reason);
        assert_eq!(
            v["attempts"],
            json!([[r["captures"][0]["pid"], 5], [r["target_pid"], 5]])
        );
        if fault == "denied" {
            assert!(r.get("cleanup_errors").is_none());
        } else {
            assert_eq!(r["cleanup_errors"].as_array().unwrap().len(), 2);
        }
    }
}

struct Controller(Child);
impl Drop for Controller {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn signal_case(fault: &str) {
    let joining = fault == "term_join";
    let twice = matches!(fault, "int_int" | "term_int");
    let mut t = Trial::new(
        "combined",
        if joining { "ok" } else { "hanging_target" },
        if joining {
            "hang"
        } else if twice {
            "ignore_term"
        } else {
            "ok"
        },
    );
    let mut cmd = t.prepare(fault);
    let dir = t.tmp.path();
    let mut child = Controller(
        cmd.process_group(0)
            .stderr(fs::File::create(dir.join("controller.log")).unwrap())
            .spawn()
            .unwrap(),
    );
    let signal = |child: &Child, sig| {
        rustix::process::kill_process(Pid::from_raw(child.id() as i32).unwrap(), sig).unwrap()
    };
    let start = Instant::now();
    loop {
        let receipt = fs::read(dir.join("plan-result.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
        if let Some(r) = receipt
            && r["captures"][0]["pid"].is_number()
            && dir.join("plan-capture-1.ready").exists()
            && (!matches!(fault, "term" | "term_int") || dir.join("between").exists())
            && (!joining || dir.join("plan-capture-1.stopping").exists())
        {
            for v in [&r["target_pid"], &r["captures"][0]["pid"]] {
                test_kill_process_group(pid(v)).unwrap();
            }
            break;
        }
        assert!(child.0.try_wait().unwrap().is_none() && start.elapsed() < Duration::from_secs(5));
        thread::sleep(Duration::from_millis(5));
    }
    signal(
        &child.0,
        if fault == "int_int" {
            Signal::INT
        } else {
            Signal::TERM
        },
    );
    if twice {
        let start = Instant::now();
        while !dir.join("plan-capture-1.terminating").exists() {
            assert!(
                child.0.try_wait().unwrap().is_none() && start.elapsed() < Duration::from_secs(3)
            );
            thread::sleep(Duration::from_millis(5));
        }
        signal(&child.0, Signal::INT);
    }
    let start = Instant::now();
    loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            assert!(!status.success());
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(8));
        thread::sleep(Duration::from_millis(10));
    }
    let (_, obs) = t.check(false, fault);
    assert_eq!(
        obs["error"][0],
        if fault == "int_int" {
            "KeyboardInterrupt"
        } else {
            "InterruptedError"
        },
        "{fault} {obs}"
    );
}
#[test]
fn terminate() {
    signal_case("term");
    signal_case("term_join");
}
#[test]
fn double_interrupt() {
    signal_case("int_int");
}
#[test]
fn terminate_interrupt() {
    signal_case("term_int");
}

#[test]
fn instruments() {
    for (i, r) in calls(
        SOURCE,
        "tracer_command",
        &[
            json!(["combined", 123, "/fresh.trace", "/options.json"]),
            json!(["cpu", 123, "/fresh.trace", "/options.json"]),
        ],
    )
    .iter()
    .enumerate()
    {
        let cmd = r["ok"].as_array().unwrap();
        assert_eq!(
            &cmd[cmd.len() - 4..],
            ["--window", "8s", "--time-limit", "45s"]
        );
        assert_eq!(
            cmd.iter().filter(|v| *v == "--instrument").count(),
            if i == 0 { 3 } else { 0 }
        );
        for (key, v) in [
            ("--attach", "123"),
            ("--recording-options", "/options.json"),
        ] {
            assert_eq!(cmd[cmd.iter().position(|x| x == key).unwrap() + 1], v);
        }
    }
}

#[test]
fn rss() {
    let cases = [
        ("Z 0\n", 0, "", Some(0)),
        ("Z+ 0\n", 0, "", Some(0)),
        ("?Es 0\n", 0, "", Some(0)),
        ("E 0\n", 0, "", Some(0)),
        ("?Es 1\n", 0, "", Some(0)),
        ("?Es -1\n", 0, "", None),
        ("", 1, "", Some(0)),
        ("", 0, "", Some(0)),
        ("S 1\n", 0, "", Some(1024)),
        ("R 10485760\n", 0, "", Some(10u64 << 30)),
        ("R 0\n", 0, "", None),
        ("S 0\n", 0, "", None),
        ("?s 0\n", 0, "", None),
        ("S 10485761\n", 0, "", None),
        ("S -1\n", 0, "", None),
        ("S 1\nR 2\n", 0, "", None),
        ("", 1, "denied", None),
        ("", 2, "", None),
        ("S 1\n", 1, "", None),
    ];
    let mut args: Vec<_> = cases
        .iter()
        .map(|(raw, code, error, _)| json!([SOURCE, raw, code, error, 0]))
        .collect();
    args.push(json!([SOURCE, "", 0, "", 16384]));
    let rows = memory::batch(
        r#"
import sys,runpy,subprocess,json
from unittest.mock import Mock,patch
for source,raw,code,error,swap in json.load(sys.stdin):
    guard=runpy.run_path(source)['guard']
    vm={'Swapins':0,'Swapouts':swap,'Pages free':11000000000,'File-backed pages':0}
    guard.__globals__.update(PARSE_VM=lambda _:vm,QUIET=lambda *args:None)
    sample=Mock(return_value=subprocess.CompletedProcess([],code,raw,error))
    record={}
    with patch.object(subprocess,'check_output',return_value="Now drawing from 'AC Power'\n"),patch.object(subprocess,'run',sample):
        try: guard(record,{'Swapins':0,'Swapouts':0},10500000000,[123],True)
        except AssertionError as e: failure=str(e)
        else: failure=None
    print(json.dumps([failure,record,sample.call_args_list]))
"#,
        &args,
    );
    for ((_, _, _, expected), row) in cases.iter().zip(&rows) {
        assert_eq!(
            row[2],
            json!([[[["ps","-o","stat=,rss=","-p","123"]],{"text":true,"capture_output":true,"timeout":5,"check":false}]])
        );
        assert_eq!(row[0].is_null(), expected.is_some());
        if let Some(bytes) = expected {
            assert_eq!(row[1]["last_owned_process_rss_samples"][0]["pid"], 123);
            assert_eq!(
                row[1]["maximum_sampled_process_rss_bytes"]
                    .as_u64()
                    .unwrap_or(0),
                *bytes
            );
        }
    }
    let last = rows.last().unwrap();
    assert_eq!(last[0], "Swapouts");
    assert_eq!(last[1]["maximum_live_swapouts_bytes"], 16384);
}
