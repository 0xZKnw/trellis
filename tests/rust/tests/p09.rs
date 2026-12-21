use super::*;
use crate::memory::batch;
const DIR: &str = "docs/measurements/decode-profile-p09-20261101";

fn anchor(out: u64, input: u64) -> Value {
    json!({"campaign":"DECODE-PROFILE-09","vm_bytes":{"Swapouts":out,"Swapins":input}})
}

#[test]
fn counters() {
    let tmp = tempdir().unwrap();
    let mut args = Vec::new();
    for fault in ["ok", "campaign", "bool", "negative", "missing", "path"] {
        let mut data = anchor(10, 20);
        match fault {
            "campaign" => data["campaign"] = json!("old"),
            "bool" => data["vm_bytes"]["Swapouts"] = json!(true),
            "negative" => data["vm_bytes"]["Swapins"] = json!(-1),
            "missing" => {
                data["vm_bytes"].as_object_mut().unwrap().remove("Swapins");
            }
            _ => (),
        }
        let path = tmp.path().join(fault);
        fs::write(&path, data.to_string()).unwrap();
        args.push(json!([
            path,
            if fault == "path" {
                tmp.path().join("other")
            } else {
                path
            }
        ]));
    }
    let rows = batch(
        r#"
import runpy,sys,json
from pathlib import Path
fn=runpy.run_path('docs/measurements/decode-profile-p09-20261101/run.py')['load_baseline']
for anchor,path in json.load(sys.stdin):
    fn.__globals__['ANCHOR']=Path(anchor)
    try: print(json.dumps(fn(Path(path))))
    except (AssertionError,KeyError) as e: print(json.dumps(type(e).__name__))
"#,
        &args,
    );
    assert_eq!(rows[0], anchor(10, 20)["vm_bytes"]);
    for (i, r) in rows.iter().enumerate().skip(1) {
        assert_eq!(r, if i == 4 { "KeyError" } else { "AssertionError" });
    }
    let mut args = Vec::new();
    for capture in [false, true] {
        for (out, input) in [
            (196608, 0),
            (32 << 20, 256 << 20),
            ((32 << 20) + 1, 0),
            (-1, 0),
            (0, -1),
            (0, (256 << 20) + 1),
        ] {
            args.push(json!([capture,{"Swapouts":out+10,"Swapins":input+20}]));
        }
    }
    let rows = batch(
        r#"
import runpy,sys,json
api=runpy.run_path('docs/measurements/decode-profile-p09-20261101/run.py')
for capture,counters in json.load(sys.stdin):
    guard=api['CAPTURE']['guard'] if capture else api['CORE']['check_vm']
    ns=guard.__globals__
    ns['MAXIMUM_NEW_SWAPOUT_BYTES']=api['MAXIMUM_NEW_SWAPOUT_BYTES']
    baseline={'Swapouts':10,'Swapins':20}
    try:
        if capture:
            ns['subprocess'].check_output=lambda *a,**kw:"Now drawing from 'AC Power'"
            ns['QUIET']=lambda *args:None
            ns['PARSE_VM']=lambda raw:counters
            guard({},baseline,10500000000,[])
        else: guard(counters,baseline)
    except AssertionError: print('false')
    else: print('true')
"#,
        &args,
    );
    for (i, r) in rows.iter().enumerate() {
        assert_eq!(r, i % 6 < 2, "{}", args[i]);
    }
}

