use super::*;
const FLASH: &str = "physical_qwen_flash_conversion";
const INK: &str = "physical_inkling_conversion";
const SCRIPT: &str = "tests/physical_qwen_flash_conversion.py";

#[test]
fn metrics() {
    let rows = calls(
        FLASH,
        "mini_config",
        &[json!(["all"]), json!(["sparse"]), json!(["other"])],
    );
    let full = &rows[0]["ok"];
    let sparse = &rows[1]["ok"]["text_config"];
    assert_eq!(
        full["architectures"],
        json!(["Qwen4ExpForConditionalGeneration"])
    );
    assert_eq!(full["text_config"]["num_experts_per_tok"], 2);
    assert_eq!(sparse["num_experts_per_tok"], 1);
    assert_eq!(sparse["ple_layer_ids"], json!([1]));
    assert!(
        full["text_config"]["indexer_budget"].as_u64().unwrap() >= 40
            && sparse["indexer_budget"].as_u64().unwrap() < 40
    );
    assert_eq!(sparse["mtp_num_hidden_layers"], 1);
    assert_eq!(
        sparse["layer_types"],
        json!(["linear_attention", "full_attention"])
    );
    assert_eq!(rows[2]["error"], "ValueError");
    let rows = calls(
        FLASH,
        "gate",
        &[
            json!([0.035, 0.001, 0.035, 0.001]),
            json!([0.0351, 0., 0.035, 0.001]),
            json!([0., 0.0011, 0.035, 0.001]),
            json!(["__NONFINITE_NAN__", 0., 0.035, 0.001]),
            json!([0., -0.5, 0.035, 0.001]),
        ],
    );
    assert_eq!(rows[0], json!({"ok":null}));
    for r in &rows[1..] {
        assert_eq!(r["error"], "ValueError");
    }
    let mut args = Vec::new();
    for ink in [true, false] {
        let a = if ink {
            json!([
                [0., 1. / 3., 2. / 3., 1.],
                [4. / 3., 5. / 3., 2., 7. / 3.],
                [8. / 3., 3., 10. / 3., 11. / 3.]
            ])
        } else {
            json!([[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]])
        };
        args.push(json!([ink, a, a, 0, 0]));
        let mut reversed = a.clone();
        if ink {
            for row in reversed.as_array_mut().unwrap() {
                row.as_array_mut().unwrap().reverse();
            }
        } else {
            reversed.as_array_mut().unwrap().reverse();
        }
        args.push(json!([ink, reversed, a, 0.035, 0.001]));
        let (h, w) = if ink { (3, 4) } else { (2, 96) };
        for bad in [
            json!([]),
            if ink {
                json!(vec![vec![1; 3]; 3])
            } else {
                json!([[0], [0]])
            },
            json!(vec![vec!["__NAN__"; w]; h]),
        ] {
            args.push(json!([
                ink,
                bad,
                if ink { json!(vec![vec![1; 4]; 3]) } else { bad },
                0.035,
                0.001
            ]));
        }
    }
    let rows = memory::batch(
        r#"
import sys,json,numpy as np
sys.path.insert(0,'tests')
import physical_inkling_conversion as ink, physical_qwen_flash_conversion as flash
for first,x,y,l2,kl in json.load(sys.stdin):
    a,b=np.asarray(x),np.asarray(y)
    if a.size==0: a=a.reshape(0,4 if first else 96)
    if b.size==0: b=b.reshape(0,96)
    try: result=ink.compare(a,b,l2,kl) if first else flash.distances(a,b)
    except ValueError as e: result=str(e)
    print(json.dumps(result,allow_nan=False))
"#,
        &args,
    );
    for i in [0, 5] {
        assert_eq!(
            rows[i],
            json!({"relative_l2":0.0,"mean_kl":0.0,"top1_agreement":1.0})
        );
    }
    assert!(rows[1].as_str().unwrap().contains("logits diverged"));
    for r in &rows[2..5] {
        assert!(r.as_str().unwrap().contains("Malformed"));
    }
    assert_eq!(rows[6]["top1_agreement"].as_f64(), Some(0.));
    assert!(rows[6]["mean_kl"].as_f64().unwrap() > 0.2);
    for r in &rows[7..] {
        assert!(!r.as_str().unwrap().is_empty());
    }
}

