use super::*;
use std::collections::BTreeSet;
mod torch;
const MOE: &str = "exl3_moe_calibration";
const PILOT: &str = "pilot_lfm25_calibration";
const V3: &str = "quantize_lfm25_v3_modal";

#[test]
fn maps() {
    let mut cases = Vec::new();
    for layer in 2..40 {
        let block = format!("model.layers.{layer}.feed_forward");
        for expert in 0..64 {
            for projection in ["up", "gate", "down"] {
                cases.push(json!([block, expert, projection]));
            }
        }
    }
    let rows = calls(MOE, "expert_qmap", &cases);
    let mut keys = BTreeSet::new();
    let (triples, rest) = rows.as_chunks::<3>();
    assert!(rest.is_empty());
    for [up, gate, down] in triples {
        assert_eq!(up, gate);
        for r in [up, down] {
            assert!(keys.insert(r["ok"].as_str().unwrap()));
        }
    }
    assert_eq!(keys.len(), 4864);
    rejected(
        &calls(
            MOE,
            "expert_qmap",
            &[json!(["block", -1, "up"]), json!(["block", 0, "router"])],
        ),
        "ValueError",
    );
    let rows = calls(
        MOE,
        "check_coverage",
        &[
            json!([256, 256, 256, 256]),
            json!([0, 0, 0, 1]),
            json!([255, 255, 255, 256]),
            json!([256, 1, 1, 256]),
            json!([256, 1, 0, 1]),
            json!([256, "__NONFINITE_NAN__", 1, 1]),
            json!([256, 1, "__NONFINITE_INF__", 1]),
            json!([256, 1, 1, 0]),
        ],
    );
    assert_eq!(rows[0]["ok"].as_f64(), Some(256.));
    rejected(&rows[1..], "ValueError");
}
#[test]
fn converter() {
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("modules/block_sparse_mlp.py");
    fs::create_dir(path.parent().unwrap()).unwrap();
    let source = "from typing_extensions import override
def outer(self, params, w):
                        def mlp(exp_i, xc):
                            u = self.ups[exp_i].forward(xc, params)
                            g = self.gates[exp_i].forward(xc, params)
                            a = u * g
                            return self.downs[exp_i].forward(a, params)
";
    fs::write(&path, source).unwrap();
    let rows = batch(
        r#"
import sys,json
from pathlib import Path
sys.path.insert(0,'scripts')
import exl3_moe_calibration as m
for folder,digest in json.load(sys.stdin):
    p=Path(folder)
    if digest: m.BLOCK_SHA=digest
    try: result=m.patch_converter(p)
    except ValueError as e: result=str(e)
    print(json.dumps([result,(p/'modules/block_sparse_mlp.py').read_text()]))
"#,
        &[
            json!([tmp.path(), null]),
            json!([tmp.path(), sha(source)]),
            json!([tmp.path(), null]),
        ],
    );
    assert!(rows[0][0].as_str().unwrap().contains("unmodified"));
    assert_eq!(rows[0][1], source);
    let changed = fs::read_to_string(path).unwrap();
    assert_eq!(rows[1][0], sha(&changed));
    assert_eq!(changed.matches("forward(xc, expert_params)").count(), 2);
    assert!(changed.contains("forward(a, expert_params)"));
    assert!(rows[2][0].as_str().unwrap().contains("unmodified"));
    assert_eq!(rows[2][1], rows[1][1]);
}
fn matrix() -> Value {
    let mut panels = vec![];
    for corpus in ["original", "trace"] {
        for mode in ["all", "routed", "affinity", "squared"] {
            let rms = match (corpus, mode) {
                ("original", "all") => 0.1,
                ("trace", "affinity") => 0.07,
                _ => 0.09,
            };
            let mut validation = json!({});
            for i in 0..12 {
                validation[i.to_string()] = json!({"error":rms*rms,"energy":1,"rows":16});
            }
            let result = json!({"relative_rms":rms,"validation":validation});
            for layer in [2, 20, 39] {
                for expert in [0, 31, 63] {
                    panels.push(json!({"layer":layer,"expert":expert,"corpus":corpus,"mode":mode,"projections":{"up":result,"gate":result,"down":result}}));
                }
            }
        }
    }
    assert_eq!(panels.len(), 72);
    json!({"status":"complete","proxy_only":true,"panels":panels})
}
#[test]
fn pilot() {
    let mut negative = vec![512; 64];
    negative[0] = -1;
    let rows = calls(
        PILOT,
        "select_experts",
        &[
            json!([(0..64).map(|i| i * 100).collect::<Vec<_>>()]),
            json!([vec![512; 64]]),
            json!([vec![0; 64]]),
            json!([vec![512; 63]]),
            json!([negative]),
            json!([vec![true; 64]]),
        ],
    );
    assert_eq!(rows[0]["ok"], json!([6, 35, 63]));
    assert_eq!(rows[1]["ok"], json!([0, 32, 63]));
    rejected(&rows[2..], "ValueError");
    let base = matrix();
    let mut args = vec![json!([base])];
    for (path, v) in [
        ("/panels/54/projections/up/relative_rms", json!(0.12)),
        ("/panels/54/projections/up/validation/0/error", json!(100)),
    ] {
        args.push(json!([change(&base, path, v)]));
    }
    let mut trunk = base.clone();
    let mut entries = vec![];
    for (key, bits) in [("conv.out", 6), ("feed_forward.w2", 5)] {
        for (n, rms) in [(bits, 0.1), (8, 0.05)] {
            entries.push(json!({"key":key,"corpus":"trace","bits":n,"relative_rms":rms}));
        }
    }
    trunk["trunk"] = json!(entries);
    args.push(json!([trunk]));
    trunk["trunk_budget"] = json!(2_000_000_000);
    args.push(json!([trunk]));
    for (path, v) in [
        ("/panels", json!([])),
        (
            "/panels/0/projections/gate/relative_rms",
            json!("__NONFINITE_NAN__"),
        ),
        ("/status", json!("failed")),
        ("/panels/0/projections/gate/validation/0/rows", json!(0)),
    ] {
        args.push(json!([change(&base, path, v)]));
    }
    let mut panels = base["panels"].as_array().unwrap().clone();
    panels.push(panels[0].clone());
    args.push(json!([change(&base, "/panels", json!(panels))]));
    panels.truncate(71);
    args.push(json!([change(&base, "/panels", json!(panels))]));
    let rows = calls(PILOT, "choose_pilot", &args);
    let r = &rows[0]["ok"];
    assert!(r["corpus"] == "trace" && r["mode"] == "affinity" && r["trunk8"] == false);
    assert!((r["geomean_ratio"].as_f64().unwrap() - 0.7).abs() < 7e-7);
    for r in &rows[1..3] {
        assert_ne!(r["ok"]["mode"].as_str().unwrap(), "affinity");
    }
    assert_eq!(rows[3]["ok"]["trunk8"], true);
    assert_eq!(rows[4]["ok"]["trunk8"], false);
    rejected(&rows[5..], "ValueError");
}
#[test]
fn sources() {
    let tmp = tempdir().unwrap();
    let data = "pinned script\n";
    let cases = [
        json!([7, 124894]),
        json!([]),
        json!([-1]),
        json!([125017]),
        json!([true]),
    ];
    let rows = batch(
        r#"
import sys,json,types,io,contextlib,urllib.request
from pathlib import Path
sys.path.insert(0,'scripts')
import quantize_lfm25_v3_modal as m
class Tokenizer:
    def __len__(self): return 125017
    def apply_chat_template(self,messages,**kwargs):
        seen.append([messages,kwargs])
        return {'input_ids':tokens} if kwargs.get('return_dict',True) else tokens
def load(source,revision,trust_remote_code,cache_dir):
    seen.append([source==m.base.SOURCE,revision==m.base.REVISION,trust_remote_code,Path(cache_dir).is_dir(),cache_dir.startswith('/data/')])
    return Tokenizer()
sys.modules['transformers']=types.SimpleNamespace(AutoTokenizer=types.SimpleNamespace(from_pretrained=load))
def request(url,timeout):
    seen.append([m.base.CONVERTER in url,timeout])
    return io.BytesIO(payload.encode())
urllib.request.urlopen=request
for tokens,folder,payload,digest in json.load(sys.stdin):
    seen=[]
    try:
        with contextlib.redirect_stdout(io.StringIO()): m.trace_runtime_smoke()
    except ValueError: valid=False
    else: valid=True
    m.TRACE_SOURCES={'eval/script.py':digest}
    try: m.fetch_trace_sources(folder)
    except ValueError as e: error=str(e)
    else: error=None
    print(json.dumps([valid,seen,error]))
"#,
        &cases
            .into_iter()
            .enumerate()
            .map(|(i, tokens)| {
                let dir = tmp.path().join(i.to_string());
                fs::create_dir(&dir).unwrap();
                json!([tokens, dir, if i == 0 { data } else { "wrong" }, sha(data)])
            })
            .collect::<Vec<_>>(),
    );
    for (i, r) in rows.iter().enumerate() {
        assert_eq!(r[0], i == 0);
        assert_eq!(r[1][0], json!([true, true, false, true, false]));
        assert_eq!(r[1][1][0], json!([{"role":"user","content":"Bonjour."}]));
        for key in ["tokenize", "add_generation_prompt"] {
            assert_eq!(r[1][1][1][key], true);
        }
        assert_eq!(r[1][2], json!([true, 60]));
        let dir = tmp.path().join(i.to_string());
        if i == 0 {
            assert!(r[2].is_null());
            assert_eq!(
                fs::read_to_string(dir.join("eval/script.py")).unwrap(),
                data
            );
        } else {
            assert!(r[2].as_str().unwrap().contains("pinned"));
            assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
        }
    }
    rejected(
        &calls(
            V3,
            "convert_candidate",
            &[
                json!(["unknown", "trace"]),
                json!(["affinity", "trace", "not-a-boolean"]),
            ],
        ),
        "ValueError",
    );
    let a: Vec<_> = (0..40).collect();
    let rows = batch(
        r#"
import sys,json
sys.path.insert(0,'scripts')
from quantize_lfm25_v3_modal import ngrams
for rows in json.load(sys.stdin):
    print(json.dumps(sorted(ngrams(rows))))
"#,
        &[
            json!([a]),
            json!([a[4..20]]),
            json!([a.iter().rev().collect::<Vec<_>>()]),
            json!([[1, 2]]),
        ],
    );
    assert_eq!(rows[0], json!(a.windows(13).collect::<Vec<_>>()));
    assert_eq!(rows[1], json!(a[4..20].windows(13).collect::<Vec<_>>()));
    assert_eq!(rows[2].as_array().unwrap().len(), 28);
    assert!(
        rows[2]
            .as_array()
            .unwrap()
            .iter()
            .all(|v| !rows[0].as_array().unwrap().contains(v))
    );
    assert_eq!(rows[3], json!([]));
    rejected(&calls(V3, "ngrams", &[json!([[a], 0])]), "ValueError");
}