#[test]
fn frozen_sources() {
    let tmp = tempdir().unwrap();
    let mut args = Vec::new();
    let original = root().join(DIR).join("run.py");
    for capture in [false, true] {
        for missing in ["original_run", "none", "anchor", "entry", "original"] {
            let restart = missing != "original_run";
            let dir = tmp
                .path()
                .canonicalize()
                .unwrap()
                .join(args.len().to_string());
            fs::create_dir(&dir).unwrap();
            let entry = if restart {
                original.with_file_name("run-mtp-head.py")
            } else {
                original.clone()
            };
            let path = dir.join(if restart {
                "anchor-mtp-head.json"
            } else {
                "anchor.json"
            });
            let data = if restart {
                anchor(99, 77)
            } else {
                anchor(10, 20)
            };
            fs::write(&path, data.to_string()).unwrap();
            let mut sources = json!({});
            for (name, file) in [
                ("entry", &entry),
                ("original", &original),
                ("anchor", &path),
            ] {
                if missing != name {
                    sources[file.to_str().unwrap()] = json!("frozen");
                }
            }
            let identity = dir.join("identity.json");
            let plan = dir.join("plan.json");
            fs::write(&identity, json!({"sources":sources}).to_string()).unwrap();
            fs::write(&plan, if capture { "{}" } else { "[]" }).unwrap();
            args.push(json!([entry, plan, path, identity, capture]));
        }
    }
    let rows = batch(
        r#"
import json,sys,runpy
from pathlib import Path
for entry,plan,anchor,identity,capture in json.load(sys.stdin):
    runner=runpy.run_path(entry)
    runner['run'].__globals__['ANCHOR']=Path(anchor)
    api=runner.get('API',runner)
    records=[]
    def dispatch(*args):
        records.append([args,guard.__globals__['MAXIMUM_NEW_SWAPOUT_BYTES'],api['load_baseline'](Path(anchor))])
        return 'dispatched'
    for key in ['CAPTURE','CORE']: api[key]['run']=None
    controller=api['CAPTURE' if capture else 'CORE']
    guard=controller['guard' if capture else 'check_vm']
    guard.__globals__['MAXIMUM_NEW_SWAPOUT_BYTES']=0
    controller['run']=dispatch
    try: result=runner['run'](Path(plan),Path(identity))
    except AssertionError: result='rejected'
    print(json.dumps([result,records],default=str))
"#,
        &args,
    );
    for (i, row) in rows.iter().enumerate() {
        let a = &args[i];
        if i % 5 < 2 {
            let data = if i % 5 == 1 {
                anchor(99, 77)
            } else {
                anchor(10, 20)
            };
            assert_eq!(
                row,
                &json!([
                    "dispatched",
                    [[[a[1], a[2], a[3]], 32 << 20, data["vm_bytes"]]]
                ])
            );
            assert_eq!(report(Path::new(a[2].as_str().unwrap())), data);
        } else {
            assert_eq!(row, &json!(["rejected", []]));
        }
    }
}

// Only literal schema names, integer columns and fixed frame names occur here.
fn table(dir: &Path, name: &str, columns: &str, rows: &[Value]) {
    let mut xml = String::from("<trace-query-result><schema>");
    for key in columns.split_whitespace() {
        xml += &format!("<col><mnemonic>{key}</mnemonic></col>");
    }
    xml += "</schema>";
    for row in rows {
        xml += "<row>";
        assert_eq!(
            columns.split_whitespace().count(),
            row.as_array().unwrap().len()
        );
        for (key, value) in columns.split_whitespace().zip(row.as_array().unwrap()) {
            xml += &match key {
                "process" => format!("<process><pid>{value}</pid></process>"),
                "thread" => format!(
                    "<thread fmt=\"qwen4::profile::flash_detailed\"><tid>{value}</tid><process><pid>7</pid></process></thread>"
                ),
                "stack" => {
                    let mut frames = String::from("<stack>");
                    for frame in value.as_array().unwrap() {
                        frames += &format!("<frame name={frame}/>");
                    }
                    frames + "</stack>"
                }
                _ => format!(
                    "<{key}>{}</{key}>",
                    value
                        .as_str()
                        .map_or_else(|| value.to_string(), str::to_owned)
                ),
            };
        }
        xml += "</row>";
    }
    fs::write(
        dir.join(format!("{name}.xml")),
        xml + "</trace-query-result>",
    )
    .unwrap();
}

