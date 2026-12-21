use super::*;
const MODULE: &str = "recalibrate_lfm25_router";

#[test]
fn guards() {
    let rows = calls(
        MODULE,
        "enough_samples",
        &[
            json!([2047, 2048]),
            json!([2048, 2048]),
            json!([-1, 1]),
            json!([0, 0]),
            json!([true, 1]),
            json!([1, null]),
        ],
    );
    assert!(rows[0]["ok"] == false && rows[1]["ok"] == true);
    rejected(&rows[2..], "ValueError");
    let rows = calls(MODULE, "checked_alpha", &[json!([0]), json!([1])]);
    assert!(rows[0]["ok"] == 0. && rows[1]["ok"] == 1.);
}

// Solve the augmented least-squares problem using Givens rotations, without
// forming the normal equations used by the production implementation.
fn least_squares(mut rows: Vec<[f64; 4]>) -> [f64; 3] {
    if rows.len() < 2 {
        return [0.; 3];
    }
    let ridge = (rows
        .iter()
        .flat_map(|x| &x[..3])
        .map(|x| x * x)
        .sum::<f64>()
        / 30.)
        .sqrt();
    for i in 0..3 {
        let mut r = [0.; 4];
        r[i] = ridge;
        rows.push(r);
    }
    for i in 0..3 {
        for j in i + 1..rows.len() {
            let (a, b) = (rows[i][i], rows[j][i]);
            if b == 0. {
                continue;
            }
            let d = a.hypot(b);
            let (top, bottom) = rows.split_at_mut(j);
            for (x, y) in top[i][i..].iter_mut().zip(&mut bottom[0][i..]) {
                (*x, *y) = ((a * *x + b * *y) / d, (a * *y - b * *x) / d);
            }
        }
    }
    let mut x = [0.; 3];
    for i in (0..3).rev() {
        x[i] = (rows[i][3] - (i + 1..3).map(|k| rows[i][k] * x[k]).sum::<f64>()) / rows[i][i];
    }
    x
}
#[test]
#[cfg_attr(not(feature = "torch"), ignore = "requires Torch")]
fn equations() {
    let mut cases = vec![];
    for mode in [
        "scalar",
        "bias",
        "ties",
        "cold",
        "zero_energy",
        "identical",
        "rank",
        "random",
        "random",
        "random",
        "random",
        "random",
    ] {
        cases.push(json!([mode, {}]));
    }
    for alpha in [0., 0.25, 0.5, 1.] {
        cases.push(json!(["alpha", alpha]));
    }
    for mode in [
        "empty",
        "flat",
        "rows",
        "source",
        "shortbias",
        "integer",
        "nan",
        "inf",
        "overflow",
        "derived",
        "dtype",
        "transpose",
        "bad_delta",
        "fp16",
    ] {
        cases.push(json!([mode, {}]));
    }
    for v in [
        json!(-1),
        json!(2),
        json!("__INF__"),
        json!("__NAN__"),
        json!(true),
        Value::Null,
    ] {
        cases.push(json!(["alpha", v]));
    }
    for (name, values) in [
        ("min_samples", json!([0, true])),
        ("top_k", json!([0, 3, true])),
        ("rho", json!([0, -1, "__NAN__", "__INF__"])),
    ] {
        for v in values.as_array().unwrap() {
            cases.push(json!(["invalid",{(name):v}]));
        }
    }
    let rows = batch(
        r#"
import sys,json,torch,numpy as np
sys.path[:0]=['scripts','tests/fixtures']
from router_inputs import captures,target as m
rng=np.random.default_rng(38)
def trial(f,arg):
    if f in ('alpha','dtype','transpose','bad_delta','fp16'):
        w=torch.tensor([[0.,-0.,2.],[3.,-4.,5.]],dtype=torch.float16)
        d=torch.ones((2,3),dtype=torch.float64)
        if f=='dtype': w,arg=w.float(),0
        if f=='transpose': d,arg=d.T,1
        if f=='bad_delta': d,arg=d*float('nan'),0
        if f=='fp16': d,arg=d*1e10,1
        out=m.alpha_weight(w,d*1e300 if arg==0 else d,arg)
        return [out.numpy().view('uint16').tolist(),out.data_ptr()!=w.data_ptr(),m.tensor_sha(w),m.tensor_sha(torch.tensor(-877912083,dtype=torch.int32))]
    x,q,s,b=captures()
    options={'top_k':1,'min_samples':2}
    if f=='random':
        x,q,s,b=map(torch.from_numpy,[rng.normal(size=(17,3)),*rng.normal(size=(2,17,4)),rng.normal(size=4)*.2])
        options['top_k']=2
    elif f=='bias':
        x,q,s,b=torch.ones((3,1),dtype=torch.float16),torch.zeros((3,2)),torch.tensor([[10,2]]*3,dtype=torch.bfloat16),torch.tensor([0.,1.])
        options['min_samples']=3
    elif f=='ties': x,q,s=torch.ones((2,1)),-torch.ones((2,2)),torch.zeros((2,2))
    elif f=='cold': options['min_samples']=3
    elif f=='zero_energy': x=x*0
    elif f in ('identical','rank'):
        x=x.expand(-1,3)
        if f=='identical': q=s
    elif f=='overflow': x=x.double()*1e200
    elif f=='derived':
        x=torch.ones((3,1),dtype=torch.float64)
        q,s,b=x*0,x*1e200,torch.zeros(1)
    elif f!='scalar':
        options.update(min_samples=1)
        options.update(arg)
        if f=='empty': x,q,s=x[:0],q[:0],s[:0]
        elif f=='flat': x=x.flatten()
        elif f=='rows': q,s=q[:2],s[:2]
        elif f=='source': s=s[:,:1]
        elif f=='shortbias': b=b[:1]
        elif f=='integer': x=x.long()
        elif f=='nan': s[0,0]=float('nan')
        elif f=='inf': b[0]=float('inf')
    vals=[x,q,s,b]
    saved=[t.clone() for t in vals]
    delta,stats=m.fit_delta(*vals,**options)
    return [delta.tolist(),stats,str(delta.dtype),all(torch.equal(t,u) for t,u in zip(saved,vals)),[t.tolist() for t in saved]]
for f,arg in json.load(sys.stdin):
    try: result=trial(f,arg)
    except ValueError as e: result={'error':str(e)}
    print(json.dumps(result,allow_nan=False))
"#,
        &cases,
    );
    for (i, (case, r)) in cases.iter().zip(rows).enumerate() {
        let mode = case[0].as_str().unwrap();
        if i >= 16 {
            let msg = r["error"].as_str().unwrap_or_else(|| panic!("{case}: {r}"));
            if mode == "overflow" {
                assert!(msg.contains('H'));
            }
            if mode == "derived" {
                assert!(msg.contains("nonfinite fit statistics"));
            }
            continue;
        }
        if mode == "alpha" {
            let a = case[1].as_f64().unwrap();
            let bits = |v: f64| half::f16::from_f64(v).to_bits();
            let orig = [0., -0., 2., 3., -4., 5.];
            let want = orig.map(|v| bits(if a == 0. { v } else { v + a }));
            assert_eq!(r[0], json!([&want[..3], &want[3..]]));
            assert_eq!(r[1], true);
            assert_eq!(
                r[2],
                sha(orig
                    .map(bits)
                    .into_iter()
                    .flat_map(u16::to_le_bytes)
                    .collect::<Vec<_>>())
            );
            assert_eq!(r[3], sha((-877912083i32).to_le_bytes()));
            continue;
        }
        let delta: Vec<Vec<f64>> = serde_json::from_value(r[0].clone()).unwrap();
        let stats = &r[1];
        let experts = stats["per_expert"].as_array().unwrap();
        assert!(r[2] == "torch.float64" && r[3] == true && stats["quality_validation"] == false);
        assert_eq!(experts.len(), delta.len());
        if mode == "random" {
            type Inputs = ([[f64; 3]; 17], [[f64; 4]; 17], [[f64; 4]; 17], [f64; 4]);
            let (x, q, s, b): Inputs = serde_json::from_value(r[4].clone()).unwrap();
            assert_eq!(delta.len(), 4);
            for e in 0..4 {
                let mut selected = vec![];
                for j in 0..17 {
                    let scores = std::array::from_fn(|k| 1. / (1. + (-s[j][k]).exp()) + b[k]);
                    if mlxl3_regression::expert_rank(scores, e) < 2 {
                        selected.push([x[j][0], x[j][1], x[j][2], s[j][e] - q[j][e]]);
                    }
                }
                assert_eq!(experts[e]["samples"], selected.len());
                assert_eq!(delta[e].len(), 3);
                for (v, w) in delta[e].iter().zip(least_squares(selected)) {
                    assert!((v - w).abs() <= 1e-11 * (1. + w.abs()));
                }
            }
            continue;
        }
        assert_eq!(delta.len(), 2);
        if matches!(mode, "rank" | "identical") {
            assert!(delta.iter().all(|v| {
                v.len() == 3
                    && v.iter()
                        .all(|x| x.is_finite() && (mode == "rank" || *x == 0.))
            }));
            continue;
        }
        let (samples, want) = match mode {
            "scalar" => {
                assert_eq!(stats["fitted_experts"], 2);
                assert!(experts[0]["ridge_lambda"] == 0.5 && experts[1]["ridge_lambda"] == 1.);
                ([2, 2], [18. / 11., 9. / 11.])
            }
            "bias" => ([0, 3], [0., 2. / 1.1]),
            "ties" => ([2, 0], [1. / 1.1, 0.]),
            _ => {
                assert!(experts.iter().all(|v| v["status"] == mode));
                ([2, 2], [0.; 2])
            }
        };
        for j in 0..2 {
            assert_eq!(experts[j]["samples"], samples[j]);
            assert_eq!(delta[j].len(), 1);
            assert!((delta[j][0] - want[j]).abs() < 1e-11);
        }
    }
}

