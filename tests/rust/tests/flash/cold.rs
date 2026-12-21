use super::export::event;
use super::profile::{API, extend, invalid};
use super::*;
const TIMINGS: &str = "timings_job_worker_start_end_bytes_failed";
const FIELDS: [&str; 4] = [
    "route_rows",
    "priority",
    "cold_occurrences",
    "multiplicities",
];
fn historical() -> Value {
    report(&root().join("tests/fixtures/cold-ready-d5a776e5.json"))
}
fn trace(priority: bool, rows: usize) -> Value {
    let mut records = historical();
    let mut ids: Vec<_> = (0..10 * rows).collect();
    ids[11] = 3;
    ids[16] = 7;
    let hits: Vec<_> = ids
        .iter()
        .map(|&id| json!([id, !matches!(id, 1 | 3 | 7 | 12)]))
        .collect();
    records[2]["data"] = json!({"capacity":53,"rows":rows,"ids":ids,"slots_hit":hits,"hot_rows":rows*10-6,"cold_rows":6,"resident_gpu_rows":rows*10-6});
    records[3]["data"] = json!({"status":"finished","io_ok":true,"route_rows":rows,"priority":priority,"jobs":4,
        "jobs_mapping":if priority{[3,7,1,12]}else{[1,3,7,12]}.map(|i|[i,i]),
        "multiplicities":if priority{[2,2,1,1]}else{[1,2,2,1]},
        "cold_occurrences":[[1,1],[3,3],[7,7],[11,3],[12,12],[16,7]],"cold_rows":6,"workers":4,"schedule":"dynamic",
        "ready_initial":2,"w1_rows":3,"w2_rows":3,"split":true,(TIMINGS):[[0,0,0,40,BYTES,0],[1,1,0,20,BYTES,0],[2,2,0,50,BYTES,0],[3,3,0,10,BYTES,0]]});
    records
}
fn remove(data: &mut Value, keys: &[&str]) {
    for key in keys {
        data.as_object_mut().unwrap().remove(*key).unwrap();
    }
}
fn validate(cases: &[Value]) -> Vec<Value> {
    calls(
        API,
        "validate_events",
        &cases.iter().map(|v| json!([v])).collect::<Vec<_>>(),
    )
}
fn schedule(r: &Value) -> &Value {
    &r["ok"]["disk_batches"][0]["cold_schedule"]
}
#[test]
fn provenance() {
    let legacy = historical();
    let mut mixed = legacy.clone();
    for mut item in trace(true, 2).as_array().unwrap().iter().cloned() {
        if let Some(parent) = item["parent"].as_u64() {
            item["parent"] = json!(parent + 4);
        }
        mixed.as_array_mut().unwrap().push(item);
    }
    let mut ready = legacy.clone();
    extend(
        &mut ready[3]["data"],
        json!({"ready_initial":4,"split":false,"w1_rows":0,"w2_rows":4}),
    );
    let rows = validate(&[legacy.clone(), mixed, ready]);
    let raw = &rows[0]["ok"];
    assert_eq!(raw["event_count"], 4);
    assert_eq!(raw["disk_detail_coverage"], "unavailable_legacy");
    for key in ["disk_jobs", "disk_batches"] {
        assert_eq!(raw[key], json!([]));
    }
    let b = &raw["legacy_cold_batches"][0];
    assert!(
        b["layer"] == 0
            && b["wall_ns"] == 897
            && b["io_details"] == "unavailable_legacy"
            && b["cold_schedule"]["status"] == "unavailable_legacy"
    );
    for (k, v) in legacy[3]["data"].as_object().unwrap() {
        assert_eq!(&b[k], v);
    }
    for k in [
        "workers",
        "schedule",
        "last_completion_ns",
        "worker_finish_spread_ns",
    ] {
        assert!(b.get(k).is_none());
    }
    assert_eq!(raw["routes"][0]["cold"], 4);
    let decode = raw["components"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["component"] == "decode")
        .unwrap();
    assert_eq!(decode["wall_ns"]["total"], 1000);
    assert_eq!(decode["host_self_ns"]["total"], 2);
    let mix = &rows[1]["ok"];
    for key in ["legacy_cold_batches", "disk_batches"] {
        assert_eq!(mix[key].as_array().unwrap().len(), 1);
    }
    assert_eq!(mix["disk_jobs"].as_array().unwrap().len(), 4);
    let r = &rows[2]["ok"]["legacy_cold_batches"][0];
    assert!(r["split"] == false && r["w1_rows"] == 0 && r["w2_rows"] == 4);
    let totals = calls(
        API,
        "validate_read_bytes",
        &[
            json!([raw, 4 * BYTES]),
            json!([mix, 8 * BYTES]),
            json!([raw, 3 * BYTES]),
        ],
    );
    for (r, observed) in totals.iter().zip([0, 4]) {
        assert_eq!(
            r["ok"],
            json!({"status":"legacy_completed_job_counts","observed_job_bytes":observed*BYTES,"legacy_completed_jobs":4,"expected_bytes":(4+observed)*BYTES})
        );
    }
    assert_eq!(totals[2]["message"], "read byte mismatch");
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("decode.json");
    fs::write(&path, legacy.to_string()).unwrap();
    let rows = memory::batch(
        r#"
import sys,json
from pathlib import Path
from scripts.profile_flash import validate_events,load_events,compress
for path in json.load(sys.stdin):
    p=Path(path)
    a=validate_events(load_events(p))
    compress(p)
    print(json.dumps([a,validate_events(load_events(p))]))
"#,
        &[json!(path)],
    );
    assert!(!path.exists());
    assert_eq!(rows[0], json!([raw, raw]));
}

