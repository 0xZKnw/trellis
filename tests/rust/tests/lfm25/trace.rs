use super::*;
const TRACE: &str = "generate_lfm25_trace";
const COMPACT: &str = "docs/measurements/quant-lfm25-v3-20261015/compact-operation.py";

#[test]
fn prompts() {
    let tmp = tempdir().unwrap();
    let prompts: Vec<_> = (0..39).map(|i| format!("Question {i}")).collect();
    let pairs: Vec<_> = prompts.iter().map(|q| json!([q, []])).collect();
    let good = format!("CONVERSATIONS = {}", json!(pairs));
    let mut cases = Vec::new();
    for text in [
        &good,
        "",
        "CONVERSATIONS = []",
        "CONVERSATIONS = danger()",
        &format!("{good}\nCONVERSATIONS=[]"),
    ] {
        let path = tmp.path().join(cases.len().to_string());
        fs::write(&path, text).unwrap();
        cases.push(json!(path));
    }
    let rows = batch(
        r#"
import json,sys
from pathlib import Path
sys.path.insert(0,'scripts')
from generate_lfm25_trace import source_prompts
for path in json.load(sys.stdin):
    try: result=source_prompts(Path(path))
    except ValueError: result='ValueError'
    print(json.dumps(result))
"#,
        &cases,
    );
    assert_eq!(rows[0], json!(prompts));
    for r in &rows[1..] {
        assert_eq!(r, "ValueError");
    }
    let rows = calls(
        TRACE,
        "generated_rows",
        &[
            json!([
                [[5], [4, 5]],
                [[0, 5, 6, 9, 0], [4, 5, 8, 8, 8]],
                2,
                [9],
                64,
                10
            ]),
            json!([[], [], 1, [9], 0, 10]),
            json!([[[1]], [], 1, [9], 0, 10]),
            json!([[[1]], [[1]], 1, [9], 0, 10]),
            json!([[[1]], [[1, -1]], 1, [9], 0, 10]),
            json!([[[1]], [[1, 10]], 1, [9], 0, 10]),
            json!([[[1]], [[1, true]], 1, [9], 0, 10]),
            json!([[[1]], [[0, 2]], 1, [9], 0, 10]),
            json!([[[1]], [[1, 2]], 0, [9], 0, 10]),
        ],
    );
    let data = rows[0]["ok"].as_array().unwrap();
    assert_eq!(data.len(), 2);
    for (i, (input, response, reason)) in [
        (json!([5]), json!([6, 9]), "stop_token"),
        (json!([4, 5]), json!([8, 8, 8]), "max_new_tokens"),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(data[i]["input_ids"], input);
        assert_eq!(data[i]["response_ids"], response);
        assert_eq!(data[i]["conversation"], 64 + i);
        assert_eq!(data[i]["eos_reason"], reason);
    }
    outcomes(&rows[1..], "ValueError");
}

#[test]
fn descriptors() {
    let tensors = json!({"linear.suh":{"shape":[2],"dtype":"torch.float16","n_bytes":4}});
    let linear = json!({"stored_tensors":tensors});
    let storage = json!({"linear":linear});
    let mapping = json!({"linear.suh":"one.safetensors"});
    let cases = [
        json!([storage,{"linear.suh":"one.safetensors","model.layers.0.conv.conv.weight":"one.safetensors","model.layers.2.feed_forward.expert_bias":"two.safetensors"}]),
        json!([{"linear":linear,"other":linear},mapping]),
        json!([storage, {}]),
        json!([storage,{"linear.suh":"one.safetensors","unrecognized.weight":"two.safetensors"}]),
        json!([{"linear":{}},mapping]),
    ];
    let rows = call_batch(COMPACT, "descriptor_entries", &cases, true);
    assert_eq!(rows[0]["ok"], tensors);
    outcomes(&rows[1..], "ValueError");
}

#[test]
#[cfg_attr(not(feature = "torch"), ignore = "requires Torch")]
fn tensor_guards() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let existing = root.join("existing");
    fs::create_dir(&existing).unwrap();
    fs::write(existing.join("sentinel"), "keep").unwrap();
    fs::write(root.join("keep.json"), "keep").unwrap();
    for key in ["config", "model.safetensors.index", "quantization_config"] {
        save(root, &format!("{key}.json"), json!({}));
    }
    let mut cases = Vec::new();
    let head = [0x3c00, 0xc000, 0, 0x8000];
    let embedding = [1., -2., 0., -0.];
    cases.push(json!(["alias", head, embedding]));
    for i in 0..4 {
        let mut changed = head;
        changed[i] ^= 1;
        cases.push(json!(["alias", changed, embedding]));
    }
    cases.push(json!(["alias", [0x3c00, 0xc000, 0, 0], embedding]));
    cases.extend([
        json!(["empty", [], []]),
        json!(["cast", [[1., 1.]], [[1.], [1.]]]),
        json!(["cast", [[1, 1]], [[1., 1.]]]),
        json!(["cast", [["__NAN__"]], [[1.]]]),
        json!(["cast", [[1.]], [["__INF__"]]]),
        json!(["cast", [[1e20]], [[1e20]]]),
        json!(["compact", existing, root.join("keep.json")]),
        json!(["compact", root.join("output"), root.join("report.json")]),
    ]);
    let a = json!([[1., 2.], [3., 4.]]);
    for (x, y) in [
        (a.clone(), a.clone()),
        (json!([[-1., -2.], [-3., -4.]]), a.clone()),
        (a.clone(), json!([[0., 0.], [0., 0.]])),
        (json!([]), json!([])),
        (json!([[1., 2.]]), a.clone()),
        (json!([["__NAN__", 2.], [3., 4.]]), a),
        (json!([1e200]), json!([-1e200])),
        (json!([1e200]), json!([1.])),
    ] {
        cases.push(json!(["rms", x, y]));
    }
    let script = r#"
