use super::*;
const PILOT: &str = "pilot_lfm25_settings";
#[test]
fn conversion() {
    let tmp = tempdir().unwrap();
    let matrix = matrix();
    let mut cases = vec![];
    for (mode, fs) in [
        ("probe", &["ok", "error"][..]),
        ("pilot", &["new", "partial"][..]),
        (
            "full",
            &[
                "ok",
                "missing",
                "profile",
                "partial",
                "selection",
                "helper",
                "wrapper",
            ][..],
        ),
    ] {
        for f in fs {
            let p = tmp.path().join(cases.len().to_string());
            fs::create_dir(&p).unwrap();
            cases.push(json!([p, mode, f, matrix]));
        }
    }
    let rows = batch(
        r#"
import sys,io,json,hashlib,contextlib
from pathlib import Path
from unittest.mock import patch
sys.path.insert(0,'scripts')
import pilot_lfm25_settings as p,quantize_lfm25_settings_modal as m
def trial(folder,mode,f,data):
    root=folder/'mcg-trunk-only'
    report=folder/'pilot/report.json'
    m.DATA=folder
    m.preparation=lambda:{'folder':str(folder/'prepared'),'source':'source'}
    m.volume.commit=lambda:None
    def interrupted(*a):
        if f=='partial':
            report.parent.mkdir()
            report.write_text(json.dumps({'status':'running','projections':[{'done':1}]}))
        raise TimeoutError('bounded child interrupted')
    if mode=='pilot':
        with patch.object(m.base,'run_logged',interrupted):
            try: m.pilot.local()
            except TimeoutError:
                before=report.read_bytes()
                try: m.pilot.local()
                except FileExistsError: return before==report.read_bytes()
        return False
    if mode=='full':
        root.mkdir()
        approval={'profile':root.name,'native_sha256':m.NATIVE_SHA256,'settings_source_sha256':m.settings_sources()}
        data.update(selection=p.choose_settings(data),script_sha256=hashlib.sha256(Path(p.__file__).read_bytes()).hexdigest())
        if f=='missing': del approval['native_sha256']
        if f=='profile': approval['profile']='mcg-standard'
        if f=='partial': data['status']='running'
        if f=='selection': data['selection']['selected']['profile']='mcg-scaled'
        if f=='helper': data['script_sha256']='bad'
        if f=='wrapper': approval['settings_source_sha256']['convert_lfm25_settings.py']='bad'
        (root/'probe-approved.json').write_text(json.dumps(approval))
        report.parent.mkdir()
        report.write_text(json.dumps(data))
    probe=mode=='probe'
    seen=[]
    def convert(files,candidate):
        cmd=m.base.conversion_command(Path('src'),Path('work'),Path('out'),probe)
        seen.append([files==({'fixture':b'test'} if probe else None),candidate,m.base.DATA==root,cmd])
        if f=='error': raise RuntimeError('converter failed')
        out=root/('probe-1' if probe else 'v3')
        out.mkdir()
        return json.dumps({'status':'complete','folder':str(out)})
    def state(): return m.base.DATA,m.base.volume,m.base.conversion_command,m.base.run_logged
    before=state()
    with patch.object(m.base,'convert_model',convert):
        try: result=json.loads(m.convert_profile(root.name,*([{'fixture':b'test'}] if probe else [])))
        except (RuntimeError,ValueError) as e: result=type(e).__name__
    return result,seen,state()==before
for folder,*args in json.load(sys.stdin):
    with contextlib.redirect_stdout(io.StringIO()): result=trial(Path(folder),*args)
    print(json.dumps(result))
"#,
        &cases,
    );
    for (case, r) in cases.iter().zip(rows) {
        let p = Path::new(case[0].as_str().unwrap());
        if case[1] == "pilot" {
            assert_eq!(r, true);
            let rec = report(&p.join("pilot/report.json"));
            assert_eq!(rec["status"], "failed");
            assert_eq!(rec.get("selection"), Some(&Value::Null));
            assert!(
                rec["launcher_error"]
                    .as_str()
                    .unwrap()
                    .contains("TimeoutError")
            );
            assert_eq!(
                rec["projections"].as_array().is_some_and(|v| !v.is_empty()),
                case[2] == "partial"
            );
            continue;
        }
        assert_eq!(r[2], true);
        if case[2] == "ok" {
            assert!(r[0]["status"] == "complete" && r[0]["settings_profile"] == PROFILES[3]);
        } else if case[2] == "error" {
            assert_eq!(r[0], "RuntimeError");
        } else {
            assert!(r[0] == "ValueError" && r[1] == json!([]));
            continue;
        }
        assert_eq!(r[1].as_array().unwrap().len(), 1);
        let call = &r[1][0];
        assert!(call[0] == true && call[1] == "v3" && call[2] == true);
        let cmd = &call[3];
        assert_eq!(arg(cmd, "-cb"), "mcg");
        assert!(cmd.as_array().unwrap().contains(&json!("--scaled_hessian")));
        if case[1] == "probe" {
            assert!(!cmd.as_array().unwrap().contains(&json!("--cal_data")));
        } else {
            assert_eq!(
                Path::new(arg(cmd, "--cal_data")),
                p.join("prepared/original.safetensors")
            );
        }
    }
}
#[test]
fn wrapper() {
    let mut cases = vec![];
    for entry in ["quantize_linears_single", "quantize_linears_parallel"] {
        for p in PROFILES {
            for fail in [false, true] {
                cases.push(json!([entry, p, fail, KEYS]));
            }
        }
    }
    for f in [
        "duplicate",
        "shared",
        "empty",
        "ok",
        "arguments",
        "codebook",
        "main",
    ] {
        cases.push(json!(["quantize_linears_single", PROFILES[2], f, KEYS]));
    }
    let rows = batch(
        r#"
import sys,json,argparse,contextlib,io
from types import SimpleNamespace as NS
sys.path.insert(0,'scripts')
from convert_lfm25_settings import converter_settings,run
def trial(entry,profile,f,keys):
    seen=[]
    args={'codebook':'mcg','other':object()}
    before=args.copy()
    state,h,s=object(),{},{}
    linears=[NS(key=k,qmap='input' if i<2 else k) for i,k in enumerate(keys) if i!=3]
    if f in ('duplicate','shared','empty'):
        linears=[linears[0],linears[2]]
        if f=='duplicate': linears[1].key=linears[0].key
        if f=='shared': linears[1].qmap=linears[0].qmap
        if f=='empty': linears[1].key=''
    def original(opts,group,config,strategy,idx,devices,ratios,actual_h,actual_s,out_sens=None):
        seen.append([opts['other'] is before['other'],opts['codebook'],actual_h is h,actual_s is state,out_sens is s,config,strategy,idx,devices,ratios,opts['scaled_hessian'],[next(i for i,v in enumerate(linears) if v is item) for item in group]])
        if f is True: raise RuntimeError('official quantizer error')
    module=NS(quantize_linears_single=original,quantize_linears_parallel=original)
    try:
        if f in ('ok','arguments','codebook','main'):
            module.parser=argparse.ArgumentParser()
            module.parser.add_argument('-cb')
            module.parser.add_argument('-cr',type=int)
            def prepare(parsed):
                seen.append(parsed.cr)
                return {'codebook':parsed.cb},'state',f!='arguments','bad input'
            def main(opts,state):
                seen.append([opts,state,module.quantize_linears_single is not original])
                if f=='main': raise RuntimeError('conversion interrupted')
            module.prepare,module.main=prepare,main
            run(module,profile,['-cb','mul1' if f=='codebook' else 'mcg','-cr','250'])
        else:
            with converter_settings(module,profile):
                getattr(module,entry)(args,linears,'config','strategy',25,[0],None,h,state,out_sens=s)
    except (RuntimeError,ValueError) as e: error=type(e).__name__
    else: error=None
    return error,seen,module.quantize_linears_single is original and module.quantize_linears_parallel is original and args==before
for args in json.load(sys.stdin):
    with contextlib.redirect_stdout(io.StringIO()): result=trial(*args)
    print(json.dumps(result))
"#,
        &cases,
    );
    for (case, r) in cases.iter().zip(rows) {
        assert_eq!(r[2], true);
        let f = &case[2];
        if f == true || f == "main" {
            assert_eq!(r[0], "RuntimeError");
        } else if f == false || f == "ok" {
            assert!(r[0].is_null());
        } else {
            assert_eq!(r[0], "ValueError");
        }
        if f.is_boolean() {
            let profile = PROFILES.iter().position(|p| case[1] == *p).unwrap();
            let mut ids = vec![];
            for v in r[1].as_array().unwrap() {
                assert_eq!(
                    &v.as_array().unwrap()[..10],
                    json!([
                        true,
                        "mcg",
                        true,
                        true,
                        true,
                        "config",
                        "strategy",
                        25,
                        [0],
                        null
                    ])
                    .as_array()
                    .unwrap()
                );
                for id in v[11].as_array().unwrap() {
                    let i = id.as_u64().unwrap() as usize;
                    assert_eq!(v[10], SCALED[profile][[0, 1, 2, 4][i]]);
                    ids.push(i);
                }
            }
            assert!(!ids.is_empty());
            if f == false {
                ids.sort_unstable();
                assert_eq!(ids, [0, 1, 2, 3]);
            }
        } else if f == "ok" || f == "main" {
            assert_eq!(r[1], json!([250,[{"codebook":"mcg"},"state",true]]));
        } else if f == "codebook" || f == "arguments" {
            assert_eq!(r[1], json!([250]));
        } else {
            assert_eq!(r[1], json!([]));
        }
    }
}
const PROFILES: [&str; 4] = [
    "mcg-standard",
    "mcg-scaled",
    "mcg-no-down",
    "mcg-trunk-only",
];
const KEYS: [&str; 5] = [
    "model.layers.2.feed_forward.experts.44.w1",
    "model.layers.2.feed_forward.experts.44.w3",
    "model.layers.2.feed_forward.experts.44.w2",
    "model.layers.0.feed_forward.w2",
    "model.layers.0.conv.out_proj",
];
const SCALED: [[bool; 5]; 4] = [
    [false; 5],
    [true; 5],
    [true, true, false, true, true],
    [false, false, false, true, true],
];
fn matrix() -> Value {
    let mut validation = vec![];
    let mut projections = vec![];
    for (i, p) in PROFILES.iter().enumerate() {
        for s in [25, 26] {
            for w in 0..12 {
                let kl = [1., 0.8, 0.9, 0.7][i];
                validation.push(
                    json!({"profile":p,"seed":s,"window":w,"rows":128,"vocabulary":128000,"kl":kl}),
                );
            }
            for k in 0..29 {
                projections.push(json!({"profile":p,"seed":s,"key":format!("projection-{k}"),"rms":if i==0{0.1}else{0.09}}));
            }
        }
    }
    json!({"status":"complete","restoration_verified":true,"validation":validation,"projections":projections})
}
#[test]
fn decisions() {
    let base = matrix();
    let mut v = base.clone();
    let mut cases = vec![json!([v])];
    for row in v["validation"].as_array_mut().unwrap() {
        if row["profile"] == PROFILES[3] && row["window"].as_u64().unwrap() < 2 {
            row["kl"] = json!(1.2);
        }
    }
    cases.push(json!([v]));
    v["projections"][58]["rms"] = json!(0.2);
    cases.push(json!([v]));
    for r in v["projections"].as_array_mut().unwrap().iter_mut().skip(58) {
        r["rms"] = json!(0.2);
    }
    cases.push(json!([v]));
    for (k, x) in [
        ("/status", json!("running")),
        ("/restoration_verified", json!(false)),
        ("/validation/0/rows", json!(0)),
        ("/validation/0/vocabulary", json!(10)),
        ("/validation/0/kl", json!("__NONFINITE_NAN__")),
        ("/validation/0/kl", json!(0.)),
        ("/validation/0/kl", json!(-0.1)),
    ] {
        cases.push(json!([change(&base, k, x)]));
    }
    for key in ["validation", "projections"] {
        let mut v = base.clone();
        let list = v[key].as_array_mut().unwrap();
        list.push(list[0].clone());
        cases.push(json!([v]));
        let list = v[key].as_array_mut().unwrap();
        list.pop();
        if key == "validation" {
            list.retain(|r| r["seed"] != 26);
        } else {
            list.pop();
        }
        cases.push(json!([v]));
    }
    let rows = calls(PILOT, "choose_settings", &cases);
    for (r, i) in rows.iter().zip([3, 1, 2]) {
        assert_eq!(r["ok"]["selected"]["profile"], PROFILES[i]);
    }
    assert_eq!(rows[3].get("ok"), Some(&Value::Null));
    rejected(&rows[4..], "ValueError");
    rejected(
        &calls(
            PILOT,
            "settings_args",
            &[
                json!(["other", false]),
                json!(["mcg", 1]),
                json!(["mul1", null]),
                json!(["", true]),
            ],
        ),
        "ValueError",
    );
    rejected(
        &calls(PILOT, "profile_options", &[json!(["not-a-profile"])]),
        "ValueError",
    );
    rejected(
        &calls(
            PILOT,
            "projection_scaled",
            &[
                json!(["unknown", "a"]),
                json!(["mcg-scaled", ""]),
                json!(["mcg-standard", null]),
            ],
        ),
        "ValueError",
    );
}
fn arg<'a>(cmd: &'a Value, key: &str) -> &'a str {
    let parts = cmd.as_array().unwrap();
    let pos = parts.iter().position(|v| v == key).unwrap();
    assert_eq!(parts.iter().filter(|v| *v == key).count(), 1);
    parts[pos + 1].as_str().unwrap()
}
#[test]
fn profiles() {
    let tmp = tempdir().unwrap();
    let out = run(
        python()
            .env("MODAL_CONFIG_PATH", tmp.path().join("modal.toml"))
            .env("NO_COLOR", "1")
            .env_remove("MODAL_PROFILE")
            .args([
                "-m",
                "modal",
                "run",
                "scripts/quantize_lfm25_settings_modal.py",
                "--help",
            ]),
        20,
    );
    assert!(
        out.status.success() && out.stdout.contains("--candidate-profile TEXT"),
        "{out:?}"
    );
    assert_eq!(out.stdout.matches("--profile TEXT").count(), 1);
    let prior =
        report(&root().join("docs/measurements/quant-lfm25-settings30-20261015/pilot.json"));
    assert!(prior["status"] == "complete" && prior["restoration_verified"] == true);
    let rows = batch(
        r#"
import sys,json
from pathlib import Path
sys.path.insert(0,'scripts')
import pilot_lfm25_settings as p,quantize_lfm25_settings_modal as m
for profile,keys in json.load(sys.stdin):
    cmd=m.settings_command(Path('source'),Path('work'),Path('out'),False,profile,m.base.conversion_command)
    print(json.dumps([p.PROFILES,p.SEEDS,p.EXPERTS,p.profile_options(profile),cmd,[p.projection_scaled(profile,key) for key in keys]]))
"#,
        &PROFILES.map(|p| json!([p, KEYS])),
    );
    for (i, r) in rows.iter().enumerate() {
        assert_eq!(r[0], json!(PROFILES));
        assert_eq!(r[1], json!([25, 26]));
        let experts = r[2].as_object().unwrap();
        assert_eq!(experts.len(), 3);
        assert_eq!(
            experts.len(),
            prior["expert_selection"].as_object().unwrap().len()
        );
        for (k, panel) in experts {
            assert_eq!(*panel, prior["expert_selection"][k]["chosen"]);
            let mut ids: Vec<u32> = serde_json::from_value(panel.clone()).unwrap();
            ids.sort_unstable();
            ids.dedup();
            assert!(ids.len() == 3 && ids[2] < 64);
        }
        let cmd = &r[4];
        assert_eq!(r[3], json!(["mcg", i != 0]));
        for (k, v) in [
            ("-cb", "mcg"),
            ("-b", "4"),
            ("-hb", "16"),
            ("-cr", "250"),
            ("-cc", "2048"),
            ("--out_scales", "auto"),
        ] {
            assert_eq!(arg(cmd, k), v);
        }
        let has = |key: &str| cmd.as_array().unwrap().contains(&json!(key));
        assert!(has("--hq") && !has("--recipe") && has("--scaled_hessian") == (i != 0));
        let entry = if i >= 2 {
            ["/opt/mlxl3/convert_lfm25_settings.py", PROFILES[i]]
        } else {
            ["-m", "exllamav3.conversion.convert_model"]
        };
        assert_eq!(cmd[2], entry[0]);
        assert_eq!(cmd[3], entry[1]);
        assert_eq!(r[5], json!(SCALED[i]));
    }
}
#[test]
#[cfg_attr(not(feature = "torch"), ignore = "requires Torch")]
fn tensors() {
    let mut cases = vec![json!(["kl", "ok"])];
    for f in ["empty", "mismatch", "nan", "inf"] {
        cases.push(json!(["kl", f]));
    }
    for f in ["empty", "missing", "shape", "dtype", "nan"] {
        cases.push(json!(["bad", f]));
    }
    for seed in 0..4 {
        for fail in [true, false] {
            cases.push(json!(["live", seed, fail]));
        }
    }
    let rows = batch(
        r#"
import sys,json,torch,math
sys.path.insert(0,'scripts')
import pilot_lfm25_settings as m
def trial(kind,f,fail=False):
    if kind=='kl':
        if f=='ok':
            a=torch.tensor([[math.log(3),0.]],dtype=torch.float64)
            b=torch.zeros_like(a)
            return m.kl_rows(a,b),m.kl_rows(a,a),m.kl_rows(a+10000,b+10000)
        a=torch.ones(2,3)
        b=a.clone()
        if f=='empty': a=b=torch.empty(0,3)
        elif f=='mismatch': b=torch.ones(2,4)
        else: b[0,0]=float(f)
        return m.kl_rows(a,b)
    if kind=='bad': live={'a':torch.ones(2,2),'b':torch.ones(2,2)}
    else:
        g=torch.Generator().manual_seed(f)
        live={'a':torch.randn(3,4,generator=g),'b':torch.randn(4,2,generator=g)}
    repl={k:torch.full_like(v,2) for k,v in live.items()}
    if f=='empty': live=repl={}
    if f=='missing': del repl['b']
    if f=='shape': repl['b']=torch.ones(3,2)
    if f=='dtype': repl['b']=repl['b'].half()
    if f=='nan': repl['b'][0,0]=float('nan')
    orig={k:(v.data_ptr(),v.clone().view(torch.uint8)) for k,v in live.items()}
    seen=[]
    try:
        with m.applied_weights(live,repl):
            seen=[v.data_ptr()==orig[k][0] and bool((v==2).all()) for k,v in live.items()]
            if fail: raise RuntimeError('interrupted panel')
    except (ValueError,RuntimeError) as e: err=type(e).__name__
    else: err=None
    return err,seen,all(torch.equal(v.view(torch.uint8),orig[k][1]) for k,v in live.items())
for args in json.load(sys.stdin):
    try: result=trial(*args)
    except ValueError: result='ValueError'
    print(json.dumps(result,allow_nan=False))
"#,
        &cases,
    );
    let k = 0.75 * 1.5f64.ln() + 0.25 * 0.5f64.ln();
    let v = &rows[0];
    assert!(v[0]["rows"] == 1 && v[0]["vocabulary"] == 2);
    assert!((v[0]["kl"].as_f64().unwrap() - k).abs() < 1e-14);
    assert!(v[1]["kl"] == 0. && (v[2]["kl"].as_f64().unwrap() - k).abs() < 1e-12);
    for r in &rows[1..5] {
        assert_eq!(r, "ValueError");
    }
    for r in &rows[5..10] {
        assert_eq!(*r, json!(["ValueError", [], true]));
    }
    for (i, r) in rows.iter().enumerate().skip(10) {
        assert_eq!(
            *r,
            json!([(i % 2 == 0).then_some("RuntimeError"), [true, true], true])
        );
    }
}