#[test]
fn incomplete() {
    let old = historical();
    let base = trace(true, 2);
    let mut bad = vec![];
    for bits in 1..8 {
        let mut v = base.clone();
        for (i, k) in [TIMINGS, "jobs_mapping", "workers"].iter().enumerate() {
            if bits & (1 << i) != 0 {
                remove(&mut v[3]["data"], &[k]);
            }
        }
        bad.push(v);
    }
    for key in FIELDS.into_iter().chain(["schedule", "ready_job_indices"]) {
        let mut v = old.clone();
        v[3]["data"][key] = Value::Null;
        bad.push(v);
    }
    assert_eq!(old[3]["data"].as_object().unwrap().len(), 8);
    for key in [
        "status",
        "jobs",
        "cold_rows",
        "ready_initial",
        "w1_rows",
        "w2_rows",
        "split",
        "io_ok",
    ] {
        let mut v = old.clone();
        remove(&mut v[3]["data"], &[key]);
        bad.push(v);
    }
    let mut v = base.clone();
    remove(&mut v[3]["data"], &["multiplicities"]);
    bad.push(v);
    let mut v = base.clone();
    v[3]["data"][TIMINGS].as_array_mut().unwrap().pop();
    bad.push(v.clone());
    for k in ["jobs_mapping", "multiplicities"] {
        v[3]["data"][k].as_array_mut().unwrap().pop();
    }
    v[3]["data"]["jobs"] = json!(3);
    bad.push(v);
    let mut v = base.clone();
    v[3]["data"]["cold_occurrences"]
        .as_array_mut()
        .unwrap()
        .pop();
    extend(&mut v[3]["data"], json!({"cold_rows":5,"w2_rows":2}));
    bad.push(v);
    let mut v = base.clone();
    v[3]["data"]["jobs_mapping"]
        .as_array_mut()
        .unwrap()
        .swap(0, 1);
    bad.push(v);
    let mut v = base.clone();
    extend(
        &mut v[3]["data"],
        json!({"split":false,"w1_rows":0,"w2_rows":6}),
    );
    bad.push(v);
    bad.push(trace(true, 3));
    for (key, value) in [
        ("status", json!("incomplete")),
        ("io_ok", json!(false)),
        ("cold_occurrences/1", json!([1, 1])),
        ("cold_occurrences/0/1", json!(8)),
        ("cold_occurrences/5/0", json!(20)),
        ("jobs_mapping/0/0", json!(13)),
        ("jobs_mapping/0/1", json!(7)),
        ("multiplicities/0", json!(1)),
        ("multiplicities/0", json!(true)),
        ("route_rows", json!(3)),
        ("w2_rows", json!(2)),
    ] {
        bad.push(change(&base, &format!("/3/data/{key}"), value));
    }
    invalid(&validate(&bad));
    let mut bad = vec![];
    for (key, value) in [
        ("status", json!("incomplete")),
        ("status", json!("failed_finish")),
        ("io_ok", json!(false)),
        ("jobs", json!(true)),
        ("jobs", json!(3)),
        ("jobs", json!(21)),
        ("cold_rows", json!(3)),
        ("cold_rows", json!(21)),
        ("ready_initial", json!(1)),
        ("ready_initial", json!(5)),
        ("w1_rows", json!(true)),
        ("w1_rows", json!(3)),
        ("w2_rows", json!(0)),
        ("split", json!(1)),
        ("split", json!(false)),
    ] {
        bad.push(change(&old, &format!("/3/data/{key}"), value));
    }
    for n in [json!(-1), json!(21), json!(true), json!(15)] {
        bad.push(change(&base, "/2/data/resident_gpu_rows", n));
    }
    for indices in [
        Value::Null,
        json!([]),
        json!([1]),
        json!([1, 1]),
        json!([1, 4]),
        json!([-1, 1]),
        json!([true, 1]),
        json!([1., 3]),
    ] {
        let mut v = base.clone();
        v[3]["data"]["ready_job_indices"] = indices;
        bad.push(v);
    }
    rejected(&validate(&bad), "AssertionError");
}

