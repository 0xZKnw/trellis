use super::*;
#[test]
#[cfg_attr(not(feature = "torch"), ignore = "requires Torch")]
fn hessians() {
    let tmp = tempdir().unwrap();
    let mut cases = Vec::new();
    let mut expected = Vec::new();
    let mut seed = 25u32;
    let mut sample = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / 16777216.
    };
    let x: Vec<[f32; 3]> = (0..32)
        .map(|_| std::array::from_fn(|_| 4. * sample() - 2.))
        .collect();
    let weights: Vec<_> = (0..32).map(|_| 0.01 + 0.99 * sample()).collect();
    for (power, mode) in ["routed", "affinity", "squared"].into_iter().enumerate() {
        cases.push(json!(["capture", mode, x, weights]));
        let outer = |reverse: bool| {
            let mut h = [0.; 9];
            for (i, row) in x.iter().enumerate() {
                let w = f64::from(weights[if reverse { 31 - i } else { i }]).powi(power as i32);
                for j in 0..9 {
                    h[j] += w * f64::from(row[j / 3]) * f64::from(row[j % 3]);
                }
            }
            h
        };
        let h = outer(false);
        if power > 0 {
            assert!(
                h.iter()
                    .zip(outer(true))
                    .any(|(a, b)| (a - b).abs() > 1e-3 * (1. + a.abs()))
            );
        }
        expected.push(h);
    }
    cases.push(json!([
        "capture",
        "affinity",
        [[2, 4, 1], [3, 9, 8], [1, 0, 7]],
        [0.1, 0.3, 0.9]
    ]));
    cases.push(json!([
        "capture",
        "affinity",
        [[1, 0, 7], [2, 4, 1], [3, 9, 8]],
        [0.9, 0.1, 0.3]
    ]));
    for weights in [
        json!([0]),
        json!([-1]),
        json!(["__NAN__"]),
        json!(["__INF__"]),
        json!([1, 2]),
        json!([[1]]),
    ] {
        cases.push(json!(["bad", "affinity", [[1, 2, 3]], weights]));
    }
    for values in [
        json!([[1, 2, "__NAN__"]]),
        json!([[1, 2, "__INF__"]]),
        json!([[1, 2]]),
    ] {
        cases.push(json!(["bad", "affinity", values, [1]]));
    }
    for (mode, w) in [("unknown", 1.), ("squared", 1e30), ("squared", 1e-40)] {
        cases.push(json!(["bad", mode, [[1, 2, 3]], [w]]));
    }
    cases.push(json!([
        "hooks",
        tmp.path(),
        [[1, 2, 3], [4, 5, 6]],
        [0.25, 0.75]
    ]));
    let rows = batch(
        r#"
import os,sys,json,types,torch
sys.path.insert(0,'scripts')
import exl3_moe_calibration as m
class Linear:
    def __init__(self,key='block.experts.0.w3',qmap='expert0'):
        self.key,self.qmap,self.in_features=key,qmap,3
    def init_H_data(self,_):
        return dict(H=torch.zeros((3,3)),first_key=self.key,count=0,num_total=0,finalized=False)
    def capture_H(self,*args): raise AssertionError('legacy capture')
class Block:
    def __init__(self):
        self.key='block'
        self.ups,self.gates,self.downs=([Linear(f'block.experts.{i}.w{j}') for i in range(2)] for j in [3,1,2])
    def forward(self,x,params):
        if 'capture' in params:
            seen.append(params['activate_all_experts'])
            for linear in self.ups+self.gates+self.downs:
                linear.capture_H(x,m.expert_capture_params(params,w))
        return x
def hooks():
    cap={}
    for i,vals in enumerate(([[1,0,0],[0,2,0]],[[0,0,7],[0,0,9]])):
        for j in (3,1):
            m.capture_weighted(Linear(f'block.experts.{i}.w{j}',m.expert_qmap('block',i,'up')),torch.tensor(vals),
                dict(capture=cap,mlxl3_moe_mode='affinity',mlxl3_expert_weights=torch.tensor([.2,.8])))
    identity=[m.expert_capture_params(p,w) is p for p in [dict(cache=object()),dict(capture={})]]
    for suffix in ('','.modules','.modules.block_sparse_mlp','.modules.linear','.modules.quant','.modules.quant.exl3_lib'):
        name='exllamav3'+suffix
        sys.modules[name]=types.ModuleType(name)
    sys.modules['exllamav3.modules.linear'].Linear=Linear
    sys.modules['exllamav3.modules.block_sparse_mlp'].BlockSparseMLP=Block
    fallback=False
    def finalize(d,*args):
        d['finalized']=True
        return fallback,d['H']
    q=types.SimpleNamespace(finalize_capture_H=finalize)
    sys.modules[name].quantize=q
    os.environ['MLXL3_MOE_COVERAGE']=mode+'/coverage.jsonl'
    m.install('affinity',1)
    b=Block()
    p=dict(capture={},activate_all_experts=True)
    identity.extend([b.forward(x,{}) is x,b.forward(x,p) is x,p['activate_all_experts']])
    for d in p['capture'].values(): q.finalize_capture_H(d,{},False)
    fallback=True
    errors=[]
    try: q.finalize_capture_H(next(iter(p['capture'].values())),{},False)
    except ValueError as e: errors.append(str(e))
    try: m.install('affinity',1)
    except RuntimeError as e: errors.append(str(e))
    return identity,seen,[(d['count'],d['H'][2,2].item()) for d in cap.values()],[d['count'] for d in p['capture'].values()],errors
for op,mode,values,weights in json.load(sys.stdin):
    seen=[]
    x,w=torch.tensor(values,dtype=torch.float32),torch.tensor(weights)
    p=dict(capture={},mlxl3_moe_mode=mode)
    if op=='hooks': result=hooks()
    elif op=='bad':
        p['mlxl3_expert_weights']=w
        try: m.capture_weighted(Linear(),x,p)
        except ValueError: result=len(p['capture'])
        else: result=None
    else:
        for a,b in zip(x.split(16),w.split(16),strict=True):
            m.capture_weighted(Linear(),a,m.expert_capture_params(p,b[:,None]))
        d=p['capture']['expert0']
        result=d['H'].tolist(),d['count'],d['num_total'],m.check_coverage(d['count'],d['affinity_mass'],d['affinity_mass2'],1),'mlxl3_expert_weights' in p
    print(json.dumps(result,allow_nan=False))
"#,
        &cases,
    );
    let h = |i: usize| {
        serde_json::from_value::<[[f64; 3]; 3]>(rows[i][0].clone())
            .unwrap()
            .as_flattened()
            .to_vec()
    };
    for (i, oracle) in expected.iter().enumerate() {
        assert_eq!(rows[i][1], 32);
        assert_eq!(rows[i][2], 96);
        assert!(rows[i][3].as_f64().unwrap() > 1. && rows[i][4] == false);
        for (a, b) in h(i).iter().zip(oracle) {
            assert!((a - b).abs() <= 2e-6 * (1. + b.abs()), "{a} {b}");
        }
    }
    for (a, b) in h(3).iter().zip(h(4)) {
        assert!((a - b).abs() <= 1e-5 + 1.3e-6 * b.abs());
    }
    assert!(rows[5..17].iter().all(|v| v == 0));
    let r = &rows[17];
    assert_eq!(r[0], json!(vec![true; 5]));
    assert_eq!(r[1], json!([false]));
    assert_eq!(r[2].as_array().unwrap().len(), 2);
    assert_eq!(r[2][0], json!([2, 0.0]));
    assert!(r[2][1][0] == 2 && r[2][1][1].as_f64().unwrap() > 0.);
    assert_eq!(r[3], json!([2, 2, 2, 2]));
    assert!(
        r[4][0].as_str().unwrap().contains("fallback")
            && r[4][1].as_str().unwrap().contains("already")
    );
    let log = fs::read_to_string(tmp.path().join("coverage.jsonl")).unwrap();
    assert_eq!(log.lines().count(), 4);
    for line in log.lines() {
        assert_eq!(
            serde_json::from_str::<Value>(line).unwrap()["mode"],
            "affinity"
        );
    }
}

