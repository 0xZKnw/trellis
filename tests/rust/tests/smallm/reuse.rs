use super::*;
const SHADER: &str = "native/shaders/_qmv_mapped_tile_kernel.metal";

#[test]
fn transformations() {
    let source = fs::read_to_string(root().join(SHADER)).unwrap();
    let group = &source[source
        .find("#if MLXL3_GROUPED_ROUTES\n                        float decoded[4]")
        .unwrap()..];
    let group = &group[..group.find("#endif").unwrap() + 6];
    let start = source
        .find("                    for (uint group = 0u; group < 2u; ++group)")
        .unwrap();
    let tail = &source[start..];
    let suffix = &tail[tail.find("\n            for (uint batch_row").unwrap()..];
    let old =
        "#else\n                                float(mlxl3_decode_codeword(cw0, CB)),\n#endif";
    let guard = "                            MLXL3_PLAN_SKIP\n                            uint j =";
    assert_eq!(source.matches(old).count(), 1);
    assert_eq!(source.matches(guard).count(), 1);
    let broken = [
        String::new(),
        source.repeat(2),
        source.replace(old, &old.replace("cw0", "cw1")),
        source.replace(
            old,
            &old.replace(
                ",\n#endif",
                ", float(mlxl3_decode_codeword(cw0, CB)),\n#endif",
            ),
        ),
        source.replacen(
            "                        }\n                    }\n#endif\n",
            "",
            1,
        ),
        source.replace(old, &format!("{{{old}}}")),
        source.replace(
            old,
            &old.replace("cw0, CB)),", "cw0, CB)), fma(0.0f, 0.0f, 0.0f),"),
        ),
        source.replace(guard, "                            uint j ="),
    ];
    for name in ["shared_decode", "lookup_decode"] {
        let mut args = vec![json!([source])];
        args.extend(broken.iter().map(|s| json!([s])));
        let rows = calls(REUSE, name, &args);
        rejected(&rows[1..], "ValueError");
        let text = rows[0]["ok"].as_str().unwrap();
        assert!(
            text.contains(group) && text.starts_with(&source[..start]) && text.ends_with(suffix)
        );
        assert!(text.contains("#if !MLXL3_GROUPED_ROUTES\n                        float weight0"));
        let body = &text[text.find("float weight0").unwrap()..];
        let mark = body
            .find("for (uint batch_row = 0u; batch_row < MLXL3_QMV_MB; ++batch_row) {")
            .unwrap();
        assert_eq!(text.matches("fma(").count(), source.matches("fma(").count());
        for i in 0..4 {
            let call = format!("float(mlxl3_decode_codeword(cw{i}, CB))");
            let old = format!("{call},");
            assert_eq!(text.matches(&old).count() + 1, source.matches(&old).count());
            assert!(text.contains(&format!(
                "                                decoded[{i}],\n#else"
            )));
            let weight = if name == "lookup_decode" {
                assert!(!text.contains(&format!("{call};")));
                format!("float(codebook_table[cw{i} & 0xffffu])")
            } else {
                call
            };
            let declaration = format!("float weight{i} = {weight};");
            assert_eq!(text.matches(&declaration).count(), 1);
            assert!(body.find(&declaration).unwrap() < mark);
            assert!(text.contains(&format!(
                "#else\n                                weight{i},\n#endif"
            )));
        }
        rejected(&calls(REUSE, name, &[json!([text])]), "ValueError");
    }
}

