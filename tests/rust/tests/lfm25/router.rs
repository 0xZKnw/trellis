use super::*;
mod capture;
mod fit;
mod score;
const PLAN: &str = "lfm25_router_plan";
#[test]
fn plan() {
    let rows = calls(
        PLAN,
        "child_timeout",
        &[
            json!([31, 100]),
            json!([100, 20]),
            json!([100, 200]),
            json!([30, 10]),
            json!([-1, 10]),
            json!([100, 0]),
            json!([100, true]),
            json!([true, 2]),
        ],
    );
    for (r, n) in rows.iter().zip([1, 20, 70]) {
        assert_eq!(r["ok"], n);
    }
    rejected(&rows[3..], "ValueError");
    let plan =
        report(&root().join("docs/measurements/quant-lfm25-router38-20261015/input-plan.json"));
    assert!(plan["fit_allowed"] == true && plan["separation"]["all_passed"] == true);
    assert_eq!(plan["train"]["shape"], json!([16, 2048]));
    assert_eq!(plan["validation"]["shape"], json!([12, 1023]));
    let ptr = "/train/input_ids/0/0";
    let bad = change(
        &plan,
        ptr,
        json!(plan.pointer(ptr).unwrap().as_u64().unwrap() + 1),
    );
    let rows = batch(
        r#"
import sys,json
sys.path.insert(0,'scripts')
from lfm25_router_plan import validate_plan
for plan in json.load(sys.stdin):
    try: print(json.dumps(validate_plan(plan) is plan))
    except ValueError as e: print(json.dumps(str(e)))
"#,
        &[plan, bad],
    );
    assert_eq!(rows[0], true);
    assert!(rows[1].as_str().unwrap().contains("frozen"));
}
#[test]
fn pipeline() {
    let tmp = tempdir().unwrap();
    let faults = [
        "ok",
        "reject",
        "timeout",
        "partial",
        "cache",
        "cache_append",
        "missing",
        "passive",
        "reload",
        "exists",
        "wrong",
        "copy",
        "teacher",
    ];
    let cases = faults.map(|f| {
        let dir = tmp.path().join(f);
        fs::create_dir(&dir).unwrap();
        if f == "exists" {
            fs::create_dir(dir.join("router38")).unwrap();
            fs::write(dir.join("router38/evidence"), "preserve").unwrap();
        }
        json!([
            dir,
            f,
            if matches!(f, "ok" | "copy") {
                json!("0.5")
            } else {
                Value::Null
            }
        ])
    });
    let rows = batch(
        r#"
import sys,json,contextlib,io
from pathlib import Path
from unittest.mock import patch,Mock
from types import SimpleNamespace
sys.path[:0]=['scripts','tests/fixtures']
from router_children import runner,fake_children,install_scores
for folder,fault,selected in json.load(sys.stdin):
    with contextlib.ExitStack() as stack:
        patches=SimpleNamespace(setattr=lambda *a:stack.enter_context(patch.object(*a)))
        m,commits=runner(Path(folder),patches)
        calls=fake_children(m,patches,fault)
        install_scores(patches,selected)
        if fault=='copy': patches.setattr(m.shutil,'copyfile',Mock(side_effect=OSError('volume write failed')))
        if fault=='teacher': patches.setattr(m,'verified_teacher',Mock(side_effect=ValueError('teacher file changed')))
        if fault=='wrong': m.CACHE_SOURCE.write_bytes(b'wrong')
        with contextlib.redirect_stdout(io.StringIO()):
            try: result=m.execute({} if fault in ('teacher','wrong','exists') else {'validation':{'domains':['fixture']}})
            except (OSError,ValueError) as e: result=[type(e).__name__,str(e)]
        print(json.dumps([result,calls,commits]))
"#,
        &cases,
    );
    for (f, row) in faults.into_iter().zip(rows) {
        let dir = tmp.path().join(f).join("router38");
        let r = &row[0];
        if matches!(f, "exists" | "wrong") {
            assert_eq!(row[2], json!([]));
            assert_eq!(row[1], json!([]));
            if f == "exists" {
                assert_eq!(r[0], "FileExistsError");
                assert_eq!(fs::read(dir.join("evidence")).unwrap(), b"preserve");
            } else {
                assert!(
                    !dir.exists()
                        && r[0] == "ValueError"
                        && r[1].as_str().unwrap().contains("cache")
                );
            }
            continue;
        }
        assert_eq!(row[2], json!([true]));
        let saved = report(&dir.join("report.json"));
        assert_eq!(saved["publication"], false);
        match f {
            "ok" => {
                assert_eq!(saved, *r);
                assert_eq!(
                    row[1],
                    json!([
                        "quant-train",
                        "fit",
                        "validation-baseline",
                        "validation-alpha-025",
                        "validation-alpha-050",
                        "validation-alpha-100",
                        "final-baseline",
                        "final-alpha-050"
                    ])
                );
                assert!(r["status"] == "complete" && r["selected"] == "alpha-050");
                for k in [
                    "teacher_reused",
                    "final_quality_passed",
                    "cache_prefix_preserved",
                ] {
                    assert_eq!(r[k], true);
                }
                assert_eq!(
                    fs::read_dir(dir.join("fit-artifacts"))
                        .unwrap()
                        .filter(|e| e
                            .as_ref()
                            .unwrap()
                            .path()
                            .extension()
                            .is_some_and(|s| s == "safetensors"))
                        .count(),
                    3
                );
            }
            "reject" => {
                assert!(
                    r["stage"] == "rejected_validation" && r.get("selected") == Some(&Value::Null)
                );
                assert!(
                    !row[1]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|v| v.as_str().unwrap().starts_with("final-"))
                );
            }
            _ => {
                assert_eq!(saved["status"], "failed");
                if f != "teacher" {
                    assert_eq!(saved["final_quality_passed"], false);
                }
                assert_eq!(
                    r[0],
                    match f {
                        "timeout" => "TimeoutError",
                        "copy" => "OSError",
                        _ => "ValueError",
                    },
                    "{f} {r}"
                );
                if f == "copy" {
                    assert!(
                        r[1].as_str().unwrap().contains("volume write")
                            && saved.get("selected") == Some(&Value::Null)
                    );
                }
                if f == "teacher" {
                    assert!(
                        r[1].as_str().unwrap().contains("teacher file changed")
                            && row[1] == json!([])
                    );
                }
            }
        }
    }
}
#[test]
fn identity() {
    let scores = |kl: f64| {
        let metric = json!({"kl":kl,"ppl":10.,"teacher_ppl":9.,"tokens":1024,"labels_u32le_sha256":"a".repeat(64),"teacher":{"sha256":"b".repeat(64)}});
        json!({"status":"complete","cases":{"chat-holdout":metric,"cjk-holdout":metric}})
    };
    let base = scores(0.1);
    let candidate = scores(0.08);
    let changed = change(
        &base,
        "/cases/chat-holdout/teacher/sha256",
        json!("changed"),
    );
    let rows = calls(
        "recalibrate_lfm25_router_modal",
        "final_guard",
        &[
            json!([base, candidate]),
            json!([
                base,
                change(&candidate, "/cases/chat-holdout/ppl", json!(10.21))
            ]),
            json!([base, changed]),
            json!([{"status":"running"},changed]),
        ],
    );
    assert!(rows[0]["ok"] == true && rows[1]["ok"] == false);
    rejected(&rows[2..], "ValueError");
    let tmp = tempdir().unwrap();
    let mut files = json!({});
    for name in (2..40)
        .map(|i| format!("layer-{i}.safetensors"))
        .chain((0..12).map(|i| format!("validation-{i:02}.npy")))
        .chain(
            [
                "routing-parameters.safetensors",
                "chat-holdout.npy",
                "cjk-holdout.npy",
            ]
            .map(str::to_owned),
        )
    {
        files[&name] = json!({"bytes":name.len(),"sha256":sha(&name)});
    }
    assert_eq!(files.as_object().unwrap().len(), 53);
    let valid = json!({"status":"complete","kind":"teacher","plan_sha256":"76806e9bc30a0f196c4ac48052030d4d4acfdf726b37462e2d4706794cfdbfbb","passive_hook_control":{"bitexact":true},"files":files});
    let mut cases = vec![];
    for fault in [
        "ok",
        "report",
        "status",
        "kind",
        "plan_sha256",
        "passive",
        "files",
        "missing",
        "short",
        "bytes",
        "symlink",
    ] {
        let dir = tmp.path().join(fault);
        fs::create_dir(&dir).unwrap();
        for name in files.as_object().unwrap().keys() {
            fs::write(dir.join(name), name).unwrap();
        }
        let mut r = valid.clone();
        let key = "layer-2.safetensors";
        let p = dir.join(key);
        match fault {
            "status" | "kind" | "plan_sha256" => r[fault] = json!("wrong"),
            "passive" => r["passive_hook_control"]["bitexact"] = json!(false),
            "files" => {
                r["files"].as_object_mut().unwrap().remove(key);
            }
            "missing" => fs::remove_file(p).unwrap(),
            "short" => fs::write(p, "x").unwrap(),
            "bytes" => fs::write(p, "X".repeat(key.len())).unwrap(),
            "symlink" => {
                fs::rename(&p, dir.join("replacement")).unwrap();
                std::os::unix::fs::symlink("replacement", p).unwrap();
            }
            _ => (),
        }
        let raw = r.to_string();
        fs::write(
            dir.join("report.json"),
            if fault == "report" { "changed" } else { &raw },
        )
        .unwrap();
        cases.push(json!([dir, sha(raw)]));
    }
    let rows = batch(
        r#"
import sys,json
from pathlib import Path
sys.path.insert(0,'scripts')
import recalibrate_lfm25_router_modal as m
for folder,m.TEACHER_REPORT_SHA256 in json.load(sys.stdin):
    m.TEACHER=Path(folder)
    try: print(json.dumps(m.verified_teacher()))
    except ValueError: print('false')
"#,
        &cases,
    );
    assert_eq!(rows[0], valid);
    assert!(rows[1..].iter().all(|v| v == false));
}
