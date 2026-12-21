use super::*;
use regex::Regex;
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, sync::LazyLock};

const DIR: &str = "docs/measurements/flash-next-ssd-impl";
const FLAGS: [&str; 7] = [
    "MLXL3_K3_WINDOW_DECODE",
    "MLXL3_QMV_NT",
    "MLXL3_QMV_MB",
    "MLXL3_BATCH_ROWS",
    "EXPERT_MAP",
    "MLXL3_SLOT_MAJOR",
    "MLXL3_REFERENCE_ACCUMULATION",
];

fn configurations() -> BTreeSet<[u8; 7]> {
    let mut cases = BTreeSet::new();
    for k3 in [0, 1] {
        for nt in [1, 2, 4] {
            for mb in [1, 2, 3] {
                for (expert, slot) in [(0, 0), (1, 0), (1, 1)] {
                    for reference in [0, 1] {
                        cases.insert([k3, nt, mb, u8::from(mb > 1), expert, slot, reference]);
                    }
                }
            }
        }
    }
    assert_eq!(cases.len(), 108);
    cases
}

fn preprocess(path: &Path, cases: &BTreeSet<[u8; 7]>) -> Vec<String> {
    let source = fs::read_to_string(path).unwrap();
    assert!(
        !Regex::new(r"(?m)^\s*#\s*(include|import|pragma)")
            .unwrap()
            .is_match(&source)
    );
    let mut macros = BTreeSet::from(FLAGS);
    for cap in Regex::new(r"(?m)^\s*#\s*define\s+(\w+)")
        .unwrap()
        .captures_iter(&source)
    {
        macros.insert(cap.get(1).unwrap().as_str());
    }
    let mut unit = String::new();
    for case in cases {
        for (key, n) in FLAGS.iter().zip(case) {
            unit.push_str(&format!("#define {key} {n}\n"));
        }
        unit.push_str(&format!(
            "#include \"{}\"\n",
            path.file_name().unwrap().to_str().unwrap()
        ));
        for key in &macros {
            unit.push_str(&format!("#undef {key}\n"));
        }
        unit.push_str("MLXL3_END_SHADER_CASE\n");
    }
    let out = execute(
        Command::new("clang")
            .current_dir(path.parent().unwrap())
            .args(["-E", "-P", "-x", "c++", "-"]),
        unit.as_bytes(),
        Duration::from_secs(10),
    )
    .unwrap();
    assert!(out.status.success(), "{}: {}", path.display(), out.stderr);
    let mut chunks: Vec<_> = out
        .stdout
        .split("MLXL3_END_SHADER_CASE")
        .map(String::from)
        .collect();
    assert!(chunks.pop().unwrap().trim().is_empty());
    assert_eq!(chunks.len(), cases.len());
    chunks
}

fn tokens(text: &str, route: bool) -> Vec<String> {
    static INLINE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(uint route = sub / uint\(ROUTING_REPEAT\);\s*",
            r"uint projection = sub - route \* uint\(ROUTING_REPEAT\);\s*",
            r"uint source_base =\s*tile_map\[)sub / uint\(ROUTING_REPEAT\)\]"
        ))
        .unwrap()
    });
    static TOKEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\w+|\S").unwrap());
    let text = if route {
        INLINE.replace_all(text, "${1}route]")
    } else {
        text.into()
    };
    TOKEN
        .find_iter(&text)
        .map(|m| m.as_str().to_owned())
        .collect()
}

fn compare(old: &Path, new: &Path, route: bool) -> Result<(), String> {
    let cases = configurations();
    let before = preprocess(old, &cases);
    let after = preprocess(new, &cases);
    for ((a, b), case) in before.iter().zip(after).zip(cases) {
        let expected = tokens(a, route);
        if expected.is_empty() {
            return Err(format!("empty shader: {case:?}"));
        }
        if expected != tokens(&b, route) {
            return Err(format!("{}: {FLAGS:?} = {case:?}", new.display()));
        }
    }
    Ok(())
}

#[test]
fn historical_controls() {
    let shader = "native/shaders/_qmv_mapped_tile_kernel.metal";
    let dir = root().join(DIR);
    let pair = dir.join("opt-48-paired-experts");
    let qmv = dir.join("opt-54-qmv");
    compare(
        &pair.join("original-source").join(shader),
        &pair.join("candidate-source").join(shader),
        false,
    )
    .unwrap();
    compare(
        &qmv.join("reference.metal"),
        &qmv.join("candidate-source").join(shader),
        false,
    )
    .unwrap();
    compare(
        &dir.join("opt-56-hybrid-hot/reference.metal"),
        &root().join(shader),
        true,
    )
    .unwrap();
}

