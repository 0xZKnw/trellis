use super::*;
#[test]
fn queue() {
    let records = ["d", "a", "c", "new", "b"].map(|name| json!({"name":name}));
    let seconds = json!({"a":10,"b":6,"c":5,"d":6});
    let rows = calls(
        CI,
        "longest_first",
        &[json!([records, seconds]), json!([[], seconds])],
    );
    assert_eq!(rows[0]["ok"], json!([1, 4, 0, 3, 2]));
    assert_eq!(rows[1]["ok"], json!([]));
}
#[test]
fn scheduling() {
    let tmp = tempdir().unwrap();
    let mut cases = Vec::new();
    for (mode, workers) in [
        ("budget", 1),
        ("budget", 3),
        ("crash", 2),
        ("overlap", 2),
        ("overlap", 3),
    ] {
        let dir = tmp.path().join(cases.len().to_string());
        fs::create_dir(&dir).unwrap();
        let names = match mode {
            "budget" if workers == 1 => vec!["p"],
            "budget" => vec!["p0", "p1", "p2", "p3", "p4"],
            "crash" => vec!["c", "heavy", "a", "b"],
            _ => vec![
                "s3", "m2", "heavy", "s0", "mid", "s5", "edge", "m3", "s1", "s2", "s4",
            ],
        };
        let mut seconds =
            json!({"heavy":400,"edge":200,"mid":199,"m2":50,"m3":40,"a":20,"b":10,"c":5});
        for i in 0..6 {
            seconds[format!("s{i}")] = json!(10 + i);
        }
        cases.push(json!([mode, workers, dir, names, seconds]));
    }
    let rows = memory::batch(
        r#"
import sys,os,time,json,threading,contextlib,io
from pathlib import Path
from scripts import kani_ci as c
for mode,workers,dir,names,times in json.load(sys.stdin):
    folder=Path(dir)
    records=[dict(name=n,status='pending') for n in names]
    report=dict(status='incomplete',proofs=records)
    spans={}
    guard=threading.Lock()
    def execute(record,log,timeout,deadline,env=None,on_start=None):
        name=record['name']
        if mode=='crash' and name=='heavy': raise RuntimeError('worker crash')
        begin=time.monotonic()
        time.sleep(0.05)
        with guard: spans[name]=[begin,time.monotonic()]
        log.write_text('fixture')
        return dict(status='success',seconds=.05)
    c.measured_seconds=lambda:times
    c.execute_proof=execute
    outcome=[]
    def run():
        outcome.append(c.run_proofs(records,folder,report,folder/'report.json',1 if mode=='budget' else 10,
            0 if mode=='budget' else time.monotonic()+60,[None]+[dict(os.environ)]*(workers-1)))
    with contextlib.redirect_stdout(io.StringIO()):
        thread=threading.Thread(target=run,daemon=True)
        thread.start()
        thread.join(10)
        if thread.is_alive(): raise TimeoutError('blocked worker')
    print(json.dumps([outcome,spans,c.EXCLUSIVE_SECONDS]))
"#,
        &cases,
    );
    for (arg, row) in cases.iter().zip(rows) {
        let r = report(&Path::new(arg[2].as_str().unwrap()).join("report.json"));
        let ok = arg[0] == "overlap";
        assert_eq!(row[2], 200.0);
        assert_eq!(row[0], json!([ok]));
        assert_eq!(r["status"], if ok { "success" } else { "failure" });
        let records = r["proofs"].as_array().unwrap();
        let names = strings(&arg[3]);
        assert_eq!(records.len(), names.len());
        for (rec, name) in records.iter().zip(&names) {
            assert_eq!(rec["name"], *name);
            assert_eq!(
                rec["status"],
                if arg[0] == "budget" {
                    "budget_exhausted"
                } else if !ok && name == "heavy" {
                    "running"
                } else {
                    "success"
                }
            );
        }
        if ok {
            let spans = &row[1];
            assert_eq!(spans.as_object().unwrap().len(), names.len());
            let start = |s: &str| spans[s][0].as_f64().unwrap();
            let end = |s: &str| spans[s][1].as_f64().unwrap();
            assert!(end("heavy") <= start("edge"));
            let mut overlap = false;
            for name in names.iter().filter(|s| *s != "edge" && *s != "heavy") {
                assert!(start(name) >= end("edge"));
                overlap |= names.iter().any(|other| {
                    name != other && start(name) < end(other) && start(other) < end(name)
                });
            }
            assert!(overlap);
        }
    }
}
