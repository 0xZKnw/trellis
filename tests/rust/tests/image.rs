use super::*;
use memory::batch;
use sha2::{Digest, Sha256};
const CAP: u64 = 512 << 20;
const PREVIOUS: u64 = 4 << 30;
fn worker(body: &str, cases: &[Value]) -> Vec<Value> {
    batch(
        &format!(
            r#"
import sys,contextlib,io,json,os,runpy
from pathlib import Path
from types import SimpleNamespace as NS
from unittest.mock import Mock,call,patch
sys.path.insert(0,'tests/fixtures')
from image_worker import Worker
{body}
for case in json.load(sys.stdin):
    with contextlib.ExitStack() as stack,contextlib.redirect_stdout(io.StringIO()):
        x=Worker(stack)
        m=x.worker
        result=trial(*case)
    print(json.dumps(result,allow_nan=False))
"#
        ),
        cases,
    )
}
#[test]
fn rendering() {
    let mut args = vec![];
    let mut expected = vec![];
    for (gpu, ram) in [
        ("Apple M5", 24),
        ("Apple M5", 16),
        ("Apple M5", 32),
        ("Apple M5", 0),
        ("Apple M5 Pro", 24),
        ("Apple M5 Max", 24),
    ] {
        for variant in ["base", "turbo"] {
            for side in [512, 768, 1024, 2048u16] {
                for low in [false, true] {
                    for size in [side.to_string(), format!("{side}x{side}")] {
                        let mut flags = vec!["--variant", variant, "--size", &size];
                        if low {
                            flags.push("--low-memory");
                        }
                        args.push(json!([gpu, ram, side, flags]));
                        let turbo = variant == "turbo";
                        expected.push((
                            variant,
                            side,
                            if turbo { 8 } else { 40 },
                            mlxl3_regression::image_caps(
                                side,
                                turbo,
                                low,
                                gpu == "Apple M5" && ram == 24,
                            ),
                        ));
                    }
                }
            }
        }
    }
    for (flags, n) in [
        (vec![], 40),
        (vec!["--steps", "2"], 2),
        (vec!["--steps", "50"], 50),
        (vec!["--variant", "turbo"], 8),
    ] {
        args.push(json!(["Apple M5 Max", 0, 512, flags]));
        expected.push((if n == 8 { "turbo" } else { "base" }, 512, n, (true, false)));
    }
    args.push(json!([
        "Apple M5",
        24,
        512,
        [
            "--variant",
            "turbo",
            "--size",
            "512x512",
            "--low-memory",
            "--reference-image",
            "User image.png"
        ]
    ]));
    expected.push(("editor", 512, 8, (true, false)));
    let rows = worker(
        r#"
def trial(gpu,ram,side,flags):
    info={'device_name':gpu}
    if ram: info['memory_size']=ram<<30
    x.core.device_info.return_value=info
    x.core.set_cache_limit.return_value=4<<30
    x.image.size=(side,side)
    order=Mock()
    for obj,name in [(x.core.set_cache_limit,'limit'),(x.build,'build'),(x.decode,'decode'),(x.build_editor,'editor')]: order.attach_mock(obj,name)
    edit='--reference-image' in flags
    if edit: flags[-1]=str(x.root/flags[-1])
    with patch.object(m,'load_reference',return_value='source') as load:
        path=x.run_worker(*flags)
    def describe(name,args,kwargs):
        if kwargs: raise ValueError(kwargs)
        if name=='limit': return args[0]
        if name=='decode': return 'decode' if args==(x.latent,) else None
        if name=='editor': return 'editor' if args==(x.root,) else None
        return args[1] if args[0]==x.root else None
    return [x.core.device_info.call_args_list==[call()], [describe(*a) for a in order.method_calls],
        x.model.generate_image.call_count,x.model.generate_image.call_args.kwargs,
        x.image.save.call_args_list==[call(path,format='PNG')],load.call_args_list==([call(x.root/'User image.png')] if edit else [])]
"#,
        &args,
    );
    for (r, (mode, side, n, (load, decode))) in rows.iter().zip(expected) {
        let mut order = vec![];
        if load {
            order.push(json!(CAP));
        }
        order.push(json!(mode));
        if decode {
            order.push(json!(CAP));
        }
        order.push(json!("decode"));
        if decode {
            order.push(json!(PREVIOUS));
        }
        let mut request =
            json!({"seed":371,"prompt":"oak","width":side,"height":side,"num_inference_steps":n});
        if mode == "editor" {
            request["output_resolution"] = json!(512);
            request["image_paths"] = json!(["source"]);
        }
        assert_eq!(*r, json!([true, order, 1, request, true, true]));
    }
}
#[test]
fn errors() {
    let mut cases = vec![];
    let mut messages = vec![];
    let mut add = |args: Value, msg: &str| {
        cases.push(args);
        messages.push(msg.to_owned());
    };
    for v in [
        "",
        "0",
        "-2048",
        "4096",
        "4096x4096",
        "3840x2160",
        "2048x2047",
        "2048x1536",
        "2752",
        "2752x",
        "x1536",
        "2752x1536x1",
        "2752X1536",
        "2752×1536",
        "x",
        &"9".repeat(5000),
    ] {
        add(json!(["cli", ["--size", v]]), "--size");
    }
    for v in ["0", "1", "51"] {
        add(json!(["cli", ["--steps", v]]), "--steps");
    }
    add(
        json!(["cli", ["--variant", "turbo", "--steps", "40"]]),
        "exactly 8 steps",
    );
    for mode in ["base", "turbo"] {
        for v in [
            "2400x1792",
            "1792x2400",
            "2528x1696",
            "1696x2528",
            "2752x1536",
            "1536x2752",
        ] {
            add(
                json!(["cli", ["--variant", mode, "--size", v, "--low-memory"]]),
                "--size",
            );
        }
    }
    for v in [
        "512",
        "768",
        "768x768",
        "1024",
        "1024x1024",
        "2048",
        "2048x2048",
    ] {
        let mode = if v == "512" { "base" } else { "turbo" };
        add(
            json!([
                "cli",
                [
                    "--variant",
                    mode,
                    "--size",
                    v,
                    "--reference-image",
                    "ref.png"
                ]
            ]),
            "requires Turbo at 512 px",
        );
    }
    add(
        json!([
            "corrupt",
            ["--variant", "turbo", "--reference-image", "bad.png"]
        ]),
        "Invalid reference image: corrupt PNG",
    );
    for dim in [[2048, 1024], [1024, 2048], [1024, 1024]] {
        add(
            json!(["dimensions", ["--variant", "turbo", "--size", "2048"], dim]),
            "image dimensions",
        );
    }
    for key in ["latent", "pixels"] {
        for bad in ["nan", "inf", "-inf", "empty"] {
            add(
                json!([key, [], bad]),
                if key == "latent" { "latents" } else { "pixels" },
            );
        }
    }
    for (os, gpu, metal, disabled) in [
        ("26.3", "Apple M4 Max", true, false),
        ("26.3", "Apple M50", true, false),
        ("26.2.9", "Apple M5", true, false),
        ("", "", false, false),
        ("27.0", "Apple M5", false, false),
        ("27.0", "Apple M5", true, true),
    ] {
        for mut flags in [vec![], vec!["--low-memory"]] {
            flags.extend(["--size", "1024"]);
            add(
                json!(["gpu", flags, [os, gpu, metal, disabled]]),
                "M5 GPU and macOS 26.3",
            );
        }
    }
    let rows = worker(
        r#"
def trial(f,flags,value=None):
    if f=='dimensions': x.image.size=tuple(value)
    if f in ('latent','pixels'):
        values=[] if value=='empty' else [.1,float(value)]
        setattr(x,f,x.tensor(values))
    if f=='gpu':
        version,gpu,metal,disabled=value
        m.platform.mac_ver.return_value=(version,(),'')
        x.core.device_info.return_value={'device_name':gpu}
        x.core.metal.is_available.return_value=metal
        if disabled: os.environ['MLXL3_DISABLE_TENSOR_OPS']='1'
    with patch.object(m,'load_reference',side_effect=OSError('corrupt PNG')) as load,contextlib.redirect_stderr(io.StringIO()) as err:
        try: x.run_worker(*flags)
        except (RuntimeError,ValueError,SystemExit) as e:
            return [getattr(e,'code',type(e).__name__),err.getvalue()+str(e),load.call_count,x.core.device_info.call_count,x.build.call_count,x.build_editor.call_count,x.core.set_cache_limit.call_count,x.decode.call_count,x.image.save.call_count]
"#,
        &cases,
    );
    for ((a, r), msg) in cases.iter().zip(rows).zip(messages) {
        assert!(r[1].as_str().unwrap().contains(&msg), "{r}");
        assert_eq!(r[8], 0);
        match a[0].as_str().unwrap() {
            "cli" | "corrupt" => {
                assert!(r[0] == 2 && r[2] == u8::from(a[0] == "corrupt"));
                assert!((3..8).all(|i| r[i] == 0));
            }
            "gpu" => assert!(r[0] == "RuntimeError" && (4..7).all(|i| r[i] == 0)),
            _ => assert!(r[0] == "ValueError" && r[7] == u8::from(a[0] != "latent")),
        }
    }
}
#[test]
fn cleanup() {
    let rows = worker(
        r#"
def trial():
    with patch.object(sys,'argv',[m.__file__,'--interpreter']),contextlib.redirect_stdout(io.StringIO()) as log:
        try: runpy.run_path(m.__file__,run_name='__main__')
        except SystemExit as e: probe=[e.code,log.getvalue()==sys.executable+'\n',x.core.device_info.call_args_list==[call()],x.core.set_cache_limit.call_count]
    errors=[]
    for prev,latent,result in [(0,x.tensor([float('nan')]),x.pixels),(12345,x.latent,x.tensor([float('inf')])),(512<<20,x.latent,RuntimeError('decode failed')),(8<<30,x.latent,KeyboardInterrupt())]:
        x.core.set_cache_limit.reset_mock()
        x.core.set_cache_limit.return_value=prev
        decode=Mock(side_effect=[result])
        try: m.capped_decode(decode,latent)
        except (ValueError,RuntimeError,KeyboardInterrupt) as e: errors.append([type(e).__name__,decode.call_count,[c.args[0] for c in x.core.set_cache_limit.call_args_list]])
    return probe,errors
"#,
        &[json!([])],
    );
    assert_eq!(rows[0][0], json!([0, true, true, 0]));
    assert_eq!(
        rows[0][1],
        json!([
            ["ValueError", 0, [CAP, 0]],
            ["ValueError", 1, [CAP, 12345]],
            ["RuntimeError", 1, [CAP, CAP]],
            ["KeyboardInterrupt", 1, [CAP, 8u64 << 30]]
        ])
    );
}
#[test]
fn models() {
    let rows = worker(
        r#"
def trial():
    source=x.root/'reference'
    source.write_bytes(b'fixture')
    img=Mock()
    class Bomb(Exception): pass
    opening=Mock(side_effect=lambda *a,**kw:contextlib.nullcontext(img))
    images=[]
    with patch.dict(sys.modules,{'PIL':NS(Image=NS(open=opening,DecompressionBombError=Bomb))}):
        for w,h,n in [(4097,512,1),(512,63,1),(0,512,1),(512,512,2),(4096,512,1),(-1,512,1)]:
            img.size,img.n_frames=(w,h),n
            if w==-1: opening.side_effect=Bomb()
            try: v=m.load_reference(source) is img.copy.return_value
            except ValueError as e: v=str(e)
            images.append([v,img.copy.call_count,opening.call_args==call(source,formats=['PNG'])])
    modules,apply,init,local,comp,definition,load,flatten,language,vision,path,weights=x.editor()
    editor=[]
    with patch.dict(sys.modules,modules):
        for values in ({},{'language_model.layers.0.weight':vision},{'visual.patch_embed.weight':vision}):
            x.core.load.return_value=values
            try: result=m.load_edit_encoder(x.model,x.root,path)
            except ValueError as e: result=str(e)
            editor.append([result,apply.call_count])
    expected={'language_model.layers.0.weight':language,'visual.patch_embed.weight':vision}
    detail=[x.core.load.call_args==call(str(path)),load.call_args==call(local,x.root),dict(flatten.call_args.args[0])==expected,
        apply.call_args_list==[call(weights,x.model,comp,None,definition.quantization_predicate)],init._validate_weights.call_args_list==[call('text_encoder',x.model,expected,definition)]]
    modules,cfg,init=x.scheduler()
    schedule=[]
    with patch.dict(sys.modules,modules),patch.object(m,'load_denoiser') as base,patch.object(m,'load_turbo_denoiser') as turbo:
        for variant in ('turbo','base'):
            model=x.actual_build(x.root,variant)
            expected=cfg.qwen_image_21_turbo.return_value if variant=='turbo' else cfg.qwen_image_21.return_value
            schedule.append([init.init_config.call_args==call(model,expected),base.call_args_list==[call(model.transformer,x.root)],turbo.call_args_list==[call(model.transformer,x.root)],base.call_count+turbo.call_count])
            base.reset_mock()
            turbo.reset_mock()
    return images,editor,detail,schedule
"#,
        &[json!([])],
    );
    let r = &rows[0];
    for i in 0..6 {
        let v = &r[0][i];
        assert!(v[1] == u8::from(i >= 4) && v[2] == true);
        if i == 4 {
            assert_eq!(v[0], true);
        } else {
            assert!(v[0].as_str().unwrap().contains(if i == 5 {
                "safe decode dimensions"
            } else {
                "still PNG"
            }));
        }
    }
    for i in 0..2 {
        assert!(r[1][i][0].as_str().unwrap().contains("Unexpected tensors") && r[1][i][1] == 0);
    }
    assert_eq!(r[1][2], json!([4, 1]));
    assert_eq!(r[2], json!(vec![true; 5]));
    assert_eq!(
        r[3],
        json!([[true, false, true, 1], [true, true, false, 1]])
    );
}
#[test]
fn manifest() {
    let names: Vec<_> = (0..32)
        .flat_map(|i| {
            [
                "attn.to_q",
                "attn.to_k",
                "attn.to_v",
                "attn.to_out.0",
                "img_mlp.proj",
                "img_mlp.gate_layer",
                "img_mlp.out",
            ]
            .map(|p| format!("transformer_blocks.{i}.{p}"))
        })
        .collect();
    let mut layers = json!({});
    for name in &names {
        let hash = format!("{:x}", Sha256::digest(name));
        layers[name] = json!({"file":format!("{hash}.safetensors"),"sha256":hash,"bits":4,"mcg":false,"mul1":false,"bias":false,"in_features":128,"out_features":256});
    }
    let data = json!({"source":{"repo_id":"Qwen/Qwen-Image-2.1-Turbo","revision":"fc13ba1986fcb905854dc8de2f52eee395f49b5b"},"layers":layers,"unquantized_sha256":format!("{:x}",Sha256::digest(b"dense"))});
    let rows = worker(
        r#"
import hashlib
def trial(names,data):
    path=x.root/'quantization.json'
    path.write_text('{"source":"base"}')
    errors=[]
    try: m.load_turbo_denoiser(None,x.root)
    except ValueError as e: errors.append([str(e),x.core.load.call_count])
    # JSON object keys arrive sorted; the real manifest follows block order.
    layers=data['layers']={name:data['layers'][name] for name in names}
    for name in names: (x.root/layers[name]['file']).write_bytes(name.encode())
    (x.root/'unquantized.safetensors').write_bytes(b'dense')
    m.tree_flatten.return_value=[(n+'.weight',NS(shape=(256,128))) for n in names]
    values={k:object() for k in ('trellis','suh','svh')}
    dense={'learned.weight':object()}
    x.core.load.side_effect=lambda path:dense if 'unquantized.' in path else values
    def load():
        raw=json.dumps(data).encode()
        path.write_bytes(raw)
        with patch.object(m,'TURBO_MANIFEST_SHA256',hashlib.sha256(raw).hexdigest()):
            m.load_turbo_denoiser(x.model,x.root)
    with patch.object(m,'EXL3Linear') as linear,patch.object(m,'install_denoiser') as install:
        load()
        evidence=[install.call_args.args[2]==dense,[n for n,_ in install.call_args.args[3]],[[c.args[0]=={name+'.'+k:v for k,v in values.items()},c.args[1:],c.kwargs] for name,c in zip(names,linear.call_args_list,strict=True)]]
        for key,v in [('mcg',True),('mul1',True),('bits',3),('file','../outside'),('sha256','0'*64)]:
            with patch.dict(layers[names[0]],{key:v}):
                try: load()
                except ValueError as e: errors.append(str(e))
        del layers[names[0]]
        try: load()
        except ValueError as e: errors.append(str(e))
    return errors,evidence
"#,
        &[json!([names, data])],
    );
    let r = &rows[0];
    assert!(r[0][0][0].as_str().unwrap().contains("Turbo EXL3") && r[0][0][1] == 0);
    for i in 1..7 {
        assert!(r[0][i].as_str().unwrap().contains(match i {
            5 => "Checksum mismatch",
            6 => "Incomplete Turbo",
            _ => "Invalid Turbo EXL3 layer",
        }));
    }
    assert_eq!(r[1][0], true);
    assert_eq!(r[1][1], json!(names));
    assert_eq!(names.len(), 224);
    for (i, n) in names.iter().enumerate() {
        assert_eq!(r[1][2][i], json!([true,[n,[256,128],4],{"mcg":false}]));
    }
}
#[test]
fn shaders() {
    let mut cases = vec![];
    let mut depths = vec![];
    for (a, b, bits, d) in [
        (4096, 4096, 3, 64),
        (4096, 4096, 4, 64),
        (4096, 12288, 3, 64),
        (4096, 12288, 4, 32),
        (12288, 4096, 3, 32),
        (12288, 4096, 4, 64),
        (4096, 4096, 5, 16),
        (128, 256, 3, 16),
    ] {
        for (block, group, k) in [(64, 4, d), (32, 1, 16)] {
            cases.push(json!([a, b, bits, block, group]));
            depths.push(k);
        }
    }
    let rows = worker(
        r#"
def trial(*args):
    m.qmm(*args)
    kw=x.core.fast.metal_kernel.call_args.kwargs
    return kw['header'].splitlines(),kw['source'] if args==(4096,4096,3,64,4) else None
"#,
        &cases,
    );
    for (row, k) in rows.iter().zip(depths) {
        assert!(
            row[0]
                .as_array()
                .unwrap()
                .contains(&json!(format!("#define OP_K {k}u")))
        );
    }
    let shader = rows[0][1].as_str().unwrap();
    let preprocess = |tiles: u32, n: u32, k: Option<u32>| {
        let mut cmd = Command::new("cc");
        cmd.args(["-E", "-P", "-x", "c", "-DBK=16u"]).args([
            format!("-DSTEP_TILES={tiles}u"),
            format!("-DINPUT_DIMS={n}u"),
        ]);
        if let Some(k) = k {
            cmd.arg(format!("-DOP_K={k}u"));
        }
        execute(cmd.arg("-"), shader.as_bytes(), Duration::from_secs(10)).unwrap()
    };
    for tiles in [1, 2, 4, 8] {
        let a = preprocess(tiles, 4112, None);
        let b = preprocess(tiles, 4112, Some(16));
        assert!(a.status.success() && b.status.success() && !a.stdout.is_empty());
        assert_eq!(a.stdout, b.stdout);
    }
    for (t, n, k) in [(1, 4096, 32), (4, 4112, 64), (4, 4096, 24)] {
        assert!(!preprocess(t, n, Some(k)).status.success());
    }
}
