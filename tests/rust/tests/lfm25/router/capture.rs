use super::*;
const MODULE: &str = "capture_lfm25_router";
#[test]
#[cfg_attr(not(feature = "torch"), ignore = "requires Torch")]
fn controls() {
    let tmp = tempdir().unwrap();
    let mut cases = vec![];
    for (n, f) in [
        (0, "length"),
        (127, "length"),
        (129, "length"),
        (128, "ok"),
        (128, "passive_change"),
        (128, "capture_nonfinite"),
        (128, "missing_layer"),
        (128, "hook_interrupt"),
    ] {
        folder(tmp.path(), &mut cases, json!([n, f]));
    }
    let rows = torch(
        r#"
for folder,(n,f) in json.load(sys.stdin):
    model=FakeTeacher(f)
    with contextlib.chdir(folder):
        try: result=m._teacher_control(model,model.modules,list(range(n)) if f=='ok' else [0]*n)
        except (RuntimeError,ValueError) as e: result=type(e).__name__
    emit([result,model.calls,restored(model,True)])
"#,
        &cases,
    );
    for (case, r) in cases.iter().zip(rows) {
        let rec = &r[0];
        assert_eq!(r[2], true);
        assert_eq!(fs::read_dir(case[0].as_str().unwrap()).unwrap().count(), 0);
        match case[1][1].as_str().unwrap() {
            "length" => assert!(*rec == "ValueError" && r[1] == json!([])),
            "ok" | "passive_change" => {
                let ok = case[1][1] == "ok";
                assert!(rec["tokens"] == 128 && rec["values"] == 512 && rec["bitexact"] == ok);
                assert_eq!(
                    r[1],
                    json!(
                        (0..128)
                            .map(|i| [if ok { i } else { 0 }, i])
                            .collect::<Vec<_>>()
                            .repeat(2)
                    )
                );
                for k in ["without_hook", "with_hook"] {
                    let offset = if !ok && k == "with_hook" { 1. } else { 0. };
                    let bytes = [0f32, 1., 2., 3.]
                        .into_iter()
                        .flat_map(|x| (x + offset).to_le_bytes())
                        .collect::<Vec<_>>()
                        .repeat(128);
                    assert_eq!(rec[k]["logits_payload_sha256"], sha(bytes));
                    assert_eq!(rec[k]["shape"], json!([128, 4]));
                    assert_eq!(rec[k]["compute_dtypes"], json!(["torch.bfloat16"]));
                }
            }
            _ => assert!(*rec == "RuntimeError" || *rec == "ValueError"),
        }
    }
}
#[test]
#[cfg_attr(not(feature = "torch"), ignore = "requires Torch")]
fn runs() {
    let tmp = tempdir().unwrap();
    let mut cases = vec![];
    for t in [false, true] {
        for f in [
            "ok",
            "interrupt",
            "shape",
            "plan",
            "passive_change",
            "empty_cache",
        ] {
            folder(tmp.path(), &mut cases, json!([t, "train", f]));
        }
    }
    for f in ["backend", "cache_stale", "control"] {
        folder(tmp.path(), &mut cases, json!([true, "train", f]));
    }
    for f in ["short_control", "nonfinite"] {
        folder(tmp.path(), &mut cases, json!([false, "train", f]));
    }
    for (phase, f) in [
        ("validation", "ok"),
        ("final", "ok"),
        ("validation", "unload"),
    ] {
        folder(tmp.path(), &mut cases, json!([false, phase, f]));
    }
    let rows = torch(
        r#"
from safetensors.torch import load_file
def trial(p,t,phase,f,stack):
    def replace(obj,key,v): stack.enter_context(patch.object(obj,key,v))
    plan=tiny_plan()
    model=FakeTeacher(f) if t else FakeQuantized(f)
    modules=model.modules.copy()
    control=m._teacher_control
    observed=[]
    def observe(actual,mods,tokens):
        observed.append([actual is model,tuple(mods)==m.LAYERS,model.implementation,len(model.calls),torch.is_inference_mode_enabled(),tokens])
        return control(actual,mods,tokens)
    if f=='plan':
        plan={}
        for key in ('load_source','_load_quantized'): replace(m,key,Mock(side_effect=AssertionError('premature load')))
    else:
        replace(m,'validate_plan',lambda p:p)
        if t:
            replace(m,'load_source',lambda *a:model)
            real=f in ('control','passive_change')
            if real: plan['train']['input_ids']=[[0]*128]
            replace(m,'_teacher_control',observe if real else lambda *a:{'bitexact':True})
        else:
            replace(m,'_load_quantized',fake_quant_loader(model))
            plan['train']['input_ids']=[[0]*(127 if f=='short_control' else 128),[1,2]]
    if f in ('empty_cache','unload'):
        replace(torch.cuda if f=='empty_cache' else model,f,Mock(side_effect=RuntimeError('injected cleanup failure')))
    out=p/'run'
    def invoke():
        return m.run_teacher(p/'source',plan,out) if t else m.run_quantized(p/'model',plan,out,'validation' if f=='empty_cache' else phase)
    exports={}
    try: result=invoke()['status']
    except (RuntimeError,ValueError) as e: result=[type(e).__name__,str(e)]
    else:
        for file in out.glob('*.safetensors'):
            exports[file.name]={k:list(v.shape) for k,v in load_file(file).items()}
        before=(out/'report.json').read_bytes(),len(model.calls)
        try: invoke()
        except FileExistsError: blocked=before==((out/'report.json').read_bytes(),len(model.calls))
        else: blocked=False
        result=[result,blocked]
    restored_all=all(not a.gate._forward_hooks if t else a.routing_fn is model.originals[k] for k,a in modules.items())
    return [result,observed,model.implementation if t else model.unloads,restored_all,[v[1] for v in model.calls],exports]
for p,args in json.load(sys.stdin):
    with contextlib.ExitStack() as stack,contextlib.redirect_stdout(io.StringIO()):
        r=trial(Path(p),*args,stack)
    emit(r)
"#,
        &cases,
    );
    for (case, r) in cases.iter().zip(rows) {
        let dir = Path::new(case[0].as_str().unwrap()).join("run");
        let report = report(&dir.join("report.json"));
        let a = &case[1];
        let t = a[0] == true;
        let phase = a[1].as_str().unwrap();
        let f = a[2].as_str().unwrap();
        let files = report["files"].as_object().unwrap();
        let calls = r[4].as_array().unwrap();
        assert!(
            r[3] == true && report["publication"] == false && !dir.join("report.tmp").exists(),
            "{a}"
        );
        if t {
            assert_eq!(r[2], "grouped_mm");
        } else if !matches!(f, "plan" | "unload") {
            assert_eq!(r[2], 1);
        }
        if t && matches!(f, "control" | "passive_change") {
            assert_eq!(
                r[1],
                json!([[true, true, "batched_mm", 0, true, vec![0; 128]]])
            );
            assert_eq!(
                &calls[..256],
                json!((0..128).collect::<Vec<_>>().repeat(2))
                    .as_array()
                    .unwrap()
            );
            assert_eq!(report["passive_hook_control"]["bitexact"], f == "control");
            assert!(
                fs::read_dir(&dir).unwrap().all(|e| !e
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .contains("control"))
            );
        }
        if !matches!(f, "ok" | "control") {
            assert_eq!(report["status"], "failed", "{a}");
            assert!(r[0][0] == "RuntimeError" || r[0][0] == "ValueError");
            if matches!(f, "empty_cache" | "unload") {
                for msg in [&r[0][1], &report["cleanup_error"]] {
                    assert!(msg.as_str().unwrap().contains("injected cleanup failure"));
                }
                continue;
            }
            assert!(report["error"].as_str().is_some_and(|s| !s.is_empty()));
            assert!(!files.keys().any(|k| k.starts_with("layer-")));
            if f == "plan" {
                assert!(files.is_empty());
            }
            if f == "passive_change" {
                assert_eq!(report["passive_hook_control"]["bitexact"], false);
                if t {
                    assert!(
                        r[0][1]
                            .as_str()
                            .unwrap()
                            .contains("Passive teacher router capture changes normal logits")
                    );
                    assert!(calls.len() == 256 && report["sequences"] == json!({}));
                    assert!(
                        files.len() == 1 && files.contains_key("routing-parameters.safetensors")
                    );
                    assert!(!fs::read_dir(&dir).unwrap().any(|e| {
                        e.unwrap()
                            .file_name()
                            .to_string_lossy()
                            .starts_with("layer-")
                    }));
                }
            }
            continue;
        }
        assert_eq!(r[0], json!(["complete", true]));
        assert_eq!(report["status"], "complete");
        if !t {
            assert_eq!(report["phase"], phase);
        }
        let names = report["sequences"].as_object().unwrap();
        if phase != "train" {
            assert!(
                report.get("passive_hook_control").is_none()
                    && files.len() == 2
                    && names.len() == 2
            );
            assert!(!dir.join("routing-parameters.safetensors").exists());
            let keys = if phase == "validation" {
                ["validation-00", "validation-01"]
            } else {
                ["chat-holdout", "cjk-holdout"]
            };
            assert!(keys.iter().all(|k| names.contains_key(*k)));
            continue;
        }
        let count = if t && f == "ok" {
            3
        } else if t {
            128
        } else {
            130
        };
        assert_eq!(
            r[5]["routing-parameters.safetensors"]
                .as_object()
                .unwrap()
                .len(),
            76
        );
        for i in 2..40 {
            let expected = if t {
                json!({"zsource":[count,64]})
            } else {
                json!({"x":[count,2048],"zq":[count,64]})
            };
            assert_eq!(r[5][format!("layer-{i}.safetensors")], expected);
        }
        if t {
            assert_eq!(report["experts_implementation"], json!({"":"batched_mm"}));
            assert_eq!(files.len(), 43);
            if f == "ok" {
                assert_eq!(r[4], json!([0, 1, 0, 0, 1, 0, 0, 1, 0]));
                assert_eq!(names.len(), 6);
                for k in [
                    "train-00",
                    "train-01",
                    "validation-00",
                    "validation-01",
                    "chat-holdout",
                    "cjk-holdout",
                ] {
                    assert!(names.contains_key(k));
                }
            } else {
                assert_eq!(calls.len(), 390);
            }
        } else {
            let c = &report["passive_hook_control"];
            assert!(c["bitexact"] == true && c["tokens"] == 128 && c["values"] == 512);
            let hash = sha([0u8, 0, 0, 60, 0, 64, 0, 66].repeat(128));
            for name in ["with_hook", "without_hook"] {
                assert_eq!(c[name]["logits_payload_sha256"], hash);
            }
            let mut offsets = (0..128).collect::<Vec<_>>().repeat(3);
            offsets.extend([0, 1]);
            assert_eq!(r[4], json!(offsets));
        }
    }
}
#[test]
#[cfg_attr(not(feature = "torch"), ignore = "requires Torch")]
fn loading() {
    let tmp = tempdir().unwrap();
    let mut cases = vec![];
    for phase in ["train", "validation"] {
        for fault in [
            "ok",
            "not_fused",
            "missing",
            "no_reconstruct",
            "load",
            "sha",
            "config",
            "config_missing",
        ] {
            folder(tmp.path(), &mut cases, json!([phase, fault]));
        }
    }
    for t in [false, true] {
        for f in ["ok", "gate_shape", "gate_dtype", "bias_shape", "bias_dtype"] {
            folder(tmp.path(), &mut cases, json!(["parameters", f, t]));
        }
    }
    for f in ["empty", "nan", "inf", "existing"] {
        folder(tmp.path(), &mut cases, json!(["save", f]));
    }
    let rows = torch(
        r#"
def parameters(t,f):
    model=FakeTeacher() if t else FakeQuantized()
    a=model.modules[2]
    gate=a.gate.weight if t else a.routing_cfg.gate_tensor
    key='expert_bias' if t else 'e_score_correction_bias'
    bias=getattr(a,key)
    if f.startswith('gate'):
        if t: a.gate.weight=torch.nn.Parameter(gate.float() if f.endswith('dtype') else gate[:,:2047])
        else: a.routing_cfg.gate_tensor=gate.float() if f.endswith('dtype') else gate[:2047]
    if f.startswith('bias'): setattr(a,key,bias.half() if f.endswith('dtype') else bias[:63])
    tensors=m._parameters(model.modules,t)
    gate.data.fill_(-99)
    bias.fill_(-98)
    desc={k:[list(v.shape),str(v.dtype),v.min().item(),v.max().item()] for k,v in tensors.items()}
    if not t:
        original=torch.arange(64,dtype=torch.float16)[:,None]+torch.arange(2048).remainder(16).half()[None]/16
        a.routing_cfg.gate_tensor=original.T.contiguous()
        v=m._parameters(model.modules,False)['model.layers.2.feed_forward.gate.weight']
        return desc,[v.is_contiguous(),torch.equal(v,original),v[63,2031].item(),v[2,16].item()]
    return desc,None
for p,(phase,f,*args) in json.load(sys.stdin):
    p=Path(p)
    if phase=='parameters':
        try: result=parameters(args[0],f)
        except ValueError: result='ValueError'
        emit(result)
    elif phase=='save':
        path=p/'output'
        values={'zq':torch.zeros((1,64),dtype=torch.float16)}
        if f=='existing': path.write_bytes(b'preserve')
        elif f=='empty': values.clear()
        else: values['zq'][0,0]=float(f)
        try: m._save_tensors(path,values)
        except ValueError: emit('ValueError')
        else: emit(None)
    else:
        with contextlib.ExitStack() as stack:
            patches=SimpleNamespace(setattr=lambda *a:stack.enter_context(patch.object(*a)),setitem=lambda d,k,v:stack.enter_context(patch.dict(d,{k:v})))
            path,model,events=loader(p,patches,f)
            try: actual,caches,controls,mods=m._load_quantized(path,[('first',[0]*1023),('second',[0]*257)],phase,{})
            except (ValueError,RuntimeError) as e: result=type(e).__name__
            else: result=[actual is model,list(mods),[c.capacity for c in caches.values()],[c.capacity for c in controls]]
            emit([result,model.unloads,events])
"#,
        &cases,
    );
    for (case, r) in cases.iter().zip(rows) {
        let args = &case[1];
        let f = args[1].as_str().unwrap();
        match args[0].as_str().unwrap() {
            "save" => {
                assert_eq!(r, "ValueError");
                let p = Path::new(case[0].as_str().unwrap()).join("output");
                if f == "existing" {
                    assert_eq!(fs::read(p).unwrap(), b"preserve");
                } else {
                    assert!(!p.exists());
                }
            }
            "parameters" => {
                if f != "ok" {
                    assert_eq!(r, "ValueError");
                    continue;
                }
                let t = args[2] == true;
                assert_eq!(r[0].as_object().unwrap().len(), 76);
                for i in 2..40 {
                    let prefix = format!("model.layers.{i}.feed_forward");
                    let v = i as f64 / 8.;
                    assert_eq!(
                        r[0][format!("{prefix}.gate.weight")],
                        json!([
                            [64, 2048],
                            if t { "torch.bfloat16" } else { "torch.float16" },
                            v,
                            v
                        ])
                    );
                    assert_eq!(
                        r[0][format!("{prefix}.expert_bias")],
                        json!([[64], "torch.float32", v / 16., v / 16.])
                    );
                }
                if !t {
                    assert_eq!(r[1], json!([true, true, 63.9375, 2.]));
                }
            }
            phase => {
                let ok = f == "ok" || f == "sha" && phase != "train";
                let early = !ok && matches!(f, "sha" | "config" | "config_missing");
                assert_eq!(r[1], u8::from(!ok && !early));
                if ok {
                    let controls = if phase == "train" {
                        vec![256, 256]
                    } else {
                        vec![]
                    };
                    assert_eq!(
                        r[0],
                        json!([true, (2..40).collect::<Vec<_>>(), [1024, 512], controls])
                    );
                } else {
                    assert!(r[0] == "ValueError" || r[0] == "RuntimeError");
                }
                let events = r[2].as_array().unwrap();
                if early {
                    assert!(events.is_empty());
                    continue;
                }
                let end = events.iter().position(|v| v == "load").unwrap();
                assert!(events[0] == "model" && events[1..end].iter().all(|v| v[0] == "cache"));
                assert_eq!(events.last().unwrap(), if ok { "load" } else { "unload" });
            }
        }
    }
}
#[test]
#[cfg_attr(not(feature = "torch"), ignore = "requires Torch")]
fn sequences() {
    let tmp = tempdir().unwrap();
    let mut cases = vec![];
    for t in [false, true] {
        for f in ["ok", "interrupt", "shape", "nonfinite", "existing", "empty"] {
            folder(tmp.path(), &mut cases, json!([t, f]));
        }
    }
    for f in [
        "cache_missing",
        "cache_stale",
        "f16_overflow",
        "hash_overflow",
    ] {
        folder(tmp.path(), &mut cases, json!([f.starts_with("cache"), f]));
    }
    for (n, c) in PAGES
        .into_iter()
        .chain([(1, 0), (128, 0), (257, 256), (1023, 768)])
    {
        folder(tmp.path(), &mut cases, json!([false, "pages", n, c]));
    }
    let rows = torch(
        r#"
import numpy as np
def trial(p,t,f,args):
    model=FakeTeacher(f) if t else FakeQuantized('f16_overflow' if f=='hash_overflow' else f)
    progress=[]
    records=[]
    c=None
    def decode(tokens,path=None,offset=0):
        if t: return m.decode_teacher_sequence(model,tokens,path,c,offset,progress.append,hash_logits=True)
        return m.decode_quantized_sequence(model,quant_cache(),tokens,path,c,offset,progress.append,f!='f16_overflow')
    try:
        if f=='pages':
            n,cap=args
            model.modules.clear()
            r=m.decode_quantized_sequence(model,quant_cache(cap),list(range(n)),hash_logits=True)
            records=[r['shape'],[a[0] for a in model.calls],sorted(set(a[3] for a in model.calls))]
        elif f in ('existing','empty'):
            if f=='existing': (p/f).write_bytes(b'preserve')
            decode([0] if f=='existing' else [],p/f)
        elif f.startswith('cache'): decode([0,1])
        elif f.endswith('overflow'): decode([0],None if f=='hash_overflow' else p/f)
        else:
            n=3 if f=='ok' else 2
            c=m.TeacherCapture({i:a.gate for i,a in model.modules.items()},n) if t else m.QuantCapture(model.modules,n)
            with c:
                for offset,tokens in ([(0,[1,2]),(2,[3])] if f=='ok' else [(0,[0,1])]):
                    path=p/str(offset)
                    r=decode(tokens,path,offset)
                    v=np.load(path,allow_pickle=False)
                    records.append([r,str(v.dtype),v.tolist()])
                records.append(c.payload(2)['zsource' if t else 'zq'].tolist())
                if not t:
                    a,b,d=model.calls
                    records.extend([a[2] is b[2] and a[2] is not d[2],[v[3] for v in model.calls]])
    except (ValueError,RuntimeError,AssertionError) as e:
        error=[type(e).__name__,str(e)]
        if c is not None:
            try: c.payload(2)
            except ValueError: records.append('incomplete')
    else: error=None
    return [error,records,progress,[a[1] for a in model.calls],restored(model,t)]
for path,(t,f,*args) in json.load(sys.stdin): emit(trial(Path(path),t,f,args))
"#,
        &cases,
    );
    for (case, r) in cases.iter().zip(rows) {
        let p = Path::new(case[0].as_str().unwrap());
        let a = &case[1];
        let t = a[0] == true;
        let v = &r[1];
        assert_eq!(r[4], true);
        match a[1].as_str().unwrap() {
            "pages" => {
                let n = a[2].as_u64().unwrap();
                let cap = a[3].as_u64().unwrap();
                if n > cap {
                    assert!(
                        r[0][0] == "AssertionError"
                            && r[0][1]
                                .as_str()
                                .unwrap()
                                .contains("Cache too small for batch shape")
                            && r[3] == json!([])
                    );
                    continue;
                }
                assert!(r[0].is_null());
                assert_eq!(r[3], json!((0..n).collect::<Vec<_>>()));
                assert_eq!(*v, json!([[n, 4], r[3], [[1, cap]]]));
            }
            "ok" => {
                assert!(r[0].is_null());
                assert_eq!(r[2], json!([2, 1]));
                assert_eq!(r[3], json!([0, 1, 0]));
                for (i, n) in [2, 1].into_iter().enumerate() {
                    let rec = &v[i][0];
                    assert_eq!(rec["shape"], json!([n, 4]));
                    assert_eq!(
                        rec["sha256"],
                        sha(fs::read(p.join((2 * i).to_string())).unwrap())
                    );
                    assert_eq!(v[i][1], if t { "float32" } else { "float16" });
                    assert_eq!(v[i][2], json!(vec![[0., 1., 2., 3.]; n]));
                    if !t {
                        assert_eq!(
                            rec["logits_payload_sha256"],
                            sha([0u8, 0, 0, 60, 0, 64, 0, 66].repeat(n))
                        );
                    }
                }
                if !t {
                    assert!(v[3] == true && v[4] == json!(vec![[1, 256]; 3]));
                }
                let expected: Vec<Vec<_>> = (1..=3)
                    .map(|i| {
                        (0..64)
                            .map(|j| i as f64 + (j % 19) as f64 / 16. + if t { 0.25 } else { 0.75 })
                            .collect()
                    })
                    .collect();
                assert_eq!(v[2], json!(expected));
            }
            "existing" | "empty" => {
                assert!(r[0][0] == "ValueError" && r[3] == json!([]));
                if a[1] == "existing" {
                    assert_eq!(fs::read(p.join("existing")).unwrap(), b"preserve");
                }
                assert!(!p.join("empty").exists());
            }
            "interrupt" | "shape" | "nonfinite" => {
                assert!(r[0][0] == "RuntimeError" || r[0][0] == "ValueError");
                assert_eq!(*v, json!(["incomplete"]));
            }
            _ => assert_eq!(r[0][0], "ValueError", "{a}"),
        }
    }
}
const PAGES: [(usize, usize); 10] = [
    (1, 256),
    (2, 256),
    (127, 256),
    (128, 256),
    (255, 256),
    (256, 256),
    (257, 512),
    (1023, 1024),
    (1024, 1024),
    (2048, 2048),
];
fn folder(tmp: &Path, cases: &mut Vec<Value>, v: Value) {
    let p = tmp.join(cases.len().to_string());
    fs::create_dir(&p).unwrap();
    cases.push(json!([p, v]));
}
#[test]
fn cli() {
    let mut args = PAGES.map(|(n, _)| json!([n])).to_vec();
    args.extend([
        json!([0]),
        json!([-1]),
        json!([true]),
        json!([false]),
        json!([1.]),
        json!(["1"]),
        json!([null]),
    ]);
    let rows = calls(MODULE, "cache_capacity", &args);
    for (r, (_, n)) in rows.iter().zip(PAGES) {
        assert_eq!(r["ok"], n);
    }
    rejected(&rows[PAGES.len()..], "ValueError");
    let help = run(
        python().args([
            "-c",
            r#"
import sys,runpy
sys.modules['torch']=None
sys.path.insert(0,'scripts')
sys.argv=['scripts/capture_lfm25_router.py','--help']
runpy.run_path(sys.argv[0],run_name='__main__')
"#,
        ]),
        20,
    );
    assert!(help.status.success() && help.stdout.to_lowercase().contains("usage:"));
    let tmp = tempdir().unwrap();
    let p = tmp.path();
    let plan = json!({"name":"fixture"});
    save(p, "plan", plan.clone());
    let rows = batch(
        r#"
import sys,json
from pathlib import Path
sys.path.insert(0,'scripts')
import capture_lfm25_router as m
for path in json.load(sys.stdin):
    p=Path(path)
    m.atomic_report(p,{'status':'running','rows':0})
    before=(p/'report.json').read_bytes()
    try: m.atomic_report(p,{'status':'complete','score':float('nan')})
    except ValueError: ok=before==(p/'report.json').read_bytes() and not (p/'report.tmp').exists()
    else: ok=False
    m.atomic_report(p,{'status':'failed','error':'injected interruption'})
    plan=json.loads(Path('docs/measurements/quant-lfm25-router38-20261015/input-plan.json').read_text())
    seen=[]
    m.run_teacher=lambda *args:seen.append(args)
    m.run_quantized=lambda *args:seen.append(args)
    for kind,flags in [('teacher',['--source',path+'/source']),('quantized',['--model',path+'/model','--phase','final'])]:
        m.main([kind,path+'/plan',path+'/out',*flags])
    print(json.dumps([ok,m.validate_plan(plan)==plan,seen],default=str))
"#,
        &[json!(p)],
    );
    let out = p.join("out");
    assert_eq!(
        rows[0],
        json!([
            true,
            true,
            [
                [p.join("source"), plan, out],
                [p.join("model"), plan, out, "final"]
            ]
        ])
    );
    assert!(!out.exists() && !p.join("report.tmp").exists());
    assert_eq!(
        report(&p.join("report.json")),
        json!({"status":"failed","error":"injected interruption"})
    );
}
fn torch(script: &str, cases: &[Value]) -> Vec<Value> {
    batch(
        &format!(
            r#"
import sys,json,torch,io,contextlib,os
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch,Mock
sys.path[:0]=['scripts','tests/fixtures']
from router_models import *
import capture_lfm25_router as m
torch.set_num_threads(1)
m.VOCABULARY=4
def emit(result): print(json.dumps(result,allow_nan=False))
def restored(model,t):
    if t: return all(not mod.gate._forward_hooks for mod in model.modules.values())
    return all(mod.routing_fn is model.originals[k] for k,mod in model.modules.items())
{script}
"#
        ),
        cases,
    )
}
#[test]
#[cfg_attr(not(feature = "torch"), ignore = "requires Torch")]
fn hooks() {
    let mut cases = vec![];
    for t in [false, true] {
        for f in [
            "ok",
            "reentry",
            "install",
            "interrupt",
            "hook_error",
            "outside",
            "negative",
            "bool",
            "overflow",
            "skipped",
            "nested",
            "missing",
            "double",
            "empty",
            "absent",
            "extra",
            "zero",
            "boolean",
            "early",
            "unknown",
            "exhausted",
        ] {
            cases.push(json!([t, f, null]));
        }
        for field in if t {
            &["zsource"][..]
        } else {
            &["x", "zq"][..]
        } {
            for bad in ["nan", "inf", "-inf"] {
                cases.push(json!([t, field, bad]));
            }
        }
    }
    for f in [
        "no_x",
        "rank3",
        "rank3_no_x",
        "input_dtype",
        "input_shape",
        "buffer_dtype",
        "buffer_shape",
        "batch",
        "ids_shape",
        "ids_dtype",
        "weights_shape",
        "weights_dtype",
        "tuple_short",
        "tuple_long",
    ] {
        cases.push(json!([false, f, null]));
    }
    for f in ["not_tuple", "short", "dtype", "shape"] {
        cases.push(json!([true, f, null]));
    }
    let rows = torch(
        r#"
def exercise(t,f,bad,modules,obs):
    cls=m.TeacherCapture if t else m.QuantCapture
    if f=='empty': modules.clear()
    if f=='absent': del modules[39]
    if f=='extra': modules[40]=modules[2]
    if f=='install':
        if t: modules[20].register_forward_hook=Mock(side_effect=RuntimeError('install'))
        else: modules[20].device='invalid-fixture-device'
    good=f in ('ok','rank3','no_x','rank3_no_x')
    n=3 if good else 1 if bad or f=='reentry' else {'zero':0,'boolean':True}.get(f,2)
    c=cls(modules,n,**({} if t else {'capture_inputs':not f.endswith('no_x')}))
    if f in ('empty','absent','extra','zero','boolean','install'):
        with c: return
    a=modules[2]
    def call():
        return a(features(2,0).bfloat16()) if t else call_quant(a,features(2,0))
    def repeat():
        try:
            with c: pass
        except ValueError as e: return str(e)
    if f=='reentry':
        with c:
            obs.append(repeat())
            fill_capture(c,modules,'teacher' if t else 'quant',1)
        obs.append(repeat())
        return
    try:
        with c:
            if f=='outside': return call()
            if f=='early': return c.payload(2)
            if f in ('unknown','exhausted'):
                fill_capture(c,modules,'teacher' if t else 'quant',2)
                return c.payload(1) if f=='unknown' else c.begin(2)
            starts={'negative':-1,'bool':True,'overflow':2,'skipped':1}
            if f in starts: return c.begin(starts[f])
            if good or bad or f in ('interrupt','hook_error'):
                copies=[]
                for row in range(n):
                    c.begin(row)
                    for k,g in modules.items():
                        x=features(k,row,(1,1,2048) if f.startswith('rank3') else (1,2048))
                        if k==2 and f in ('x','zsource'): x[0,0]=float(bad)
                        if k==20 and f=='hook_error':
                            if t: g.result=(g.logits.float(),*g.result[1:])
                            else: g.cfg.router_logits_bsz1=g.cfg.router_logits_bsz1.float()
                        if t:
                            r=g(x.bfloat16())
                            copies.append(r is g.result and r[0] is g.logits)
                            g.logits.fill_(-13)
                        else:
                            if k==2 and f=='zq': g.corrupt=float(bad)
                            before=[v.clone() for v in g.result]
                            r=call_quant(g,x.requires_grad_())
                            copies.append(r is g.result and g.calls[-1][2] is x and all(torch.equal(u,v) for u,v in zip(before,r,strict=True)))
                            g.cfg.router_logits_bsz1.fill_(-12)
                            x.detach().fill_(-11)
                    if f=='interrupt': raise RuntimeError('interrupted')
                    c.finish()
                if bad:
                    obs.append('payload')
                    return c.payload(2)
                obs.extend([len(copies),all(copies)])
                for k in m.LAYERS:
                    values={}
                    for name,v in c.payload(k).items():
                        expected=torch.cat([features(k,i) for i in range(3)])
                        if name=='zq': expected=expected[:,:64]+.5
                        if name=='zsource': expected=expected[:,:64].bfloat16()
                        values[name]=[str(v.dtype),v.device.type,v.requires_grad,torch.equal(v,expected)]
                        v.fill_(-100)
                        values[name].append(torch.equal(c.payload(k)[name],expected))
                    obs.append(values)
                return
            c.begin(0)
            if f=='nested': return c.begin(0)
            if f in ('missing','double'):
                call()
                return c.finish() if f=='missing' else call()
            if t:
                a.result={'not_tuple':a.logits,'short':(a.logits,),'dtype':(a.logits.float(),*a.result[1:]),'shape':(a.logits.reshape(1,1,64),*a.result[1:])}[f]
                call()
            else:
                ids,w=a.result
                a.result={'ids_shape':(ids[:,:3],w),'ids_dtype':(ids.int(),w),'weights_shape':(ids,w[:,:3]),'weights_dtype':(ids,w.float()),'tuple_short':(ids,),'tuple_long':(ids,w,object())}.get(f,a.result)
                x=features(2,0)
                if f=='input_dtype': x=x.float()
                if f=='input_shape': x=x.reshape(2048,1)
                if f=='buffer_dtype': a.cfg.router_logits_bsz1=a.cfg.router_logits_bsz1.float()
                if f=='buffer_shape': a.cfg.router_logits_bsz1=torch.zeros(64,dtype=torch.float16)
                a.routing_fn(2 if f=='batch' else 1,a.cfg,x,{})
    finally:
        if f in ('interrupt','hook_error'):
            try: c.payload(2)
            except ValueError: obs.append('incomplete')
for t,f,bad in json.load(sys.stdin):
    modules=teacher_gates() if t else quant_modules()
    seen=[]
    if t and f=='reentry': modules[2].register_forward_hook(lambda m,a,r:seen.append(r))
    def state(): return {k:dict(v._forward_hooks) if t else v.routing_fn for k,v in modules.items()}
    before=state()
    obs=[]
    try: exercise(t,f,bad,modules,obs)
    except (ValueError,RuntimeError,KeyError) as e: error=type(e).__name__
    else: error=None
    emit([error,all(v==before[k] for k,v in state().items() if k in before),obs,len(seen)==1 and seen[0] is modules[2].result])
"#,
        &cases,
    );
    for (case, r) in cases.iter().zip(rows) {
        let t = case[0] == true;
        let f = case[1].as_str().unwrap();
        assert_eq!(r[1], true, "{case}");
        let obs = r[2].as_array().unwrap();
        match f {
            "ok" | "no_x" | "rank3" | "rank3_no_x" => {
                assert!(r[0].is_null() && obs.len() == 40 && obs[0] == 114 && obs[1] == true);
                let mut expected = json!({});
                if t {
                    expected["zsource"] = json!(["torch.bfloat16", "cpu", false, true, true]);
                } else {
                    expected["zq"] = json!(["torch.float16", "cpu", false, true, true]);
                    if !f.ends_with("no_x") {
                        expected["x"] = expected["zq"].clone();
                    }
                }
                for item in &obs[2..] {
                    assert_eq!(*item, expected);
                }
            }
            "reentry" => assert!(
                r[0].is_null()
                    && obs.len() == 2
                    && obs
                        .iter()
                        .all(|v| v.as_str().unwrap().contains("single-use"))
                    && (!t || r[3] == true)
            ),
            "unknown" => assert!(r[0] == "KeyError" || r[0] == "ValueError"),
            "install" => assert!(r[0] == "RuntimeError" || r[0] == "ValueError"),
            "hook_error" | "interrupt" => {
                assert_eq!(
                    r[0],
                    if f == "interrupt" {
                        "RuntimeError"
                    } else {
                        "ValueError"
                    }
                );
                assert_eq!(r[2], json!(["incomplete"]));
            }
            _ => {
                assert_eq!(r[0], "ValueError", "{case}");
                if !case[2].is_null() {
                    assert_eq!(r[2], json!(["payload"]));
                }
            }
        }
    }
}
