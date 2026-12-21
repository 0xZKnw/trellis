use super::*;
const MODULE: &str = "evaluate_lfm25_router";
#[test]
fn reports() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let data = |n: usize| json!({"input_ids":(0..n).map(|i|i%2).collect::<Vec<_>>(),"labels":(0..n).map(|i|1-i%2).collect::<Vec<_>>()});
    let plan =
        json!({"status":"frozen","final":{"chat-holdout":data(1024),"cjk-holdout":data(1024)}});
    save(dir, "plan.json", plan.clone());
    let output = dir.join("failed.json");
    let out = run(
        python()
            .arg("scripts/evaluate_lfm25_router.py")
            .arg("score")
            .arg("--plan")
            .arg(dir.join("plan.json"))
            .arg("--teacher-dir")
            .arg(dir)
            .arg("--candidate-dir")
            .arg(dir)
            .arg("--output")
            .arg(&output)
            .args(["--phase", "final"]),
        20,
    );
    assert!(
        !out.status.success() && out.stdout.is_empty() && report(&output)["status"] == "failed"
    );
    let v = data(1023);
    let validation = json!({"status":"frozen","validation":{"input_ids":vec![&v["input_ids"];12],"labels":vec![&v["labels"];12],"domains":domains(),"shape":[12,1023]}});
    let mut cases = vec![];
    for mode in [
        "cli",
        "interrupt",
        "duplicate",
        "unfrozen",
        "running",
        "list",
        "short",
        "validation",
        "running-report",
        "failed",
        "missing",
        "wrongplan",
        "shape",
        "sha",
        "bytes",
        "dtype",
        "kind",
    ] {
        let p = dir.join(mode);
        fs::create_dir(&p).unwrap();
        let mut input = plan.clone();
        match mode {
            "validation" => input = validation.clone(),
            "list" => input = json!([]),
            "running" => input = json!({"status":"running"}),
            "unfrozen" => input = json!({}),
            "short" => {
                input["final"]["chat-holdout"]["labels"]
                    .as_array_mut()
                    .unwrap()
                    .pop();
            }
            _ => (),
        }
        cases.push(json!([p, mode, input]));
    }
    let rows = batch(
        r#"
import sys,io,json,contextlib,hashlib,numpy as np
from pathlib import Path
from unittest.mock import patch,Mock
sys.path.insert(0,'scripts')
import evaluate_lfm25_router as s
def trial(p,mode,plan,stack):
    a,t=p/'actual',p/'teacher'
    if mode=='duplicate':
        (p/'bad').write_text('{"status":"frozen","status":"running"}')
        return s._read_json(p/'bad')
    if mode in ('unfrozen','running','list'): return s.run_score(plan,p,p)
    stack.enter_context(patch.object(s,'validate_plan',lambda p:p))
    if mode=='short': return s.run_score(plan,p,p,'final',vocabulary=2)
    phase='validation' if mode=='validation' else 'final'
    for folder in (t,a):
        folder.mkdir()
        files={}
        for name in (s.VALIDATION_NAMES if phase=='validation' else plan['final']):
            path=folder/(name+'.npy')
            x=np.zeros((1023 if phase=='validation' else 1024,2),dtype='f4')
            if mode=='cli': x=np.tile(np.array([[0,1],[2,3]],dtype='f2' if folder==a else 'f4')+int(folder==t),(512,1))
            np.save(path,x)
            files[path.name]=dict(bytes=path.stat().st_size,sha256=hashlib.sha256(path.read_bytes()).hexdigest(),shape=list(x.shape),storage_dtype=str(x.dtype))
        digest=hashlib.sha256(json.dumps(plan,sort_keys=True,separators=(',',':')).encode()).hexdigest()
        manifest=dict(status='complete',kind='teacher' if folder==t else 'quantized',plan_sha256=digest,files=files)
        if folder==a and phase=='final':
            row=files['chat-holdout.npy']
            if mode in ('running-report','failed'): manifest['status']=mode.split('-')[0]
            if mode=='missing': del files['chat-holdout.npy']
            if mode=='wrongplan': manifest['plan_sha256']='0'*64
            if mode=='shape': row['shape'][0]-=1
            if mode=='sha': row['sha256']='0'*64
            if mode=='bytes': row['bytes']-=1
            if mode=='kind': manifest['kind']='teacher'
            if mode=='dtype': row['storage_dtype']='float16'
        (folder/'report.json').write_text(json.dumps(manifest))
    original=s.run_score
    result=original(plan,t,a,phase,vocabulary=2)
    if phase=='validation': return result,s.select_candidate(result,{k:result for k in s.ALPHAS},plan[phase]['domains'])
    if mode not in ('cli','interrupt'): return result
    path=p/'plan.json'
    path.write_text(json.dumps(plan))
    output=p/'score.json'
    args=['score','--plan',str(path),'--teacher-dir',str(t),'--candidate-dir',str(a),'--output',str(output),'--phase','final']
    if mode=='interrupt':
        stack.enter_context(patch.object(s,'run_score',Mock(side_effect=KeyboardInterrupt('fixture'))))
        return s.main(args)
    stack.enter_context(patch.object(s,'run_score',lambda *a:original(*a,vocabulary=2)))
    replace=Path.replace
    transitions=[]
    def checked(src,dest):
        transitions.append(json.loads(src.read_text())['status'])
        return replace(src,dest)
    with patch.object(Path,'replace',checked),contextlib.redirect_stdout(io.StringIO()) as log: s.main(args)
    saved=output.read_bytes()
    try: s.main(args)
    except FileExistsError: blocked=True
    else: blocked=False
    same=output.read_bytes()==saved
    output.unlink()
    (a/'cjk-holdout.npy').write_bytes(b'')
    with contextlib.redirect_stdout(io.StringIO()) as failed:
        try: s.main(args)
        except (ValueError,EOFError): rejected=True
        else: rejected=False
    return result,transitions,json.loads(saved),json.loads(log.getvalue()),blocked,same,rejected,failed.getvalue()
for folder,mode,plan in json.load(sys.stdin):
    with contextlib.ExitStack() as stack:
        try: r=trial(Path(folder),mode,plan,stack)
        except (ValueError,KeyboardInterrupt) as e: r=[type(e).__name__,str(e)]
        print(json.dumps(r,allow_nan=False))
"#,
        &cases,
    );
    for (case, row) in cases.iter().zip(rows) {
        let p = Path::new(case[0].as_str().unwrap());
        match case[1].as_str().unwrap() {
            "validation" => {
                assert!(row[0]["status"] == "complete" && row[0]["overall"]["tokens"] == 12276);
                assert_eq!(row[0]["domains"].as_object().unwrap().len(), 6);
                for d in domains() {
                    let v = &row[0]["domains"][d];
                    assert!(v["tokens"] == 2046 && (v["ppl"].as_f64().unwrap() - 2.).abs() < 1e-6);
                }
                assert_eq!(row[1].get("selected"), Some(&Value::Null));
            }
            mode @ ("cli" | "interrupt") => {
                if mode == "cli" {
                    assert_eq!(row[0]["overall"]["tokens"], 2048);
                    assert_eq!(row[1], json!(["running", "complete"]));
                    for i in [0, 2, 3] {
                        assert_eq!(row[i]["status"], "complete");
                    }
                    assert!(row[4] == true && row[5] == true && row[6] == true && row[7] == "");
                } else {
                    assert_eq!(row[0], "KeyboardInterrupt");
                }
                assert_eq!(report(&p.join("score.json"))["status"], "failed");
                assert!(
                    fs::read_dir(p).unwrap().all(|v| !v
                        .unwrap()
                        .file_name()
                        .to_string_lossy()
                        .ends_with(".tmp"))
                );
            }
            _ => {
                assert_eq!(row[0], "ValueError", "{case}");
                if case[1] == "short" {
                    assert!(row[1].as_str().unwrap().contains("1024"));
                }
            }
        }
    }
}
fn domains() -> Vec<String> {
    (0..12).map(|i| format!("domain{}", i / 2)).collect()
}
fn probs(a: &[f64; 5]) -> [f64; 5] {
    let m = a.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let x = a.map(|v| (v - m).exp());
    let sum = x.iter().sum::<f64>();
    x.map(|v| v / sum)
}
#[test]
fn metrics() {
    let tmp = tempdir().unwrap();
    let mut cases = vec![json!([tmp.path(), "", "", null, 32])];
    for side in ["actual", "teacher"] {
        for fault in [
            "short",
            "extra",
            "vocab",
            "rank",
            "float64",
            "int32",
            "nan",
            "inf",
            "truncated",
            "empty",
        ] {
            cases.push(json!([tmp.path(), side, fault, null, 32]));
        }
    }
    for labels in [
        json!([]),
        json!([true]),
        json!([-1]),
        json!([5]),
        json!([1.]),
        json!("tuple"),
    ] {
        cases.push(json!([tmp.path(), "invalid", "", labels, 32]));
    }
    for n in [json!(0), json!(33), json!(true), json!(1.5)] {
        cases.push(json!([tmp.path(), "invalid", "", [0], n]));
    }
    let rows = batch(
        r#"
import sys,json,numpy as np
from pathlib import Path
from unittest.mock import patch
sys.path.insert(0,'scripts')
import evaluate_lfm25_router as s
for folder,side,f,labels,n in json.load(sys.stdin):
    p=Path(folder)
    if side=='invalid':
        try: s.score_case('absent','absent',(1,) if labels=='tuple' else labels,vocabulary=5,chunk_size=n)
        except ValueError: print('false')
        else: print('true')
        continue
    rng=np.random.default_rng(20261015)
    size=3 if side else 71
    labels=[i%5 for i in range(size)]
    x,y=rng.normal(size=(size,5)).astype('f2'),rng.normal(size=(size,5)).astype('f4')
    a,t=[p/(key+side+'.npy') for key in ('actual','teacher')]
    np.save(a,x)
    np.save(t,y)
    if side:
        path,v=(a,x) if side=='actual' else (t,y)
        if f=='short': v=v[:-1]
        if f=='extra': v=np.concatenate([v,v[:1]])
        if f=='vocab': v=v[:,:4]
        if f=='rank': v=v.flatten()
        if f in ('float64','int32'): v=v.astype(f)
        if f in ('nan','inf'): v[-1,-1]=float(f)
        np.save(path,v)
        if f in ('truncated','empty'): path.write_bytes(path.read_bytes()[:130 if f=='truncated' else 0])
        try: s.score_case(a,t,labels,vocabulary=5)
        except (ValueError,OSError,EOFError): print('false')
        else: print('true')
    else:
        chunks=[]
        finite=np.isfinite
        def watch(v,*args,**kw):
            if v.ndim==2: chunks.append(len(v))
            return finite(v,*args,**kw)
        with patch.object(np,'load',wraps=np.load) as load,patch.object(np,'isfinite',watch):
            r=s.score_case(a,t,labels,vocabulary=5)
        print(json.dumps([r,x.tolist(),y.tolist(),chunks,[c.kwargs for c in load.call_args_list],s.score_case(t,t,labels,vocabulary=5)['kl']],allow_nan=False))
"#,
        &cases,
    );
    assert!(rows[1..].iter().all(|v| v == false));
    let row = &rows[0];
    let r = &row[0];
    assert!(r["status"] == "complete" && r["tokens"] == 71);
    assert_eq!(row[3], json!([32, 32, 32, 32, 7, 7]));
    let loads = row[4].as_array().unwrap();
    assert!(
        !loads.is_empty()
            && loads
                .iter()
                .all(|v| v == &json!({"mmap_mode":"r","allow_pickle":false}))
    );
    assert_eq!(row[5].as_f64(), Some(0.));
    let matrix = |i: usize| serde_json::from_value::<Vec<[f64; 5]>>(row[i].clone()).unwrap();
    let (a, t) = (matrix(1), matrix(2));
    assert_eq!((a.len(), t.len()), (71, 71));
    let mut scores = [0.; 3];
    let mut matched = 0;
    for (i, (x, y)) in a.iter().zip(t).enumerate() {
        let (p, q) = (probs(x), probs(&y));
        scores[0] -= p[i % 5].ln();
        scores[1] -= q[i % 5].ln();
        scores[2] += q.iter().zip(p).map(|(b, a)| b * (b / a).ln()).sum::<f64>();
        let argmax = |v: &[f64; 5]| (0..5).rev().max_by(|&a, &b| v[a].total_cmp(&v[b])).unwrap();
        matched += i32::from(argmax(&p) == argmax(&q));
    }
    let [n, m, k] = scores.map(|x| x / 71.);
    assert_eq!(r["greedy_matches"], matched);
    for (key, want) in [
        ("nll", n),
        ("teacher_nll", m),
        ("kl", k),
        ("ppl", n.exp()),
        ("teacher_ppl", m.exp()),
    ] {
        assert!((r[key].as_f64().unwrap() - want).abs() <= 2e-13 * want.max(1.));
    }
    for key in ["actual", "teacher"] {
        let raw = fs::read(tmp.path().join(format!("{key}.npy"))).unwrap();
        assert_eq!(r[key]["bytes"], raw.len());
        assert_eq!(r[key]["sha256"], sha(raw));
    }
    assert_eq!(
        r["labels_u32le_sha256"],
        sha((0..71u32)
            .flat_map(|i| (i % 5).to_le_bytes())
            .collect::<Vec<_>>())
    );
}
fn panel(kl: f64) -> Value {
    let mut v = json!({});
    for i in 0..12 {
        v[format!("validation-{i:02}")] = json!({"status":"complete","tokens":2,"kl":kl,"nll":1.,"ppl":1f64.exp(),"teacher_nll":1.,"teacher_ppl":1f64.exp(),"greedy_matches":2,
        "labels_u32le_sha256":"a".repeat(64),"teacher":{"sha256":"b".repeat(64),"bytes":100},"actual":{"sha256":"c".repeat(64),"bytes":100}});
    }
    v
}
fn candidates(v: &Value) -> Value {
    json!({"0.25":v,"0.5":v,"1":v})
}
fn loss(row: &mut Value, n: f64, t: f64) {
    row["nll"] = json!(n);
    row["ppl"] = json!(n.exp());
    row["teacher_nll"] = json!(t);
    row["teacher_ppl"] = json!(t.exp());
}
#[test]
fn selection() {
    let (a, b) = ("validation-00", "validation-01");
    let mut baseline = panel(0.2);
    let mut p = panel(0.198);
    for r in baseline.as_object_mut().unwrap().values_mut() {
        loss(r, 2f64.ln(), 4f64.ln());
    }
    for r in p.as_object_mut().unwrap().values_mut() {
        loss(r, 4f64.ln(), 4f64.ln());
    }
    let mut options = candidates(&p);
    let mut cases = vec![json!([{"status":"complete","cases":baseline},options,domains()])];
    options["1"][a]["kl"] = json!(0.19);
    cases.push(json!([baseline, options, domains()]));
    for weighted in [true, false] {
        let mut base = panel(0.2);
        let mut better = panel(0.1);
        for rows in [&mut base, &mut better] {
            if weighted {
                for (k, n) in [(a, 1), (b, 9)] {
                    rows[k]["tokens"] = json!(n);
                    rows[k]["greedy_matches"] = json!(n);
                }
            } else {
                loss(&mut rows[a], 0., 0.);
                loss(&mut rows[b], 9f64.ln(), 0.);
            }
        }
        if weighted {
            better[a]["kl"] = json!(0);
            better[b]["kl"] = json!(0.3);
        } else {
            for k in [a, b] {
                loss(&mut better[k], 4f64.ln(), 0.);
            }
        }
        let mut c = candidates(&base);
        c["0.25"] = better;
        cases.push(json!([base, c, domains()]));
    }
    let base = panel(0.2);
    let list = json!(base.as_object().unwrap().values().collect::<Vec<_>>());
    cases.push(json!([list, candidates(&list), domains()]));
    cases.push(json!([panel(0.), candidates(&panel(0.)), domains()]));
    let rows = batch(
        r#"
import sys,json
sys.path.insert(0,'scripts')
from evaluate_lfm25_router import select_candidate
for base,c,domains in json.load(sys.stdin):
    r=select_candidate(base,dict(reversed(c.items())),domains)
    print(json.dumps([r,list(r['candidates'])],allow_nan=False))
"#,
        &cases,
    );
    assert_eq!(rows[0][0]["selected"], "0.25");
    assert_eq!(rows[0][1], json!(["0.25", "0.5", "1"]));
    assert!(
        rows[0][0]["candidates"]
            .as_object()
            .unwrap()
            .values()
            .all(|v| v["eligible"] == true)
    );
    assert_eq!(rows[1][0]["selected"], "1");
    for r in &rows[2..] {
        assert_eq!(r[0].get("selected"), Some(&Value::Null));
    }
    for r in &rows[2..4] {
        assert_eq!(
            r[0]["candidates"]["0.25"]["failed_domains"],
            json!(["domain0"])
        );
    }
    let chosen = &rows[2][0]["candidates"]["0.25"];
    assert!(chosen["overall"]["kl"].as_f64().unwrap() < 0.198);
    assert!((chosen["domains"]["domain0"]["kl"].as_f64().unwrap() - 0.27).abs() < 1e-12);
    assert!(
        (rows[3][0]["baseline_domains"]["domain0"]["ppl"]
            .as_f64()
            .unwrap()
            - 3.)
            .abs()
            < 1e-12
    );
    let mut bad = vec![json!([base, candidates(&base), vec!["one"; 12]])];
    for (key, value) in [
        ("status", json!("failed")),
        ("tokens", json!(0)),
        ("tokens", json!(3)),
        ("greedy_matches", json!(3)),
        ("kl", json!("__NONFINITE_NAN__")),
        ("kl", json!("__NONFINITE_INF__")),
        ("kl", json!(-0.1)),
        ("ppl", json!(100)),
        ("labels_u32le_sha256", json!("d".repeat(64))),
        ("teacher/sha256", json!("d".repeat(64))),
        ("teacher", json!([])),
    ] {
        bad.push(json!([
            base,
            change(&candidates(&base), &format!("/0.25/{a}/{key}"), value),
            domains()
        ]));
    }
    for fault in [
        "report",
        "missing",
        "extra",
        "duplicate",
        "missingalpha",
        "unknownalpha",
        "teacher_nll",
    ] {
        let mut c = candidates(&base);
        let rows = &mut c["0.25"];
        match fault {
            "report" => *rows = json!({"status":"running","cases":base}),
            "missing" => {
                rows.as_object_mut().unwrap().remove(a);
            }
            "extra" => rows["extra"] = base[a].clone(),
            "duplicate" => {
                let mut v = base[a].clone();
                v["name"] = json!(a);
                *rows = json!(vec![v; 12]);
            }
            "teacher_nll" => loss(&mut rows[a], 1., 2.),
            _ => {
                c.as_object_mut().unwrap().remove("1");
                if fault == "unknownalpha" {
                    c["0.75"] = base.clone();
                }
            }
        }
        bad.push(json!([base, c, domains()]));
    }
    rejected(&calls(MODULE, "select_candidate", &bad), "ValueError");
    for (name, args) in [
        (
            "improves_kl",
            vec![json!([0.99, 1]), json!([0.99f64.next_up(), 1])],
        ),
        (
            "domain_gate",
            vec![
                json!([1.02, 1, 4.08, 2, 4]),
                json!([1.02f64.next_up(), 1, 4, 2, 4]),
                json!([1, 1, 4.08f64.next_up(), 2, 4]),
            ],
        ),
    ] {
        for (i, r) in calls(MODULE, name, &args).iter().enumerate() {
            assert_eq!(r["ok"], i == 0);
        }
    }
}