#[test]
fn route_alias_only_in_original_block() {
    let definition = "uint route = sub / uint(ROUTING_REPEAT);\nuint projection = sub - route * uint(ROUTING_REPEAT);\n";
    let named = "uint source_base = tile_map[route];";
    let inline = "uint source_base = tile_map[sub / uint(ROUTING_REPEAT)];";
    let expanded =
        |mutation: &str, lookup: &str| tokens(&format!("{definition}{mutation}{lookup}"), true);
    assert_eq!(expanded("", named), expanded("", inline));
    for mutation in ["sub += 1u;", "route = 0u;"] {
        assert_ne!(expanded(mutation, named), expanded(mutation, inline));
    }
    assert_ne!(
        expanded("", named),
        expanded("", &inline.replace("ROUTING_REPEAT", "OUTPUT_TILES"))
    );
}

#[test]
fn isolated_macros_and_nonempty_controls() {
    let tmp = tempdir().unwrap();
    let a = tmp.path().join("reference.metal");
    let b = tmp.path().join("candidate.metal");
    fs::write(&a, "uint x = 1;\n").unwrap();
    fs::write(
        &b,
        "#ifdef SEEN\n#error leaked macro\n#endif\n#define SEEN\nuint x = 1;\n",
    )
    .unwrap();
    compare(&a, &b, false).unwrap();
    fs::write(
        &b,
        "uint x = 1;\n#if MLXL3_QMV_MB == 3 && MLXL3_SLOT_MAJOR\nx++;\n#endif\n",
    )
    .unwrap();
    assert!(compare(&a, &b, false).unwrap_err().contains("MLXL3_QMV_MB"));
    fs::write(&a, "// no shader\n").unwrap();
    assert!(compare(&a, &a, false).unwrap_err().contains("empty shader"));
}

fn micro(qmv: bool) -> Value {
    let mut records = vec![];
    for layer in [0, 23, 47] {
        for rows in [1, 2] {
            let mut samples = vec![];
            for pair in 0..4 {
                for candidate in [false, true] {
                    let seconds = if candidate && (rows == 2 || qmv) {
                        0.98
                    } else {
                        1.
                    };
                    samples.push(json!({"pair":pair,"candidate":candidate,"seconds":seconds}));
                }
            }
            let ids: Vec<_> = (0..10).cycle().take(rows * 10).collect();
            records.push(json!({"layer":layer,"rows":rows,"route_ids":ids,"io_bytes_after_warm":12480120,"samples":samples}));
        }
    }
    json!({"status":"complete","parity":"byte_exact_independent","no_timed_io":true,"samples_per_cell":8,
        "forwards_per_sample":if qmv{256}else{16},"records":records})
}

#[test]
fn qualification_thresholds_and_malformed_cells() {
    for (qmv, path) in [
        (false, "opt-48-paired-experts/qualify-micro.txt"),
        (true, "opt-54-qmv/qualify-micro.py"),
    ] {
        let mut cases = vec![];
        let mut verdicts = vec![];
        for (row, seconds, status) in [
            (0, 0.0, "eligible_micro_only"),
            (1, 0.995, "rejected_micro"),
            (0, if qmv { 1. } else { 1.02 }, "rejected_micro"),
            (0, 1.1, "inconclusive_drift"),
        ] {
            let mut data = micro(qmv);
            if seconds != 0. {
                for sample in data["records"][row]["samples"].as_array_mut().unwrap() {
                    if sample["candidate"] == true || qmv {
                        sample["seconds"] = json!(seconds);
                        if seconds == 1.1 {
                            break;
                        }
                    }
                }
            }
            cases.push(json!([data]));
            verdicts.push(status);
        }
        for fault in [
            "incomplete",
            "parity",
            "io",
            "missing",
            "duplicate_cell",
            "missing_sample",
            "duplicate_sample",
            "nan",
            "zero",
            "bool",
            "bad_slot",
            "bad_route",
            "no_pair",
            "short",
        ] {
            let mut data = micro(qmv);
            let idx = if qmv && fault == "nan" { 0 } else { 1 };
            let cell = &mut data["records"][idx];
            match fault {
                "incomplete" => data["status"] = json!("incomplete"),
                "parity" => data["parity"] = json!("mismatch"),
                "io" => data["no_timed_io"] = json!(false),
                "missing" => {
                    data["records"].as_array_mut().unwrap().pop();
                }
                "duplicate_cell" => data["records"][0] = cell.clone(),
                "missing_sample" => {
                    cell["samples"].as_array_mut().unwrap().pop();
                }
                "duplicate_sample" => cell["samples"][0] = cell["samples"][1].clone(),
                "nan" => cell["samples"][0]["seconds"] = json!("__NONFINITE_NAN__"),
                "zero" => cell["samples"][0]["seconds"] = json!(0),
                "bool" => cell["samples"][0]["seconds"] = json!(true),
                "bad_slot" => cell["route_ids"][0] = json!(512),
                "bad_route" => cell["route_ids"][0] = json!(1),
                "no_pair" => cell["route_ids"] = json!((0..20).collect::<Vec<_>>()),
                "short" => data["forwards_per_sample"] = json!(if qmv { 16 } else { 8 }),
                _ => unreachable!(),
            }
            cases.push(json!([data]));
        }
        let results = calls(&format!("{DIR}/{path}"), "qualify", &cases);
        for (i, r) in results.iter().enumerate() {
            if let Some(status) = verdicts.get(i) {
                assert_eq!(r["ok"]["status"], *status, "{path} {i} {r}");
                assert_eq!(r["ok"]["full_model_eligible"], i == 0);
                assert_eq!(r["ok"]["throughput_gain_confirmed"], false);
            } else {
                assert_eq!(r["error"], "AssertionError", "{path} {i} {r}");
            }
        }
    }
}

