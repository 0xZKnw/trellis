use super::*;
use memory::batch;
use sha2::{Digest, Sha256};
mod vision;

const SHARD: &str = "model-00001-of-00001.safetensors";
const BASE: &str = "Qwen/Qwen3.5-0.8B";
const REPORT: &str = "mlxl3_convert_report.json";
const NAME: &str = "Qwen3.5-0.8B-EXL3-4.0bpw";

fn save(dir: &Path, name: &str, v: Value) {
    fs::write(dir.join(name), v.to_string()).unwrap();
}

fn bundle(root: &Path) -> PathBuf {
    let dir = root.join(NAME);
    fs::create_dir_all(dir.join(".mlxl3-convert-work-x")).unwrap();
    save(&dir, "config.json", json!({"model_type":"qwen3_5"}));
    save(
        &dir,
        "quantization_config.json",
        json!({"quant_method":"exl3","bits":4.0,"head_bits":6,"codebook":"mcg",
        "tensor_storage":{"model.visual.blocks.0.attn.qkv":{"stored_tensors":{"model.visual.blocks.0.attn.qkv.weight":{"n_bytes":2_000_000}}}}}),
    );
    save(
        &dir,
        "model.safetensors.index.json",
        json!({"metadata":{},"weight_map":{"a":SHARD}}),
    );
    fs::write(dir.join(SHARD), [0; 64]).unwrap();
    save(&dir, "tokenizer.json", json!({}));
    fs::write(dir.join("LICENSE"),"                                 Apache License\n                           Version 2.0, January 2004\n").unwrap();
    save(
        &dir,
        REPORT,
        json!({"status":"complete","bits":4.0,"head_bits":6,"codebook":1,"modules":["m1","m2"],
        "plan":{"average_bits":4.0034},"converter":{"engine_version":"2.0.43","commit":"0123456789abcdef"},"tied_head_from_embeddings":true}),
    );
    dir
}

#[test]
fn publish_cli() {
    let tmp = tempdir().unwrap();
    let dir = bundle(tmp.path());
    let path = tmp.path().join("README.md");
    for (repo, code, status) in [("a/b", 0, "dry_run"), ("bad", 1, "failed")] {
        let mut cmd = python();
        cmd.env("HF_HUB_OFFLINE", "1")
            .env_remove("HF_TOKEN")
            .arg("scripts/mlxl3_publish.py")
            .arg(&dir)
            .args(["--repo", repo]);
        if code == 0 {
            cmd.args(["--base-model", BASE, "--dry-run", "--card-out"])
                .arg(&path);
        }
        let out = run(&mut cmd, 30);
        assert_eq!(out.status.code(), Some(code), "{out:?}");
        let r: Value = serde_json::from_str(&out.stdout).unwrap();
        assert_eq!(r["status"], status);
    }
    assert!(
        fs::read_to_string(path)
            .unwrap()
            .contains("Converted with [MLXL3]")
    );
    let job = |name: &str, status: &str| {
        save(
            tmp.path(),
            name,
            json!({"status":status,"output":dir,"source":{"source":BASE,"revision":"2fc0636"},"quality":{"ppl":10.,"teacher_ppl":9.5,"kl":0.03,"tokens":256}}),
        );
        json!([{"output":dir,"repo":"a/b","private":true,"job":tmp.path().join(name),"dry_run":true}])
    };
    let rows = calls(
        "quantization_studio",
        "publish_job",
        &[
            job("good.json", "complete"),
            job("failed.json", "failed"),
            json!([{"output":dir,"repo":"a/b","private":"yes","dry_run":true}]),
        ],
    );
    let card = rows[0]["ok"]["card"].as_str().unwrap();
    assert!(
        card.contains("base_model: Qwen/Qwen3.5-0.8B")
            && card.contains("| Perplexity (EXL3) | 10.0000 |")
    );
    for (r, reason) in rows[1..].iter().zip(["completed conversion", "visibility"]) {
        assert_eq!(r["error"], "ValueError");
        assert!(r["message"].as_str().unwrap().contains(reason));
    }
}

