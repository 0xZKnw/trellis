use super::*;
use half::f16;
const SRC: &str = "scripts/experimental-draft-head.py";
const ARTIFACT: &str = "draft_head_q4.safetensors";
const META: &str = "draft_head_q4.json";
fn metadata() -> Value {
    json!({"input":128,"output":256,"bits":4,"group_size":64,"mode":"affine"})
}
fn transactions(cases: &[Value]) -> Vec<Value> {
    memory::batch(
        r#"
import sys,runpy,json,io,contextlib,numpy as np
from unittest.mock import patch
from pathlib import Path
from safetensors.numpy import save_file,load_file
sys.path.insert(0,'scripts')
import mlx.core as mx
from exl3_reference import effective_weight
mx.set_default_device(mx.cpu)
main=runpy.run_path('scripts/experimental-draft-head.py')['main']
original=Path.open
def late(p,*a,**kw):
    if p==out/'draft_head_q4.json': raise KeyboardInterrupt('activation')
    return original(p,*a,**kw)
for folder,mode,fault,meta in json.load(sys.stdin):
    root=Path(folder)
    src=root/'source'
    src.mkdir(exist_ok=True)
    out=root/'out'
    extra=['--chunk','128']
    if mode=='prune':
        extra=['--draft-vocab',str(root/'ids')]
        (src/'draft_head_q4.json').write_text(json.dumps(meta))
        arrays={'lm_head.weight':np.arange(4096,dtype=np.uint32).reshape(256,16),
            'lm_head.scales':np.ones((256,2),np.float16),'lm_head.biases':np.arange(512,dtype=np.float16).reshape(256,2)}
        if fault=='shape': arrays['lm_head.weight']=arrays['lm_head.weight'][:-1]
        if fault=='dtype': arrays['lm_head.weight']=arrays['lm_head.weight'].astype(np.float32)
        if fault=='nan': arrays['lm_head.scales'][0,0]=np.nan
        if fault=='zero': arrays['lm_head.scales'][:]=0
        if fault=='extra': arrays['extra']=np.ones(1,np.float16)
        source=src/'draft_head_q4.safetensors'
        save_file(arrays,source)
    else:
        source=src/'head.safetensors'
        x=((np.arange(8*16*96,dtype=np.uint32)*1729+391)%65536).astype(np.int16).reshape(8,16,96)
        a=np.linspace(-1.2,.9,128,dtype=np.float16)
        b=np.linspace(.2,1.1,256,dtype=np.float16)
        save_file({'lm_head.trellis':x,'lm_head.suh':a,'lm_head.svh':b,'lm_head.'+mode:np.array(1,np.int32)},source)
        if fault=='duplicate': (src/'duplicate.safetensors').write_bytes(source.read_bytes())
        if fault=='empty': source.write_bytes(b'')
        if fault=='length': source.write_bytes((100000001).to_bytes(8,'little'))
        if fault=='same': out=src
    if fault=='truncated': source.write_bytes(source.read_bytes()[:-1])
    before=source.read_bytes()
    def invoke():
        with contextlib.ExitStack() as stack:
            stack.enter_context(contextlib.redirect_stdout(io.StringIO()))
            stack.enter_context(patch.object(sys,'argv',['converter',str(src),str(out),*extra]))
            if fault=='late': stack.enter_context(patch.object(Path,'open',late))
            if fault=='interrupt': stack.enter_context(patch.object(mx,'quantize',side_effect=RuntimeError('interrupted conversion')))
            try: main()
            except BaseException as e: return [type(e).__name__,str(e)]
    result=invoke()
    evidence=None
    if result is None:
        artifact=out/'draft_head_q4.safetensors'
        raw=artifact.read_bytes()
        actual=load_file(artifact)
        if mode=='prune':
            evidence={k:v.tolist() for k,v in actual.items()}
        else:
            full=effective_weight(x,6,mode=='mcg',a,b,mul1=mode=='mul1')
            expected=mx.quantize(mx.array(full,dtype=mx.float16),group_size=64,bits=4)
            evidence=[bool(np.array_equal(actual['lm_head.'+key],np.array(v))) for key,v in zip(('weight','scales','biases'),expected,strict=True)]
        result=[invoke(),artifact.read_bytes()==raw]
    print(json.dumps([result,evidence,source.read_bytes()==before],allow_nan=False))
"#,
        cases,
    )
}
#[test]
fn artifacts() {
    let tmp = tempdir().unwrap();
    let mut cases = Vec::new();
    for mode in ["prune", "mcg", "mul1"] {
        let faults = if mode == "prune" {
            vec![
                "ok",
                "late",
                "config.json",
                "truncated",
                "shape",
                "dtype",
                "nan",
                "zero",
                "extra",
                "token_ids",
                "bits",
                "mode",
                "input",
                "output",
                "huge",
            ]
        } else {
            vec![
                "ok",
                "late",
                "empty",
                "length",
                "truncated",
                "duplicate",
                "interrupt",
                "dangling",
                META,
                "conversion.json",
                "reference.json",
                "same",
            ]
        };
        for fault in faults {
            let dir = tmp
                .path()
                .canonicalize()
                .unwrap()
                .join(cases.len().to_string());
            let src = dir.join("source");
            let out = dir.join("out");
            fs::create_dir_all(&src).unwrap();
            let mut meta = metadata();
            if mode == "prune" {
                fs::write(src.join("config.json"), "{}").unwrap();
                fs::write(src.join("model.safetensors"), "original MTP fixture").unwrap();
                fs::write(
                    dir.join("ids"),
                    if fault == "huge" {
                        "0 ".repeat(1024 * 1024 + 1)
                    } else {
                        "249 128 64".into()
                    },
                )
                .unwrap();
                match fault {
                    "token_ids" => meta[fault] = json!([0]),
                    "bits" => meta[fault] = json!(8),
                    "mode" => meta[fault] = json!("symmetric"),
                    "input" => meta[fault] = json!(63),
                    "output" => meta[fault] = json!(1u64 << 32),
                    _ => (),
                }
            }
            if fault.ends_with(".json") {
                fs::create_dir(&out).unwrap();
                fs::write(out.join(fault), "preserve me").unwrap();
            } else if fault == "dangling" {
                fs::create_dir(&out).unwrap();
                std::os::unix::fs::symlink(dir.join("untouched"), out.join(ARTIFACT)).unwrap();
            }
            cases.push(json!([dir, mode, fault, meta]));
        }
    }
    for (case, r) in cases.iter().zip(transactions(&cases)) {
        let dir = Path::new(case[0].as_str().unwrap());
        let out = dir.join("out");
        let prune = case[1] == "prune";
        let fault = case[2].as_str().unwrap();
        assert_eq!(r[2], true, "{case}");
        if out.exists() {
            assert!(fs::read_dir(&out).unwrap().all(|e| {
                !e.unwrap()
                    .file_name()
                    .to_string_lossy()
                    .starts_with("draft-q4-")
            }));
        }
        if fault == "ok" {
            assert_eq!(r[0][0][0], "FileExistsError", "{case}: {}", r[0]);
            assert_eq!(r[0][1], true);
            let m = report(&out.join(META));
            if prune {
                assert_eq!(m["output"], 64);
                assert_eq!(m["token_ids"], json!(ids()));
                for file in ["config.json", "model.safetensors"] {
                    assert_eq!(
                        out.join(file).canonicalize().unwrap(),
                        dir.join("source").join(file)
                    );
                }
                for (key, n) in [("weight", 16), ("biases", 2), ("scales", 2)] {
                    let rows = &r[1][format!("lm_head.{key}")];
                    assert_eq!(rows.as_array().unwrap().len(), 64);
                    for (i, id) in ids().into_iter().enumerate() {
                        assert_eq!(rows[i].as_array().unwrap().len(), n);
                        for k in 0..n {
                            assert_eq!(
                                rows[i][k].as_f64().unwrap(),
                                if key == "scales" {
                                    1.
                                } else {
                                    (id * n + k) as f64
                                }
                            );
                        }
                    }
                }
            } else {
                assert_eq!(m, metadata());
                assert_eq!(r[1], json!([true, true, true]));
                let raw = fs::read(out.join(ARTIFACT)).unwrap();
                let n = u64::from_le_bytes(raw[..8].try_into().unwrap()) as usize;
                assert_eq!(
                    serde_json::from_slice::<Value>(&raw[8..8 + n]).unwrap()["__metadata__"],
                    json!({"format":"mlx"})
                );
            }
            continue;
        }
        let (kind, msg) = match fault {
            "late" => {
                assert_eq!(fs::read_dir(&out).unwrap().count(), 0);
                ("KeyboardInterrupt", "activation")
            }
            "interrupt" => ("RuntimeError", "interrupted conversion"),
            "dangling" => {
                assert!(!dir.join("untouched").exists());
                ("FileExistsError", "")
            }
            "duplicate" => ("ValueError", "duplicate head tensor"),
            "same" => ("ValueError", "target checkpoint"),
            "huge" => ("ValueError", "2 MiB"),
            s if s.ends_with(".json") => {
                assert_eq!(fs::read_to_string(out.join(s)).unwrap(), "preserve me");
                ("FileExistsError", "")
            }
            "truncated" | "empty" | "length" if r[0][0] == "SafetensorError" => {
                ("SafetensorError", "")
            }
            _ => ("ValueError", ""),
        };
        assert_eq!(r[0][0], kind, "{case} {r}");
        assert!(r[0][1].as_str().unwrap().contains(msg), "{case} {r}");
        if prune && kind == "ValueError" || prune && kind == "SafetensorError" {
            assert!(!out.exists());
        }
        assert!(!out.join(ARTIFACT).exists());
        assert!(fault == META || !out.join(META).exists());
    }
}
fn ids() -> Vec<usize> {
    (0..61).chain([64, 128, 249]).collect()
}
#[test]
fn bounds() {
    let cases = [
        json!([[249, 128, 64], 256]),
        json!([[], 256]),
        json!([[-1], 256]),
        json!([[256], 256]),
        json!([[1, 1], 256]),
        json!([[true], 256]),
        json!([[0], 64]),
        json!([[0], 255]),
        json!([(0..250).collect::<Vec<_>>(), 256]),
    ];
    let rows = calls(SRC, "compact_draft_ids", &cases);
    assert_eq!(rows[0]["ok"], json!(ids()));
    rejected(&rows[1..], "ValueError");
    for r in &rows[1..] {
        assert!(r["message"].as_str().unwrap().contains("strict subset"));
    }
    let mut args = vec![];
    let mut expected = vec![];
    for total in [128, 256, 384, 248320usize] {
        for step in [128, 4096, 65536] {
            for start in (0..total).step_by(step) {
                args.push(json!([start, total, step]));
                expected.push((start + step).min(total));
            }
        }
    }
    args.extend(
        [
            [-128, 256, 128],
            [256, 256, 128],
            [0, 129, 128],
            [0, 128, 0],
            [0, 128, -128],
            [0, 128, 129],
            [1, 256, 128],
        ]
        .map(|a| json!(a)),
    );
    let rows = calls(SRC, "chunk_end", &args);
    rejected(&rows[expected.len()..], "ValueError");
    for (r, n) in rows.iter().zip(expected) {
        assert_eq!(r["ok"], n);
    }
    let mut cases = vec![];
    for (shape, dtype, k) in [
        (vec![8, 8, 96], "uint32", 6),
        (vec![8, 8, 96], "uint16", 0),
        (vec![8, 8, 96], "uint16", 9),
        (vec![8, 8, 95], "uint16", 6),
        (vec![8, 0, 96], "uint16", 6),
        (vec![8, 96], "uint16", 6),
    ] {
        cases.push(json!(["decode", shape, dtype, k, true, false]));
    }
    for op in ["rotate", "effective"] {
        cases.push(json!([op, [8, 8, 96], "uint16", 6, true, false]));
    }
    for (a, b) in [
        (json!(true), json!(true)),
        (json!(1), json!(false)),
        (json!(false), json!(0)),
        (Value::Null, json!(false)),
    ] {
        cases.push(json!(["decode", [8, 8, 96], "uint16", 6, a, b]));
    }
    let rows = memory::batch(
        r#"
import sys,json,numpy as np
from scripts import exl3_reference as m
for op,shape,dtype,k,a,b in json.load(sys.stdin):
    x=np.zeros(shape,dtype=dtype)
    try:
        if op=='rotate': m.rotate128(np.zeros((2,127)))
        elif op=='effective': m.effective_weight(x,k,a,np.ones(127),np.ones(128))
        else: m.decode_inner(x,k,a,b)
    except ValueError as e: print(json.dumps(str(e)))
    else: print('null')
"#,
        &cases,
    );
    assert!(rows.iter().all(Value::is_string));
    assert!(
        rows[8..]
            .iter()
            .all(|v| v.as_str().unwrap().contains("codebook"))
    );
}
fn scalar(packed: &[u16], k: usize, cols: usize, book: &str) -> Vec<u16> {
    let mut values = vec![0; packed.len() * 16 / k];
    for (t, tile) in packed.chunks(16 * k).enumerate() {
        let word = |i: usize| {
            let j = 2 * (i % (8 * k));
            u64::from(tile[j]) | (u64::from(tile[j + 1]) << 16)
        };
        for index in 0..=255u8 {
            let end = (257 + usize::from(index)) * k;
            let a = (end - 16) / 32;
            let b = (end - 1) / 32;
            let w = (((word(a) << 32) | word(b)) >> (32 * (b + 1) - end)) as u16;
            let v = if book == "mul1" {
                mul1(w)
            } else {
                let bits = if book == "mcg" {
                    u32::from(w).wrapping_mul(0xcbac1fed)
                } else {
                    u32::from(w).wrapping_mul(89226354).wrapping_add(64248484)
                };
                let bits = 0x3b603b60 ^ (bits & 0x8fff8fff);
                f16::from_f32(
                    f16::from_bits(bits as u16).to_f32()
                        + f16::from_bits((bits >> 16) as u16).to_f32(),
                )
            };
            assert!(v.is_finite());
            let (r, c) = mlxl3_regression::tile_position(index);
            values[(t / cols * 16 + r) * cols * 16 + t % cols * 16 + c] = v.to_bits();
        }
    }
    values
}
fn packed(n: usize) -> Vec<u16> {
    (0..n).map(|i| (i * 1729 + 391) as u16).collect()
}
#[test]
fn codecs() {
    let mut cases = vec![];
    let mut expected = vec![];
    for k in 1..=8 {
        for book in ["mcg", "affine", "mul1"] {
            let mut x = packed(96 * k);
            if book == "mul1" {
                let mut seed = 1016 + k as u32;
                for v in &mut x {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    *v = (seed >> 16) as u16;
                }
            }
            cases.push(json!([k, book, x]));
            expected.push(scalar(&x, k, 3, book));
        }
    }
    let rows = memory::batch(
        r#"
import sys,json,numpy as np
from scripts.exl3_reference import decode_inner
for k,book,words in json.load(sys.stdin):
    x=np.array(words,np.uint16).reshape(2,3,16*k)
    out=[decode_inner(v,k,book=='mcg',mul1=book=='mul1').view(np.uint16).tolist() for v in (x,x.view(np.int16))]
    try: decode_inner(x,k,True,mul1=True)
    except ValueError as e: out.append(str(e))
    print(json.dumps(out))
"#,
        &cases,
    );
    for (row, want) in rows.iter().zip(expected) {
        assert_eq!(want.len(), 1536);
        for i in [0, 1] {
            assert_eq!(
                row[i],
                json!(
                    want.as_chunks::<48>()
                        .0
                        .iter()
                        .map(|a| a.as_slice())
                        .collect::<Vec<_>>()
                )
            );
        }
        assert!(row[2].as_str().unwrap().contains("codebook"));
    }
}
#[test]
fn rotations() {
    let x = packed(8 * 16 * 96);
    let cases = ["mcg", "mul1"].map(|book| json!([book, x]));
    let rows = memory::batch(
        r#"
import sys,json,numpy as np
from scripts.exl3_reference import effective_weight as weight,rotate128,decode_inner
for book,words in json.load(sys.stdin):
    x=np.array(words,np.uint16).reshape(8,16,96)
    a=np.linspace(-1.2,.9,128,dtype=np.float16)
    b=np.linspace(.2,1.1,256,dtype=np.float16)
    def block(i,n): return weight(x[:,i:i+n],6,book=='mcg',a,b[i*16:(i+n)*16],mul1=book=='mul1')
    full=block(0,16)
    chunks=np.concatenate([block(i,8) for i in (0,8)])
    inner=decode_inner(x,6,book=='mcg',mul1=book=='mul1').astype(np.float32)
    print(json.dumps([a.tolist(),b.tolist(),full.tolist(),bool(np.array_equal(full,chunks)),rotate128(rotate128(inner)).tolist()],allow_nan=False))
"#,
        &cases,
    );
    let sign = |i: usize, j: usize| {
        if (i & j).count_ones().is_multiple_of(2) {
            1.
        } else {
            -1.
        }
    };
    for (row, book) in rows.iter().zip(["mcg", "mul1"]) {
        let inner = scalar(&x, 6, 16, book);
        assert_eq!(row[3], true);
        let mut left = vec![0.; 128 * 256];
        for (i, v) in left.iter_mut().enumerate() {
            *v = (0..128)
                .map(|j| sign(i / 256, j) * f16::from_bits(inner[j * 256 + i % 256]).to_f64())
                .sum::<f64>();
        }
        for idx in [2, 4] {
            let actual: Vec<Vec<f64>> = serde_json::from_value(row[idx].clone()).unwrap();
            if idx == 4 {
                assert_eq!(actual.len(), 128);
                for (line, want) in actual.iter().zip(inner.chunks(256)) {
                    assert_eq!(line.len(), 256);
                    for (&v, &w) in line.iter().zip(want) {
                        assert!((v - f16::from_bits(w).to_f64()).abs() <= 2e-5);
                    }
                }
                continue;
            }
            assert_eq!(actual.len(), 256);
            for (i, values) in actual.iter().enumerate() {
                assert_eq!(values.len(), 128);
                for (j, &v) in values.iter().enumerate() {
                    let dot = (0..128)
                        .map(|k| sign(k, i % 128) * left[j * 256 + i / 128 * 128 + k])
                        .sum::<f64>();
                    let want =
                        dot / 128. * row[0][j].as_f64().unwrap() * row[1][i].as_f64().unwrap();
                    assert!((v - want).abs() <= 2e-5 + 5e-5 * want.abs());
                }
            }
        }
    }
}