#[test]
fn waves() {
    let base = trace(true, 2);
    let mut cases = vec![base.clone()];
    for n in 2..=4 {
        let mut v = trace(false, n);
        cases.push(v.clone());
        for i in 2..n {
            v[2]["data"]["ids"][10 * i] = json!(3);
            v[2]["data"]["slots_hit"][10 * i] = json!([3, false]);
            v[3]["data"]["cold_occurrences"]
                .as_array_mut()
                .unwrap()
                .push(json!([10 * i, 3]));
        }
        extend(
            &mut v[2]["data"],
            json!({"hot_rows":9*n-4,"resident_gpu_rows":9*n-4,"cold_rows":n+4}),
        );
        extend(&mut v[3]["data"], json!({"cold_rows":n+4,"w1_rows":n+1}));
        v[3]["data"]["multiplicities"][1] = json!(n);
        for exact in [false, true] {
            if exact {
                v[3]["data"]["ready_job_indices"] = json!([3, 1]);
            }
            cases.push(v.clone());
            let mut bad = v.clone();
            extend(&mut bad[3]["data"], json!({"w1_rows":n+3,"w2_rows":1}));
            cases.push(bad);
        }
    }
    let rows = validate(&cases);
    let r = schedule(&rows[0]);
    assert_eq!(r["status"], "validated_schedule_only");
    assert!(r["duplicated_jobs"] == 2 && r["duplicated_job_fraction"] == 0.5);
    assert_eq!(r["first_two_completed_jobs"], json!([3, 1]));
    assert_eq!(r["first_two_completed_slots"], json!([12, 7]));
    assert_eq!(r["first_two_completed_occurrences"], 3);
    assert_eq!(r["read_tail_after_second_completion_ns"], 30);
    assert_eq!(r["readiness_validation"], "bounded_multiplicities");
    assert_eq!(r["timing_bounds_validation"], "batch_wall");
    assert_eq!(r["parent_partition_validation"], "resident_count");
    assert!(
        r["limits"]
            .as_str()
            .unwrap()
            .contains("not readiness publication, GPU idle or speedup")
    );
    for (n, group) in (2..=4).zip(rows[1..].chunks(5)) {
        let r = schedule(&group[0]);
        assert!(
            r["route_rows"] == n
                && r["priority"] == false
                && r["first_two_completed_occurrences"] == 3
        );
        for (i, key) in [(1, "bounded_multiplicities"), (3, "exact_indices")] {
            let r = schedule(&group[i]);
            assert_eq!(r["readiness_validation"], key);
            assert_eq!(r["first_two_completed_occurrences"], n + 1);
            assert_eq!(r["w1_rows"], n + 1);
            assert_eq!(group[i + 1]["error"], "AssertionError");
        }
    }
}

