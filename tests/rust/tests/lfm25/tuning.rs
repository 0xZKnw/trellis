use super::*;
const STAGES: [&str; 4] = ["cold-a", "warm-a", "cold-b", "routes-a"];
const LEGACY: &str =
    "docs/measurements/quant-lfm25-diagnostics35-36-20261015/diagnostic23-original.py.txt";
const DIGEST: &str = "99c650616348c59a2d5a2c28f5b4519051a3a6295c305329f2aa0b2e5a617910";
const LOCAL: &str = "diagnose_lfm25_tuning";
const MODAL: &str = "diagnose_lfm25_tuning_modal";
#[test]
fn legacy() {
    let tmp = tempdir().unwrap();
    let path = root().join(LEGACY);
    let mut raw = fs::read(&path).unwrap();
    assert_eq!(sha(&raw), DIGEST);
    raw.push(b'\n');
    fs::write(tmp.path().join("bad"), raw).unwrap();
    let rows = batch(
        &format!(
            "{SETUP}{}",
            r#"
import diagnose_lfm25_tuning_modal as m,importlib.metadata as meta
for bad in json.load(sys.stdin):
    with contextlib.ExitStack() as stack:
        d.synthetic_plan(patches(stack))
        try: d.target.load_legacy(Path(bad))
        except ValueError as e: err=str(e)
        else: err=None
        orig=d.target.load_legacy(d.LEGACY)
        evidence=[orig.__name__,orig.__code__.co_filename,list(orig.__code__.co_names),'exllamav3' in sys.modules,orig.__globals__['SOURCE_HASHES']==__import__('quantize_lfm25_modal').SOURCE_HASHES]
        checks=[]
        for field,v in [('status','failed'),('window',None),('shape',[0,128000]),('bytes',0),('dtype','float32'),('token_sha256','0'*64),('sha256','z'*64)]:
            data=d.legacy_report()
            if field=='status': data[field]=v
            elif field=='window': del data['windows']['window5']
            else: data['windows']['window1'][field]=v
            try: d.target.validate_legacy_report(data)
            except ValueError: checks.append(True)
        for stage,data in [('cold-a',d.legacy_capture()),('routes-a',d.routes_capture())]:
            checks.append(m.validate_capture(data,stage) is data)
            if stage=='cold-a': data['windows']['window1']['shape']=[0,128000]
            else:
                data['ids_only']='not_executed_binding_absent'
                for k in ('own_ids','source_ids'): del data['arms'][k]
            try: m.validate_capture(data,stage)
            except ValueError: checks.append(True)
    m.LEGACY=d.LEGACY
    results=[]
    for missing in (None,'torch','exllamav3','numpy','safetensors','modal','wrong-modal'):
        seen=[]
        def version(k):
            seen.append(k)
            if k==missing: raise meta.PackageNotFoundError(k)
            if k=='modal': return '1.0.0' if missing=='wrong-modal' else '1.5.5'
            return 'pinned-base'
        with patch.object(meta,'version',version),contextlib.redirect_stdout(io.StringIO()):
            try: result=m.runtime_preflight()
            except (meta.PackageNotFoundError,ValueError): result=False
        results.append([result,seen])
    print(json.dumps([err,evidence,checks,results,d.target.file_sha(d.LEGACY),d.target.LEGACY_SHA256]))
"#
        ),
        &[json!(tmp.path().join("bad"))],
    );
    let r = &rows[0];
    assert!(r[0].as_str().unwrap().contains("source changed"));
    let e = &r[1];
    assert!(e[0] == "diagnose" && e[1] == json!(path) && e[3] == false && e[4] == true);
    for k in ["Cache", "Model"] {
        assert!(e[2].as_array().unwrap().contains(&json!(k)));
    }
    assert_eq!(r[2], json!(vec![true; 11]));
    let result = &r[3][0][0];
    assert_eq!(
        r[3][0][1],
        json!(["torch", "exllamav3", "numpy", "safetensors", "modal"])
    );
    assert!(
        result["status"] == "complete"
            && result["gpu_requested"] == false
            && result["callable_source"] == json!(path)
    );
    assert!(result["legacy_sha256"] == DIGEST && r[4] == DIGEST && r[5] == DIGEST);
    for i in 1..7 {
        assert_eq!(r[3][i][0], false);
    }
}
#[test]
fn image() {
    check_image(MODAL);
}
pub(super) fn check_image(module: &str) {
    let tmp = tempdir().unwrap();
    let p = tmp.path();
    let offline = || {
        let mut cmd = python();
        cmd.env("MODAL_CONFIG_PATH", p.join("modal.toml"))
            .env("NO_COLOR", "1");
        for name in ["MODAL_PROFILE", "MODAL_TOKEN_ID", "MODAL_TOKEN_SECRET"] {
            cmd.env_remove(name);
        }
        cmd
    };
    let out = run(
        offline().args([
            "-m",
            "modal",
            "run",
            &format!("scripts/{module}.py"),
            "--help",
        ]),
        20,
    );
    assert!(
        out.status.success() && out.stdout.contains("--profile TEXT"),
        "{out:?}"
    );
    let out=run(offline().args(["-c",r#"
import sys,asyncio,inspect,shlex,json
from types import SimpleNamespace
sys.path.insert(0,'scripts')
import importlib
m=importlib.import_module(sys.argv[1])
from modal._image import _Image
from modal._utils.async_utils import synchronizer
image=synchronizer._translate_in(m.image)
seen=set()
commands=[]
functions=[]
env={}
def visit(node):
    if node in seen: return
    seen.add(node)
    for dep in node._deps_():
        if hasattr(dep,'_rep'): visit(dep)
    variables=inspect.getclosurevars(node._load).nonlocals
    builder=variables.get('dockerfile_function')
    if builder:
        for c in builder('2025.06').commands:
            commands.append(c)
            if 'env.' in node._rep and c.startswith('ENV '):
                for entry in shlex.split(c[4:]):
                    k,v=entry.split('=',1)
                    env[k]=v
    if variables.get('build_function'): functions.append(inspect.unwrap(variables['build_function'].get_raw_f()))
visit(image)
snapshots={}
class Offline:
    async def load(self,obj,context):
        if isinstance(obj,_Image): raise RuntimeError('unexpected image resolution')
async def load(node):
    if node in snapshots: return
    snapshots[node]=dict(node.__dict__)
    for dep in node._deps_():
        if isinstance(dep,_Image): await load(dep)
    try: await node._load(node,Offline(),SimpleNamespace(app_id=None),None)
    except AssertionError:
        if node._rep=='Image(local files)': raise
        node._hydrate('im-offline-test',SimpleNamespace(),None)
    else:
        if node._rep!='Image(local files)': raise RuntimeError(node._rep)
try: asyncio.run(load(image))
finally:
    for node,state in snapshots.items():
        node.__dict__.clear()
        node.__dict__.update(state)
fn=synchronizer._translate_in(m.diagnose)
kw=inspect.getclosurevars(fn._load).nonlocals
details=m.runtime_preflight in functions if hasattr(m,'runtime_preflight') else [str(m.TUNE_CACHE),m.CACHE_BYTES,m.CACHE_SHA256,m.app.name,env['EXLLAMAV3_TUNE_CACHE'],m.VOLUME]
print(json.dumps([str(m.DATA),commands,details,env['PYTHONPATH'],kw['timeout'],kw['startup_timeout'],kw['scaledown_window'],fn._spec.gpus,fn._spec.cpu,fn._spec.memory]))
"#,module]),20);
    assert!(out.status.success(), "{out:?}");
    let r: Value = serde_json::from_str(&out.stdout).unwrap();
    assert!(
        r[1].as_array()
            .unwrap()
            .iter()
            .any(|v| v.as_str().unwrap().contains("modal==1.5.5"))
    );
    if module != "diagnose_lfm25_tuning_modal" {
        let cache = "/data/diagnostic37-fixed-tune-trace/cache-a-recovery.bin";
        assert_eq!(r[0], "/data/diagnostic37-routes-recovery");
        assert_eq!(
            r[2],
            json!([
                cache,
                176,
                "1cd9c092bd749dc10fdc017a936477ed9ef0d6072d4af401711d5a7ce5bb0f65",
                "mlxl3-lfm25-routes-recovery37",
                cache,
                "mlxl3-lfm25-v3-20261015"
            ])
        );
        assert_eq!(
            &r.as_array().unwrap()[3..],
            json!(["/opt/mlxl3", 660, 660, 2, "H100!", 8, 98304])
                .as_array()
                .unwrap()
        );
        return;
    }
    assert_eq!(r[0], "/data/diagnostic37-fixed-tune-trace");
    assert_eq!(
        &r.as_array().unwrap()[2..],
        json!([true, "/opt/mlxl3", 2160, 2160, 2, "H100!", 8, 98304])
            .as_array()
            .unwrap()
    );
    assert!(3 * 480 + 540 < r[4].as_u64().unwrap());
    let payload = p.join("payload");
    fs::create_dir(&payload).unwrap();
    for (base, modules) in [
        (p, &[MODAL, "quantize_lfm25_modal"][..]),
        (
            &payload,
            &[
                "diagnose_lfm25_routes",
                "diagnose_lfm25_routes_modal",
                LOCAL,
            ][..],
        ),
    ] {
        for name in modules {
            let file = format!("{name}.py");
            fs::copy(root().join("scripts").join(&file), base.join(file)).unwrap();
        }
    }
    let out=run(offline().current_dir(p).env("PYTHONPATH",&payload).args(["-c",r#"
import sys,json,modal
from pathlib import Path
modal.is_local=lambda:False
import diagnose_lfm25_tuning_modal as m,diagnose_lfm25_routes as r,diagnose_lfm25_tuning as t
print(json.dumps([m.STAGES,str(Path(r.__file__).parent.resolve()),str(Path(t.__file__).parent.resolve()),sys.argv[1] in [str(Path(p).resolve()) for p in sys.path if p]]))
"#]).arg(root().join("scripts")),20);
    assert!(out.status.success(), "{out:?}");
    let payload = payload.canonicalize().unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&out.stdout).unwrap(),
        json!([STAGES, payload, payload, false])
    );
}
fn records(keys: &[u64]) -> Vec<u8> {
    let mut raw = b"EX3ATUNE\x01\0\0\0\x20\0\0\0".to_vec();
    for k in keys {
        raw.extend(k.to_le_bytes());
        raw.extend(
            [2u32, 128, 132, 1, 0, 0]
                .into_iter()
                .flat_map(u32::to_le_bytes),
        );
    }
    raw
}
#[test]
fn cache() {
    let mut stages = STAGES.map(|s| json!([s])).to_vec();
    stages.extend([
        json!(["cold"]),
        json!(["warm-b"]),
        json!([""]),
        json!([false]),
        json!([null]),
        json!([1]),
    ]);
    let rows = calls(LOCAL, "cold_stage", &stages);
    for (r, stage) in rows.iter().zip(STAGES) {
        assert_eq!(r["ok"], stage.starts_with("cold-"));
    }
    rejected(&rows[4..], "ValueError");
    let rows = calls(MODAL, "cache_name", &stages[..5]);
    for (r, s) in rows.iter().zip(STAGES) {
        assert_eq!(
            r["ok"],
            if s == "cold-b" {
                "cache-b.bin"
            } else {
                "cache-a.bin"
            }
        );
    }
    rejected(&rows[4..], "ValueError");
    let tmp = tempdir().unwrap();
    let p = tmp.path();
    let mut paths = vec![json!(p.join("absent"))];
    for f in [
        "valid", "empty", "magic", "format", "size", "partial", "geometry", "conflict",
    ] {
        let mut data = records(&[1]);
        match f {
            "valid" => data = records(&[1, 8]),
            "empty" => data.clear(),
            "magic" => data[..8].copy_from_slice(b"INVALID!"),
            "format" => data[8] = 2,
            "size" => data[12] = 16,
            "partial" => {
                data.pop();
            }
            "geometry" => data[28] = 0,
            _ => {
                data = records(&[1, 1]);
                data[56] = 3;
            }
        }
        fs::write(p.join(f), data).unwrap();
        paths.push(json!(p.join(f)));
    }
    std::os::unix::fs::symlink(p.join("absent"), p.join("link")).unwrap();
    paths.extend([json!(p), json!(p.join("link"))]);
    let rows = batch(
        r#"
import sys,json
from pathlib import Path
sys.path.insert(0,'scripts')
import diagnose_lfm25_tuning as m
for i,p in enumerate(json.load(sys.stdin)):
    try:
        path=Path(p)
        r=[m.cache_snapshot(path),m.cache_records(path)] if i<2 else m.cache_records(path) if i<9 else m.cache_snapshot(path)
    except ValueError: r='ValueError'
    print(json.dumps(r))
"#,
        &paths,
    );
    assert_eq!(
        rows[0],
        json!([{"path":paths[0],"exists":false,"bytes":0,"sha256":null},{}])
    );
    assert_eq!(rows[1][0]["bytes"], 80);
    let item = json!({"tag":2,"block_dim":128,"num_sms":132,"concurrency":1});
    assert_eq!(
        rows[1][1],
        json!({"0000000000000001":item,"0000000000000008":item})
    );
    assert!(rows[2..].iter().all(|v| v == "ValueError"));
}
fn cases(p: &Path, faults: &[&str]) -> Vec<Value> {
    faults
        .iter()
        .map(|f| {
            let dir = p.join(f);
            fs::create_dir(&dir).unwrap();
            json!([dir, f])
        })
        .collect()
}
const SETUP: &str = r#"
import sys,json,contextlib,io,os
from types import SimpleNamespace
from pathlib import Path
from unittest.mock import patch
sys.path[:0]=['scripts','tests/fixtures']
import tuning_children as d
def patches(stack):
    return SimpleNamespace(setattr=lambda *a:stack.enter_context(patch.object(*a)),setitem=lambda dic,k,v:stack.enter_context(patch.dict(dic,{k:v})))
"#;
#[test]
fn stages() {
    let tmp = tempdir().unwrap();
    let inputs = cases(
        tmp.path(),
        &[
            "cold-a",
            "cold-b",
            "warm-a",
            "routes-a",
            "exception",
            "incomplete",
            "different_report",
            "retune",
            "cold_existing",
            "warm_absent",
            "warm_empty",
            "cache_directory",
            "legacy_existing",
            "loaded_exllama",
            "changed_plan",
            "cli",
            "metadata",
            "driver",
            "config",
        ],
    );
    let rows = batch(
        &format!(
            "{SETUP}{}",
            r#"
import diagnose_lfm25_routes_modal as validator
m=d.target
def exercise(p,f,mp):
    d.synthetic_plan(mp)
    if f in ('metadata','driver','config'):
        d.fake_driver(p,mp,f)
        try: return m.runtime_metadata()
        except ValueError: return 'ValueError'
    data=d.plan()
    if f=='cli':
        (p/'plan').write_text(json.dumps(data))
        observed=[]
        mp.setattr(m,'run_stage',lambda *a:observed.append(a) or {'status':'complete'})
        result=m.main(['cold-a',str(p/'plan'),str(p/'out'),str(p/'cache'),str(d.LEGACY)])
        return result,observed==[('cold-a',data,p/'out',p/'cache',d.LEGACY)]
    cache,out,legacy,seen,raw,volume=d.setup_run(p,mp,failure=f)
    stage=f if f in m.STAGES else 'warm-a' if f in ('exception','incomplete','different_report','retune','warm_absent','warm_empty') else 'cold-a'
    if f in ('warm-a','routes-a','cold_existing','exception','incomplete','different_report','retune'): cache.write_bytes(d.cache_bytes(1))
    if f=='warm_empty': cache.touch()
    if f=='cache_directory': cache.mkdir()
    if f=='legacy_existing':
        legacy.mkdir()
        (legacy/'keep').write_text('preserve')
    if f=='loaded_exllama': mp.setitem(sys.modules,'exllamav3',SimpleNamespace())
    if f=='changed_plan': data['windows']['window1'][0]=9
    if f=='routes-a':
        def capture(plan,path):
            seen.append(['routes36',plan==data,path==out/'capture'])
            path.mkdir()
            result={'status':'complete','test_only':True}
            (path/'report.json').write_text(json.dumps(result))
            cache.write_bytes(d.cache_bytes(1,2))
            return result
        mp.setattr(d.routes,'run',capture)
        mp.setattr(validator,'validate_result',lambda v:v)
    def run(): return m.run_stage(stage,data,out,cache,d.LEGACY)
    try: result=run()
    except (ValueError,RuntimeError,FileExistsError) as e: result=type(e).__name__
    else:
        before=(out/'run.json').read_bytes()
        try: run()
        except FileExistsError: blocked=(out/'run.json').read_bytes()==before
        else: blocked=False
        result=[result,blocked,m.cache_snapshot(cache)]
    return result,seen,raw.__globals__['volume'] is volume
for folder,f in json.load(sys.stdin):
    with contextlib.ExitStack() as stack,contextlib.redirect_stdout(io.StringIO()),patch.dict(os.environ,{}):
        result=exercise(Path(folder),f,patches(stack))
    print(json.dumps(result))
"#
        ),
        &inputs,
    );
    for (i, (case, r)) in inputs.iter().zip(rows).enumerate() {
        let p = Path::new(case[0].as_str().unwrap());
        let f = case[1].as_str().unwrap();
        match f {
            "metadata" => {
                assert!(r["driver"] == "550.0" && r["cuda"] == "12.8");
                assert!(
                    r["flags_before"]["matmul_allow_tf32"] == false
                        && r["flags_before"]["cudnn_allow_tf32"] == true
                );
                assert_eq!(r["config_files"].as_object().unwrap().len(), 2);
                for k in ["config.json", "quantization_config.json"] {
                    assert_eq!(
                        r["config_files"][k]["sha256"],
                        sha(fs::read(p.join(k)).unwrap())
                    );
                }
            }
            "driver" | "config" => assert_eq!(r, "ValueError"),
            "cli" => assert_eq!(r, json!([{"status":"complete"},true])),
            _ => {
                assert_eq!(r[2], true);
                let saved = report(&p.join("out/run.json"));
                if i < 8 {
                    assert!(
                        !p.join("diagnostic23").exists()
                            && p.join("out/capture/report.json").is_file()
                    );
                }
                if i >= 4 {
                    assert!(r[0].is_string() && saved["status"] == "failed");
                    if i >= 8 {
                        assert_eq!(r[1], json!([]));
                    }
                    if f == "legacy_existing" {
                        assert_eq!(fs::read(p.join("diagnostic23/keep")).unwrap(), b"preserve");
                    }
                    continue;
                }
                assert_eq!(r[0][1], true);
                assert_eq!(saved, r[0][0]);
                assert!(
                    saved["stage"] == f
                        && saved["status"] == "complete"
                        && saved["causal_interpretation"] == false
                );
                assert_eq!(
                    saved["cache_before"]["exists"],
                    matches!(f, "warm-a" | "routes-a")
                );
                assert_eq!(saved["cache_after"], r[0][2]);
                assert_eq!(saved["cache_reuse"]["existing_records_preserved"], true);
                assert_eq!(
                    r[1],
                    if f == "routes-a" {
                        json!(["metadata", ["routes36", true, true]])
                    } else {
                        json!(["metadata", "load", "original"])
                    }
                );
            }
        }
    }
}
#[test]
fn worker() {
    let tmp = tempdir().unwrap();
    let inputs = cases(
        tmp.path(),
        &[
            "ok",
            "timeout",
            "error",
            "invalid_json",
            "list_json",
            "incomplete_run",
            "incomplete_capture",
            "window",
            "wrong_cache",
            "wrong_sha",
            "before",
            "after",
            "left_legacy",
            "lost_cache",
            "route_arm",
            "tamper_a",
            "existing",
            "changed",
            "main",
        ],
    );
    let rows = batch(
        &format!(
            "{SETUP}{}",
            r#"
def exercise(p,f,mp):
    m,commits=d.runner(p,mp)
    commands=d.install_child(m,mp,f)
    plan={'frozen':True}
    if f=='main':
        mp.setattr(m,'ROOT',p)
        (p/'build').mkdir()
        (p/'build/diagnostic23-input.json').write_text(json.dumps(plan))
        calls=[]
        mp.setattr(m.diagnose,'remote',lambda a:calls.append(a) or {'status':'complete','causal_interpretation':False})
        m.main()
        return calls
    if f=='existing': m.LEGACY_CAPTURE.mkdir()
    if f=='changed': m.LEGACY.write_bytes(b'changed source')
    try: result=m.execute(plan)
    except (ValueError,TypeError,RuntimeError,FileExistsError,TimeoutError) as e: result=[type(e).__name__,str(e)]
    else:
        before=(m.DATA/'report.json').read_bytes()
        try: m.execute(plan)
        except FileExistsError: result=[result,before==(m.DATA/'report.json').read_bytes()]
    return result,commands,commits,m.STAGES,m.VOLUME
for folder,f in json.load(sys.stdin):
    with contextlib.ExitStack() as stack,contextlib.redirect_stdout(io.StringIO()):
        r=exercise(Path(folder),f,patches(stack))
    print(json.dumps(r))
"#
        ),
        &inputs,
    );
    for (case, r) in inputs.iter().zip(rows) {
        let p = Path::new(case[0].as_str().unwrap());
        let dir = p.join("tuning37");
        let f = case[1].as_str().unwrap();
        if f == "main" {
            assert_eq!(r, json!([{"frozen":true}]));
            assert_eq!(
                report(&p.join("build/lfm25-tuning37-cloud.json"))["status"],
                "complete"
            );
            continue;
        }
        assert_eq!(r[3], json!(STAGES));
        assert_eq!(r[4], "mlxl3-lfm25-v3-20261015");
        if matches!(f, "existing" | "changed") {
            assert!(!dir.exists() && r[1] == json!([]) && r[2] == json!([]));
            if f == "existing" {
                assert_eq!(r[0][0], "FileExistsError");
            } else {
                assert!(r[0][0] == "ValueError" && r[0][1].as_str().unwrap().contains("legacy"));
            }
            continue;
        }
        assert_eq!(r[2], json!([true]));
        let commands = r[1].as_array().unwrap();
        assert_eq!(
            commands.len(),
            match f {
                "ok" | "route_arm" => 4,
                "tamper_a" => 3,
                _ => 2,
            }
        );
        for (c, stage) in commands.iter().zip(STAGES) {
            assert_eq!(c[3], stage);
            assert_eq!(
                c[6],
                json!(dir.join(if stage == "cold-b" {
                    "cache-b.bin"
                } else {
                    "cache-a.bin"
                }))
            );
        }
        let saved = report(&dir.join("report.json"));
        assert!(saved["causal_interpretation"] == false && saved["publication"] == false);
        let stages = &saved["stages"];
        assert_eq!(stages["cold-a"]["run"]["status"], "complete");
        if f != "ok" {
            assert!(
                saved["status"] == "failed"
                    && saved["launcher_error"]
                        .as_str()
                        .is_some_and(|s| !s.is_empty())
            );
            if f == "tamper_a" {
                assert!(
                    r[0][0] == "ValueError" && r[0][1].as_str().unwrap().contains("cache changed")
                );
            }
            continue;
        }
        assert_eq!(r[0][1], true);
        assert_eq!(saved, r[0][0]);
        assert!(saved["status"] == "complete" && saved["stage"] == "awaiting_cpu_comparison");
        assert_eq!(stages.as_object().unwrap().len(), 4);
        for (a, b) in [("warm-a", "cold-a"), ("routes-a", "warm-a")] {
            assert_eq!(
                stages[a]["run"]["cache_before"],
                stages[b]["run"]["cache_after"]
            );
        }
        assert_eq!(
            fs::read(dir.join("cache-a.bin")).unwrap(),
            b"cold-awarm-aroutes-a"
        );
        assert_eq!(fs::read(dir.join("cache-b.bin")).unwrap(), b"cold-b");
    }
}
