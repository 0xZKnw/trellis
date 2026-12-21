use super::*;
use memory::batch;
use mlxl3_regression::draft_bf16;
use sha2::{Digest, Sha256};

const MODULE: &str = "check_flash_drafts";
const REV: &str = "a22a1744e85c17364dcc54a6a420af7135d4c7f6";
const SPARK: &str = "aafaf1bf59fdc4639183600d7747474990623171";
const VOCAB: usize = 248320;

// Keep NumPy objects inside the interpreter. Each case returns exactly one
// result or a named exception; unexpected exceptions fail the whole batch.
fn trials(body: &str, cases: &[Value]) -> Vec<Value> {
    batch(
        &format!(
            r#"
import sys,json,numpy as np
from pathlib import Path
from unittest.mock import Mock,patch
sys.path.insert(0,'scripts')
import check_flash_drafts as d
{body}
for args in json.load(sys.stdin):
    try: result=trial(*args)
    except (ValueError,FileExistsError,KeyboardInterrupt) as e:
        result=dict(error=type(e).__name__,message=str(e))
    print(json.dumps(result,allow_nan=False))
"#
        ),
        cases,
    )
}

#[test]
fn rounding_and_confidence() {
    let mut bits = vec![
        0, 0x80000000, 0x3f808000, 0x3f818000, 0xbf808000, 0xbf818000, 0x7f7f7fff,
    ];
    let mut seed = 43u32;
    for _ in 0..25700 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        bits.push(((seed as i32 as f32) / 2097152.).to_bits());
    }
    let mut cases = vec![json!([bits])];
    cases.extend(
        [
            0x7f800000u32,
            0xff800000,
            0x7fc00000,
            0x7f7fffff,
            0x7f7f8000,
        ]
        .map(|v| json!([[v]])),
    );
    let rows = trials(
        r#"
def trial(bits):
    y=d.bf16(np.array(bits,np.uint32).view(np.float32))
    return [v.view(np.uint32).tolist() for v in (y,d.bf16(y))]
"#,
        &cases,
    );
    let expected = json!(
        bits.into_iter()
            .map(|b| draft_bf16(b).unwrap())
            .collect::<Vec<_>>()
    );
    assert_eq!(rows[0][0], expected);
    assert_eq!(rows[0][1], expected);
    rejected(&rows[1..], "ValueError");
    let mut cases = Vec::new();
    for offset in [0, 1000000] {
        for step in [0, 1000] {
            cases.push(json!([(0..16)
                .map(|i| offset + i * step)
                .collect::<Vec<_>>()]));
        }
    }
    cases.extend([
        json!([[]]),
        json!([vec![1; 15]]),
        json!([vec![1; 17]]),
        json!([vec!["__NONFINITE_NAN__"; 16]]),
        json!([vec!["__NONFINITE_INF__"; 16]]),
    ]);
    let rows = calls(MODULE, "candidate_confidence", &cases);
    for (r, expected) in rows[..4].iter().zip([0.0625, 1., 0.0625, 1.]) {
        assert_eq!(r["ok"], expected);
    }
    rejected(&rows[4..], "ValueError");
}