#[test]
fn attribution() {
    for mode in [
        "full",
        "gpu_idle",
        "sampling",
        "shared_window",
        "shared_uncovered",
        "shared_short",
        "bytes",
        "missing_read",
        "mapping",
        "parity",
        "child",
        "cpu_gap",
        "too_short",
    ] {
        let tmp = tempdir().unwrap();
        let dir = tmp.path();
        let profile = dir.join("profile");
        fs::create_dir(&profile).unwrap();
        fs::write(dir.join("capture.json"),json!({"status":"native_validated_captures_pending_inspection","parity":mode!="parity","target_reaped":true,"target_pid":7}).to_string()).unwrap();
        fs::write(profile.join("trace_1-summary.json"),json!({"full_logits_target_head_states_byte_exact":true,"tokens":(0..128).collect::<Vec<_>>(),"logit_count":248320,"decode_epoch":1}).to_string()).unwrap();
        let mut events =
            vec![json!({"name":"decode","parent":null,"start_ns":0,"end_ns":500000,"data":null})];
        let mut reads = Vec::new();
        for step in 16..if mode == "too_short" { 28 } else { 48 } {
            let t = step * 10000;
            let parent = events.len();
            for (name, p, start, end, data) in [
                ("output_step", 0, 0, 10000, json!({"step":step})),
                (
                    "disk_read_batch",
                    parent,
                    1000,
                    3000,
                    json!({"ok":true,"jobs":[[1,1]]}),
                ),
                (
                    "cold_ready_batch",
                    parent,
                    4000,
                    8000,
                    json!({"io_ok":true,"status":"finished","jobs":3,"jobs_mapping":[[2,2],[3,3],[4,4]]}),
                ),
                ("cold_ready_wait", parent + 2, 4000, 7000, Value::Null),
            ] {
                events.push(
                    json!({"name":name,"parent":p,"start_ns":t+start,"end_ns":t+end,"data":data}),
                );
            }
            for (a, b) in [(1100, 2900), (4100, 6900), (4500, 7900), (4600, 6000)] {
                reads.push(json!([7, "BSC_sys_preadv", t + a, b - a, 0, 1248012]));
            }
        }
        match mode {
            "bytes" => reads[5][5] = json!(1248011),
            "missing_read" => {
                reads.remove(5);
            }
            "mapping" => {
                events[7]["data"]["jobs_mapping"]
                    .as_array_mut()
                    .unwrap()
                    .pop();
            }
            "child" => events[8]["end_ns"] = json!(178001),
            _ => (),
        }
        fs::write(
            profile.join("trace_1-decode.json"),
            json!(events).to_string(),
        )
        .unwrap();
        table(
            dir,
            "syscall",
            "process call start duration errno return",
            &reads,
        );
        table(dir, "time-info", "trace-start-time", &[json!([1])]);
        let sampling = mode == "sampling";
        let idle = mode == "gpu_idle";
        let shared = mode == "shared_window";
        table(
            dir,
            "metal-gpu-intervals",
            "state start duration process",
            &[json!([
                "Active",
                0,
                if sampling {
                    100000
                } else if idle {
                    250000
                } else {
                    500000
                },
                7
            ])],
        );
        if sampling {
            table(
                dir,
                "time-profile",
                "process thread time stack",
                &[
                    json!([7, 8, 175000, ["malloc", "mlx::eval_impl"]]),
                    json!([7, 8, 180000, []]),
                    json!([7, 8, 300000, ["blocked_frame"]]),
                ],
            );
            table(
                dir,
                "time-sample-standard",
                "thread time sample-type",
                &[json!([8, 175000, "Timer"])],
            );
        }
        table(
            dir,
            "thread-state",
            "process thread start duration state",
            &[
                json!([7, 8, 0, 250000, "Running"]),
                json!([
                    7,
                    8,
                    if mode == "cpu_gap" { 260000 } else { 250000 },
                    250000,
                    "Blocked"
                ]),
            ],
        );
        let mut cmd = python();
        cmd.arg(root().join(DIR).join("analyze.py")).arg(dir);
        match mode {
            "shared_window" => cmd.args(["20", "39"]),
            "shared_uncovered" => cmd.args(["16", "45"]),
            "shared_short" => cmd.args(["20", "30"]),
            _ => &mut cmd,
        };
        let out = run(&mut cmd, 15);
        let path = dir.join("attribution.json");
        if !(mode == "full" || sampling || idle || shared) {
            assert!(!out.status.success() && !path.exists(), "{mode} {out:?}");
            continue;
        }
        assert!(out.status.success(), "{mode} {out:?}");
        let data = report(&path);
        let n = if shared { 20u64 } else { 31 };
        assert_eq!(data["complete_steps"], n);
        assert_eq!(data["clock_fit_halfwidth_ns"], 100);
        let io = &data["io"];
        assert_eq!(io["jobs"], 4 * n);
        assert_eq!(io["bytes"], 4 * n * 1248012);
        assert_eq!(
            io["batch_types"],
            json!({"disk_read_batch":n,"cold_ready_batch":n})
        );
        assert_eq!(io["wall_ns"], 5600 * n);
        let b = &data["decode_selected"];
        assert_eq!(b["wall_ns"], 10000 * n);
        assert_eq!(
            b["model_gpu_active_ns"],
            if sampling {
                0
            } else if idle {
                80000
            } else {
                10000 * n
            }
        );
        assert_eq!(b["cpu_Running_ns"], if shared { 50000 } else { 80000 });
        assert_eq!(b["cpu_Blocked_ns"], if shared { 150000 } else { 230000 });
        assert_eq!(
            b["cpu_Running_gpu_idle_ns"],
            if sampling { 80000 } else { 0 }
        );
        assert_eq!(
            b["cpu_Blocked_gpu_idle_ns"],
            if idle || sampling { 230000 } else { 0 }
        );
        assert_eq!(
            data["components_exclusive"]
                .as_object()
                .unwrap()
                .values()
                .map(|v| v["wall_ns"].as_u64().unwrap())
                .sum::<u64>(),
            10000 * n
        );
        if sampling {
            let s = &data["cpu_idle_sampling"];
            assert_eq!(
                s["counts"],
                json!({"main_samples_in_window":3,"eligible_cpu_running_gpu_idle_samples":2,"eligible_missing_backtrace":1})
            );
            assert_eq!(
                s["mapping"],
                json!({"direct_running":2,"not_running_or_interrupted":1})
            );
            assert_eq!(
                s["nearest_mlx_counts"],
                json!([["mlx::eval_impl", 1], ["<no MLX frame>", 1]])
            );
            assert_eq!(
                s["raw_kinds"],
                json!({"['Timer']":1,"no_exact_raw_match":1})
            );
        }
    }
}
