use super::*;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
mod cli;
mod scheduler;
mod verdict;

const CI: &str = "scripts.kani_ci";
const BASE: &str = "docs/measurements/kani-ci-repair/baseline-library-inventory.json";
const API: &str = "openai::proofs::validated_usage_respects_budget_without_total_overflow";
const PARSER: &str =
    "flash_support::verification::layer_slot_parser_checks_last_two_utf8_bytes_and_full_shape";
const FILL: &str = "flash_support::verification::failed_fill_invalidates_ready_keys_without_releasing_pending_slots";
const BUDGET: &str =
    "flash_cache_profile::verification::cache_allocation_rejects_every_invalid_two_layer_budget";
type Names = BTreeSet<String>;
fn strings(v: &Value) -> Vec<String> {
    serde_json::from_value(v.clone()).unwrap()
}
fn set(v: &Value) -> Names {
    strings(v).into_iter().collect()
}
fn text(file: &str) -> String {
    fs::read_to_string(root().join(file)).unwrap()
}
fn data(file: &str) -> Value {
    report(&root().join(file))
}
fn required() -> Names {
    set(&data("scripts/kani_obligations.json")["required_harnesses"])
}
fn baseline() -> Names {
    data(BASE)["standard-harnesses"]
        .as_object()
        .unwrap()
        .values()
        .flat_map(strings)
        .collect()
}
fn info() -> Value {
    memory::batch(
        r#"
import sys,json
from scripts import kani_ci as c
for _ in json.load(sys.stdin):
    print(json.dumps(dict(shards=c.SHARDS,targets=list(c.TARGETS),tests=c.TEST_ONLY_HARNESSES,
        required=c.required_names(),seconds=c.measured_seconds(),workers=c.MAX_WORKERS)))
"#,
        &[Value::Null],
    )
    .remove(0)
}
fn declared(file: &str) -> Names {
    let re = Regex::new(r"#\[kani::proof\](?:\s*#\[[^\n]*\])*\s*fn\s+(\w+)\s*\(").unwrap();
    let names: Names = re
        .captures_iter(&text(file))
        .map(|m| m[1].to_owned())
        .collect();
    assert!(!names.is_empty(), "{file}");
    names
}
#[test]
fn declarations() {
    let meta = info();
    let required = required();
    assert_eq!(set(&meta["required"]), required);
    let tests = strings(&meta["tests"]);
    assert_eq!(tests.len(), 5);
    let mut targets = Names::from([API.into()]);
    targets.extend(tests.clone());
    assert_eq!(set(&meta["targets"]), targets);
    assert!(targets.is_disjoint(&baseline()) && targets.is_disjoint(&required));
    for (module, path) in [
        ("flash_support::slru", "flash_support/slru"),
        ("qsa_chain_policy", "qsa_chain_policy"),
    ] {
        let prefix = format!("{module}::");
        let actual: Names = required
            .iter()
            .filter_map(|s| s.strip_prefix(&prefix).map(str::to_owned))
            .collect();
        assert_eq!(actual, declared(&format!("native/src/{path}.rs")));
    }
    for (module, name) in [
        (
            "ar10_defaults",
            "qualified_defaults_preserve_strict_overrides_and_legacy_io",
        ),
        (
            "expert_ar_policy",
            "expert_ar_flags_preserve_qualified_defaults_and_overrides",
        ),
    ] {
        assert!(declared(&format!("native/src/{module}.rs")).contains(name));
        assert!(required.contains(&format!("{module}::{name}")));
    }
    assert!(!required.contains(
        "expert_ar_policy::expert_ar_flags_are_strict_off_and_require_qualified_hardware"
    ));
    let mut args = vec![json!(["core::proof"]), json!([API])];
    args.extend(tests.iter().map(|name| json!([name])));
    for (i, (arg, row)) in args
        .iter()
        .zip(calls(CI, "proof_record", &args))
        .enumerate()
    {
        let name = arg[0].as_str().unwrap();
        let cmd = strings(&row["ok"]["command"]);
        let prefix = match i {
            0 => "cargo kani --lib --no-default-features",
            1 => "cargo kani --no-default-features --bin mlxl3-rs --tests",
            _ => "cargo kani --lib --tests --no-default-features",
        };
        assert!(cmd.join(" ").starts_with(prefix));
        assert_eq!(row["ok"]["expected_instances"], 1);
        assert!(
            cmd.windows(2).any(|p| p == ["--harness", name]) && cmd.iter().any(|a| a == "--exact")
        );
        if i == 0 {
            assert!(!cmd.iter().any(|a| a == "--tests"));
            continue;
        }
        let path = match i {
            1 => "openai",
            2 => "flash_cache_profile/shared",
            _ => "flash_profile",
        };
        assert!(
            declared(&format!("native/src/{path}.rs")).contains(name.rsplit("::").next().unwrap())
        );
    }
}
#[test]
fn obligations() {
    let required = required();
    let retired = Names::from([
        "contracts::mtp_pipeline_default_is_limited_to_measured_target".into(),
        "hub::verification::flash_sidecar_collection_preserves_present_files_and_size".into(),
    ]);
    let mut removed = retired.clone();
    removed.extend(["flash_cache_profile::verification::cache_allocation_is_optimal_and_exact_on_two_layers_two_levels",
        "speculative::verification::lookup_proposes_only_latest_in_bounds_history",
        "flash_support::draft_contract_proofs::unique_expert_prefix_is_bounded_for_eighty_routes",
        "ssd_prefetch::verification::prediction_order_preserves_all_values_within_two_rows"].map(str::to_owned));
    let mut grid = Names::new();
    for n in 0..=20 {
        let name = format!("speculative::verification::dflash_copy_len_{n}");
        for a in 0..8 {
            grid.insert(format!("{name}::accepted_{a}"));
        }
        removed.insert(name);
        grid.insert(format!("speculative::verification::lookup_len_{n}"));
    }
    grid.extend(
        (1..=8).map(|n| {
            format!("flash_support::draft_contract_proofs::unique_expert_prefix_rows_{n}")
        }),
    );
    for size in ["empty", "one_byte", "two_bytes"] {
        grid.insert(format!(
            "flash_support::verification::slot_capacity_{size}_matches_std"
        ));
    }
    let frozen = set(&data("tests/fixtures/kani-obligations-d5a776e5.json")["required_harnesses"]);
    let added: Names = text("tests/fixtures/kani-added-f1a92484.txt")
        .lines()
        .map(str::to_owned)
        .collect();
    let lfm3: Names = text("tests/fixtures/kani-added-lfm3.txt")
        .lines()
        .map(str::to_owned)
        .collect();
    assert_eq!(&baseline() - &required, removed);
    assert_eq!(frozen.len(), 322);
    assert_eq!(added.len(), 229);
    assert_eq!(lfm3.len(), 26);
    assert!(added.is_disjoint(&lfm3));
    assert!((&frozen - &retired).is_subset(&required) && required.is_disjoint(&retired));
    assert_eq!(&required - &frozen, &added | &lfm3);
    assert!(grid.is_subset(&required));
    let mut cases = vec![Value::Null];
    cases.extend(required.iter().map(|s| json!(s)));
    let rows = memory::batch(
        r#"
import sys,json
from scripts import kani_ci as c
names=set(c.required_names())
for key in json.load(sys.stdin):
    try: c.check_obligations(names-{key} if key else names|{'future_module::new_proof'})
    except ValueError as e: print(json.dumps(str(e)))
    else: print('null')
"#,
        &cases,
    );
    assert_eq!(rows[0], Value::Null);
    for (name, row) in required.iter().zip(&rows[1..]) {
        assert_eq!(row, &format!("missing proof obligations: {name}"));
    }
}
fn inventory(names: &Names) -> Value {
    json!({"kani-version":"0.68.0","file-version":"0.1","standard-harnesses":{"real.rs":names},
        "contract-harnesses":{},"contracts":[],"totals":{"standard-harnesses":names.len(),"contract-harnesses":0,"functions-under-contract":0}})
}
#[test]
fn invalid_inputs() {
    let good = inventory(&Names::from(["core::proof".into()]));
    let args = [
        ("/kani-version", json!("next")),
        (
            "/standard-harnesses/real.rs",
            json!(["core::proof", "core::proof"]),
        ),
        ("/standard-harnesses", json!({})),
        ("/totals/standard-harnesses", json!(2)),
        ("/contract-harnesses", json!({"new":["new::proof"]})),
        ("/standard-harnesses/real.rs", json!([null])),
    ]
    .map(|(p, v)| json!([change(&good, p, v)]));
    rejected(&calls(CI, "inventory_names", &args), "ValueError");
    let tmp = tempdir().unwrap();
    let cases = [
        json!({}),
        json!({"seconds":{}}),
        json!({"seconds":{"a":0}}),
        json!({"seconds":{"a":"__NAN__"}}),
        json!({"seconds":{"a":true}}),
    ];
    let rows = memory::batch(
        r#"
import sys,json
from pathlib import Path
from scripts import kani_ci as c
for path,payload in json.load(sys.stdin):
    c.DURATIONS=Path(path)
    c.DURATIONS.write_text(json.dumps(payload))
    try: c.measured_seconds()
    except ValueError as e: print(json.dumps(str(e)))
    else: print('null')
"#,
        &cases.map(|p| json!([tmp.path().join("times"), p])),
    );
    assert!(
        rows.iter()
            .all(|v| v.as_str().unwrap().contains("duration"))
    );
    for (name, bad) in [
        (
            "parse_part",
            &["0/3", "4/3", "1/0", "a/b", "01/2", "1/65", " 1/2", "1/2/3"][..],
        ),
        (
            "worker_count",
            &["0", "9", "-1", "1.5", "01", " 2", "two", "1/2", "a", ""],
        ),
        (
            "positive_seconds",
            &["0", "-1", "nan", "inf", "-inf", "5401", "5400.1"],
        ),
    ] {
        let rows = calls(
            CI,
            name,
            &bad.iter().map(|v| json!([v])).collect::<Vec<_>>(),
        );
        rejected(&rows, "ArgumentTypeError");
        let message = match name {
            "worker_count" => "workers",
            "positive_seconds" => "finite",
            _ => "part",
        };
        assert!(
            rows.iter()
                .all(|r| r["message"].as_str().unwrap().contains(message))
        );
    }
    let rows = calls(
        CI,
        "worker_count",
        &(1..=8).map(|i| json!([i.to_string()])).collect::<Vec<_>>(),
    );
    for (i, r) in rows.iter().enumerate() {
        assert_eq!(r["ok"], i + 1);
    }
}
#[test]
fn partitions() {
    let base = baseline();
    assert_eq!(base.len(), 140);
    assert_eq!(
        calls(CI, "inventory_names", &[json!([data(BASE)])])[0]["ok"],
        json!(base)
    );
    let meta = info();
    let shards = strings(&meta["shards"]);
    assert_eq!(
        shards,
        ["core", "flash", "routes", "speculative", "allocator"]
    );
    let targets = set(&meta["targets"]);
    let required = required();
    let all = &(&base | &targets) | &required;
    let mut cases = vec![json!([base, "all"]), json!([["only::core"], "flash"])];
    for names in [&base, &all] {
        cases.extend(shards.iter().map(|s| json!([names, s])));
    }
    let rows = calls(CI, "select_names", &cases);
    assert_eq!(rows[0]["ok"], json!(base));
    assert!(rows[1]["message"].as_str().unwrap().contains("zero"));
    let mut args = vec![json!([["b", "a"], [1, 1]])];
    let (groups, rest) = rows[2..].as_chunks::<5>();
    assert!(groups.len() == 2 && rest.is_empty());
    for (names, group) in [&base, &all].into_iter().zip(groups) {
        let mut flat = vec![];
        for row in group {
            let selected = strings(&row["ok"]);
            assert!(!selected.is_empty());
            for count in 1..=8 {
                for index in 1..=count {
                    args.push(json!([selected, [index, count]]));
                }
            }
            flat.extend(selected);
        }
        flat.sort();
        assert_eq!(flat, names.iter().cloned().collect::<Vec<_>>());
    }
    let parts = calls(CI, "select_part", &args);
    for (case, row) in args.iter().zip(parts) {
        let mut names = strings(&case[0]);
        names.sort();
        let index = case[1][0].as_u64().unwrap() as usize - 1;
        let count = case[1][1].as_u64().unwrap() as usize;
        if let Some(n) = mlxl3_regression::partition_size(names.len(), index, count) {
            let part = strings(&row["ok"]);
            assert_eq!(part.len(), n);
            assert_eq!(
                part,
                names
                    .into_iter()
                    .skip(index)
                    .step_by(count)
                    .collect::<Vec<_>>()
            );
        } else {
            assert!(row["message"].as_str().unwrap().contains("zero"));
        }
    }
    let rows = calls(
        CI,
        "shard_for",
        &[
            "new_module::new_proof",
            "flash_cache_profile::proof",
            "flash_support::grouped_route_verification::future_proof",
        ]
        .map(|s| json!([s])),
    );
    for (r, expected) in rows.iter().zip(["core", "allocator", "routes"]) {
        assert_eq!(r["ok"], expected);
    }
}
#[test]
fn measured() {
    let meta = info();
    let seconds: BTreeMap<String, f64> = serde_json::from_value(meta["seconds"].clone()).unwrap();
    let mut names = required();
    names.extend(set(&meta["targets"]));
    assert!(names.iter().all(|n| seconds.contains_key(n)));
    names.extend(baseline());
    names.extend(seconds.keys().cloned());
    let mut args = vec![];
    for count in 1..=16 {
        for i in 1..=count {
            args.push(json!([i, count, false]));
        }
    }
    args.push(json!([3, 12, true]));
    let rows = memory::batch(
        r#"
import sys,json
from scripts import kani_ci as c
for names,i in json.load(sys.stdin):
    if i[2]: names.reverse()
    print(json.dumps(c.select_balanced_part(names,i[:2],c.measured_seconds())))
"#,
        &args.iter().map(|a| json!([names, a])).collect::<Vec<_>>(),
    );
    let mut start = 0;
    for count in 1..=16 {
        let mut flat = vec![];
        for row in &rows[start..start + count] {
            let part = strings(row);
            assert!(!part.is_empty() && part.is_sorted());
            let load = part.iter().filter_map(|n| seconds.get(n)).sum::<f64>();
            assert!(
                load <= seconds.values().sum::<f64>() / count as f64
                    + seconds.values().copied().fold(0., f64::max)
                    + 1e-6
            );
            flat.extend(part);
        }
        if count == 12 {
            assert_eq!(rows[start + 2], *rows.last().unwrap());
        }
        start += count;
        flat.sort();
        assert_eq!(flat, names.iter().cloned().collect::<Vec<_>>());
    }
    let times = json!({"a":10,"b":6,"c":5,"d":4});
    let rows = calls(
        CI,
        "select_balanced_part",
        &[
            json!([["a", "b", "c", "d", "new"], [1, 2], times]),
            json!([["a", "b", "c", "d", "new"], [2, 2], times]),
            json!([["a"], [2, 2], times]),
        ],
    );
    assert_eq!(rows[0]["ok"], json!(["a", "c"]));
    assert_eq!(rows[1]["ok"], json!(["b", "d", "new"]));
    assert!(rows[2]["message"].as_str().unwrap().contains("zero"));
}
#[test]
fn matrix() {
    let workflow = text(".github/workflows/kani.yml");
    assert!(
        !text(".github/workflows/rust.yml")
            .to_lowercase()
            .contains("kani")
    );
    let re = Regex::new(r"(?m)^\s+- \{ shard: (\w+), part: (\d+), parts: (\d+) \}$").unwrap();
    let mut parts: Vec<_> = re
        .captures_iter(&workflow)
        .map(|m| {
            assert_eq!(&m[1], "all");
            (
                m[2].parse::<usize>().unwrap(),
                m[3].parse::<usize>().unwrap(),
            )
        })
        .collect();
    parts.sort();
    let count = parts.len();
    assert!(count > 0 && count <= required().len());
    assert_eq!(parts, (1..=count).map(|i| (i, count)).collect::<Vec<_>>());
    for flag in [
        "--shard ${{ matrix.shard }} --balance measured",
        "--part ${{ matrix.part }}/${{ matrix.parts }}",
    ] {
        assert!(workflow.contains(flag));
    }
    assert!(!workflow.contains("continue-on-error"));
    let workers: Vec<_> = Regex::new(r"--workers (\d+)")
        .unwrap()
        .captures_iter(&workflow)
        .map(|m| m[1].parse::<u64>().unwrap())
        .collect();
    assert_eq!(workers.len(), 1);
    assert!((1..=info()["workers"].as_u64().unwrap()).contains(&workers[0]));
    let paths: Names = Regex::new(r"(?m)^      - ([\w./*-]+)$")
        .unwrap()
        .captures_iter(&workflow)
        .map(|m| m[1].to_owned())
        .collect();
    for path in [
        "native/**",
        "Cargo.toml",
        "Cargo.lock",
        "build.rs",
        "scripts/kani_ci.py",
    ] {
        assert!(paths.contains(path));
    }
    for p in paths {
        assert!(super::workflows::exists(&p), "{p}");
    }
}