#[test]
fn files() {
    let tmp = tempdir().unwrap();
    let p = tmp.path();
    let mut cases = Vec::new();
    let good = json!({"dtype":"BF16","shape":[2,3],"data_offsets":[0,12]});
    for (i, meta) in [
        good.clone(),
        change(&good, "/dtype", json!("F16")),
        change(&good, "/shape/0", json!(0)),
        change(&good, "/data_offsets", json!([2, 14])),
        change(&good, "/data_offsets/1", json!(10)),
        good.clone(),
        good.clone(),
        good,
    ]
    .iter()
    .enumerate()
    {
        let header = json!({"weight":meta}).to_string();
        let mut bytes = (header.len() as u64).to_le_bytes().to_vec();
        bytes.extend_from_slice(header.as_bytes());
        let mut payload = (1..=6)
            .flat_map(|x| half::bf16::from_f32(x as f32).to_le_bytes())
            .collect::<Vec<_>>();
        match i {
            5 => payload.truncate(10),
            6 => payload.push(0),
            7 => payload[..2].copy_from_slice(&0x7fc0u16.to_le_bytes()),
            _ => (),
        }
        bytes.extend(payload);
        let path = p.join(format!("{i}.safetensors"));
        fs::write(&path, bytes).unwrap();
        cases.push(json!([path]));
    }
    let rows = trials(
        r#"
def trial(path):
    w=d.Weights(path)
    return w.finite(),w('weight').tolist(),w('weight',[1]).tolist()
"#,
        &cases,
    );
    assert_eq!(
        rows[0],
        json!([6, [[1., 2., 3.], [4., 5., 6.]], [[4., 5., 6.]]])
    );
    rejected(&rows[1..], "ValueError");
    assert!(rows[7]["message"].as_str().unwrap().contains("nonfinite"));
    let out = p.join("out");
    fs::create_dir(&out).unwrap();
    let rows = trials(
        r#"
def trial(p,v):
    return d.save_array(Path(p),'sample' if v is None else 'bad',np.arange(12).reshape(3,4) if v is None else np.array(v))
"#,
        &[
            json!([out, null]),
            json!([out, []]),
            json!([out, ["__NAN__"]]),
            json!([out, ["__INF__"]]),
        ],
    );
    rejected(&rows[1..], "ValueError");
    let bytes = (0..12)
        .flat_map(|n| (n as f32).to_le_bytes())
        .collect::<Vec<_>>();
    assert_eq!(
        rows[0],
        json!({"file":"sample.f32","count":12,"shape":[3,4],"sha256":format!("{:x}",Sha256::digest(&bytes))})
    );
    assert_eq!(fs::read(out.join("sample.f32")).unwrap(), bytes);
    assert_eq!(fs::read_dir(out).unwrap().count(), 1);
}

#[test]
fn chain() {
    let tmp = tempdir().unwrap();
    let mut cases = Vec::new();
    let mut good = Vec::new();
    for (kind, n, revision) in [
        ("dflash2", 1, REV),
        ("dspark", 1, SPARK),
        ("dspark", 7, SPARK),
    ] {
        let file = format!("logits-{n}.f32");
        let payload = 1f32.to_le_bytes().repeat(n * VOCAB);
        fs::write(tmp.path().join(&file), &payload).unwrap();
        let data = json!({"kind":kind,"proposals":n,"status":"complete_native_probe","revision":revision,
            "arrays":{"hidden":{"sha256":"a".repeat(64)},"native_logits":{"file":file,"shape":[n,VOCAB],"count":n*VOCAB,"sha256":format!("{:x}",Sha256::digest(&payload))}},
            "native":{"tokens":vec![42;n],"confidence":vec![0.5;n]}});
        for v in [0.5, 0.5001, 0.500101] {
            cases.push(json!([
                tmp.path(),
                n,
                change(&data, "/native/confidence/0", json!(v))
            ]));
            good.push((n, v));
        }
    }
    let base = cases[3].clone();
    for (ptr, v) in [
        ("status", json!("incomplete")),
        ("revision", json!("foreign")),
        ("proposals", json!(0)),
        ("proposals", json!(8)),
        ("arrays/native_logits/shape", json!([VOCAB])),
        ("arrays/native_logits/count", json!(0)),
        ("arrays/native_logits/sha256", json!("b".repeat(64))),
        ("arrays/native_logits/file", json!("../logits-1.f32")),
        ("native/tokens/0", json!(43)),
        ("native/tokens/0", json!(true)),
        ("native/confidence", json!([])),
        ("native/confidence/0", json!(0.25)),
        ("native/confidence/0", json!("__NAN__")),
        ("native/confidence/0", json!(-0.1)),
    ] {
        cases.push(change(&base, &format!("/2/{ptr}"), v));
    }
    for (file, x, len) in [
        ("short", 1., VOCAB * 4 - 1),
        ("extra", 1., VOCAB * 4 + 1),
        ("nan", f32::NAN, VOCAB * 4),
        ("different", 1.01, VOCAB * 4),
    ] {
        let mut payload = x.to_le_bytes().repeat(VOCAB);
        payload.resize(len, 0);
        fs::write(tmp.path().join(file), &payload).unwrap();
        let mut case = base.clone();
        let meta = &mut case[2]["arrays"]["native_logits"];
        meta["file"] = json!(file);
        meta["sha256"] = json!(format!("{:x}", Sha256::digest(payload)));
        cases.push(case);
    }
    let rows = trials(
        r#"
def trial(p,n,data):
    return d.check_native_chain(Path(p),data,np.ones((n,248320),np.float32),[42]*n,[.5]*n)
"#,
        &cases,
    );
    for (r, (n, v)) in rows.iter().zip(&good) {
        if *v > 0.5001 {
            assert!(
                r["message"]
                    .as_str()
                    .unwrap()
                    .contains("confidence diverged")
            );
        } else {
            assert_eq!(r["status"], "passed_native_chain");
            assert_eq!(r["logit_count"], n * VOCAB);
            assert_eq!(r["relative_rmse"], 0.);
            assert_eq!(r["confidence_count"], *n);
            assert_eq!(r["maximum_confidence_error"], v - 0.5);
        }
    }
    rejected(&rows[good.len()..], "ValueError");
}