#[test]
#[cfg_attr(not(feature = "torch"), ignore = "requires Torch")]
fn exports() {
    let tmp = tempdir().unwrap();
    let mut cases = vec![];
    for (cli, faults) in [
        (
            false,
            &[
                "ok",
                "missing",
                "extra",
                "shape",
                "dtype",
                "index",
                "duplicate",
                "inside",
                "write",
                "corrupt",
                "partial",
            ][..],
        ),
        (
            true,
            &[
                "ok",
                "absent",
                "interrupt",
                "stale",
                "teacher",
                "quant",
                "extra",
                "missing",
                "layers",
            ][..],
        ),
    ] {
        for f in faults {
            let p = tmp.path().join(cases.len().to_string());
            fs::create_dir(&p).unwrap();
            cases.push(json!([p, cli, f]));
        }
    }
    let rows = batch(
        r#"
import sys,io,json,contextlib,torch
from pathlib import Path
from unittest.mock import patch,Mock
from types import SimpleNamespace
import safetensors.torch as st
from mlxl3_quantizer.checkpoint import validate_checkpoint_files
sys.path[:0]=['scripts','tests/fixtures']
from router_inputs import target as m,fixture_checkpoint,cli_fixture,directory_sha,save_file
def trial(p,cli,f,stack):
    patches=SimpleNamespace(setattr=lambda *a:stack.enter_context(patch.object(*a)))
    src,out=p/'source',p/'output'
    if cli:
        src,t,q,out,g=cli_fixture(p,patches)
        if f=='stale': save_file({k:v+1 for k,v in g.items()},q/'routing-parameters.safetensors')
        if f in ('teacher','quant','extra'):
            path=(t if f=='teacher' else q)/'layer-2.safetensors'
            vals=st.load_file(path)
            if f=='extra': vals['surprise']=torch.ones(1)
            else:
                key='x' if f=='quant' else 'zsource'
                vals[key]=vals[key].float()
            save_file(vals,path)
        if f=='missing': (q/'layer-3.safetensors').unlink()
        if f=='layers': patches.setattr(m,'LAYERS',tuple(range(2,40)))
        if f=='interrupt': patches.setattr(m,'_owners',Mock(side_effect=KeyboardInterrupt()))
        def invoke():
            if f=='absent': return m.run(src,p/'absent',q,out)
            if f=='interrupt': return m.run(src,t,q,out)
            return m.main([str(x) for x in (src,t,q,out)])
    else:
        g=fixture_checkpoint(src)
        key=next(iter(g))
        if f=='ok': g={k:v+.5 for k,v in g.items()}
        if f=='missing': del g[key]
        if f=='extra': g[key.replace('.2.','.4.')]=g[key].clone()
        if f=='shape': g[key]=torch.ones((3,2),dtype=torch.float16)
        if f=='dtype': g[key]=g[key].float()
        if f=='index': (src/'model.safetensors.index.json').write_text('{"weight_map":{}}')
        if f=='duplicate': save_file(g,src/'model-duplicate.safetensors')
        if f=='inside': out=src/'new'
        if f in ('write','corrupt','partial'):
            written=[]
            def save(values,path,**kw):
                if f=='write': raise OSError('disk full')
                if f=='partial' and written: raise OSError('second shard interrupted')
                if f=='corrupt':
                    k=next(k for k in values if k.endswith('.trellis'))
                    values={**values,k:values[k]+1}
                save_file(values,path,**kw)
                written.append(path)
            patches.setattr(st,'save_file',save)
        def invoke(): return m.export_checkpoint(src,out,g)
    before=directory_sha(src)
    try: report=invoke()
    except (ValueError,OSError,KeyboardInterrupt) as e:
        return [type(e).__name__,str(e),before==directory_sha(src),len(st.load_file(written[0])) if f=='partial' and written else 0]
    if cli:
        evidence={k:sorted(st.load_file(c['gatefile'])) for k,c in report['candidates'].items()}
    else:
        validate_checkpoint_files(out)
        evidence=[m._owners(out)==m._owners(src),{k:[m.tensor_sha(st.load_file(out/name)[k]),m.tensor_sha(g[k] if k in g else st.load_file(src/name)[k])] for k,name in m._owners(src).items()}]
    saved=directory_sha(out)
    try: invoke()
    except FileExistsError: blocked=True
    else: blocked=False
    return [report,evidence,before==directory_sha(src),blocked and saved==directory_sha(out)]
for folder,cli,f in json.load(sys.stdin):
    with contextlib.ExitStack() as stack,contextlib.redirect_stdout(io.StringIO()):
        result=trial(Path(folder),cli,f,stack)
    print(json.dumps(result,allow_nan=False))
"#,
        &cases,
    );
    let keys = [2, 3].map(|i| format!("model.layers.{i}.feed_forward.gate.weight"));
    for (case, r) in cases.iter().zip(rows) {
        let p = Path::new(case[0].as_str().unwrap());
        let cli = case[1] == true;
        let f = case[2].as_str().unwrap();
        let out = if f == "inside" {
            p.join("source/new")
        } else {
            p.join("output")
        };
        assert_eq!(r[2], true, "{case}");
        let file = out.join(if cli {
            "report.json"
        } else {
            "router-export.json"
        });
        if f != "ok" {
            let kind = r[0].as_str().unwrap();
            match f {
                "interrupt" => assert_eq!(kind, "KeyboardInterrupt"),
                "absent" => assert_eq!(kind, "FileNotFoundError"),
                "corrupt" => {
                    assert!(kind == "ValueError" && r[1].as_str().unwrap().contains("tensor bytes"))
                }
                "partial" => assert!(
                    kind == "OSError"
                        && r[1].as_str().unwrap().contains("second shard")
                        && r[3].as_u64().unwrap() > 0
                ),
                "write" => assert_eq!(kind, "OSError"),
                _ => assert!(
                    matches!(kind, "ValueError" | "FileNotFoundError"),
                    "{case} {r}"
                ),
            }
            if cli || out.exists() {
                let saved = report(&file);
                assert_eq!(saved["status"], "failed");
                if cli {
                    assert_eq!(saved["publication"], false);
                    assert!(saved["candidates"].as_object().unwrap().is_empty());
                }
                if f == "partial" {
                    assert_eq!(saved["shards"].as_object().unwrap().len(), 1);
                }
            }
            continue;
        }
        let saved = report(&file);
        assert_eq!(saved, r[0]);
        assert_eq!(saved["status"], "complete");
        assert_eq!(r[3], true);
        if cli {
            assert_eq!(saved["quality_validation"], false);
            assert_eq!(saved["candidates"].as_object().unwrap().len(), 3);
            for name in ["alpha-025", "alpha-050", "alpha-100"] {
                let c = &saved["candidates"][name];
                assert!(Path::new(c["checkpointdir"].as_str().unwrap()).is_dir());
                assert_eq!(
                    c["gatefile_sha256"],
                    sha(fs::read(c["gatefile"].as_str().unwrap()).unwrap())
                );
                assert_eq!(r[1][name], json!(keys));
            }
        } else {
            assert_eq!(saved["publication"], false);
            assert_eq!(saved["gate_sha256"].as_object().unwrap().len(), 2);
            for k in &keys {
                assert!(saved["gate_sha256"].get(k).is_some());
            }
            assert_eq!(saved["non_gate_sha256"].as_object().unwrap().len(), 6);
            assert_eq!(r[1][0], true);
            let pairs = r[1][1].as_object().unwrap();
            assert!(pairs.len() == 8 && pairs.values().all(|v| v[0].is_string() && v[0] == v[1]));
            for name in [
                "config.json",
                "quantization_config.json",
                "model.safetensors.index.json",
                "tokenizer.json",
            ] {
                assert_eq!(
                    fs::read(out.join(name)).unwrap(),
                    fs::read(p.join("source").join(name)).unwrap()
                );
            }
        }
    }
}