#[test]
fn table_and_inputs() {
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("table.bin");
    let rows = memory::batch(
        r#"
import json,sys,numpy as np
from types import SimpleNamespace
from pathlib import Path
sys.path.insert(0,'benchmarks')
import benchmark_smallm as b,benchmark_smallm_reuse as r
for path,source in json.load(sys.stdin):
    stock=Path(source).read_text()
    table=r.mul1_table_cpu()
    table.tofile(path)
    specs=[]
    calls=[]
    def kernel(**kw):
        specs.append(kw)
        def call(**kw):
            calls.append(kw)
            return ['result']
        return call
    mx=SimpleNamespace(fast=SimpleNamespace(metal_kernel=kernel),float16=np.float16,float32=np.float32,uint32=np.uint32,array=np.array)
    shape={'input':5120,'widths':[17408,17408],'k':2,'cb':2}
    for body in [None,stock,r.shared_decode(stock),'body']:
        b.qmv(mx,shape,2,source=body)
    call=b.qmv(mx,shape,2,source='body',codebook_table=table)
    value=call('input','weights','sub')
    errors=[]
    for bad in (table[:8],table[:-1],table.reshape(256,256),table.astype(np.float32),table,None):
        try: b.qmv(mx,{**shape,'cb':1 if bad is table else 2},2,codebook_table=bad,source=' \n' if bad is None else None)
        except ValueError as e: errors.append(str(e))
    try: b.assert_exact(table,np.roll(table,1))
    except AssertionError: roll=True
    else: roll=False
    print(json.dumps(dict(shape=table.shape,dtype=str(table.dtype),finite=bool(np.isfinite(table).all()),names=[s['name'] for s in specs],
        sources=[s['source']==stock for s in specs[:3]],inputs=specs[4]['input_names'],count=len(calls[0]['inputs']),same=calls[0]['inputs'][-1] is table,value=value,errors=errors,roll=roll)))
"#,
        &[json!([path, SHADER])],
    );
    let r = &rows[0];
    assert_eq!(r["shape"], json!([65536]));
    assert!(r["finite"] == true && r["dtype"] == "float16" && r["roll"] == true);
    let data = fs::read(path).unwrap();
    assert_eq!(data.len(), 131072);
    assert_ne!(data[..16], data[16..32]);
    for (n, &bytes) in data.as_chunks::<2>().0.iter().enumerate() {
        assert_eq!(bytes, mul1(n as u16).to_le_bytes(), "word {n}");
    }
    let names = r["names"].as_array().unwrap();
    assert_eq!(names.len(), 5);
    assert!(names[0] == names[1] && names[1] != names[2] && names[3] != names[4]);
    assert_eq!(r["sources"], json!([true, true, false]));
    assert_eq!(
        r["inputs"],
        json!(["xhat", "trellis", "tile_map", "tile_sub", "codebook_table"])
    );
    assert!(r["count"] == 5 && r["same"] == true && r["value"] == "result");
    let errors = r["errors"].as_array().unwrap();
    assert_eq!(errors.len(), 6);
    for (error, reason) in errors.iter().zip([
        "complete FP16",
        "complete FP16",
        "complete FP16",
        "complete FP16",
        "Mul1",
        "empty",
    ]) {
        assert!(error.as_str().unwrap().contains(reason));
    }
}

#[test]
fn exact() {
    let rows = memory::batch(
        r#"
import json,sys,numpy as np
from benchmarks.benchmark_smallm import assert_exact
for a,b,dtype in json.load(sys.stdin):
    try: assert_exact(np.array(a,dtype='float16'),np.array(b,dtype=dtype))
    except AssertionError: print('false')
    else: print('true')
"#,
        &[
            json!([[1], [1], "float16"]),
            json!([[], [], "float16"]),
            json!([["__INF__"], ["__INF__"], "float16"]),
            json!([["__NAN__"], ["__NAN__"], "float16"]),
            json!([[1], [1], "float32"]),
            json!([[0.], [-0.0], "float16"]),
            json!([[1], [2], "float16"]),
        ],
    );
    assert_eq!(
        rows,
        json!([true, false, false, false, false, false, false])
            .as_array()
            .unwrap()
            .as_slice()
    );
}

#[test]
fn paired_orders() {
    let half = |a: f64, b: f64| [vec![a; 20], vec![b; 20]].concat();
    let order: Vec<_> = (0..40)
        .map(|i| if i % 2 == 0 { 1. / 1.02 } else { 1. / 1.08 })
        .collect();
    let mut args = vec![
        json!([[vec![1.; 40], vec![0.8; 40]]]),
        json!([[half(1., 1.04), half(0.8, 0.832)]]),
        json!([[vec![1.; 40], order]]),
        json!([[vec![1.; 40], half(0.5, 1.01)]]),
    ];
    for bad in [
        json!([]),
        json!(vec![1.; 7]),
        json!(vec![1.; 9]),
        json!(vec![0.; 8]),
        json!(vec![true; 8]),
        json!(vec!["__NONFINITE_NAN__"; 8]),
    ] {
        args.push(json!([[bad, bad]]));
    }
    let rows = calls(REUSE, "speed_gate", &args);
    rejected(&rows[4..], "ValueError");
    let ok = &rows[0]["ok"];
    assert!(ok["passed"] == true && ok["wins"] == 40);
    let gains = ok["AB_BA_gain_percent"].as_array().unwrap();
    assert_eq!(gains.len(), 2);
    for g in gains.iter().chain([&ok["gain_percent"]]) {
        assert!((g.as_f64().unwrap() - 25.).abs() < 1e-8);
    }
    for r in &rows[1..4] {
        assert_eq!(r["ok"]["passed"], false);
    }
    let order = &rows[2]["ok"];
    assert!(order["wins"] == 40 && order["gain_percent"].as_f64().unwrap() > 3.);
}