#[test]
fn captures() {
    let tmp = tempdir().unwrap();
    let p = tmp.path();
    let mut steps = Vec::new();
    for step in 0..5 {
        let mut layers = Vec::new();
        for layer in 0..48 {
            let file = format!("s{step}-l{layer}.f32");
            let mut data = Vec::with_capacity(40960);
            for stream in 0..4 {
                data.extend(
                    ((16 * layer + step + stream) as f32)
                        .to_le_bytes()
                        .repeat(2560),
                );
            }
            fs::write(p.join(&file), data).unwrap();
            layers.push(json!({"file":file,"shape":[1,1,10240],"count":10240}));
        }
        steps.push(json!({"token":step,"layers":layers}));
    }
    fs::write(
        p.join("reference.json"),
        json!({"status":"complete","mode":"eval","steps":steps}).to_string(),
    )
    .unwrap();
    let rows = trials(
        r#"
def trial(p,kind,fault):
    p=Path(p)
    if fault=='short': (p/'s0-l45.f32').write_bytes(b'')
    if fault=='partial': (p/'reference.json').write_text('{"status":"incomplete","mode":"eval","steps":[]}')
    x,t=d.capture(p,d.CAPTURES[kind])
    x.astype('<f4').tofile(p/kind)
    return t,x.shape
"#,
        &[
            json!([p, "dflash2", ""]),
            json!([p, "dspark", ""]),
            json!([p, "dspark", "short"]),
            json!([p, "dflash2", "short"]),
            json!([p, "dflash2", "partial"]),
        ],
    );
    for (i, (kind, ids)) in [
        ("dflash2", [5, 15, 25, 35, 45]),
        ("dspark", [1, 12, 23, 34, 45]),
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(rows[i], json!([[0, 1, 2, 3, 4], [5, 12800]]));
        let data = fs::read(p.join(kind)).unwrap();
        assert_eq!(data.len(), 5 * 12800 * 4);
        for (j, &chunk) in data.as_chunks::<4>().0.iter().enumerate() {
            let mean = (16 * ids[(j / 2560) % 5] + j / 12800) as f32 + 1.5;
            assert_eq!(chunk, draft_bf16(mean.to_bits()).unwrap().to_le_bytes());
        }
    }
    rejected(&rows[2..], "ValueError");
    for (r, msg) in rows[2..].iter().zip([
        "invalid target capture",
        "invalid target capture",
        "incomplete",
    ]) {
        assert!(r["message"].as_str().unwrap().contains(msg));
    }
}