#[test]
fn capture() {
    let mut cases = Vec::new();
    for (ink, seed, n, selected) in [
        (true, 42, 38, (0..32).collect::<Vec<_>>()),
        (false, 5151, 8, vec![5, 0, 3, 1]),
    ] {
        for fault in [
            "valid",
            "wrong",
            "duplicates",
            if ink { "empty" } else { "switch" },
        ] {
            cases.push(json!([ink, seed, n, selected, fault]));
        }
    }
    let rows = memory::batch(
        r#"
import sys,json,numpy as np
sys.path.insert(0,'tests')
import physical_inkling_conversion as ink, physical_qwen_flash_conversion as flash
for first,seed,n,selected,fault in json.load(sys.stdin):
    rng=np.random.default_rng(seed)
    ref,sample,banks={},{},{}
    for layer in range(2):
        for expert in range(2):
            prefix=f'model.llm.layers.{layer}.mlp.experts.{expert}' if first else flash.expert_prefix(layer,expert)
            for role in ['gate_proj','down_proj']:
                key=prefix+'.'+role
                ref[key]=rng.normal(size=(n,128)).astype(np.float32)
                sample[key]=ref[key][selected].astype(np.float16)
            sample[prefix+'.up_proj']=sample[prefix+'.gate_proj'].copy()
    a,b=flash.expert_prefix(0,0),flash.expert_prefix(0,1)
    if fault=='empty': sample,ref={},{}
    if fault=='wrong':
        if first: sample[prefix+'.down_proj']=sample[prefix+'.down_proj'][::-1]
        else: sample[a+'.down_proj']=sample[b+'.down_proj']
    if fault=='switch':
        for role in ['.gate_proj','.up_proj','.down_proj']: sample[a+role][0]=sample[b+role][0]
    if fault=='duplicates': sample={k:np.repeat(v[:1],len(selected),axis=0) for k,v in sample.items()}
    try: result=ink.check_capture(sample,ref) if first else flash.check_capture(sample,ref,4,details=banks)
    except ValueError as e: result=str(e)
    print(json.dumps([result,banks,a],allow_nan=False))
"#,
        &cases,
    );
    for (i, want) in [
        "",
        "Invalid routed calibration",
        "Duplicated routed calibration",
        "Wrong set",
        "",
        "Wrong routed calibration pair",
        "Repeated routed calibration visit",
        "Wrong routed calibration pair",
    ]
    .iter()
    .enumerate()
    {
        let r = &rows[i][0];
        if want.is_empty() {
            assert!(r.as_f64().unwrap() < if i == 0 { 0.001 } else { 0.002 });
        } else {
            assert!(r.as_str().unwrap().contains(want), "{i} {r}");
        }
    }
    let banks = rows[7][1].as_object().unwrap();
    assert_eq!(banks.len(), 4);
    for (name, bank) in banks {
        if name == rows[7][2].as_str().unwrap() {
            assert_eq!(bank["unmatched_rows"], json!([0]));
        } else {
            assert_eq!(bank["distinct_routed_visits"], true);
        }
    }
}

