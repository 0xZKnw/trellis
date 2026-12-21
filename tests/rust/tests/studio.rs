use super::*;
use memory::batch;
use std::process::Stdio;
const SCRIPT: &str = "scripts/quantization_studio.py";
const MODULE: &str = "quantization_studio";
const BIN: &str = env!("CARGO_BIN_EXE_fixture");
fn child_pid(dir: &Path) -> Pid {
    Pid::from_raw(
        fs::read_to_string(dir.join("child.pid"))
            .unwrap()
            .parse()
            .unwrap(),
    )
    .unwrap()
}
#[test]
fn timeout() {
    let tmp = tempdir().unwrap();
    let rows = trials(
        r#"
def trial(p):
    os.environ['FAKE_MODE']='hang-inspect'
    try: s.run_child([s.converter(),'inspect',str(p)],p,'inspect',1.)
    except TimeoutError as e: return str(e),s._CHILD is None
"#,
        &[json!([tmp.path()])],
    );
    assert!(rows[0][0].as_str().unwrap().contains("exceeded") && rows[0][1] == true);
    assert_eq!(
        test_kill_process(child_pid(tmp.path())),
        Err(rustix::io::Errno::SRCH)
    );
}
struct Worker(std::process::Child, Pid);
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = kill_process_group(self.1, Signal::KILL);
        let _ = self.0.wait();
    }
}
#[test]
fn interrupted() {
    let tmp = tempdir().unwrap();
    let cases = folders(
        tmp.path(),
        &[
            "base-convert-model",
            "ink-capture-calibration",
            "ink-convert-model",
            "flash-capture-calibration",
            "flash-convert-model",
        ],
    );
    let requests = trials(
        &format!(
            "{}{}",
            source_setup(),
            r#"
def trial(p,f):
    src=source(p,f.split('-')[0])
    return dict(operation='convert',source=s.inspect_local(src),output=str(p/'out'),jobs=str(p/'jobs'),settings={})
"#
        ),
        &cases,
    );
    for (case, req) in cases.iter().zip(requests) {
        let p = Path::new(case[0].as_str().unwrap());
        let (kind, stage) = case[1].as_str().unwrap().split_once('-').unwrap();
        let mut input = tempfile().unwrap();
        write!(input, "{req}").unwrap();
        input.rewind().unwrap();
        let mut output = tempfile().unwrap();
        let child = python()
            .arg(SCRIPT)
            .env("MLXL3_CONVERTER", BIN)
            .env("MLXL3_STUDIO_FIXTURE", p)
            .env("FAKE_MODE", format!("hang-{stage}"))
            .env_remove("MLXL3_OWNER_PID")
            .stdin(Stdio::from(input))
            .stdout(output.try_clone().unwrap())
            .process_group(0)
            .spawn()
            .unwrap();
        let pid = Pid::from_raw(child.id() as i32).unwrap();
        let mut worker = Worker(child, pid);
        let start = Instant::now();
        while !p.join("child.pid").is_file() {
            assert!(
                worker.0.try_wait().unwrap().is_none() && start.elapsed() < Duration::from_secs(20),
                "{case}"
            );
            thread::sleep(Duration::from_millis(10));
        }
        let child = child_pid(p);
        rustix::process::kill_process(pid, Signal::TERM).unwrap();
        let start = Instant::now();
        loop {
            if let Some(status) = worker.0.try_wait().unwrap() {
                assert_eq!(status.code(), Some(1));
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(20));
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(test_kill_process(child), Err(rustix::io::Errno::SRCH));
        drop(worker);
        let mut raw = String::new();
        output.rewind().unwrap();
        output.read_to_string(&mut raw).unwrap();
        let events = raw
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(
            events.last().unwrap(),
            &json!({"type":"error","text":"Conversion stopped"})
        );
        let j = job(p);
        assert_eq!(report(&j.join("job.json"))["status"], "interrupted");
        assert!(!p.join("out").exists() && j.join("work/capture.log").is_file());
        let calls = log(p);
        let capture = Path::new(calls[0]["argv"][2].as_str().unwrap());
        assert_eq!(calls.last().unwrap()["argv"][0], stage);
        assert_eq!(capture.exists(), kind == "base");
        assert!(!capture.with_file_name(".tmp-native-capture").exists());
        if kind == "flash" {
            assert!(
                !p.join(".fake-native-stage").exists() && p.join("flash/base.safetensors").exists()
            );
            assert!(fs::read_dir(j.join("work")).unwrap().all(|e| {
                !e.unwrap()
                    .file_name()
                    .to_string_lossy()
                    .starts_with("flash-calibration-")
            }));
        }
    }
}
#[test]
fn storage() {
    let rows = calls(
        MODULE,
        "inkling_row_bytes",
        &[json!([2, 3, 5, 7]), json!([1, true, 128, 128])],
    );
    assert_eq!(rows[0]["ok"], 204);
    rejected(&rows[1..], "ValueError");
    let mut args = [2, 4, 6].map(|b| json!([6, 256, 128, 48, b])).to_vec();
    args.push(json!([25088, 2560, 640, 1024, 2]));
    let rows = calls(MODULE, "flash_storage", &args);
    for (r, b) in rows.iter().zip([2, 4, 6]) {
        let words = 16 * 8 * 16 * b;
        assert_eq!(
            r["ok"],
            json!([
                18 * 256 * 128 * 2,
                18 * (2 * words + 2 * (256 + 128) + 4),
                6 * 48 * 2 * (256 + 256 + 128)
            ])
        );
    }
    assert_eq!(
        rows[3]["ok"],
        json!([246625075200u64, 31310125056u64, 295950090240u64])
    );
    let tmp = tempdir().unwrap();
    let rows = trials(
        r#"
def trial(p):
    a,b=Mock(),Mock()
    a.stat.return_value.st_dev=4
    available={}
    mp.setattr(s.shutil,'disk_usage',lambda path:NS(free=available[path]))
    def check(same,x,y,fn,*args,**kw):
        b.stat.return_value.st_dev=4 if same else 5
        available.update({a:x,b:y})
        try: fn(*args,**kw)
        except ValueError as e: return str(e)
        return True
    gib=1<<30
    pairs=[s.inkling_disk_bytes(d.INKLING_MINI_GEOMETRY,1024,bits,4490000000) for bits in (4,10/3,7)]
    x,y=pairs[0]
    ink=[check(shared,j,k,s.require_inkling_space,a,b,x,out) for shared,j,k,out in (
        (True,58*gib,58*gib,y),(True,62*gib,62*gib,y),(True,62*gib,62*gib,pairs[1][1]),
        (False,x,y,y),(False,x-1,y,y),(False,x,y-1,y))]
    text=dict(model_type='qwen4_exp_text',hidden_size=2560,moe_intermediate_size=640,vocab_size=248320,num_experts=512,num_experts_per_tok=8,num_hidden_layers=48,mtp_num_hidden_layers=1,layer_types=['linear_attention']*48)
    sizes=dict(source_bytes=359999963128,download_bytes=360015000000,asset_bytes=10000000)
    flash=[]
    for downloading in (False,True):
        x=296042889216+downloading*360015000000
        y=144957642744+10000000
        for shared,j,k in [(True,x+y,0),(True,x+y-1,0),(False,x,y),(False,x-1,y),(False,x,y-1)]:
            flash.append(check(shared,j,k,s.require_flash_space,sizes,dict(text_config=text),1024,a,b,downloading=downloading,bits=2))
    return pairs,ink,flash
"#,
        &[json!([tmp.path()])],
    );
    let r = &rows[0];
    for (v, lo, hi) in [
        (&r[0][0][0], 33.75, 33.76),
        (&r[0][0][1], 27.08, 27.3),
        (&r[0][1][1], 33.78, 34.1),
        (&r[0][2][1], 64., 65.),
    ] {
        let gib = v.as_f64().unwrap() / 1073741824.;
        assert!(lo < gib && gib < hi);
    }
    for (v, msg, n) in [(&r[1], "space for Inkling", 6), (&r[2], "disk space", 10)] {
        assert_eq!(v.as_array().unwrap().len(), n);
        for i in 0..n {
            if if n == 6 {
                matches!(i, 1 | 3)
            } else {
                matches!(i % 5, 0 | 2)
            } {
                assert_eq!(v[i], true);
            } else {
                assert!(v[i].as_str().unwrap().contains(msg));
            }
        }
    }
}
#[test]
fn remote() {
    let tmp = tempdir().unwrap();
    let cases = folders(tmp.path(), &["ink", "flash", "qwen4_exp", "lfm3"]);
    let rows = trials(
        r#"
def trial(p,f):
    if f=='ink':
        src=d.inkling_source(d.source(p))
        model,api,fetch=d.remote_inkling(src,mp)
        mp.setattr(s.shutil,'disk_usage',lambda _:NS(free=free))
        results=[]
        for n in (18,77,81):
            free=n<<30
            try: result=s.download(model,p/'cache',p,dict(rows=1024,bits=4))
            except ValueError as e: result=str(e)
            results.append([result,fetch.call_count])
            if n==77:
                results.append([fetch.call_args.args,fetch.call_args.kwargs,api.parse_safetensors_file_metadata.call_args.args,api.parse_safetensors_file_metadata.call_args.kwargs,api.parse_safetensors_file_metadata.call_count])
        return results,sum('local_dir' in c.kwargs for c in fetch.call_args_list)
    if f=='flash':
        files,downloads=d.remote_flash(d.flash_source(p),mp)
        result=s.probe('owner/flash')
        before=sorted(set(downloads))
        public={k:result[k] for k in ('source','revision','fingerprint','model_type','source_bytes')}
        mp.setattr(s.shutil,'disk_usage',lambda _:NS(free=512<<20))
        try: s.convert(dict(source=public,jobs=str(p/'jobs'),output=str(p/'out')))
        except ValueError as e: error=str(e)
        else: error=None
        after=sorted(set(downloads))
        del files['mtp.safetensors']
        return result,before,after,error,s.probe('owner/flash')['conversion_supported'],len(list((p/'jobs').glob('conversion-*')))
    import eval_lfm25_quality as q
    source=p/'source'
    source.mkdir()
    config=dict(model_type=f)
    if f=='qwen4_exp': config['text_config']={'vocab_size':2}
    else: config['vocab_size']=2
    (source/'config.json').write_text(json.dumps(config))
    data=p/'heldout'
    data.write_text('test data')
    seen=[]
    def teacher(cmd,work,name,timeout):
        seen.append(timeout)
        np.save(cmd[3],np.zeros((32,2),dtype=np.float32))
        return {'tokens':[1]*33}
    def native(engine,out,tokens,labels,teacher,log,timeout,*,response_timeout,env=None):
        seen.extend([timeout,response_timeout])
        return dict(tokens=len(tokens),nll=0.,bf16_nll=0.,kl=0.)
    mp.setattr(s,'run_child',teacher)
    mp.setattr(q,'native_window',native)
    return s.validate_quality(source,p,data,p,data,data),seen
"#,
        &cases,
    );
    let r = &rows[0][0];
    let rev = "a".repeat(40);
    assert!(
        r[0][0]
            .as_str()
            .unwrap()
            .contains("space for source download")
            && r[0][1] == 0
    );
    assert!(r[1][0].as_str().unwrap().contains("space for Inkling") && r[1][1] == 1);
    assert_eq!(
        r[2],
        json!([["fixture/Inkling","config.json"],{"revision":rev},["fixture/Inkling","model-00001-of-00001.safetensors"],{"revision":rev},1])
    );
    assert_eq!(
        r[3][0],
        json!(tmp.path().canonicalize().unwrap().join("ink/cache"))
    );
    assert_eq!(rows[0][1], 3);
    let v = &rows[1];
    assert!(
        v[0]["conversion_supported"] == true
            && v[0]["revision"] == rev
            && v[0]["header_checked"] == false
    );
    assert_eq!(v[1], json!(["config.json", "model.safetensors.index.json"]));
    assert_eq!(v[2], v[1]);
    assert!(
        v[3].as_str().unwrap().contains("disk space")
            && v[4] == false
            && v[5] == 0
            && !tmp.path().join("flash/calls").exists()
    );
    for (v, expected) in rows[2..]
        .iter()
        .zip([json!([1800, 14400, 900]), json!([1800, 120, null])])
    {
        assert_eq!(v[1], expected);
        assert!(v[0]["tokens"] == 32 && v[0]["kl"] == 0. && v[0]["ppl"] == 1.);
    }
}
fn log(p: &Path) -> Vec<Value> {
    fs::read_to_string(p.join("calls"))
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect()
}
fn job(p: &Path) -> PathBuf {
    let jobs = fs::read_dir(p.join("jobs"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.join("job.json").exists())
        .collect::<Vec<_>>();
    assert_eq!(jobs.len(), 1);
    jobs[0].clone()
}
fn source_setup() -> &'static str {
    r#"
def source(p,kind):
    if kind=='flash': return d.flash_source(p)
    src=d.source(p)
    if kind=='ink': return d.inkling_source(src)
    if kind=='qwen':
        (src/'config.json').write_text(json.dumps(dict(model_type='qwen3_5',text_config=d.QWEN_TEXT)))
        save_file({'model.language_model.layers.0.mlp.up_proj.weight':np.zeros((128,128),np.float16)},src/'model.safetensors')
    if kind=='head':
        save_file({k:np.zeros((128,128),np.float16) for k in ['model.layers.0.feed_forward.w1.weight','lm_head.weight']},src/'model.safetensors')
    return src
"#
}
#[test]
fn convert() {
    let tmp = tempdir().unwrap();
    let cases = folders(
        tmp.path(),
        &[
            "base",
            "head",
            "qwen",
            "ink",
            "flash",
            "flash-default",
            "fail-capture-calibration",
            "fail-convert-model",
            "wrong-type",
            "ink-fail",
            "ink-exclude",
            "ink-space",
            "ink-58",
            "flash-incomplete",
            "flash-fail",
            "flash-bits",
            "flash-head",
            "flash-keep",
            "existing",
            "missing",
            "exclude",
        ],
    );
    let rows = trials(
        &format!(
            "{}{}",
            source_setup(),
            r#"
def trial(p,f):
    kind=f.split('-')[0]
    src=source(p,kind)
    file=src/('base.safetensors' if kind=='flash' else 'model.safetensors')
    original=file.read_bytes()
    if f=='ink-58': d.limited_space(src,mp)
    if f=='ink-space':
        usage=s.shutil.disk_usage
        mp.setattr(s.shutil,'disk_usage',lambda path:usage(path)._replace(free=64<<20 if path==p else 1))
    opts={'base':dict(bits=4.5,head_bits=8,rows=64,sequence=128,excluded=['model.layers.0'],keep_head=True),
        'ink':dict(bits=3.33),'ink-exclude':dict(excluded=['model']),'head':dict(keep_head=True),'exclude':dict(excluded=['model.layers.1']),
        'flash-bits':dict(bits=2.5),'flash-head':dict(excluded=['lm_head']),'flash-keep':dict(keep_head=False)}
    settings=opts.get(f,dict(bits=2,head_bits=6) if f in ('flash','flash-fail','flash-incomplete') else {})
    if f=='missing': os.environ['MLXL3_CONVERTER']=str(p/'absent')
    os.environ['FAKE_MODE']={'ink-fail':'fail-convert-model','flash-incomplete':'incomplete','flash-fail':'fail-capture-calibration'}.get(f,f)
    info=s.inspect_local(src)
    try: result=s.convert(dict(source=info,output=str(src if f=='existing' else p/'out'),jobs=str(p/'jobs'),settings=settings))
    except ValueError as e: result=str(e)
    events=[json.loads(line) for line in sys.__stdout__.getvalue().splitlines()]
    progress=[[e['phase'],e['completed'],e['total']] for e in events if e['type']=='progress']
    if f=='ink':
        (src/'quantization_config.json').write_text('{"quant_method":"exl3"}')
        marked=s.inspect_local(src)['conversion_supported']
    else: marked=None
    flags=[v.name for v in (p/'jobs').rglob('*') if v.name in ('.fake-native-tmp','calibration.safetensors')]
    return result,info,progress,str(s.default_calibration()),marked,flags,file.read_bytes()==original
"#
        ),
        &cases,
    );
    for (case, r) in cases.iter().zip(rows) {
        let p = Path::new(case[0].as_str().unwrap());
        let f = case[1].as_str().unwrap();
        let flash = f.starts_with("flash");
        let src = p.join(if flash { "flash" } else { "source" });
        if f != "ink-58" {
            assert_eq!(r[6], true);
        }
        let err = match f {
            "fail-capture-calibration" | "flash-fail" => "capture failed with status 3: boom",
            "fail-convert-model" => "convert failed with status 3: boom",
            "wrong-type" | "flash-incomplete" => "does not match the source architecture",
            "ink-fail" => "convert failed",
            "ink-exclude" => "exclusions",
            "ink-space" | "ink-58" => "space for Inkling",
            "flash-bits" | "flash-head" | "flash-keep" => "Flash Next",
            "existing" => "new output",
            "missing" => "converter is missing",
            "exclude" => "matches no source module",
            _ => "",
        };
        if !err.is_empty() {
            assert!(
                r[0].as_str().is_some_and(|s| s.contains(err)),
                "{f}: {}",
                r[0]
            );
        }
        if matches!(
            f,
            "ink-exclude" | "flash-bits" | "flash-head" | "flash-keep" | "existing" | "missing"
        ) {
            assert!(!p.join("calls").exists() && !p.join("jobs").exists(), "{f}");
            assert_eq!(r[1]["conversion_supported"], true, "{f}");
            continue;
        }
        let j = job(p);
        let saved = report(&j.join("job.json"));
        assert_eq!(
            saved["status"],
            if err.is_empty() { "complete" } else { "failed" }
        );
        if matches!(f, "ink-space" | "ink-58" | "exclude") {
            assert!(!p.join("calls").exists(), "{f}");
            assert!(saved["error"].as_str().unwrap().contains(err));
            continue;
        }
        let calls = log(p);
        let capture = &calls[0]["argv"];
        assert_eq!(capture[0], "capture-calibration");
        assert_eq!(capture[1], json!(src));
        if flash {
            assert!(j.join("work/capture.log").is_file() && r[5] == json!([]));
        }
        if !err.is_empty() {
            assert!(
                saved["error"]
                    .as_str()
                    .unwrap()
                    .contains(err.split(':').next().unwrap())
            );
            if f == "ink-fail" {
                assert!(
                    !Path::new(capture[2].as_str().unwrap()).exists()
                        && fs::read_to_string(j.join("work/convert.log"))
                            .unwrap()
                            .contains("boom: converter refused")
                );
            }
            continue;
        }
        assert_eq!(r[0]["status"], "complete");
        assert_eq!(calls.len(), 3);
        assert!(calls.iter().all(|v| v["offline"] == "1"));
        let convert = &calls[1]["argv"];
        let out = p.join("out");
        assert_eq!(calls[2]["argv"], json!(["inspect", out, "--summary"]));
        assert!(
            convert[0] == "convert-model" && convert[1] == json!(src) && convert[2] == json!(out)
        );
        let flags = |cmd: &Value, key: &str| {
            cmd.as_array()
                .unwrap()
                .windows(2)
                .filter(|v| v[0] == key)
                .map(|v| v[1].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        let arg = |k: &str| flags(convert, k).into_iter().next().unwrap();
        assert_eq!(arg("--calibration"), capture[2].as_str().unwrap());
        assert!(!Path::new(&arg("--calibration")).exists());
        assert_eq!(
            arg("--family"),
            match f {
                "ink" => "inkling2_loop",
                "qwen" => "qwen3_5",
                _ if flash => "qwen4_exp",
                _ => "lfm2",
            }
        );
        let progress = r[2].as_array().unwrap();
        match f {
            "base" => {
                assert!(
                    r[0]["output"] == json!(out)
                        && r[0]["conversion"]["average_bits"] == 4.
                        && r[0]["calibration"].get("modules").is_none()
                );
                assert_eq!(flags(capture, "--text"), [r[3].as_str().unwrap()]);
                assert_eq!(flags(capture, "--rows"), ["64"]);
                assert_eq!(flags(capture, "--seq-len"), ["128"]);
                assert_eq!(arg("--bits"), "4.5");
                assert_eq!(arg("--head-bits"), "8");
                assert_eq!(flags(convert, "--exclude"), ["model.layers.0"]);
                let pos = |key: &str, n: u8| {
                    progress
                        .iter()
                        .position(|v| v == &json!([key, n, 2]))
                        .unwrap()
                };
                assert!(pos("calib", 2) < pos("convert", 1));
                assert_eq!(saved["converter_sha256"].as_str().unwrap().len(), 64);
            }
            "head" => assert_eq!(flags(convert, "--exclude"), ["lm_head"]),
            "ink" => {
                assert!(
                    r[1]["inference_supported"] == true
                        && r[1]["conversion_supported"] == true
                        && r[4] == false
                );
                let extra = ["config.json", "mtp.safetensors", "tokenizer.json"]
                    .iter()
                    .map(|k| src.join(k).metadata().unwrap().len())
                    .sum::<u64>();
                assert_eq!(r[1]["inkling_protected_bytes"], extra + 512);
                assert_eq!(arg("--bits"), "3.33");
                assert_eq!(
                    json!(
                        progress
                            .iter()
                            .filter(|v| v[0] == "calib")
                            .collect::<Vec<_>>()
                    ),
                    json!([["calib", 1, 2], ["calib", 2, 2]])
                );
            }
            _ if flash => {
                let s = &r[0]["settings"];
                assert_eq!(s["keep_head"], true);
                assert_eq!(arg("--codebook"), "mul1");
                assert!(flags(convert, "--exclude").is_empty());
                if f == "flash-default" {
                    assert!(s["bits"].as_f64() == Some(4.) && s["rows"] == 128);
                    assert_eq!(flags(capture, "--rows"), ["128"]);
                    assert_eq!(arg("--bits").parse::<f64>().unwrap(), 4.);
                }
            }
            _ => (),
        }
    }
}
fn trials(script: &str, cases: &[Value]) -> Vec<Value> {
    prepare_fixture();
    batch(
        &format!(
            r#"
import sys,os,io,contextlib,json
from pathlib import Path
from unittest.mock import Mock,patch
from types import SimpleNamespace as NS
sys.path[:0]=['scripts','tests/fixtures','benchmarks']
import studio_inputs as d
import quantization_studio as s
import numpy as np
from safetensors.numpy import save_file
{script}
for directory,*args in json.load(sys.stdin):
    p=Path(directory)
    with contextlib.ExitStack() as stack,patch.dict(os.environ,MLXL3_STUDIO_FIXTURE=directory,MLXL3_CONVERTER=os.environ['MLXL3_FIXTURE'],FAKE_MODE=''),patch.object(sys,'__stdout__',io.StringIO()),contextlib.redirect_stdout(io.StringIO()):
        mp=NS(setattr=lambda *a:stack.enter_context(patch.object(*a)))
        s._JOB_RECORD=None
        os.environ.pop('HF_HUB_OFFLINE',None)
        result=trial(p,*args)
    print(json.dumps(result,allow_nan=False,default=str))
"#
        ),
        cases,
    )
}
fn folders(p: &Path, keys: &[&str]) -> Vec<Value> {
    let p = p.canonicalize().unwrap();
    keys.iter()
        .map(|k| {
            let path = p.join(k);
            fs::create_dir(&path).unwrap();
            json!([path, k])
        })
        .collect()
}
#[test]
fn options() {
    let args = [
        "LiquidAI/LFM2.5-2.6B",
        "https://huggingface.co/owner/model",
        "https://huggingface.co/owner/model/tree/v1",
        "https://hf.co/owner/model/resolve/main/model.safetensors",
        "https://evil.test/owner/model",
        "http://huggingface.co/owner/model",
        "https://huggingface.co@evil.test/a/b",
        "https://huggingface.co:443/a/b",
        "../model",
        "owner/../file",
        "https://huggingface.co/a/b/tree/..",
        "https://huggingface.co/a/b?token=secret",
        "a/b/c",
        "a/b\0",
    ];
    let rows = calls(MODULE, "hub_reference", &args.map(|v| json!([v])));
    for (i, r) in rows[..4].iter().enumerate() {
        assert_eq!(
            r["ok"],
            json!([
                if i == 0 { args[0] } else { "owner/model" },
                if i == 2 { "v1" } else { "main" }
            ])
        );
    }
    rejected(&rows[4..], "ValueError");
    let tmp = tempdir().unwrap();
    let a = tmp.path().join("a.txt");
    let b = tmp.path().join("b.txt");
    fs::write(&a, "same corpus").unwrap();
    fs::write(&b, "same corpus").unwrap();
    let mut settings = [2., 3.5, 8.]
        .map(|bits| json!([{"bits":bits,"rows":32,"sequence":4096}]))
        .to_vec();
    settings.push(json!([{"calibration":a,"validation":b}]));
    for (k, v) in [
        (
            "bits",
            json!([true, "__NONFINITE_NAN__", "__NONFINITE_INF__", 1.9, 8.1]),
        ),
        ("rows", json!([0, 8193, 32.])),
        ("sequence", json!([4097])),
        ("head_bits", json!([1])),
        ("excluded", json!([["../secret"], ["x;rm -rf /"]])),
        ("keep_head", json!(["yes"])),
    ] {
        for val in v.as_array().unwrap() {
            settings.push(json!([{(k):val}]));
        }
    }
    let rows = calls(MODULE, "settings", &settings);
    for (i, r) in rows[..3].iter().enumerate() {
        assert_eq!(r["ok"]["bits"].as_f64(), settings[i][0]["bits"].as_f64());
    }
    assert!(rows[3]["message"].as_str().unwrap().contains("separate"));
    rejected(&rows[3..], "ValueError");
    fs::write(&b, "held out corpus").unwrap();
    assert_eq!(
        calls(MODULE, "settings", &[json!([{"validation":b}])])[0]["ok"]["validation"],
        json!(b)
    );
    let cases = folders(
        tmp.path(),
        &["running", "complete", "failed", "interrupted"],
    );
    let statuses = trials(
        r#"
def trial(p,status):
    record=s._JOB_RECORD=p/'job.json'
    record.write_text(json.dumps(dict(status=status,output='fixture',error='original')))
    with patch.object(os,'getppid',lambda:2),patch.object(os,'_exit',sys.exit):
        try: s.watch_parent(1)
        except SystemExit as e: return e.code
"#,
        &cases,
    );
    for (c, r) in cases.iter().zip(statuses) {
        let status = c[1].as_str().unwrap();
        let running = status == "running";
        assert_eq!(r, 130);
        assert_eq!(
            report(&tmp.path().join(status).join("job.json")),
            json!({"status":if running{"interrupted"}else{status},"output":"fixture","error":if running{"Desktop process exited"}else{"original"}})
        );
    }
}
#[test]
fn compatibility() {
    let mut configs = vec![
        json!({"model_type":"lfm3","layer_types":["conv","sliding_attention","full_attention"]}),
        json!({"model_type":"lfm3","layer_types":["conv","mamba"]}),
        json!({"model_type":"lfm2","layer_types":["conv","full_attention"]}),
        json!({"model_type":"lfm2","layer_types":["conv","sliding_attention"]}),
        json!({"model_type":"lfm2","num_experts":32}),
        json!({"model_type":"lfm3"}),
        json!({"model_type":"lfm2_moe"}),
        json!({"model_type":"bailing_hybrid"}),
    ];
    for (i, c) in configs.iter_mut().enumerate() {
        c["tie_word_embeddings"] = json!(i != 5);
    }
    let text = json!({"tie_word_embeddings":true,"layer_types":["linear_attention","linear_attention","linear_attention","full_attention"],"vocab_size":248320});
    for i in 0..5 {
        let mut t = text.clone();
        match i {
            1 => t["tie_word_embeddings"] = json!(false),
            2 => t["layer_types"] = json!(["conv"]),
            3 => t["num_experts"] = json!(256),
            _ => (),
        }
        configs.push(json!({"model_type":if i==4{"qwen3_5_moe"}else{"qwen3_5"},"text_config":t}));
    }
    configs.extend([
        json!({"model_type":"gemma4"}),
        json!({"model_type":"qwen3"}),
    ]);
    let rows = calls(
        MODULE,
        "compatibility",
        &configs.iter().map(|c| json!([c, 1])).collect::<Vec<_>>(),
    );
    for (i, r) in rows.iter().enumerate() {
        assert_eq!(r["ok"]["conversion_supported"], matches!(i, 0 | 2 | 8 | 9));
        if i < 8 {
            assert_eq!(r["ok"]["inference_supported"], true);
        }
        if (8..12).contains(&i) {
            assert_eq!(r["ok"]["tied_head"], i != 9);
        }
    }
}
#[test]
fn probe() {
    let tmp = tempdir().unwrap();
    let cases = folders(
        tmp.path(),
        &[
            "normal",
            "index",
            "duplicate",
            "linked",
            "quant",
            "missing",
            "inkling",
            "nested",
            "marker",
            "mtp",
            "unindexed",
            "router",
            "marked",
        ],
    );
    let rows = trials(
        r#"
def trial(p,f):
    source=d.flash_source(p) if f in ('nested','marker','mtp','unindexed','router','marked') else d.source(p)
    path=source/'config.json'
    weights=source/'model.safetensors'
    index=source/'model.safetensors.index.json'
    config=json.loads(path.read_text())
    if f=='normal':
        flat={'vocab_size':9}
        result=[s.inspect_local(source),s.probe(str(weights))['fingerprint']]
        tokenizer=source/'tokenizer.json'
        tokenizer.write_text('{"changed":true}')
        result.append(s.inspect_local(source)['fingerprint'])
        tokenizer.write_text('{}')
        path.write_text(path.read_text()+' ')
        result.append(s.inspect_local(source)['fingerprint'])
        for kind in ('qwen3_5','unknown'):
            path.write_text(json.dumps(dict(model_type=kind)))
            result.append(s.inspect_local(source))
        path.write_text(json.dumps(config))
        return result+[s.text_config(flat) is flat,s.text_config(dict(text_config={'vocab_size':7},**flat)),s.text_config(dict(text_config=None,**flat))['vocab_size']]
    if f=='inkling':
        d.inkling_source(source)
        config=json.loads(path.read_text())
        config['text_config']['num_hidden_layers']=2
        path.write_text(json.dumps(config))
        first=s.inspect_local(source)
        config['quantization_config']['quant_algo']='OTHER'
        path.write_text(json.dumps(config))
        return first,s.inspect_local(source)
    if f in ('marker','marked'): config['mlxl3_text_runtime']='qwen4_exp_exl3_v1'
    if f=='nested': config['text_config']['quantization']={'bits':4}
    if f=='mtp': config['text_config'].update(mtp_num_hidden_layers=1,mtp={'num_hidden_layers':True})
    if f=='unindexed': index.unlink()
    if f=='router':
        w=source/'mtp.safetensors'
        data=w.read_bytes()
        start=data.index(b'mtp.layers.0.mlp.gate.weight')
        w.write_bytes(data[:start]+data[start:].replace(b'"BF16"',b'"F16" ',1))
    path.write_text(json.dumps(config))
    if f=='marked':
        import safetensors
        index.write_text('index must not be opened')
        opening=Path.open
        def guarded(path,*a,**kw):
            if path==index: raise AssertionError('opened index')
            return opening(path,*a,**kw)
        mp.setattr(Path,'open',guarded)
        mp.setattr(safetensors,'safe_open',Mock(side_effect=AssertionError('opened shard')))
        r=s.probe(str(source))
        result=[r,s.probe(str(source/'base.safetensors'))['fingerprint']]
        try: s.convert(dict(source=r,output=str(p/'out'),jobs=str(p/'jobs')))
        except ValueError as e: result.append(str(e))
        (source/'alias.safetensors').symlink_to(source/'base.safetensors')
        try: s.probe(str(source))
        except ValueError as e: result.append(str(e))
        return result
    if f=='missing': (source/'tokenizer.json').unlink()
    if f=='quant': (source/'quantization_config.json').write_text('{"quant_method":"exl3"}')
    if f=='index': index.write_text('{"weight_map":{"x":"../secret.safetensors"}}')
    if f=='duplicate': (source/'other.safetensors').write_bytes(weights.read_bytes())
    if f=='linked': (source/'other.safetensors').symlink_to(weights)
    try: return s.probe(str(source)) if source.name=='flash' else s.inspect_local(source)
    except ValueError as e: return str(e)
"#,
        &cases,
    );
    let v = &rows[0];
    let r = &v[0];
    for k in [
        "inference_supported",
        "conversion_supported",
        "header_checked",
    ] {
        assert_eq!(r[k], true);
    }
    assert_eq!(r["parameters"], 16385);
    assert_eq!(r["modules"], json!(["model.layers.0.feed_forward.w1"]));
    assert!(r["fingerprint"] == v[1] && v[1] != v[2] && v[1] != v[3]);
    for i in 4..6 {
        assert!(v[i]["inference_supported"] == (i == 4) && v[i]["conversion_supported"] == false);
    }
    assert!(v[6] == true && v[7] == json!({"vocab_size":7}) && v[8] == 9);
    for (v, k) in rows[1..4].iter().zip(["index", "Duplicate", "Linked"]) {
        assert!(v.as_str().unwrap().contains(k));
    }
    for row in rows[4..6].iter().chain(&rows[7..12]) {
        assert_eq!(row["conversion_supported"], false);
    }
    assert!(rows[5]["reason"].as_str().unwrap().contains("tokenizer"));
    assert!(
        rows[6][0]["reason"]
            .as_str()
            .unwrap()
            .contains("Incomplete Inkling")
            && rows[6][1]["conversion_supported"] == false
    );
    let marked = &rows[12];
    let r = &marked[0];
    assert!(
        r["conversion_supported"] == false
            && r["header_checked"] == false
            && r["parameters"] == 0
            && r["modules"] == json!([])
    );
    assert!(
        r["reason"].as_str().unwrap().contains("already quantized")
            && r["fingerprint"] == marked[1]
    );
    assert!(
        marked[2].as_str().unwrap().contains("already quantized")
            && marked[3].as_str().unwrap().contains("Linked")
    );
    let p = tmp.path().join("marked");
    assert!(!p.join("calls").exists());
    assert_eq!(
        r["source_bytes"],
        ["base", "mtp"]
            .map(|k| p
                .join(format!("flash/{k}.safetensors"))
                .metadata()
                .unwrap()
                .len())
            .iter()
            .sum::<u64>()
    );
    let request =
        json!({"operation":"probe","source":tmp.path().join("normal/source")}).to_string();
    for (i, text) in [
        request,
        "{}".into(),
        "{broken".into(),
        "x".repeat(1_000_001),
    ]
    .iter()
    .enumerate()
    {
        let out = execute(
            python().arg(SCRIPT),
            text.as_bytes(),
            Duration::from_secs(if i == 0 { 15 } else { 10 }),
        )
        .unwrap();
        assert_eq!(out.status.success(), i == 0);
        let event: Value = serde_json::from_str(&out.stdout).unwrap();
        assert_eq!(event["type"], if i == 0 { "result" } else { "error" });
        if i == 0 {
            assert_eq!(event["result"]["header_checked"], true);
        }
    }
}