#[test]
fn equations() {
    let path=root().join("docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/drafts-speed/residual-norm-counterexample.json");
    let doc = report(&path);
    let fixture = doc["results"].as_array().unwrap().last().unwrap();
    let rows = trials(
        r#"
def trial(f,shape):
    oracle=d.Oracle(lambda _:np.ones(2560,np.float32),'dflash2')
    if shape is not None:
        x=np.zeros(shape,np.float32)
        return oracle.residual_norm(x,x,'norm')
    def vector(k):
        return np.tile(np.array(f[k],np.uint32).view(np.float32),160)[None]
    x,y=vector('x_bits'),vector('residual_bits')
    norm,retained=oracle.residual_norm(x,y,'norm')
    zero=oracle.residual_norm(x*0,y*0,'norm')
    values=np.zeros((1,2,3,128),np.float32)
    values[...,:64]=1
    rotations=[d.rope(values[:,:,:1],10000,0),d.rope(values,10000,17),d.rope(values,10000000,17)]
    def weights(name):
        if name!='conv.base_kernel': raise KeyError(name)
        return np.broadcast_to(np.array([1,2],np.float32)[:,None,None],(2,2,2560))
    conv=d.Oracle(weights,'dflash2')
    a=np.broadcast_to(np.array([1,2,4,8],np.float32)[:,None],(4,2560))
    delta=np.zeros((4,640),np.float32)
    return [norm.view(np.uint32).tolist(),retained.view(np.uint32).tolist(),
            int(np.count_nonzero(norm!=oracle.norm(retained,'norm'))),
            [v.tolist() for v in zero],[v.tolist() for v in rotations],
            [conv.convolve(a[:n],delta[:n],'conv',side).tolist() for n,side in [(4,0),(4,1),(1,0)]]]
"#,
        &[
            json!([fixture, null]),
            json!([null, []]),
            json!([null, [2560]]),
            json!([null, [0, 2560]]),
            json!([null, [9, 2560]]),
            json!([null, [1, 2559]]),
        ],
    );
    rejected(&rows[1..], "ValueError");
    for r in &rows[1..] {
        assert!(r["message"].as_str().unwrap().contains("shape"));
    }
    let r = &rows[0];
    let bits = |k: &str, i: usize| u32::try_from(fixture[k][i % 16].as_u64().unwrap()).unwrap();
    for j in 0..2 {
        assert_eq!(r[j].as_array().unwrap().len(), 1);
        assert_eq!(r[j][0].as_array().unwrap().len(), 2560);
    }
    for i in 0..2560 {
        assert_eq!(r[0][0][i], bits("guide_bits", i));
        let sum = f32::from_bits(bits("x_bits", i)) + f32::from_bits(bits("residual_bits", i));
        assert_eq!(r[1][0][i], draft_bf16(sum.to_bits()).unwrap());
    }
    assert_eq!(r[2], 320);
    assert_eq!(r[3], json!(vec![vec![vec![0.; 2560]]; 2]));
    let mut unit = vec![1.; 64];
    unit.resize(128, 0.);
    assert_eq!(r[4][0], json!([vec![vec![unit]; 2]]));
    assert_ne!(r[4][1], r[4][2]);
    for index in 1..=2 {
        let rot: Vec<Vec<Vec<Vec<f64>>>> = serde_json::from_value(r[4][index].clone()).unwrap();
        assert_eq!(rot.len(), 1);
        assert_eq!(rot[0].len(), 2);
        for head in &rot[0] {
            assert_eq!(head.len(), 3);
            for row in head {
                assert_eq!(row.len(), 128);
                assert!((row.iter().map(|x| x * x).sum::<f64>() - 64.).abs() <= 0.004 * 64.);
            }
        }
    }
    for (i, v) in [vec![1., 3., 6., 12.], vec![2., 6., 12., 24.], vec![1.]]
        .into_iter()
        .enumerate()
    {
        assert_eq!(
            r[5][i],
            json!(v.iter().map(|x| vec![x; 2560]).collect::<Vec<_>>())
        );
    }
}