#[test]
fn quantization_plan() {
    let rows = calls(
        FLASH,
        "checked_extent",
        &[
            json!([516, 520, 1, 4]),
            json!([520, 4616, 2048, 2]),
            json!([516, 522, 1, 4]),
            json!([0, 0, 0, 2]),
            json!([-1, 1, 1, 2]),
            json!([6, 4, 1, 2]),
            json!([6, 6, 1, 0]),
        ],
    );
    assert_eq!(rows[0]["ok"], 520);
    assert_eq!(rows[1]["ok"], 4616);
    for r in &rows[2..] {
        assert_eq!(r["error"], "ValueError");
    }
    let tmp = tempdir().unwrap();
    fs::write(
        tmp.path().join("model.safetensors"),
        100_000_000u64.to_le_bytes(),
    )
    .unwrap();
    let out=run(python().args(["-c","import sys; sys.path.insert(0,'tests'); from pathlib import Path; from physical_qwen_flash_conversion import record_offsets; record_offsets(Path(sys.argv[1]))"]).arg(tmp.path()),10);
    assert!(
        !out.status.success()
            && out.stderr.contains("ValueError:")
            && out.stderr.contains("header length")
    );
    let mut args = Vec::new();
    let stem = "model.language_model.layers.0.mlp.experts.1";
    for bits in [2, 4, 6] {
        let mut fields = json!({});
        let mut storage = json!({});
        let mut offsets = json!({});
        let mut cursor = 0;
        for role in ["down_proj", "gate_proj", "up_proj"] {
            let name = format!("{stem}.{role}");
            let mut tensors = json!({});
            for (part, shape, dtype, size) in [
                ("suh", json!([128]), "float16", 256),
                ("svh", json!([128]), "float16", 256),
                ("mul1", json!([]), "int32", 4),
                ("trellis", json!([8, 8, 16 * bits]), "int16", 2048 * bits),
            ] {
                let key = format!("{name}.{part}");
                tensors[&key] = json!({"shape":shape,"dtype":dtype,"n_bytes":size});
                fields[&key] = tensors[&key].clone();
                offsets[&key] = json!(["expert.safetensors", cursor, cursor + size]);
                cursor += size;
            }
            storage[name] = json!({"stored_tensors":tensors,"bits_per_weight":bits,"quant_format":"exl3","mul1_multiplier":true,"mcg_multiplier":false});
        }
        let plan =
            json!({"bits":bits,"codebook":"mul1","quant_method":"exl3","tensor_storage":storage});
        let report = json!({"status":"complete","family":"qwen4_exp","codebook":"mul1","bits":bits,"average_bits":bits,"shards":1,"modules":3,"protected_tensors":0,"tensor_bytes":cursor});
        let other = if bits == 6 { 2 } else { 6 };
        args.push(json!(["record", fields, stem, offsets, bits]));
        args.push(json!(["record", fields, stem, offsets, other]));
        let span = &mut offsets[format!("{stem}.up_proj.suh")];
        for i in [1, 2] {
            span[i] = json!(span[i].as_i64().unwrap() + 2);
        }
        args.push(json!(["record", fields, stem, offsets, bits]));
        let valid = json!(["plan", plan, report, fields, bits]);
        let mut wrong = valid.clone();
        wrong[1]["tensor_storage"][format!("{stem}.gate_proj")]["bits_per_weight"] = json!(other);
        let mut changed = valid.clone();
        changed[2]["average_bits"] = json!(other);
        args.extend([
            valid,
            wrong,
            changed,
            json!(["plan", plan, report, fields, other]),
        ]);
    }
    let rows = memory::batch(
        r#"
import sys,json
sys.path.insert(0,'tests')
import physical_qwen_flash_conversion as m
for kind,a,b,c,bits in json.load(sys.stdin):
    try:
        if kind=='record': m.check_record(a,b,c,bits)
        else: m.check_plan(a,b,c,set(a['tensor_storage']),bits,1)
    except ValueError as e: print(json.dumps(str(e)))
    else: print('null')
"#,
        &args,
    );
    for (i, row) in rows.iter().enumerate() {
        let want = [
            "",
            "mul1 record",
            "Non-contiguous",
            "",
            "per-projection",
            "conversion report",
            "global",
        ][i % 7];
        if want.is_empty() {
            assert!(row.is_null(), "{i}: {row}");
        } else {
            assert!(row.as_str().unwrap().contains(want));
        }
    }
}

#[test]
fn processes() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let mut args = Vec::new();
    for module in [INK, FLASH] {
        for (fault, command) in [
            ("invalid", vec!["/bin/echo", "{"]),
            ("failed", vec!["/bin/sh", "-c", "exit 7"]),
            (
                "silent",
                vec![
                    "/bin/sh",
                    "-c",
                    "echo $$ >> silent.pids; exec /bin/sleep 20",
                ],
            ),
        ] {
            let timeout = if fault != "silent" {
                5.
            } else if module == INK {
                1.
            } else {
                0.15
            };
            args.push(json!([module, dir, command, timeout, fault]));
        }
    }
    let rows = memory::batch(
        r#"
import sys,os,importlib,json
from pathlib import Path
sys.path.insert(0,str(Path('tests').resolve()))
for module,folder,cmd,timeout,fault in json.load(sys.stdin):
    m=importlib.import_module(module)
    os.chdir(folder)
    try: m.command(cmd,os.environ,timeout,*([Path(fault)] if hasattr(m,'bridge') else []))
    except Exception as e: print(json.dumps([type(e).__name__,str(e)]))
"#,
        &args,
    );
    for (i, r) in rows.iter().enumerate() {
        assert_eq!(
            r[0],
            ["JSONDecodeError", "RuntimeError", "TimeoutExpired"][i % 3]
        );
        if i % 3 == 1 {
            assert!(r[1].as_str().unwrap().contains("exited 7"));
        }
    }
    check_pids(dir, "silent", 2);
}