import sys,json,torch,runpy
from pathlib import Path
sys.path.insert(0,'scripts')
from generate_lfm25_trace import relative_rms
m=runpy.run_path(sys.argv[1])
for kind,x,y in json.load(sys.stdin):
    try:
        if kind=='compact': result=m['compact'](Path(x).parent,Path(x),Path(y))
        elif kind=='alias': result=m['require_alias'](torch.tensor([x],dtype=torch.uint16).view(torch.float16),torch.tensor([y],dtype=torch.bfloat16))
        elif kind=='rms': result=relative_rms(torch.tensor(x,dtype=torch.float64),torch.tensor(y,dtype=torch.float64))
        else:
            a,b=torch.tensor(x),torch.tensor(y)
            if kind=='empty': a,b=a.reshape(0,2),b.reshape(0,2)
            result=m['require_alias'](a,b)
    except (ValueError,FileExistsError) as e: result=type(e).__name__
    print(json.dumps(result,allow_nan=False))
"#;
    let rows = batch(
        &script.replace("sys.argv[1]", &format!("'{COMPACT}'")),
        &cases,
    );
    assert!(rows[0].is_null());
    for (i, r) in rows.iter().enumerate().skip(1) {
        match i {
            12 => assert_eq!(r, "FileExistsError"),
            14 => assert_eq!(r.as_f64(), Some(0.)),
            15 => assert_eq!(r.as_f64(), Some(2.)),
            _ => assert_eq!(r, "ValueError", "{i}"),
        }
    }
    for p in [existing.join("sentinel"), root.join("keep.json")] {
        assert_eq!(fs::read_to_string(p).unwrap(), "keep");
    }
    let r = report(&root.join("report.json"));
    assert_eq!(r["status"], "failed");
    assert_eq!(r["parity"], false);
    assert!(!root.join("output").exists());
}

#[test]
#[cfg_attr(
    not(feature = "transformers"),
    ignore = "requires Torch and Transformers"
)]
fn recurrent_state() {
    let config = json!({"hidden_size":128,"intermediate_size":128,"moe_intermediate_size":128,"num_experts":8,"num_experts_per_tok":2,"num_dense_layers":1,"num_hidden_layers":3,"num_attention_heads":1,"num_key_value_heads":1,"vocab_size":128,"layer_types":["conv","full_attention","conv"],"max_position_embeddings":512,"eos_token_id":127,"pad_token_id":0,"tie_word_embeddings":true,"use_expert_bias":true});
    let script = r#"
import sys,json,torch
from transformers import Lfm2MoeConfig,Lfm2MoeForCausalLM
torch.set_num_threads(1)
config=Lfm2MoeConfig(**json.load(sys.stdin))
config._attn_implementation=config._experts_implementation='eager'
torch.manual_seed(25)
torch.set_default_dtype(torch.bfloat16)
model=Lfm2MoeForCausalLM(config).eval()
torch.set_default_dtype(torch.float32)
def generate(ids,mask):
    return model.generate(torch.tensor(ids),attention_mask=torch.tensor(mask),max_new_tokens=4,do_sample=False).tolist()
with torch.inference_mode():
    logits=model(input_ids=torch.tensor([[4,5,6]]),logits_to_keep=0).logits
    trials=[generate([[4,5,6]],[[1,1,1]]) for _ in range(2)]
    padded=generate([[0,4,5],[4,5,6]],[[0,1,1],[1,1,1]])
    print(json.dumps([logits.tolist(),trials,padded],allow_nan=False))
"#;
    let out = execute(
        python().args(["-c", script]).env("HF_HUB_OFFLINE", "1"),
        config.to_string().as_bytes(),
        Duration::from_secs(60),
    )
    .unwrap();
    assert!(out.status.success(), "{out:?}");
    let data: Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(data[0].as_array().unwrap().len(), 1);
    let logits = data[0][0].as_array().unwrap();
    assert_eq!(logits.len(), 3);
    for row in logits {
        let row = row.as_array().unwrap();
        assert!(row.len() == 128 && row.iter().all(|v| v.as_f64().unwrap().is_finite()));
    }
    assert_eq!(data[1][0], data[1][1]);
    assert_eq!(data[1][0].as_array().unwrap().len(), 1);
    let ids = data[1][0][0].as_array().unwrap();
    assert!((4..=7).contains(&ids.len()) && ids.iter().all(|v| v.as_u64().unwrap() < 128));
    let r = calls(
        TRACE,
        "generated_rows",
        &[json!([[[4, 5], [4, 5, 6]], data[2], 3, [127], 0, 128])],
    );
    let rows = r[0]["ok"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert!(
        rows.iter()
            .all(|r| !r["response_ids"].as_array().unwrap().is_empty())
    );
}