#[test]
fn selector() {
    let cases = [
        "dflash2", "dspark", "empty", "width", "hidden", "nan", "kind", "anchor",
    ]
    .map(|v| json!([v]));
    let rows = trials(
        r#"
def weights(name,ids=None):
    if name=='candidate_selector.hidden_projection.weight':
        w=np.zeros((256,2560),np.float32)
        w[0,0]=1
    elif name in ['candidate_selector.predecessor_codebook','markov_head.markov_w1.weight','candidate_selector.successor_codebook']:
        w=np.zeros((len(ids),256),np.float32)
        w[:,0]=np.where(np.asarray(ids)==1,*( (2,0) if 'successor' in name else (-1,1) ))
    elif name=='markov_head.markov_w2.weight':
        w=np.zeros((248320,1),np.float32)
        w[1]=2
        w=np.broadcast_to(w,(248320,256))
    elif name=='confidence_head.proj.weight':
        w=np.zeros((1,2816),np.float32)
        w[0,2560]=1
    elif name=='confidence_head.proj.bias': w=np.zeros(1,np.float32)
    else: raise KeyError(name)
    return w
def trial(case):
    valid=case in ('dflash2','dspark')
    n=2 if valid else 1
    x=np.zeros((n,2560),np.float32)
    x[:,0]=1
    y=np.zeros((n,248320),np.float32)
    y[:,2]=1.5
    if case=='empty': y=y[:0]
    if case=='width': y=y[:,:-1]
    if case=='hidden': x=x[:,:-1]
    if case=='nan': y[0,0]=np.nan
    reader=weights if valid else Mock(side_effect=AssertionError('unexpected weight access'))
    kind=case if valid else ('foreign' if case=='kind' else 'dflash2')
    return d.select_cpu(reader,kind,x,y,248320 if case=='anchor' else 7)
"#,
        &cases,
    );
    let a = 2f64.exp();
    let b = 1.5f64.exp();
    for (r, expected) in rows[..2].iter().zip([
        [a / (a + b + 14.), b / (1. / a + b + 14.)],
        [0.7310585786300049, 0.2689414213699951],
    ]) {
        assert_eq!(r[0], json!([1, 2]));
        assert_eq!(r[1].as_array().unwrap().len(), 2);
        for (i, v) in expected.into_iter().enumerate() {
            assert!((r[1][i].as_f64().unwrap() - v).abs() <= 1e-6 * v);
        }
    }
    rejected(&rows[2..], "ValueError");
}

#[test]
fn cli() {
    let tmp = tempdir().unwrap();
    let cases = ["KeyboardInterrupt", "ValueError", "FileExistsError"]
        .map(|kind| json!([tmp.path().join(kind), kind]));
    let previous = "{\"status\":\"complete_cpu_oracle\"}\n";
    let old = tmp.path().join("FileExistsError");
    fs::create_dir(&old).unwrap();
    fs::write(old.join("oracle.json"), previous).unwrap();
    let rows = trials(
        r#"
def trial(out,kind):
    sys.argv=['oracle','model','draft','reference',out,'--kind','dflash2']
    with patch.object(d,'Weights') as weights,patch.object(d,'Oracle') as oracle,patch.object(d,'capture') as capture,patch.object(d,'embeddings') as embeddings:
        weights.return_value.finite.return_value=603065600
        capture.return_value=(np.ones((5,12800),np.float32),list(range(5)))
        embeddings.return_value=np.ones((4,2560),np.float32)
        oracle.return_value.append.return_value=[None]*5
        oracle.return_value.forward.side_effect=KeyboardInterrupt() if kind=='KeyboardInterrupt' else ValueError('incomplete model')
        d.main()
"#,
        &cases,
    );
    for (case, r) in cases.iter().zip(rows) {
        assert_eq!(r["error"], case[1]);
        let path = Path::new(case[0].as_str().unwrap()).join("oracle.json");
        if case[1] == "FileExistsError" {
            assert_eq!(fs::read_to_string(path).unwrap(), previous);
        } else {
            let v = report(&path);
            assert_eq!(v["status"], "failed_or_interrupted");
            assert_eq!(v["arrays"], json!({}));
            assert_eq!(v["error"], case[1]);
            assert!(v.get("parity").is_none());
        }
    }
}