#[test]
fn bridges() {
    let tmp = tempdir().unwrap();
    let mut args = Vec::new();
    for (i, fault) in [
        "ok",
        "wrong_token",
        "wrong_request",
        "extra",
        "truncated",
        "ok",
        "ok",
        "truncated",
    ]
    .iter()
    .enumerate()
    {
        let dir = tmp.path().join(i.to_string());
        fs::create_dir(&dir).unwrap();
        let arm = if i < 5 { "inkling" } else { "flash" };
        fixture(&dir, arm, "conversion", fault);
        args.push(json!([dir, arm, if i == 6 { 2 } else { 1 }]));
    }
    let rows = memory::batch(
        r#"
import os,sys,json
from pathlib import Path
sys.path.insert(0,'tests')
import physical_inkling_conversion as ink, physical_qwen_flash_conversion as flash
for folder,arm,next_id in json.load(sys.stdin):
    root=Path(folder)
    os.chdir(root)
    try:
        if arm=='inkling': result=ink.bridge_greedy([root/arm],os.environ,root/'err','word0 word1',2,0,3)
        else: result=flash.bridge(root/arm,root,'word0',40,next_id,root/'err',os.environ,5)
    except (ValueError,RuntimeError) as e: result=[type(e).__name__,str(e)]
    print(json.dumps(result))
"#,
        &args,
    );
    for (i, row) in rows.iter().enumerate() {
        let dir = tmp.path().join(i.to_string());
        let arm = args[i][1].as_str().unwrap();
        check_pids(&dir, arm, 1);
        let req = report(&dir.join(format!("{arm}.request")));
        assert_eq!(
            req["messages"],
            json!([{"role":"user","content":if i<5{"word0 word1"}else{"word0"}}])
        );
        assert_eq!(req["temperature"].as_f64(), Some(0.));
        assert_eq!(req["max_tokens"], 1);
        match i {
            0 => assert_eq!(row["generated_token"], 0),
            5 => assert_eq!(row["next_token"], 1),
            4 | 7 => {
                assert_eq!(row[0], "RuntimeError");
                assert!(row[1].as_str().unwrap().contains("before a complete"));
            }
            _ => {
                assert_eq!(row[0], "ValueError");
                if i == 6 {
                    assert!(row[1].as_str().unwrap().contains("differs from imposed"));
                }
            }
        }
    }
}

#[test]
fn cli() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let output = dir.join("evidence");
    for width in ["1", "3", "5", "7", "4.5"] {
        let out = run(
            python()
                .args([SCRIPT, "--engine", "unused", "--bits", width, "--output"])
                .arg(&output),
            10,
        );
        assert!(out.status.code() == Some(2) && out.stderr.contains("--bits") && !output.exists());
    }
    let mut cmd = python();
    cmd.args([SCRIPT, "--decode"])
        .arg(dir.join("missing-bundle"))
        .arg("--fixture")
        .arg(dir.join("missing-input"))
        .arg("--output")
        .arg(&output);
    assert!(!run(&mut cmd, 15).status.success());
    let path = output.join("report.json");
    let data = report(&path);
    assert_eq!(data["status"], "failed");
    assert_eq!(data["passed"], false);
    assert!(
        data["error"]
            .as_str()
            .unwrap()
            .contains("FileNotFoundError")
    );
    let saved = fs::read(&path).unwrap();
    assert!(!run(&mut cmd, 15).status.success());
    assert_eq!(fs::read(path).unwrap(), saved);
    let converter = dir.join("mlxl3-convert");
    let inference = dir.join("mlxl3");
    for mode in ["interrupt", "same", "separate"] {
        let output = dir.join(mode);
        let mut cmd = python();
        cmd.args([
            "-c",
            r#"
import json,sys
sys.path.insert(0,'tests')
import physical_inkling_conversion as d
def capture(root,engine,fixture,timeout,report,variant,bits,rows,inference):
    if fixture: raise KeyboardInterrupt
    print('seen:'+json.dumps([str(engine),str(inference)]))
d.qualify=capture
d.main()
"#,
            "--output",
        ])
        .arg(&output);
        if mode == "interrupt" {
            cmd.arg("--fixture-only");
        } else {
            cmd.arg("--engine").arg(&converter);
        }
        if mode == "separate" {
            cmd.arg("--inference-engine").arg(&inference);
        }
        let out = run(&mut cmd, 10);
        if mode == "interrupt" {
            assert!(!out.status.success() && out.stderr.contains("KeyboardInterrupt"));
            let data = report(&output.join("report.json"));
            assert_eq!(data["status"], "failed");
            assert_eq!(data["passed"], false);
        } else {
            assert!(out.status.success(), "{out:?}");
            let seen: Vec<Value> = out
                .stdout
                .lines()
                .filter_map(|s| s.strip_prefix("seen:"))
                .map(|s| serde_json::from_str(s).unwrap())
                .collect();
            assert_eq!(
                seen,
                vec![json!([
                    converter,
                    if mode == "separate" {
                        &inference
                    } else {
                        &converter
                    }
                ])]
            );
        }
    }
}
