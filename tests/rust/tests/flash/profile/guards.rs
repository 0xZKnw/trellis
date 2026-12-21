use super::*;
use memory::admission::{DRIVER, MONITOR, SAMPLER, SUPERVISOR, install};
const JOURNAL: &str = "docs/research/2028-02-29/flash-profilage.md";
#[test]
fn failure_journal() {
    let tmp = tempdir().unwrap();
    let errors = ["RuntimeError", "TimeoutError", "KeyboardInterrupt"];
    let cases = errors.map(|err| {
        let dir = tmp.path().join(err);
        fs::create_dir_all(dir.join(JOURNAL).parent().unwrap()).unwrap();
        fs::write(dir.join(JOURNAL), "# Protocole\n").unwrap();
        fs::write(dir.join("opti.md"), "# Index\n").unwrap();
        fs::write(dir.join("run.json"), r#"[{"profile_directory":"unused"}]"#).unwrap();
        json!([dir, err])
    });
    let rows = memory::batch(
        r#"
import sys,runpy,json,builtins,contextlib,io
from datetime import datetime
from types import SimpleNamespace
from pathlib import Path
for folder,error in json.load(sys.stdin):
    root=Path(folder)
    m=runpy.run_path('scripts/profile_flash.py')['main'].__globals__
    calls=[]
    def failed(plan,*,journal):
        calls.append(str(journal))
        raise getattr(builtins,error)('injected')
    m.update(ROOT=root,datetime=SimpleNamespace(now=lambda:datetime(2028,2,29).astimezone()),runpy=SimpleNamespace(run_path=lambda p:{'main':failed}))
    failures=[]
    with contextlib.redirect_stdout(io.StringIO()):
        for _ in range(2):
            try: m['main'](root/'run.json')
            except BaseException as e: failures.append(type(e).__name__)
    print(json.dumps([calls,failures]))
"#,
        &cases,
    );
    for (err, row) in errors.into_iter().zip(rows) {
        let dir = tmp.path().join(err);
        assert_eq!(row, json!([[dir.join(JOURNAL)], [err, "AssertionError"]]));
        let r = report(&dir.join("dataset-result.json"));
        assert!(r["parity"] == false && r["status"] == "failed_or_interrupted");
        assert_eq!(
            fs::read_to_string(dir.join("opti.md")).unwrap(),
            "# Index\n"
        );
        let journal = fs::read_to_string(dir.join(JOURNAL)).unwrap();
        assert!(journal.starts_with("# Protocole\n"));
        assert_eq!(journal.matches("failed_or_interrupted").count(), 1);
    }
}
#[test]
fn monitor() {
    let baseline = json!({"Swapins":20,"Swapouts":30});
    let before = json!({"Swapins":200,"Swapouts":30,"other":7});
    let mut cases = vec![
        json!([baseline, before, "ok", null]),
        json!([baseline, before, "timeout", null]),
    ];
    for v in [json!(31), json!(29), json!(true), Value::Null] {
        cases.push(json!([baseline, before, "live", v]));
    }
    for v in [
        json!({}),
        json!({"Swapouts":0}),
        json!({"Swapins":true,"Swapouts":0}),
        json!({"Swapins":-1,"Swapouts":0}),
    ] {
        cases.push(json!([v, before, "invalid", null]));
    }
    cases.push(json!([{"Swapins":2,"Swapouts":0},{"Swapins":1,"Swapouts":1},"future",null]));
    let rows = memory::batch(
        r#"
import sys,json
from scripts.profile_flash import cumulative_monitor
for base,before,fault,value in json.load(sys.stdin):
    seen=[]
    record={'before':{'vm_bytes':before}}
    def monitor(child,r,parse):
        seen.append(r['before']['vm_bytes'].copy())
        if fault=='timeout': raise TimeoutError('guard exceeded')
        if fault=='live': parse('sample')
        return 0
    try:
        wrapped=cumulative_monitor(monitor,base)
        base['Swapouts']=999
        outcome=wrapped(None,record,lambda s:{'Swapins':200,'Swapouts':value})
    except (TimeoutError,AssertionError) as e: outcome=[type(e).__name__,str(e)]
    print(json.dumps([outcome,seen,before,record]))
"#,
        &cases,
    );
    for (i, (case, r)) in cases.iter().zip(rows).enumerate() {
        assert_eq!(r[2], case[1]);
        assert_eq!(r[3]["before"]["vm_bytes"], case[1]);
        if i < 6 {
            assert_eq!(r[1], json!([{"Swapins":20,"Swapouts":30,"other":7}]));
            assert_eq!(r[3]["live_guard_basis"]["Swapouts"], 30);
        } else {
            assert_eq!(r[1], json!([]));
        }
        match i {
            0 => assert_eq!(r[0], 0),
            1 => assert_eq!(r[0][0], "TimeoutError"),
            _ => {
                assert_eq!(r[0][0], "AssertionError");
                if i < 6 {
                    assert!(r[0][1].as_str().unwrap().contains("live Swapouts"));
                }
            }
        }
    }
}
#[test]
fn limits() {
    let mut cases = Vec::new();
    let mut expected = Vec::new();
    for start in [0, u64::MAX] {
        for limit in [0, 1, 256 << 20] {
            for counter in ["Swapins", "Swapouts"] {
                for delta in [-1, 0, limit, limit + 1] {
                    cases.push(json!([
                        start,
                        counter,
                        (i128::from(start) + i128::from(delta)).to_string(),
                        limit
                    ]));
                    expected
                        .push((0..=if counter == "Swapouts" { 0 } else { limit }).contains(&delta));
                }
            }
        }
    }
    for v in [json!(-1), json!(true), Value::Null, json!(1.5)] {
        cases.push(json!([0, "Swapins", "0", v]));
        expected.push(false);
    }
    let rows = memory::batch(
        r#"
import sys,json
from scripts.profile_flash import cumulative_preflight
for start,counter,value,limit in json.load(sys.stdin):
    baseline=dict(Swapins=start,Swapouts=start)
    original={**baseline,counter:int(value)}
    record={'before':{'vm_bytes':original.copy()}}
    try: cumulative_preflight(record,baseline,limit)
    except AssertionError: ok=False
    else: ok=True
    print(json.dumps([ok,record.get('preflight_guard',{}).get('status'),baseline,record['before']['vm_bytes']==original]))
"#,
        &cases,
    );
    for (i, (r, ok)) in rows.iter().zip(expected).enumerate() {
        assert_eq!(r[0], ok, "{}", cases[i]);
        if i < 48 {
            assert_eq!(r[1], if ok { "passed" } else { "failed" });
        }
        assert_eq!(r[2], json!({"Swapins":cases[i][0],"Swapouts":cases[i][0]}));
        assert_eq!(r[3], true);
    }
}
#[test]
fn loader() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let body = "def monitor(child,record,parse):return record['before']['vm_bytes'].copy()\nLIMIT=256<<20\n";
    for (path, text) in [
        (
            SAMPLER,
            format!(
                "import runpy\ndef main(plan,*,journal):return runpy.run_path({:?})['main'](plan)\n",
                dir.join(SUPERVISOR)
            ),
        ),
        (
            SUPERVISOR,
            format!(
                "import runpy\ndef main(plan):return runpy.run_path({:?})['monitor'](None,plan,None)\n",
                dir.join(MONITOR)
            ),
        ),
        (MONITOR, body.into()),
    ] {
        fs::create_dir_all(dir.join(path).parent().unwrap()).unwrap();
        fs::write(dir.join(path), text).unwrap();
    }
    let baseline = json!({"Swapins":10,"Swapouts":20});
    let before = json!({"Swapins":100,"Swapouts":20});
    let rows = memory::batch(
        r#"
import sys,json,runpy
from pathlib import Path
from scripts import profile_flash as m
for path,before,baseline in json.load(sys.stdin):
    m.ROOT=Path(path)
    original=runpy.run_path
    out=m.run_sampler({'before':{'vm_bytes':before}},baseline)
    print(json.dumps([out,before,runpy.run_path is original]))
"#,
        &[json!([dir, before, baseline])],
    );
    assert_eq!(rows[0], json!([baseline, before, true]));
    assert_eq!(fs::read_to_string(dir.join(MONITOR)).unwrap(), body);
}
fn sampler(counter: &str, value: Value, ok: bool, live: bool) {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    install(dir);
    let baseline = json!({"Swapins":100,"Swapouts":100});
    let mut before = baseline.clone();
    if value.is_null() {
        before.as_object_mut().unwrap().remove(counter);
    } else {
        before[counter] = value;
    }
    let sample = if live {
        json!({"Swapins":100,"Swapouts":101})
    } else {
        before.clone()
    };
    let plan = json!([{"name":"preflight","command":["/bin/sh","-c","touch child-started; exec /bin/sleep \"$1\"","preflight",if live{"30"}else{"0"}],
        "env":{},"expected_exit":0,"timeout_seconds":5}]);
    fs::write(dir.join("run.json"), plan.to_string()).unwrap();
    let out = execute(
        python().args(["-c", DRIVER]).arg(dir),
        &serde_json::to_vec(&json!([baseline, before, sample])).unwrap(),
        Duration::from_secs(15),
    )
    .unwrap();
    assert_eq!(out.status.success(), ok, "{before} {out:?}");
    if !ok {
        assert!(
            out.stderr.contains("AssertionError") || out.stderr.contains("KeyError"),
            "{out:?}"
        );
    }
    let r = &report(&dir.join("run-result.json"))["commands"][0];
    let launched = ok || live;
    assert!(r["reaped"] == true && r.get("pid").is_some() == launched);
    assert_eq!(dir.join("child-started").exists(), launched);
    if launched {
        assert_eq!(
            test_kill_process(Pid::from_raw(r["pid"].as_i64().unwrap() as i32).unwrap()),
            Err(rustix::io::Errno::SRCH)
        );
    }
    let status = if ok {
        "completed_expected_outcome"
    } else {
        "failed_or_interrupted"
    };
    assert_eq!(r["status"], status);
    assert_eq!(r["before"]["vm_bytes"], before);
    assert_eq!(
        r["preflight_guard"]["status"],
        if launched { "passed" } else { "failed" }
    );
    assert!(!dir.join("opti.md").exists());
    assert_eq!(fs::read_dir(dir.join("docs/research")).unwrap().count(), 1);
    assert!(
        fs::read_to_string(dir.join(JOURNAL))
            .unwrap()
            .contains(status)
    );
    let calls = report(&dir.join("calls"));
    assert_eq!(calls[2], true);
    if live {
        assert_eq!(calls[0], json!([[["vm_stat"],{"text":true,"timeout":5}]]));
        assert_eq!(r["maximum_live_swapout_bytes"], 1);
        assert_eq!(r["last_live_vm_bytes"], sample);
        assert!(
            r["error"]
                .as_str()
                .unwrap()
                .contains("live Swapouts changed")
        );
    }
    assert_eq!(
        report(&dir.join("system-samples.json"))["sampler_joined"],
        true
    );
}
#[test]
fn live() {
    sampler("Swapouts", json!(100), false, true);
}
#[test]
fn preflight() {
    for counter in ["Swapins", "Swapouts"] {
        for value in [
            json!(100),
            json!(101),
            json!(100 + (256 << 20)),
            json!(101 + (256 << 20)),
            json!(99),
            Value::Null,
            json!(true),
        ] {
            let maximum = if counter == "Swapins" {
                100 + (256 << 20)
            } else {
                100
            };
            let allowed = value.as_u64().is_some_and(|v| (100..=maximum).contains(&v));
            sampler(counter, value, allowed, false);
        }
    }
}