#[test]
fn model_cards() {
    let tmp = tempdir().unwrap();
    let dir = bundle(tmp.path());
    let mut cases = vec![
        json!([dir,format!("someone/{NAME}"),{"base_model":BASE}]),
        json!([dir,"a/b",{"quality":{"ppl":12.3456,"teacher_ppl":12.,"kl":0.0312,"tokens":256,"argmax_agreement":"__NAN__","scope":"one window of 256 tokens"}}]),
    ];
    for repo in [
        "noslash",
        "a/b/c",
        "../x",
        "a/..",
        "a/b.git",
        "-a/b",
        "a/ b",
        &format!("a/{}", "x".repeat(97)),
        "",
    ] {
        cases.push(json!([dir, repo, {}]));
    }
    for fault in ["missing", "running", "foreign", "local", "unknown"] {
        let dir = bundle(&tmp.path().join(fault));
        match fault {
            "missing" => fs::remove_file(dir.join(SHARD)).unwrap(),
            "running" => {
                let mut data = report(&dir.join(REPORT));
                data["status"] = json!("running");
                save(&dir, REPORT, data);
            }
            "foreign" => save(
                &dir,
                "quantization_config.json",
                json!({"quant_method":"gptq"}),
            ),
            "local" => save(
                &dir,
                "generation_config.json",
                json!({"path":env::var("HOME").unwrap()}),
            ),
            "unknown" => fs::write(dir.join("LICENSE"), "Custom terms").unwrap(),
            _ => unreachable!(),
        }
        cases.push(json!([dir, "a/b", {}]));
        if fault == "unknown" {
            cases.push(json!([dir,"a/b",{"license_id":"Bad License!"}]));
        }
    }
    let rows = batch(
        r#"
import sys,json
from pathlib import Path
sys.path.insert(0,'scripts')
import mlxl3_publish as m
for folder,repo,opts in json.load(sys.stdin):
    try: result=m.publish(Path(folder),repo,dry_run=True,**opts)
    except m.PublishError as e: result=str(e)
    print(json.dumps(result,allow_nan=False))
"#,
        &cases,
    );
    let plan = &rows[0];
    assert_eq!(plan["status"], "dry_run");
    let files = plan["files"].as_array().unwrap();
    assert_eq!(files.last().unwrap(), "README.md");
    assert!(!files.contains(&json!(".mlxl3-convert-work-x")));
    let card = plan["card"].as_str().unwrap();
    assert!(
        card.starts_with("---\nbase_model: Qwen/Qwen3.5-0.8B\nbase_model_relation: quantized\n")
    );
    for text in [
        "license: apache-2.0",
        "MCG codebook",
        "| Target bits per weight | 4.00 |",
        "| Average bits of the quantized linears, head included | 4.003 |",
        "| Vision tower | kept unquantized (2.00 MB); MLXL3 runs this model as text only |",
        "| Output head | 6 bits |",
        "Converted with [MLXL3](https://github.com/0xZKnw/trellis).",
        "engine 2.0.43 (`0123456789ab`)",
        "tied embeddings",
        "No quality measurement was recorded for this conversion.",
    ] {
        assert!(card.contains(text), "{text}");
    }
    assert!(!card.contains("Perplexity"));
    let card = rows[1]["card"].as_str().unwrap();
    for text in [
        "| Perplexity (EXL3) | 12.3456 |",
        "| Mean KL divergence vs source | 0.03120 |",
        "| Scored tokens | 256 |",
        "Scope: one window of 256 tokens.",
    ] {
        assert!(card.contains(text));
    }
    assert!(!card.contains("Top-1"));
    for r in &rows[2..11] {
        assert!(!r.as_str().unwrap().is_empty());
    }
    for (r, reason) in rows[11..15]
        .iter()
        .zip(["missing", "not complete", "EXL3", "local path"])
    {
        assert!(r.as_str().unwrap().contains(reason));
    }
    assert!(
        rows[15]["card"]
            .as_str()
            .unwrap()
            .contains("license: other\nlicense_name: same-as-base-model")
    );
    assert!(rows[16].as_str().unwrap().contains("license"));
}

#[test]
fn upload() {
    let tmp = tempdir().unwrap();
    let dir = bundle(tmp.path());
    let rows = batch(
        r#"
import sys,json,os,types
from pathlib import Path
os.environ['HF_HUB_OFFLINE']='1'
sys.path.insert(0,'scripts')
import huggingface_hub as hub,mlxl3_publish as m
class Recorder:
    def create_repo(self,repo,**kw):
        events.append(['repo',repo,kw])
        return 'https://huggingface.co/'+repo
    def list_repo_files(self,repo): return ['.gitattributes',*existing]
    def create_commit(self,repo,operations,**kw):
        events.append(['commit',repo,[op.path_in_repo for op in operations],kw])
        return types.SimpleNamespace(oid='c0ffee')
hub.HfApi=Recorder
hub.get_token=lambda:token
for folder,token,existing in json.load(sys.stdin):
    events,steps=[],[]
    try: result=m.publish(Path(folder),'a/b',private=True,progress=lambda text,done,total:steps.append([done,total]))
    except m.PublishError as e: result=str(e)
    print(json.dumps([result,events,steps]))
"#,
        &[
            json!([dir, "hf_test_token_value", []]),
            json!([dir, "hf_test_token_value", ["README.md"]]),
            json!([dir, null, []]),
        ],
    );
    let ok = &rows[0];
    assert_eq!(ok[0]["status"], "published");
    assert_eq!(ok[0]["url"], "https://huggingface.co/a/b");
    assert_eq!(ok[0]["commit"], "c0ffee");
    assert_eq!(ok[1].as_array().unwrap().len(), 2);
    assert_eq!(
        ok[1][0],
        json!(["repo","a/b",{"repo_type":"model","private":true,"exist_ok":true}])
    );
    let commit = &ok[1][1];
    assert_eq!(commit[0], "commit");
    assert_eq!(commit[1], "a/b");
    assert_eq!(commit[3]["repo_type"], "model");
    for name in ["README.md", SHARD, REPORT, "LICENSE"] {
        assert!(commit[2].as_array().unwrap().contains(&json!(name)));
    }
    assert_eq!(ok[2], json!([[0, 3], [1, 3], [3, 3]]));
    assert!(rows[1][0].as_str().unwrap().contains("already has files"));
    assert_eq!(rows[1][1], json!([ok[1][0]]));
    assert!(rows[2][0].as_str().unwrap().contains("Sign in"));
    assert_eq!(rows[2][1], json!([]));
    assert!(!json!(rows).to_string().contains("hf_test_token_value"));
}
