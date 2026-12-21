use super::*;
#[test]
fn windows() {
    let rows = calls(
        "diagnose_lfm25_reference",
        "valid_token",
        &[
            json!([0]),
            json!([125016]),
            json!([-1]),
            json!([125017]),
            json!([true]),
            json!([1.]),
            json!(["1"]),
        ],
    );
    assert!(rows[0]["ok"] == 0 && rows[1]["ok"] == 125016);
    rejected(&rows[2..], "ValueError");
    let hashes = json!({"window1":sha(4u32.to_le_bytes().repeat(1024)),"window5":sha(5u32.to_le_bytes().repeat(1024))});
    let plan = json!({"windows":{"window1":vec![4;1024],"window5":vec![5;1024]}});
    let mut missing = plan.clone();
    missing["windows"]
        .as_object_mut()
        .unwrap()
        .remove("window5");
    let mut extra = plan.clone();
    extra["windows"]["window2"] = plan["windows"]["window1"].clone();
    let mut cases = vec![
        plan.clone(),
        plan.clone(),
        missing,
        extra,
        change(&plan, "/windows/window1", json!(vec![4; 1023])),
        json!([]),
    ];
    for v in [json!(5), json!(true), json!(125017)] {
        cases.push(change(&plan, "/windows/window1/0", v));
    }
    cases.push(plan.clone());
    let rows = batch(
        r#"
import sys,json,builtins
sys.path.insert(0,'scripts')
import diagnose_lfm25_reference as m
original=builtins.__import__
def blocked(name,*a,**kw):
    if name.split('.')[0]=='numpy': raise ModuleNotFoundError(name)
    return original(name,*a,**kw)
for i,plan,m.WINDOW_HASHES in json.load(sys.stdin):
    if i==9: plan['windows']['window1']=tuple(plan['windows']['window1'])
    builtins.__import__=blocked if i==1 else original
    try: result=m.validate_windows(plan)
    except ValueError: result=None
    print(json.dumps(result))
"#,
        &cases
            .iter()
            .enumerate()
            .map(|(i, p)| json!([i, p, hashes]))
            .collect::<Vec<_>>(),
    );
    assert_eq!(rows[0], plan["windows"]);
    assert_eq!(rows[0], rows[1]);
    assert!(rows[2..].iter().all(Value::is_null));
}
#[test]
#[cfg_attr(not(feature = "torch"), ignore = "requires Torch")]
fn captures() {
    let tmp = tempdir().unwrap();
    fs::write(tmp.path().join("old"), "keep").unwrap();
    let mut args = vec![];
    for mode in [
        "prefill", "decode", "nan", "short", "nocache", "stale", "crash", "old", "empty", "phase",
        "bias",
    ] {
        args.push(json!([tmp.path(), mode]));
    }
    let rows = batch(
        r#"
import sys,json,numpy as np,torch
from pathlib import Path
from safetensors.torch import save_file
sys.path[:0]=['scripts','tests/fixtures']
from lfm_model import FakeModel
import diagnose_lfm25_reference as m
def restore(p):
    model=torch.nn.Module()
    model.device='cpu'
    model.layers=torch.nn.ModuleList([torch.nn.Module() for _ in range(38)])
    tensors={}
    for i,layer in enumerate(model.layers):
        layer.register_buffer('expert_bias',torch.zeros(64,dtype=torch.bfloat16))
        tensors[f'layers.{i}.expert_bias']=torch.linspace(-.170103,.220137,64)+i*.00001
    index=dict.fromkeys(tensors,'biases.safetensors')
    save_file(tensors,str(p/'biases.safetensors'))
    hashes=m.restore_biases(model,p,index)
    matches=[model.get_buffer(k).dtype==torch.float32 and torch.equal(model.get_buffer(k).view(torch.uint8),v.view(torch.uint8)) for k,v in tensors.items()]
    errors=[]
    try: m.restore_biases(model,p,dict(list(index.items())[:-1]))
    except ValueError as e: errors.append(str(e))
    tensors['layers.0.expert_bias']=tensors['layers.0.expert_bias'][:63]
    save_file(tensors,str(p/'bad.safetensors'))
    try: m.restore_biases(model,p,dict.fromkeys(index,'bad.safetensors'))
    except ValueError as e: errors.append(str(e))
    return len(hashes),matches,errors
for folder,mode in json.load(sys.stdin):
    if mode=='bias':
        print(json.dumps(restore(Path(folder))))
        continue
    path=Path(folder)/mode
    if mode!='decode': model=FakeModel()
    model.failure=mode
    tokens=[2,3,1] if mode in ('prefill','decode') else [] if mode=='empty' else [1] if mode in ('old','phase') else [2,1]
    progress=[]
    try:
        result=m.capture_window(model,tokens,'bad' if mode=='phase' else 'prefill' if mode=='prefill' else 'decode',path,progress.append)
        x=np.load(path,allow_pickle=False)
        result=[result,str(x.dtype),x.tolist(),progress]
    except (ValueError,RuntimeError) as e: result=type(e).__name__
    print(json.dumps([result,model.implementation,model.calls],allow_nan=False))
"#,
        &args,
    );
    for (i, r) in rows[..10].iter().enumerate() {
        assert_eq!(r[1], "grouped_mm");
        if i < 2 {
            let path = tmp.path().join(args[i][1].as_str().unwrap());
            assert_eq!(r[0][0]["logits_dtypes"], json!(["torch.bfloat16"]));
            assert_eq!(r[0][0]["sha256"], sha(fs::read(path).unwrap()));
            assert_eq!(r[0][1], "float32");
            assert_eq!(r[0][2], json!(vec![[0., 1., 2., 3.]; 3]));
            assert_eq!(r[0][3], json!([3]));
        } else if i >= 7 {
            assert!(r[0] == "ValueError" && r[2] == json!([]));
        } else {
            assert!(r[0] == "ValueError" || r[0] == "RuntimeError");
        }
    }
    assert_eq!(
        rows[1][2],
        json!([
            [[[2, 3, 1]], true, false],
            [[[2]], true, true],
            [[[3]], false, true],
            [[[1]], false, true]
        ])
    );
    assert_eq!(fs::read(tmp.path().join("old")).unwrap(), b"keep");
    let bias = &rows[10];
    assert_eq!(bias[0], 38);
    assert_eq!(bias[1], json!(vec![true; 38]));
    assert!(
        bias[2][0].as_str().unwrap().contains("38")
            && bias[2][1].as_str().unwrap().contains("Invalid original")
    );
}
#[test]
#[cfg_attr(
    not(feature = "transformers"),
    ignore = "requires Torch and Transformers"
)]
fn causal() {
    let tmp = tempdir().unwrap();
    let rows = batch(
        r#"
import sys,json,torch,numpy as np,contextlib,io
from pathlib import Path
sys.path[:0]=['scripts','tests/fixtures']
from lfm_model import FakeModel
import diagnose_lfm25_reference as m
from transformers import Lfm2MoeConfig,Lfm2MoeForCausalLM
from transformers.integrations import moe
for folder,config in json.load(sys.stdin):
    p=Path(folder)
    c=Lfm2MoeConfig(**config)
    c._attn_implementation='sdpa'
    c._experts_implementation='eager'
    torch.manual_seed(35)
    model=Lfm2MoeForCausalLM(c).to(torch.bfloat16).eval()
    for layer in model.model.layers[1:]: layer.feed_forward.expert_bias=layer.feed_forward.expert_bias.float()
    values=[]
    for phase in ('prefill','decode'):
        path=p/(phase+'.npy')
        m.capture_window(model,[4,5,6,7],phase,path,lambda n:None)
        values.append(np.load(path,allow_pickle=False).tolist())
    values.append(sorted(set(model.get_experts_implementation().values())))
    m.validate_windows=lambda p:{'window1':[1],'window5':[2]}
    m.load_source=lambda s,r:FakeModel()
    moe._can_use_grouped_mm=lambda *args:True
    original=moe._grouped_mm=lambda *args:'called'
    def capture(model,tokens,phase,path,progress):
        if fail: raise RuntimeError('interrupted')
        seen.append(moe._grouped_mm(None,None,None))
        progress(1024)
        return {'experts_implementation':{'':'grouped_mm' if phase=='prefill' else 'batched_mm'}}
    m.capture_window=capture
    for fail in (False,True):
        seen=[]
        out=p/str(int(fail))
        with contextlib.redirect_stdout(io.StringIO()):
            try: result=m.run(p,{},out)
            except RuntimeError as e: result=str(e)
            try: m.run(p,{},out)
            except FileExistsError: blocked=True
            else: blocked=False
        values.append([result,moe._grouped_mm is original,blocked,seen])
    print(json.dumps(values,allow_nan=False))
"#,
        &[
            json!([tmp.path(),{"hidden_size":32,"intermediate_size":64,"moe_intermediate_size":32,"num_experts":4,
        "num_experts_per_tok":2,"num_dense_layers":1,"num_hidden_layers":3,"num_attention_heads":1,"num_key_value_heads":1,
        "vocab_size":128,"layer_types":["conv","full_attention","conv"],"max_position_embeddings":128,"tie_word_embeddings":true,"use_expert_bias":true}]),
        ],
    );
    let r = &rows[0];
    let matrix = |i: usize| {
        let a: Vec<Vec<f64>> = serde_json::from_value(r[i].clone()).unwrap();
        assert!(a.len() == 4 && a.iter().all(|v| v.len() == 128));
        a.into_iter().flatten()
    };
    for (a, b) in matrix(0).zip(matrix(1)) {
        assert!(a.is_finite() && b.is_finite() && (a - b).abs() <= 0.01 + 0.02 * b.abs());
    }
    assert_eq!(r[2], json!(["eager"]));
    assert_eq!(r[3][0]["status"], "complete");
    assert_eq!(r[3][0]["windows"].as_object().unwrap().len(), 4);
    assert_eq!(r[3][3], json!(vec!["called"; 4]));
    assert!(r[4][0].as_str().unwrap().contains("interrupted"));
    for i in 0..2 {
        let record = report(&tmp.path().join(format!("{i}/report.json")));
        assert_eq!(record["publication"], false);
        assert_eq!(record["status"], if i == 0 { "complete" } else { "failed" });
        assert!(r[i + 3][1] == true && r[i + 3][2] == true);
    }
}
#[test]
fn worker() {
    let tmp = tempdir().unwrap();
    let mut windows = json!({});
    for p in ["prefill", "decode"] {
        for i in [1, 5] {
            windows[format!("{p}-window{i}")] = json!({"shape":[1024,128000],"storage_dtype":"float32","logits_dtypes":["torch.bfloat16"]});
        }
    }
    let valid = json!({"status":"complete","windows":windows});
    let mut missing = valid.clone();
    missing["windows"]
        .as_object_mut()
        .unwrap()
        .remove("decode-window5");
    let payloads = [
        String::new(),
        change(&valid, "/status", json!("running")).to_string(),
        "{bad".into(),
        "[]".into(),
        change(&valid, "/windows/prefill-window1/shape/0", json!(1023)).to_string(),
        missing.to_string(),
        valid.to_string(),
    ];
    let rows = batch(
        r#"
import sys,json,io,contextlib
from pathlib import Path
sys.path.insert(0,'scripts')
import diagnose_lfm25_reference_modal as m
m.validate_windows=lambda p:{}
def logged(command,log,timeout):
    seen.append([command[2],timeout])
    m.DATA.mkdir()
    if not payload: raise TimeoutError('silent child')
    path.write_text(payload)
m.base.run_logged=logged
for folder,payload in json.load(sys.stdin):
    seen=[]
    commits=[]
    m.volume.commit=lambda:commits.append(True)
    m.DATA=Path(folder)
    path=m.DATA/'report.json'
    with contextlib.redirect_stdout(io.StringIO()):
        try: result=json.loads(m.diagnose.local({}))
        except (ValueError,TimeoutError,TypeError): result=None
        before=path.read_bytes()
        try: m.diagnose.local({})
        except FileExistsError: blocked=True
        else: blocked=False
    print(json.dumps([result,seen,commits,blocked,before==path.read_bytes(),m.VOLUME]))
"#,
        &payloads
            .iter()
            .enumerate()
            .map(|(i, s)| json!([tmp.path().join(i.to_string()), s]))
            .collect::<Vec<_>>(),
    );
    for (i, r) in rows.iter().enumerate() {
        assert_eq!(
            r[1],
            json!([["/opt/mlxl3/diagnose_lfm25_reference.py", 780]])
        );
        assert_eq!(r[2], json!([true]));
        assert!(r[3] == true && r[4] == true && r[5] == "mlxl3-lfm25-v3-20261015");
        if i == 6 {
            assert_eq!(r[0]["status"], "complete");
            continue;
        }
        assert!(r[0].is_null());
        let dir = tmp.path().join(i.to_string());
        let record = report(&dir.join("report.json"));
        assert!(record["publication"] == false && record["status"] == "failed");
        if matches!(i, 2 | 3) {
            assert_eq!(
                fs::read_to_string(dir.join("report-first-invalid.json")).unwrap(),
                payloads[i]
            );
        }
    }
}