#[test]
fn trellis_searches() {
    // Frozen below the two header lines on ccf6c63da (CONVERT-INDEP-20261208).
    // Replay physical_native_trellis_kernels before updating these digests.
    let expected = [
        "7b7041fa620f24bbe74cd56de4e65f2ea64362abe225e1d441bc4ecb9054a4cc",
        "04aca6a64891d1d613ef5a8720be6890e6f8e8af9638d1fb5091182d528070fc",
        "73661477085e7ca070f176c4724d604d751a2711727fb3c142ef06723dd235c5",
        "22d821e0af837a6b8853b452f2b7d609df4cddb859007c17d3968a8655acfa12",
        "efb4ddc919312d06d609c3de535fcc0acc11068b118b902f6c5c2a3de79d2a1c",
        "887631bde27fc818bc00ed1ffd6b9ee5465582b629a684dabca02012af4d0693",
        "e2ed4c4e40adda6bc1115bdec324889934c7b3b08a84f8b75087aaa0ea3b472c",
    ];
    let dir = root().join("native/shaders");
    let digest = |s: &str| format!("{:x}", Sha256::digest(s.splitn(3, '\n').nth(2).unwrap()));
    let generated = calls(
        "generate_packed_trellis_shaders",
        "packed",
        &[json!([2]), json!([3]), json!([4])],
    );
    for (k, hash) in (2..=8).zip(expected) {
        let name = format!("quantize_tiles_k{k}.metal");
        let src = fs::read_to_string(dir.join(&name)).unwrap();
        assert_eq!(digest(&src), hash);
        assert_eq!(src.matches("MLXL3_QUANT_DECODE(").count(), 3);
        assert!(!src.contains("dq_cw"));
        assert_eq!(src.contains("sorted_values [[buffer(5)]]"), k >= 7);
        assert_eq!(
            src.contains("device uchar* temp_edges"),
            matches!(k, 2 | 3 | 5 | 6)
        );
        if k == 4 {
            assert_ne!(
                digest(&src.replacen("float best = H_INF_F;", "float best = H_INF_F * 0.5f;", 1)),
                hash
            );
        }
        if k == 2 {
            let tmp = tempdir().unwrap();
            fs::write(
                tmp.path().join(name),
                src.replace("fresh == 128u", "fresh == 129u"),
            )
            .unwrap();
            let out=run(python().args(["-c","import sys,pathlib; from scripts import generate_packed_trellis_shaders as p; p.SHADERS=pathlib.Path(sys.argv[1]); p.packed(2)"]).arg(tmp.path()),10);
            assert!(
                !out.status.success()
                    && out.stderr.contains("RuntimeError:")
                    && out.stderr.contains("traceback read"),
                "{out:?}"
            );
        }
        if k > 4 {
            continue;
        }
        let packed =
            fs::read_to_string(dir.join(format!("quantize_tiles_packed_k{k}.metal"))).unwrap();
        assert_eq!(generated[k - 2]["ok"], packed);
        for line in src.lines().filter(|s| {
            ["select(pred", "= min(best", "half2(best"]
                .iter()
                .any(|needle| s.contains(needle))
        }) {
            assert!(packed.contains(line), "{line}");
        }
        assert_eq!(packed.matches("MLXL3_QUANT_DECODE(").count(), 3);
        assert!(!packed.contains("uchar(128)") && !packed.contains("ushort(best_pred)"));
        assert!(
            packed.contains(&format!(
                "#define PACK_BITS {}u",
                if k == 2 { 2 } else { 4 }
            )) && packed.contains("tile_flags[tile]")
        );
        for needle in ["if (pass == 1u || ri < 128u)", "saturated = true"] {
            assert_eq!(packed.matches(needle).count(), 1);
        }
    }
}
