use super::*;
const MODAL: &str = "diagnose_lfm25_routes_modal";
const ROUTES: &str = "diagnose_lfm25_routes";
#[test]
#[cfg_attr(not(feature = "torch"), ignore = "requires Torch")]
fn buffers() {
    let faults = [
        "empty",
        "missing",
        "shape",
        "ids_dtype",
        "weights_dtype",
        "nan",
        "inf",
        "zero",
        "negative",
        "range",
        "duplicate",
        "mass",
    ];
    let mut args = faults.map(|f| json!(["validate", f])).to_vec();
    for f in [
        "out_of_range",
        "skipped",
        "nested",
        "missing",
        "duplicate",
        "outside",
        "batch",
        "dtype",
    ] {
        args.push(json!(["align", f]));
    }
    for replay in ["raw", "replay", "ids"] {
        for fail in [false, true] {
            args.push(json!([replay, fail]));
        }
    }
    args.push(json!(["comparison", false]));
    let rows = batch(
        r#"
import sys,json,torch
from types import SimpleNamespace as NS
from unittest.mock import patch
sys.path[:0]=['scripts','tests/fixtures']
import diagnose_lfm25_routes as m
from route_model import module,routes
def trial(kind,f):
    a=module()
    original=a.routing_fn
    data=routes()
    ids,w=data['layer']
    if kind=='validate':
        if f=='empty': data.clear()
        elif f=='missing': data['other']=data.pop('layer')
        elif f=='shape': data['layer']=ids[:2],w[:2]
        elif f=='ids_dtype': data['layer']=ids.int(),w
        elif f=='weights_dtype': data['layer']=ids,w.float()
        elif f in ('range','duplicate'): ids[0,0]=64 if f=='range' else ids[0,1]
        else: w[0,0]={'zero':0,'negative':-1,'mass':1,'nan':float('nan'),'inf':float('inf')}[f]
        try: m.validate_routes(data,('layer',),3)
        except ValueError: return 'ValueError'
        return None
    if kind=='comparison':
        ids[0]=ids[0].flip(0)
        first=m.route_comparison(routes(),data,3)['layer']
        ids[1,0]=5
        second=m.route_comparison(routes(),data,3)['layer']
        calls=[]
        cfg=NS(**{k:k for k in ('gate_tensor','router_logits_bsz1','routed_scaling_factor','gate_tensor_t','gate_i8','gate_sb')})
        sys.modules['exllamav3.ext']=NS(exllamav3_ext=NS(routing_sel_norm=lambda *a:calls.append(a)))
        sys.modules['exllamav3.modules.block_sparse_mlp_routing']=NS(ROUTING_ACT_SIGMOID=0,_gate_t=lambda obj:calls.append(obj is cfg))
        m.cuda_selected_weights(cfg,'hidden','ids','weights')
        return first,second,calls
    def call(n=0,batch=1): return a.routing_fn(batch,None,torch.tensor(n),{})
    if kind=='align':
        try:
            with m.RouteCapture({'layer':a},3) as c:
                if f=='outside': call()
                else:
                    c.begin({'skipped':1,'out_of_range':3}.get(f,0))
                    if f=='nested': c.begin(0)
                    if f=='missing': c.finish()
                    if f=='batch': call(batch=2)
                    if f=='dtype':
                        a.routing_fn.__kwdefaults__['original']=lambda *_:(torch.zeros(1,4),torch.zeros(1,4))
                        call()
                    if f=='duplicate':
                        call()
                        call()
        except ValueError: return a.routing_fn is original
        return None
    c=m.RouteCapture({'layer':a},3,routes(offset=4) if kind!='raw' else None,ids_only=kind=='ids')
    seen=[]
    values=[]
    def normalize(cfg,x,ids,w):
        seen.append([x.item(),ids.tolist()])
        w.copy_(torch.tensor([[.5,.125,.25,.125]],dtype=torch.float16))
    try:
        with patch.object(m,'cuda_selected_weights',normalize),c:
            for n in range(3):
                c.begin(n)
                i,v=call(n)
                values.append([i.data_ptr()==a.ids.data_ptr(),v.data_ptr()==a.weights.data_ptr(),i.tolist(),v.tolist()])
                c.finish()
                if f and n==1: raise RuntimeError('interrupted')
            result=[v.view(torch.uint8).flatten().tolist() for v in c.payload()['layer']]
    except RuntimeError as err:
        if str(err)!='interrupted': raise
        try: c.payload()
        except ValueError as e: result=str(e)
        else: result=None
    return a.routing_fn is original,values,seen,result
for args in json.load(sys.stdin): print(json.dumps(trial(*args),allow_nan=False))
"#,
        &args,
    );
    for (a, r) in args.iter().zip(rows) {
        match a[0].as_str().unwrap() {
            "validate" => assert_eq!(r, "ValueError"),
            "align" => assert_eq!(r, true),
            "comparison" => {
                assert!(
                    r[0]["changed_top4_sets"] == 0
                        && r[0]["same_order"] == 2
                        && r[0]["bitexact"] == false
                        && r[1]["changed_top4_sets"] == 1
                );
                assert_eq!(
                    r[2],
                    json!([
                        true,
                        [
                            "hidden",
                            "gate_tensor",
                            "router_logits_bsz1",
                            "ids",
                            "weights",
                            "routed_scaling_factor",
                            "gate_tensor_t",
                            0,
                            "gate_i8",
                            "gate_sb"
                        ]
                    ])
                );
            }
            mode => {
                let n = if a[1] == true { 2 } else { 3 };
                let offset = if mode == "raw" { 0 } else { 4 };
                let w = if mode == "ids" {
                    [0.5, 0.125, 0.25, 0.125]
                } else {
                    [0.125, 0.25, 0.125, 0.5]
                };
                assert_eq!(r[0], true);
                assert_eq!(r[1].as_array().unwrap().len(), n);
                assert_eq!(
                    r[2].as_array().unwrap().len(),
                    if mode == "ids" { n } else { 0 }
                );
                let mut bytes = vec![];
                for i in 0..n {
                    let ids = [(i + offset) as i64, 10, 20, 30];
                    assert_eq!(r[1][i], json!([true, true, [ids], [w]]));
                    if mode == "ids" {
                        assert_eq!(r[2][i], json!([i, [ids]]));
                    }
                    bytes.extend(ids.into_iter().flat_map(i64::to_le_bytes));
                }
                if n == 2 {
                    assert!(r[3].as_str().unwrap().contains("incomplete"));
                } else {
                    let weights = w
                        .map(half::f16::from_f64)
                        .into_iter()
                        .flat_map(|x| x.to_bits().to_le_bytes())
                        .collect::<Vec<_>>()
                        .repeat(3);
                    assert_eq!(r[3], json!([bytes, weights]));
                }
            }
        }
    }
}
#[test]
#[cfg_attr(not(feature = "torch"), ignore = "requires Torch")]
fn decode() {
    let tmp = tempdir().unwrap();
    let cases = inputs(
        tmp.path(),
        &[
            "float16",
            "float32",
            "bfloat16",
            "interrupt",
            "shape",
            "nonfinite",
            "entry",
            "kl",
            "ok",
            "own_replay",
            "ids_control",
            "wrong_imposition",
            "not_fused",
        ],
    );
    let rows = batch(
        r#"
import sys,json,contextlib,io,torch,numpy as np
from pathlib import Path
from types import SimpleNamespace as NS
from unittest.mock import patch
sys.path[:0]=['scripts','tests/fixtures']
import diagnose_lfm25_routes as m
from route_model import module,install
torch.set_num_threads(1)
def trial(p,f,stack):
    plan={'windows':{k:list(range(1024)) for k in m.WINDOW_HASHES},'shards':m.V2_SHARDS.copy()}
    out=p/'output'
    if f=='kl':
        a,b=p/'a.npy',p/'b.npy'
        np.save(a,np.log(np.array([[.75,.25]]*2)))
        np.save(b,np.log(np.array([[.5,.5]]*2)))
        r=[m.compare_logits(a,b),m.compare_logits(a,a)]
        np.save(a,np.zeros((1,2)))
        for bad in (np.empty((0,2)),np.array([0,1]),np.array([[np.nan,0]]),np.zeros((2,3))):
            np.save(b,bad)
            try: m.compare_logits(a,b)
            except ValueError: r.append(True)
        return r
    if f=='entry':
        (p/'plan').write_text('{"invalid":true}')
        try: m.main([str(p/'plan'),str(out)])
        except ValueError:
            before=(out/'report.json').read_bytes()
            try: m.run(plan,out)
            except FileExistsError: return before==(out/'report.json').read_bytes()
        return False
    if f in ('ok','own_replay','ids_control','wrong_imposition','not_fused'):
        patches=NS(setattr=lambda *a:stack.enter_context(patch.object(*a)),setitem=lambda dic,k,v:stack.enter_context(patch.dict(dic,{k:v})))
        folder,live,events,calls=install(p,patches,f)
        try: result=m.run(plan,out,folder)['status']
        except ValueError: result='ValueError'
        return result,len(live),events,calls
    a=module()
    original=a.routing_fn
    seen=[]
    def forward(tokens,params):
        seen.append([params['past_len'],params['attn_mode'],params['batch_shape']])
        ids,w=a.routing_fn(1,None,tokens.flatten()[0],params)
        if f=='interrupt': raise RuntimeError('injected')
        if f=='shape': return torch.zeros(128,dtype=torch.float16)
        if f=='nonfinite': return torch.full((128000,),float('inf'),dtype=torch.float16)
        return torch.full((1,1,128000),float(ids[0,0])+float(w[0,0]),dtype=getattr(torch,f))
    path=p/'logits.npy'
    def run(): return m.decode_window(NS(forward=forward),object(),[0,1,2],{'layer':a},path)
    try: payload,result=run()
    except (RuntimeError,ValueError) as e: return type(e).__name__,a.routing_fn is original
    values=np.load(path,allow_pickle=False)
    try: run()
    except FileExistsError: blocked=True
    else: blocked=False
    return result,seen,values.shape,bool(np.isfinite(values).all()),values[:,0].tolist(),payload['layer'][0][2,0].item(),m.artifact(path)['sha256'],blocked
for folder,f,digest in json.load(sys.stdin):
    m.WINDOW_HASHES=dict.fromkeys(('window1','window5'),digest)
    with contextlib.ExitStack() as stack,contextlib.redirect_stdout(io.StringIO()):
        r=trial(Path(folder),f,stack)
    print(json.dumps(r,allow_nan=False))
"#,
        &cases,
    );
    for (a, r) in cases.iter().zip(rows) {
        let p = Path::new(a[0].as_str().unwrap());
        let f = a[1].as_str().unwrap();
        match f {
            "float16" | "float32" | "bfloat16" => {
                assert_eq!(r[0]["routes"]["layers"], 1);
                assert_eq!(r[0]["compute_dtypes"], json!([format!("torch.{f}")]));
                assert_eq!(
                    r[1],
                    json!(
                        (0..3)
                            .map(|i| json!([i, "flash_attn", [1, 3]]))
                            .collect::<Vec<_>>()
                    )
                );
                assert!(
                    r[2] == json!([3, 128000])
                        && r[3] == true
                        && r[4] == json!([0.125, 1.125, 2.125])
                        && r[5] == 2
                        && r[7] == true
                );
                assert_eq!(r[0]["sha256"], sha(fs::read(p.join("logits.npy")).unwrap()));
                assert_eq!(r[0]["sha256"], r[6]);
            }
            "shape" | "nonfinite" | "interrupt" => {
                assert!(
                    (r[0] == "ValueError" || r[0] == "RuntimeError")
                        && r[1] == true
                        && !p.join("logits.routes.safetensors").exists()
                );
            }
            "kl" => {
                let k = 0.75 * 1.5f64.ln() + 0.25 * 0.5f64.ln();
                assert!(
                    r[0]["tokens"] == 2
                        && r[0]["greedy_matches"] == 2
                        && (r[0]["kl"].as_f64().unwrap() - k).abs() < 1e-14
                );
                assert_eq!(r[1]["kl"].as_f64(), Some(0.));
                assert_eq!(&r.as_array().unwrap()[2..], vec![json!(true); 4]);
            }
            _ => {
                let saved = report(&p.join("output/report.json"));
                if f == "entry" {
                    assert!(
                        r == true
                            && saved["status"] == "failed"
                            && saved["causal_interpretation"] == false
                    );
                    continue;
                }
                assert_eq!(r[1], 0);
                assert_eq!(
                    r[2],
                    json!(["load-source", "unload-source", "load-v2", "unload-v2"])
                );
                if !matches!(f, "ok" | "ids_control") {
                    assert!(r[0] == "ValueError" && saved["status"] == "failed");
                    continue;
                }
                assert!(
                    r[0] == "complete"
                        && saved["status"] == "complete"
                        && saved["causal_interpretation"] == false
                );
                assert_eq!(
                    saved["ids_only"],
                    if f == "ok" {
                        "approved"
                    } else {
                        "not_executed_control_failed"
                    }
                );
                assert_eq!(saved["arms"].get("source_ids").is_some(), f == "ok");
                for key in ["window1", "window5"] {
                    assert_eq!(saved["arms"]["own_routes"][key]["replay_bitexact"], true);
                }
                if f == "ok" {
                    assert!(
                        r[3].as_array().unwrap().len() == 12
                            && r[3][0] == "source"
                            && r[3][1] == "source"
                    );
                }
            }
        }
    }
}
#[test]
fn image() {
    tuning::check_image(MODAL);
}
fn digest() -> String {
    sha((0..1024u32).flat_map(u32::to_le_bytes).collect::<Vec<_>>())
}
#[test]
fn plan() {
    let mut args = vec![];
    for total in 1..25 {
        for n in -1..=total {
            args.push(json!([n, total]));
        }
    }
    for (a, r) in args.iter().zip(calls(ROUTES, "checked_position", &args)) {
        if a[0] == -1 || a[0] == a[1] {
            assert_eq!(r["error"], "ValueError");
        } else {
            assert_eq!(r["ok"], a[0]);
        }
    }
    let cases = [
        "ok", "extra", "window", "short", "bool", "negative", "padding", "shard", "sha", "tokens",
        "shards",
    ]
    .map(|f| json!([f, digest()]));
    let rows = batch(
        r#"
import sys,json
sys.path.insert(0,'scripts')
import diagnose_lfm25_routes as m
original=m.WINDOW_HASHES
for f,digest in json.load(sys.stdin):
    m.WINDOW_HASHES=dict.fromkeys(('window1','window5'),digest)
    w={k:list(range(1024)) for k in m.WINDOW_HASHES}
    s=m.V2_SHARDS.copy()
    k=next(iter(s))
    data=dict(windows=w,shards=s)
    if f=='extra': data['extra']=True
    elif f=='window': w['wrong']=w.pop('window1')
    elif f=='short': w['window1'].pop()
    elif f=='shard': s['../wrong.safetensors']=s.pop(k)
    elif f in ('sha','shards'): s[k]=('z' if f=='sha' else '0')*64
    else: w['window1'][0]={'bool':True,'negative':-1,'padding':125017,'tokens':8,'ok':0}[f]
    try: result=m.validate_plan(data)
    except ValueError: result=None
    print(json.dumps([original,result]))
"#,
        &cases,
    );
    assert_eq!(
        rows[0][0],
        json!({"window1":"bdafc8c2a7c8ef0322c186013d1b99f7bff96c45fc91f47e9125e9c98fd62061","window5":"23b146a0a8b43a1b0495f9fc9bd6882e7ed628be7cd7c7aa4751082dade7f7a4"})
    );
    assert_eq!(rows[0][1]["windows"]["window1"][0], 0);
    assert!(rows[1..].iter().all(|v| v[1].is_null()));
}
fn complete() -> Value {
    let record = json!({"shape":[1024,128000],"dtype":"float16","bytes":262144128,"sha256":"0".repeat(64),"routes":{"bytes":100,"layers":38,"tokens_per_layer":1024,"top_k":4},"replay_bitexact":true});
    let mut arms = json!({});
    for key in ["source", "normal", "own_routes", "source_routes"] {
        arms[key] = json!({"window1":record,"window5":record});
    }
    json!({"status":"complete","ids_only":"not_executed_binding_absent","arms":arms})
}
#[test]
fn evidence() {
    let mut r = complete();
    let mut cases = vec![];
    for (key, k) in [("/arms", "source"), ("/arms/source", "window1")] {
        let mut d = r.clone();
        d.pointer_mut(key)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .remove(k);
        cases.push(d);
    }
    for (k, v) in [
        ("shape", json!([0, 128000])),
        ("bytes", json!(0)),
        ("routes/layers", json!(37)),
        ("replay_bitexact", json!(false)),
    ] {
        cases.push(change(&r, &format!("/arms/own_routes/window1/{k}"), v));
    }
    r["ids_only"] = json!("approved");
    for k in ["own_ids", "source_ids"] {
        r["arms"][k] = r["arms"]["normal"].clone();
    }
    for item in r["arms"]["own_ids"].as_object_mut().unwrap().values_mut() {
        item["normal_comparison"] = json!({"kl":0.,"tokens":1024,"greedy_matches":1024});
    }
    for (k, v) in [("kl", json!("__NAN__")), ("tokens", json!(0))] {
        cases.push(change(
            &r,
            &format!("/arms/own_ids/window1/normal_comparison/{k}"),
            v,
        ));
    }
    let mut missing = r.clone();
    missing["arms"]
        .as_object_mut()
        .unwrap()
        .remove("source_ids");
    cases.extend([missing, r]);
    let rows = batch(
        r#"
import sys,json
sys.path.insert(0,'scripts')
from diagnose_lfm25_routes_modal import validate_result
for d in json.load(sys.stdin):
    try: r=validate_result(d) is d
    except ValueError: r=None
    print(json.dumps(r))
"#,
        &cases,
    );
    assert!(rows[..9].iter().all(Value::is_null) && rows[9] == true);
}
fn inputs(tmp: &Path, faults: &[&str]) -> Vec<Value> {
    faults
        .iter()
        .map(|f| {
            let p = tmp.join(f);
            fs::create_dir(&p).unwrap();
            json!([p, f, digest()])
        })
        .collect()
}
#[test]
fn recovery() {
    let tmp = tempdir().unwrap();
    let mut cases = inputs(
        tmp.path(),
        &[
            "ok",
            "timeout",
            "error",
            "incomplete",
            "invalid_json",
            "partial_complete",
            "missing",
            "empty",
            "bytes",
            "sha",
            "none",
            "append",
            "replace",
            "remove",
        ],
    );
    for case in &mut cases {
        let mut data = complete();
        if case[1] == "incomplete" {
            data["status"] = json!("running");
        }
        if case[1] == "partial_complete" {
            data["arms"].as_object_mut().unwrap().remove("source");
        }
        case.as_array_mut().unwrap().push(data);
    }
    let rows = batch(
        r#"
import sys,json,hashlib,io,contextlib
from pathlib import Path
from types import SimpleNamespace
sys.path.insert(0,'scripts')
import diagnose_lfm25_routes as m,diagnose_lfm25_routes_modal as worker
def trial(p,f,digest,record):
    m.WINDOW_HASHES=dict.fromkeys(('window1','window5'),digest)
    plan=dict(windows={k:list(range(1024)) for k in m.WINDOW_HASHES},shards=m.V2_SHARDS.copy())
    cache=worker.TUNE_CACHE=p/'cache'
    raw=b'frozen-cache-fixture'
    worker.CACHE_BYTES=len(raw)
    worker.CACHE_SHA256=hashlib.sha256(raw).hexdigest()
    if f!='missing': cache.write_bytes({'empty':b'','bytes':raw+b'x','sha':b'x'*len(raw)}.get(f,raw))
    root=worker.DATA=p/'out'
    commits=[]
    calls=[]
    worker.volume=SimpleNamespace(commit=lambda:commits.append(True))
    def child(cmd,log,timeout):
        calls.append([cmd[2],json.loads(Path(cmd[3]).read_text())==plan,timeout])
        if f=='timeout': raise TimeoutError('child limit')
        if f=='error': raise RuntimeError('child nonzero')
        root.mkdir()
        (root/'report.json').write_text('{truncated' if f=='invalid_json' else json.dumps(record))
        if f=='remove': cache.unlink()
        if f=='append': cache.write_bytes(raw+b'new-record')
        if f=='replace': cache.write_bytes(b'x'*len(raw))
    worker.base.run_logged=child
    try: result=worker.execute(plan)['status']
    except ValueError: result='ValueError'
    except (TimeoutError,RuntimeError) as e: result=type(e).__name__
    before=(root/'report.json').read_bytes()
    try: worker.execute(plan)
    except FileExistsError: blocked=before==(root/'report.json').read_bytes()
    else: blocked=False
    return result,commits,calls,blocked
for folder,*args in json.load(sys.stdin):
    with contextlib.redirect_stdout(io.StringIO()): r=trial(Path(folder),*args)
    print(json.dumps(r))
"#,
        &cases,
    );
    let expected = sha(b"frozen-cache-fixture");
    for (case, r) in cases.iter().zip(rows) {
        let p = Path::new(case[0].as_str().unwrap());
        let f = case[1].as_str().unwrap();
        let saved = report(&p.join("out/report.json"));
        let e = &saved["recovery_cache"];
        assert_eq!(r[1], json!([true]));
        assert_eq!(r[3], true);
        assert!(saved["causal_interpretation"] == false && saved["publication"] == false);
        let ok = matches!(f, "ok" | "none" | "append");
        assert_eq!(saved["status"], if ok { "complete" } else { "failed" });
        assert_eq!(
            r[0],
            match f {
                "timeout" => "TimeoutError",
                "error" => "RuntimeError",
                _ if ok => "complete",
                _ => "ValueError",
            },
            "{f}"
        );
        if matches!(f, "missing" | "empty" | "bytes" | "sha") {
            assert_eq!(r[2], json!([]));
            assert_eq!(e["expected_sha256"], expected);
            assert_eq!(e["before"], e["after"]);
            continue;
        }
        assert_eq!(
            r[2],
            json!([["/opt/mlxl3/diagnose_lfm25_routes.py", true, 540]])
        );
        if matches!(f, "none" | "append" | "replace" | "remove") {
            assert_eq!(e["before"]["sha256"], expected);
            assert_eq!(e["prefix_preserved"], ok);
            assert_eq!(e["bytes_unchanged"], matches!(f, "none" | "replace"));
            assert_eq!(e["sha256_unchanged"], f == "none");
            if f == "append" {
                let raw = fs::read(p.join("cache")).unwrap();
                assert_eq!(raw, b"frozen-cache-fixturenew-record");
                assert_eq!(e["after"]["bytes"], raw.len());
                assert_eq!(e["after"]["sha256"], sha(raw));
            }
        }
    }
}