fn diagnostics(category: &str) -> (Value, Value) {
    let mut oracle = json!({"status":"complete_cpu_oracle","arrays":{},"selector_tokens":[25,18,32],"selector_confidence":[0.5,0.5,0.5]});
    let mut data =
        json!({"kind":"Dflash2","status":"passed","memory":{"process_lifetime_peak_bytes":1<<30}});
    let mut checks = Vec::new();
    let mut names = (0..5)
        .flat_map(|i| [format!("keys-{i}"), format!("values-{i}")])
        .collect::<Vec<_>>();
    names.extend((0..5).map(|i| format!("layer-{i}")));
    names.push("hidden".into());
    for (i, name) in names.iter().enumerate() {
        oracle["arrays"][name] = json!({"count":100});
        checks.push(json!({"name":name,"count":100,"relative_rmse":0.001,"tolerance":if i<10{0.01}else{0.02}}));
    }
    oracle["arrays"]["captured"] = json!({"count":100});
    match category {
        "numpy" => {
            data["checks"] = json!(checks);
            data["selector_tokens"] = oracle["selector_tokens"].clone();
            data["confidence"] = oracle["selector_confidence"].clone();
        }
        "prefix" => {
            data["prefix_cases"] = json!(15);
            data["widths"] = json!([1, 2, 4, 8]);
            data["captures"] =
                json!({"name":"captured","count":100,"relative_rmse":0.001,"tolerance":0.004});
            data["target_logits_and_states"] = json!("byte_exact");
        }
        "greedy" => {
            data["status"] = json!("passed_quality_not_speed");
            data["width"] = json!(3);
            data["results"]=json!([1,2,3,17,64].map(|n|json!({"budget":n,"accepted":0,"proposed":if n<=2{0}else{3},"blocks":if n<=2{0}else{1},"target_offset":63+n,"draft_seconds":0.01,"verify_seconds":0.02,"decode_seconds":if n==1{0.}else{0.03}})));
        }
        _ => unreachable!(),
    }
    (data, oracle)
}