#[test]
fn snapshots() {
    let base = trace(true, 2);
    let rows = calls(API, "cold_schedule_diagnostic", &[json!([base[3]["data"]])]);
    assert!(
        rows[0]["message"]
            .as_str()
            .unwrap()
            .contains("no routed parent")
    );
    let mut v = base.clone();
    extend(&mut v[3]["data"], json!({"w1_rows":2,"w2_rows":4}));
    let mut cases = vec![v.clone()];
    v[3]["data"]["ready_job_indices"] = json!([3, 1]);
    cases.push(v);
    let mut v = base.clone();
    remove(&mut v[3]["data"], &FIELDS);
    cases.push(v.clone());
    v[3]["data"]["ready_job_indices"] = json!([3, 1]);
    cases.push(v);
    let mut v = base.clone();
    extend(
        &mut v[3]["data"],
        json!({"ready_job_indices":[3,1,0,2],"ready_initial":4,"split":false,"w1_rows":0,"w2_rows":6}),
    );
    cases.push(v);
    let mut v = base.clone();
    v[3]["data"][TIMINGS][2][3] = json!(1000000000000u64);
    cases.push(v.clone());
    remove(&mut v[3]["data"], &FIELDS);
    cases.push(v);
    let mut v = base.clone();
    remove(&mut v[2]["data"], &["resident_gpu_rows"]);
    cases.push(v);
    let mut v = trace(false, 2);
    v.as_array_mut().unwrap().insert(
        2,
        event(
            "moe_unique_cohorts",
            Some(1),
            2,
            998,
            json!({"requested_rows":4}),
        ),
    );
    v[3]["parent"] = json!(2);
    v[4]["parent"] = json!(3);
    cases.push(v);
    let mut v = base;
    v[3]["data"]["cold_occurrences"]
        .as_array_mut()
        .unwrap()
        .insert(3, json!([8, 8]));
    extend(&mut v[3]["data"], json!({"cold_rows":7,"w2_rows":4}));
    cases.push(v.clone());
    v[2]["data"]["resident_gpu_rows"] = json!(13);
    extend(
        &mut v[3]["data"],
        json!({"split":false,"ready_initial":4,"w1_rows":0,"w2_rows":7}),
    );
    cases.push(v);
    let rows = validate(&cases);
    let at = |i: usize| schedule(&rows[i]);
    assert_eq!(at(0)["readiness_validation"], "bounded_multiplicities");
    assert_eq!(rows[1]["error"], "AssertionError");
    assert_eq!(
        at(2),
        &json!({"status":"unavailable_legacy","missing_fields":FIELDS})
    );
    for (i, reason) in [
        (3, "incomplete Cold schedule diagnostic"),
        (5, "timing exceeds batch span"),
        (9, "Cold/Hot parent count mismatch"),
    ] {
        assert_eq!(rows[i]["error"], "AssertionError");
        assert!(rows[i]["message"].as_str().unwrap().contains(reason));
    }
    assert!(
        at(4)["readiness_validation"] == "exact_indices"
            && at(4)["w1_rows"] == 0
            && at(4)["w2_rows"] == 6
    );
    assert_eq!(at(6)["status"], "unavailable_legacy");
    assert_eq!(
        at(7)["parent_partition_validation"],
        "unavailable_legacy_parent"
    );
    assert!(at(8)["route_rows"] == 2 && at(8)["parent_partition_validation"] == "resident_count");
    assert!(
        at(10)["jobs"] == 4
            && at(10)["w2_rows"] == 7
            && at(10)["split"] == false
            && at(10)["first_two_completed_occurrences"] == 3
    );
}

fn dataset(base: &Path, corrupt: bool) {
    let dir = base.join("case/profile");
    fs::create_dir_all(&dir).unwrap();
    let save = |name: &str, v: Value| fs::write(dir.join(name), v.to_string()).unwrap();
    let steps:Vec<_>=(1..=16).map(|i|json!({"step":i,"token":0,"offset":2+i,"seconds":0.1,"elapsed_seconds":i as f64*0.1,"mtp_proposed":0,"mtp_accepted":0,"mtp_blocks":0})).collect();
    let mut summary = profile::summary();
    extend(
        &mut summary,
        json!({"prompt_ids":[1,2],"mtp":false,"mtp_proposed":0,"mtp_accepted":0,"mtp_blocks":0,"mtp_head_verify_repair_total_seconds":[0.,0.,0.,0.1],
        "prefill_counts":vec![[6,4,4*BYTES];48],"after_counts":vec![[102,68,68*BYTES];48],"steps":steps}),
    );
    let mut old = historical();
    let hits: Vec<_> = (0..10)
        .map(|i| json!([i, !matches!(i, 1 | 3 | 7 | 8)]))
        .collect();
    extend(
        &mut old[2]["data"],
        json!({"rows":1,"ids":(0..10).collect::<Vec<_>>(),"slots_hit":hits,"hot_rows":6,"cold_rows":4,"resident_gpu_rows":6}),
    );
    for (name, span, count) in [("prefill", 1000000000, 1), ("decode", 2000000000, 16)] {
        let mut events = vec![event(name, None, 0, span, Value::Null)];
        for (i, step) in steps.iter().take(count).enumerate() {
            let start = i * 100000000 + 1;
            let parent = if name == "decode" {
                events.push(event(
                    "output_step",
                    Some(0),
                    start,
                    start + 99999999,
                    step.clone(),
                ));
                events.len() - 1
            } else {
                0
            };
            for layer in 0..48 {
                let mut p = parent;
                for j in 1..=3 {
                    let mut e = old[j].clone();
                    if j == 1 {
                        e["name"] = json!(format!("layer_{layer}"));
                    }
                    e["parent"] = json!(p);
                    for key in ["start_ns", "end_ns"] {
                        e[key] = json!(e[key].as_u64().unwrap() as usize + start + layer * 1000);
                    }
                    p = events.len();
                    events.push(e);
                }
            }
        }
        summary[format!("{name}_event_count")] = json!(events.len());
        save(&format!("trace-{name}.json"), json!(events));
    }
    let mut phases = ["warmup", "oracle", "trace", "fenced"].map(|phase| {
        let mut v = summary.clone();
        extend(
            &mut v,
            json!({"phase":phase,"traced":phase=="trace","fenced":phase=="fenced"}),
        );
        v
    });
    if corrupt {
        phases[2]["prefill_counts"][0][2] = json!(4 * BYTES - 1);
    }
    save(
        "complete.json",
        json!({"status":"complete_diagnostic_internal_full_parity_external_golden_pending","load_seconds":0.1,"kind":"quality","prompt":"MAIN","mtp":false,"summaries":phases}),
    );
    save("../run.json", json!([{"env":{"MLXL3_SSD_CACHE_GIB":"3"}}]));
    save(
        "../golden.json",
        json!({"cache_context":"known prefix continued","tokens":vec![0;128]}),
    );
    if !corrupt {
        save("../dataset-result.json", json!({"parity":true}));
    }
}