#[test]
#[cfg_attr(not(feature = "torch"), ignore = "requires Torch")]
fn conversion() {
    let tmp = tempdir().unwrap();
    let mut cases = vec![];
    for fault in [
        "complete",
        "missing",
        "duplicate",
        "mix",
        "short",
        "keys",
        "negative",
        "vocabulary",
    ] {
        let dir = tmp.path().join(fault);
        fs::create_dir_all(dir.join("probe/output")).unwrap();
        save(&dir, "config.json", json!({"vocab_size":128}));
        save(
            &dir,
            "probe/output/config.json",
            json!({"num_experts":2,"num_hidden_layers":3,"num_dense_layers":1}),
        );
        let mut rows: Vec<_> = (0..8)
            .map(|i| json!({"key":i.to_string(),"count":64,"effective_rows":32.0}))
            .collect();
        if fault == "missing" {
            rows.pop();
        } else if fault == "duplicate" {
            rows[7] = rows[0].clone();
        }
        if cases.len() >= 3 {
            let n = if fault == "short" { 38 } else { 39 };
            let rows: Vec<_> = (0..n)
                .map(|i| json!({"input_ids":vec![1000+i;1024],"response_ids":vec![2000+i;1024]}))
                .collect();
            save(&dir, "trace.json", json!({"rows":rows}));
        }
        cases.push(json!([dir, fault, rows]));
    }
    let rows = batch(
        r#"
import sys,os,types,json,torch
from pathlib import Path
from safetensors.torch import load_file,save_file
sys.path.insert(0,'scripts')
import quantize_lfm25_v3_modal as m
old=m.base.conversion_command
def convert(probe_files,candidate):
    cmd=m.base.conversion_command(p,p/'work',p/'output',True)
    t=load_file(cmd[cmd.index('--cal_data')+1])['input_ids']
    seen.extend([probe_files=={'fixture':b'test'},candidate,cmd[2],'-m' in cmd,list(t.shape),t[0].tolist()])
    m.Path(os.environ['MLXL3_MOE_COVERAGE']).write_text('\n'.join(map(json.dumps,rows)))
    return json.dumps(dict(status='complete',folder=str(p/'probe'),publication=False))
for folder,fault,rows in json.load(sys.stdin):
    p=Path(folder)
    if fault in ('complete','missing','duplicate'):
        seen=[]
        commits=[]
        m.volume=types.SimpleNamespace(commit=lambda:commits.append(True))
        m.base.convert_model=convert
        m.Path=lambda v:p/'coverage.jsonl' if str(v).startswith('/data/coverage-') else Path(v)
        for k in ('COVERAGE','CALIBRATION','MINIMUM'): os.environ['MLXL3_MOE_'+k]='before-test'
        try: outcome=json.loads(m.convert_candidate('affinity','trace',False,{'fixture':b'test'}))
        except ValueError as e: outcome=str(e)
        result=seen,bool(commits),old is m.base.conversion_command,outcome
    else:
        original={f'tensor.{i}':torch.full((1,2048),i,dtype=torch.int64) for i in range(249 if fault=='keys' else 250)}
        if fault in ('negative','vocabulary'): original['tensor.0'][0,0]=-1 if fault=='negative' else 125017
        save_file(original,str(p/'ids.safetensors'))
        try: a,b=m.make_mix(p/'ids.safetensors',p/'trace.json',p)
        except ValueError: result=None
        else:
            t=load_file(str(p/'trace-mix.safetensors'))['input_ids']
            result=list(t.shape),str(t.dtype),a[:211]==b[:211],a[211:]!=b[211:],b==t.tolist()
            (p/'actual').write_bytes(t.numpy().tobytes())
    print(json.dumps(result))
"#,
        &cases,
    );
    for (i, r) in rows.iter().enumerate() {
        let p = Path::new(cases[i][0].as_str().unwrap());
        if i < 3 {
            assert_eq!(
                r[0],
                json!([
                    true,
                    "v3",
                    "/opt/mlxl3/exl3_moe_calibration.py",
                    false,
                    [16, 128],
                    (0..128).collect::<Vec<_>>()
                ])
            );
            assert!(r[1] == true && r[2] == true);
            if i == 0 {
                assert!(r[3]["status"] == "complete" && r[3]["coverage"]["hessians"] == 8);
            } else {
                assert!(r[3].as_str().unwrap().contains("coverage"));
                assert_eq!(report(&p.join("probe/report.json"))["status"], "failed");
            }
        } else if i == 3 {
            assert_eq!(*r, json!([[250, 2048], "torch.int64", true, true, true]));
            let bytes = fs::read(p.join("actual")).unwrap();
            assert_eq!(bytes.len(), 250 * 2048 * 8);
            let mut seen = BTreeSet::new();
            for (j, row) in bytes.as_chunks::<16384>().0.iter().enumerate() {
                let first = i64::from_ne_bytes(row[..8].try_into().unwrap());
                if j < 211 {
                    assert_eq!(first, j as i64);
                } else {
                    assert!(seen.insert(first));
                }
                for (k, v) in row.as_chunks::<8>().0.iter().enumerate() {
                    assert_eq!(
                        i64::from_ne_bytes(*v),
                        first + if j >= 211 && k >= 1024 { 1000 } else { 0 }
                    );
                }
            }
            assert_eq!(seen, (1000..1039).collect());
        } else {
            assert!(r.is_null() && !p.join("trace-mix.safetensors").exists());
        }
    }
}