#[test]
fn reports() {
    let mut cases = Vec::new();
    for category in ["numpy", "prefix", "greedy"] {
        let (data, oracle) = diagnostics(category);
        let base = json!([category, data, oracle, null, "valid"]);
        cases.push(base.clone());
        for ptr in ["empty", "duplicate"] {
            cases.push(change(&base, "/4", json!(ptr)));
        }
        cases.push(change(&base, "/2/status", json!("incomplete")));
        let peak = "/memory/process_lifetime_peak_bytes";
        let mut changes = vec![
            ("/status", json!("incomplete")),
            ("/kind", json!("Dspark")),
            (peak, json!(0)),
            (peak, json!((10u64 << 30) + 1)),
            (peak, json!(true)),
        ];
        changes.extend(match category {
            "numpy" => vec![
                ("/checks", json!([])),
                ("/checks/0/count", json!(0)),
                ("/checks/0/count", json!(true)),
                ("/checks/0/relative_rmse", json!("__NAN__")),
                ("/checks/0/relative_rmse", json!(0.011)),
                ("/checks/0/tolerance", json!(0.1)),
                ("/selector_tokens", json!([])),
                ("/selector_tokens/0", json!(26)),
                ("/confidence", json!(["__NAN__"])),
                ("/confidence/0", json!("__NAN__")),
            ],
            "prefix" => vec![
                ("/prefix_cases", json!(0)),
                ("/prefix_cases", json!(14)),
                ("/prefix_cases", json!(true)),
                ("/widths", json!([1, 2, 4])),
                ("/widths/0", json!(true)),
                ("/captures/count", json!(0)),
                ("/captures/relative_rmse", json!(0.005)),
                ("/target_logits_and_states", json!("text_only")),
            ],
            _ => vec![
                ("/width", json!(7)),
                ("/results", json!([])),
                ("/results/0/budget", json!(true)),
                ("/results/0/accepted", json!(1)),
                ("/results/0/proposed", json!(-1)),
                ("/results/0/target_offset", json!(4097)),
                ("/results/0/draft_seconds", json!(-1)),
                ("/results/0/verify_seconds", json!("__NAN__")),
                ("/results/0/decode_seconds", json!(0.001)),
                ("/results/1/decode_seconds", json!(0)),
                ("/results/2/decode_seconds", json!("__NAN__")),
            ],
        });
        for (ptr, v) in changes {
            cases.push(change(&base, &format!("/1{ptr}"), v));
        }
    }
    let (mut data, mut oracle) = diagnostics("numpy");
    oracle["proposals"] = json!(3);
    oracle["revision"] = json!(REV);
    oracle["arrays"]["hidden"]["sha256"] = json!("a".repeat(64));
    let head =
        json!({"name":"coupled_logits","count":3*VOCAB,"relative_rmse":0.001,"tolerance":0.004});
    data["coupled"] = json!({"tokens":[25,18,32],"cpu_hidden_tokens":[25,18,32],"confidence":[0.5,0.5,0.5],"head":head});
    let coupled =
        json!({"kind":"dflash2","revision":REV,"hidden_sha256":"a".repeat(64),"tokens":[25,18,32]});
    let base = json!(["numpy", data, oracle, coupled, "valid"]);
    cases.push(base.clone());
    let mut empty = base.clone();
    for ptr in [
        "/3/tokens",
        "/1/coupled/tokens",
        "/1/coupled/cpu_hidden_tokens",
    ] {
        *empty.pointer_mut(ptr).unwrap() = json!([]);
    }
    cases.push(empty);
    for (ptr, v) in [
        ("/3/kind", json!("dspark")),
        ("/3/hidden_sha256", json!("b".repeat(64))),
        ("/1/coupled/head/count", json!(0)),
        ("/1/coupled/head/relative_rmse", json!("__NAN__")),
        ("/1/coupled/head/relative_rmse", json!(0.005)),
        ("/1/coupled/tokens/0", json!(26)),
    ] {
        cases.push(change(&base, ptr, v));
    }
    let rows = trials(
        r#"
def trial(category,data,oracle,coupled,mode):
    line='FLASH_DRAFT_'+category.upper()+' '+json.dumps(data)
    log={'empty':'','duplicate':line+'\n'+line,'valid':line}[mode]
    return d.native_diagnostic(log,'dflash2',category,oracle,coupled=coupled)
"#,
        &cases,
    );
    let mut seen = std::collections::BTreeSet::new();
    for (case, r) in cases.iter().zip(rows) {
        if seen.insert((case[0].as_str().unwrap(), !case[3].is_null())) {
            assert_eq!(r, case[1]);
        } else {
            assert_eq!(r["error"], "ValueError", "{case}");
            if case[2]["status"] == "incomplete" {
                assert!(
                    r["message"]
                        .as_str()
                        .unwrap()
                        .contains("independent oracle")
                );
            }
        }
    }
    assert_eq!(seen.len(), 4);
}