#[test]
fn export_csv() {
    let tmp = tempdir().unwrap();
    let good = tmp.path().join("good");
    let bad = tmp.path().join("bad");
    dataset(&good, false);
    dataset(&bad, true);
    let rows = memory::batch(
        r#"
import sys,json,csv,io,contextlib
from pathlib import Path
from scripts.profile_flash import analyze
from scripts.summarize_flash_profile import summarize
for folder,export in json.load(sys.stdin):
    base=Path(folder)
    directory=base/'case/profile'
    golden=json.loads((directory.parent/'golden.json').read_text())
    with contextlib.redirect_stdout(io.StringIO()):
        try: report=analyze(directory,'quality',golden,golden['tokens'] if export else None)
        except AssertionError as e: result=str(e)
        else:
            dest=base.parent/'export'
            result=[report['phases'][2]['parts'],summarize(base,dest,{'cases':[{'output':str(directory)}]})]
            for name in ['layers.csv','output-steps.csv']:
                with (dest/name).open() as f: result.append(list(csv.DictReader(f)))
    print(json.dumps(result,allow_nan=False))
"#,
        &[json!([bad, false]), json!([good, true])],
    );
    assert!(rows[0].as_str().unwrap().contains("read byte mismatch"));
    assert!(!bad.join("case/profile/analysis.json").exists());
    let r = &rows[1];
    for (name, count) in [("prefill", 192), ("decode", 3072)] {
        let part = &r[0][name];
        assert_eq!(part["disk_detail_coverage"], "unavailable_legacy");
        assert!(part["disk_jobs"] == json!([]) && part["disk_batches"] == json!([]));
        let a = &part["read_byte_accounting"];
        assert!(
            a["observed_job_bytes"] == 0
                && a["status"] == "legacy_completed_job_counts"
                && a["legacy_completed_jobs"] == count
        );
    }
    assert!(r[1]["parity"] == true && r[1]["disk_detail_coverage"] == "unavailable_legacy");
    assert!(
        r[1]["disk_jobs"] == 0 && r[1]["worker_rows"] == 0 && r[1]["legacy_cold_batches"] == 816
    );
    assert!(!tmp.path().join("export/workers.csv").exists());
    let layers = r[2].as_array().unwrap();
    assert_eq!(layers.len(), 96);
    assert!(
        layers
            .iter()
            .all(|l| l["batch_worker_finish_spread_p95_ns"] == "")
    );
    assert_eq!(
        layers
            .iter()
            .map(|l| l["legacy_cold_jobs"]
                .as_str()
                .unwrap()
                .parse::<usize>()
                .unwrap())
            .sum::<usize>(),
        3264
    );
    let steps = r[3].as_array().unwrap();
    assert_eq!(steps.len(), 16);
    assert!(steps.iter().all(|s| s["legacy_cold_jobs"] == "192"
        && s["ssd_jobs"] == "0"
        && s["returned_bytes"] == "0"));
}
