use super::analysis::table;
use super::*;
const SOURCE: &str = "scripts/analyze_native_metal_trace.py";
const GPU: &str = "metal-gpu-intervals";
const ENCODERS: &str = "metal-application-encoders-list";
const CLOCK: &str = "start:start-time duration process";
const IDS: &str = "cmdbuffer-id:metal-command-buffer-id encoder-id:metal-command-buffer-id";
const LABEL: &str = "mlxl3.kernel/hc_mix_f32";
const COMPOSITE: &str = "mlxl3.kernel/prepare & mlxl3.kernel/qmv & mlxl3.kernel/prepare";
const BAD: [&str; 15] = [
    "",
    "mlxl3.kernel/a & Compute Command 0",
    "Compute Command 0 & mlxl3.kernel/a",
    "mlxl3.kernel/a & mlxl3.kernel/",
    "mlxl3.kernel/a & mlxl3.kernel/1x",
    "mlxl3.kernel/a & mlxl3.kernel/é",
    "mlxl3.kernel/a & mlxl3.kernel/a/b",
    "mlxl3.kernel/a &  & mlxl3.kernel/b",
    "mlxl3.kernel/a&mlxl3.kernel/b",
    "mlxl3.kernel/a &mlxl3.kernel/b",
    "mlxl3.kernel/a& mlxl3.kernel/b",
    "mlxl3.kernel/a  & mlxl3.kernel/b",
    " mlxl3.kernel/a & mlxl3.kernel/b",
    "mlxl3.kernel/a & mlxl3.kernel/b ",
    "mlxl3.kernel/a & mlxl3.kernel/b\n",
];

fn process(pid: usize) -> String {
    format!(r#"<process fmt="other-process (999999)"><pid>{pid}</pid></process>"#)
}
fn fixture(dir: &Path, label: &str, fault: &str) {
    fs::create_dir(dir).unwrap();
    let cb = |n| {
        format!(
            "<metal-command-buffer-id>{n}</metal-command-buffer-id><metal-command-buffer-id>{}</metal-command-buffer-id>",
            n + 1
        )
    };
    let clock = |a, b, pid| {
        format!(
            "<start-time>{a}</start-time><duration>{b}</duration>{}",
            process(pid)
        )
    };
    let mut gpu=[(0,10,10,0),(2,4,10,1),(0,10,10,0),(5,10,12,0),(20,5,14,0),(0,1000,10,0)].map(|(a,b,id,depth)|{
        let prefix=clock(a,if fault=="zero"{0}else{b},if b==1000{222}else{111});
        format!("{prefix}<metal-nesting-level>{depth}</metal-nesting-level><formatted-label>secret generic event</formatted-label><gpu-state>Active</gpu-state><gpu-channel-name>Compute</gpu-channel-name>{}",cb(id))
    });
    let encoder = |a, b, id, pid, label: &str| {
        format!(
            "{}<metal-event-name>Encoding</metal-event-name><metal-object-label>{}</metal-object-label>{}",
            clock(a, b, pid),
            label.replace('&', "&amp;"),
            cb(id)
        )
    };
    let mut encoders = vec![
        encoder(0, 3, 10, 111, label),
        encoder(2, 4, 12, 111, "Compute Command 0"),
        encoder(0, 3, 10, 222, "secret-other-kernel"),
    ];
    let p = process(111);
    let start = "<start-time>0</start-time>";
    match fault {
        "nested" => {
            for row in &mut gpu[..2] {
                *row = row.replace(&p, r#"<process ref="p1"/>"#);
            }
            gpu[0] = gpu[0].replace(
                "</formatted-label>",
                &format!(
                    "{}</formatted-label>",
                    p.replace("<process ", "<process id=\"p1\" ")
                ),
            );
        }
        "missing-ref" => gpu[0] = gpu[0].replace(&p, r#"<process ref="absent"/>"#),
        "cycle" => gpu[0] = gpu[0].replace(&p, r#"<process id="cycle" ref="cycle"/>"#),
        "type-ref" => {
            gpu[0] = gpu[0]
                .replace("<start-time>", "<start-time id=\"a\">")
                .replace(&p, r#"<process ref="a"/>"#)
        }
        "duplicate-id" => {
            gpu[0] = gpu[0]
                .replace("<start-time>", "<start-time id=\"a\">")
                .replace("<duration>", "<duration id=\"a\">")
        }
        "ref-content" => {
            gpu[0] = gpu[0].replace("<process ", "<process id=\"p\" ");
            gpu[1] = gpu[1].replace("<process ", "<process ref=\"p\" ");
        }
        "cell" => gpu[0] = gpu[0].replace(start, "<unexpected>0</unexpected>"),
        "width" => gpu[0] = gpu[0].replace(start, ""),
        "negative-duration" => gpu[0] = gpu[0].replace("<duration>10", "<duration>-1"),
        "bad-integer" => gpu[0] = gpu[0].replace("-id>10<", "-id>0x10<"),
        "conflict" => encoders.push(encoder(0, 3, 10, 111, "mlxl3.kernel/different")),
        "ok" | "schema" | "column" | "zero" => (),
        _ => unreachable!(),
    }
    let mut xml = table(
        GPU,
        &format!(
            "{CLOCK} event-depth:metal-nesting-level event-label:formatted-label state:gpu-state channel-name:gpu-channel-name {IDS}"
        ),
        &gpu,
    );
    if fault == "schema" {
        xml = xml.replace(GPU, "unexpected");
    }
    if fault == "column" {
        xml = xml.replace(
            "<engineering-type>start-time",
            "<engineering-type>unexpected",
        );
    }
    fs::write(dir.join(format!("{GPU}.xml")), xml).unwrap();
    fs::write(
        dir.join(format!("{ENCODERS}.xml")),
        table(
            ENCODERS,
            &format!("{CLOCK} event-type:metal-event-name encoder-label:metal-object-label {IDS}"),
            &encoders,
        ),
    )
    .unwrap();
    let shaders = [
        (111, "registered_but_not_running"),
        (222, "secret-other-shader"),
    ]
    .map(|(pid, s)| {
        format!(
            "{}<metal-object-label>{s}</metal-object-label>",
            process(pid)
        )
    });
    for (name, cols, rows) in [
        (
            "metal-shader-profiler-shader-list",
            "process name:metal-object-label",
            shaders.as_slice(),
        ),
        ("metal-shader-profiler-intervals", CLOCK, &[]),
    ] {
        fs::write(dir.join(format!("{name}.xml")), table(name, cols, rows)).unwrap();
    }
}
fn analyze(args: &[Value]) -> Vec<Value> {
    memory::batch(
        r#"
import sys,json
from pathlib import Path
from scripts.analyze_native_metal_trace import analyze
for folder,pid in json.load(sys.stdin):
    try: r=analyze(Path(folder),pid)
    except ValueError as e: r=str(e)
    print(json.dumps(r,allow_nan=False))
"#,
        args,
    )
}
#[test]
fn attribution() {
    let tmp = tempdir().unwrap();
    let mut cases = Vec::new();
    for label in [LABEL, COMPOSITE, "hc_mix_f32"].into_iter().chain(BAD) {
        let dir = tmp.path().join(cases.len().to_string());
        fixture(&dir, label, "ok");
        cases.push(json!([dir, 111]));
    }
    let nested = tmp.path().join("nested");
    fixture(&nested, LABEL, "nested");
    cases.push(json!([nested, 111]));
    let rows = analyze(&cases);
    let r = &rows[0];
    assert_eq!(
        r["GPU"],
        json!({"total_rows":6,"target_rows":5,"active_rows":5,"states":{"Active":5},"depths":{"0":4,"1":1},"channels":{"Compute":5},
        "raw_duration_ns":39,"per_encoder_union_sum_ns":25,"global_interval_union_ns":20,"within_encoder_overlap_ns":14,"cross_encoder_overlap_ns":5,"observed_span_ns":25}),
        "{r}"
    );
    assert_eq!(r["join"]["matched_GPU_rows"], 4);
    assert_eq!(r["join"]["unmapped_GPU_encoders"], 1);
    assert_eq!(r["CPU_encoding"]["raw_duration_ns"], 7);
    assert_eq!(r["shader_metadata"]["target_rows"], 1);
    assert_eq!(
        r["shader_timeline"],
        json!({"target_rows":0,"timing_analyzed":false})
    );
    for s in [
        "secret",
        "other-process",
        "999999",
        "registered_but_not_running",
        tmp.path().to_str().unwrap(),
    ] {
        assert!(!r.to_string().contains(s));
    }
    let mut group = json!({"encoders":1,"gpu_intervals":3,"raw_duration_ns":24,"interval_union_ns":10,"per_encoder_union_sum_ns":10});
    group["declared_single_dispatch_encoder_kernel"] = json!("hc_mix_f32");
    assert_eq!(r["named_encoder_groups"], json!([group]));
    group
        .as_object_mut()
        .unwrap()
        .remove("declared_single_dispatch_encoder_kernel");
    group["declared_kernel_sequence"] = json!(["prepare", "qmv", "prepare"]);
    assert_eq!(rows[1]["aggregated_encoder_groups"], json!([group]));
    assert_eq!(rows[1]["named_encoder_groups"], json!([]));
    for r in &rows[..2] {
        assert_eq!(
            r["unknown_or_unmapped"],
            json!({"GPU_intervals":2,"interval_union_ns":15})
        );
    }
    for (i, r) in rows[2..rows.len() - 1].iter().enumerate() {
        assert_eq!(r["named_encoder_groups"], json!([]));
        if i >= 13 {
            assert_eq!(
                r["aggregated_encoder_groups"][0]["declared_kernel_sequence"],
                json!(["a", "b"])
            );
        } else {
            assert_eq!(r["aggregated_encoder_groups"], json!([]));
            assert_eq!(r["unknown_or_unmapped"]["GPU_intervals"], 5);
        }
    }
    assert_eq!(rows.last().unwrap()["GPU"]["target_rows"], 5);
    for (i, r) in rows[..2].iter().enumerate() {
        let dir = tmp.path().join(i.to_string());
        let path = dir.join("report.json");
        let cli = |name: &str| {
            run(
                python()
                    .arg(root().join(SOURCE))
                    .current_dir(&dir)
                    .args([".", "--pid", "111", "--output", name]),
                10,
            )
        };
        let out = cli("report.json");
        assert!(out.status.success(), "{out:?}");
        let actual = report(&path);
        assert_eq!(actual["GPU"], r["GPU"]);
        assert_eq!(
            actual["aggregated_encoder_groups"],
            r["aggregated_encoder_groups"]
        );
        let bytes = fs::read(&path).unwrap();
        assert!(!cli("report.json").status.success());
        assert_eq!(fs::read(path).unwrap(), bytes);
        fs::write(dir.join(format!("{GPU}.xml")), "<broken>").unwrap();
        assert_eq!(cli("failed.json").status.code(), Some(1));
        let failure = report(&dir.join("failed.json"));
        assert!(failure["status"] == "failed" && failure["kernel_attribution"] == "not_validated");
        assert!(fs::read_dir(dir).unwrap().all(|p| {
            !p.unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(".trace-")
        }));
    }
}
#[test]
fn malformed() {
    let tmp = tempdir().unwrap();
    let mut cases = vec![json!([tmp.path(), 111])];
    for fault in [
        "zero",
        "missing-ref",
        "cycle",
        "type-ref",
        "duplicate-id",
        "ref-content",
        "schema",
        "column",
        "cell",
        "width",
        "negative-duration",
        "bad-integer",
        "conflict",
    ] {
        let dir = tmp.path().join(fault);
        fixture(&dir, LABEL, fault);
        cases.push(json!([dir, 111]));
    }
    let dir = tmp.path().join("valid");
    fixture(&dir, LABEL, "ok");
    cases.extend([json!(0), json!(-1), json!(true), json!(999)].map(|pid| json!([dir, pid])));
    let rows = analyze(&cases);
    assert!(rows.iter().all(Value::is_string));
    assert!(rows[0].as_str().unwrap().contains("missing input"));
    assert!(rows[1].as_str().unwrap().contains("positive active"));
}
#[test]
fn labels() {
    let names = ["a", "Z", "_", "a1"];
    let mut args = vec![];
    let mut expected = vec![];
    for len in 1..=3 {
        for mut n in 0..4usize.pow(len) {
            let labels: Vec<_> = (0..len)
                .map(|_| {
                    let s = names[n % 4];
                    n /= 4;
                    s
                })
                .collect();
            args.push(json!([format!(
                "mlxl3.kernel/{}",
                labels.join(" & mlxl3.kernel/")
            )]));
            expected.push(json!({"ok":labels}));
        }
    }
    assert_eq!(args.len(), 84);
    args.extend(BAD.map(|s| json!([s])));
    args.push(json!([null]));
    expected.resize(args.len(), json!({"ok":null}));
    assert_eq!(calls(SOURCE, "_kernel_sequence", &args), expected);
    let mut args = vec![json!([null])];
    args.extend(
        [
            "",
            "hc",
            "mlxl3.kernel/",
            "mlxl3.kernel/a/b",
            "mlxl3.kernel/a b",
            "mlxl3.kernel/é",
            "mlxl3.kernel/1x",
        ]
        .map(|s| json!([s])),
    );
    assert_eq!(
        calls(SOURCE, "_kernel", &args),
        vec![json!({"ok":null}); args.len()]
    );
}
#[test]
fn intervals() {
    use std::collections::BTreeSet;
    let pairs: Vec<_> = (-3..=3)
        .flat_map(|a| (a..=3).map(move |b| (a, b)))
        .collect();
    let mut cases: Vec<_> = pairs
        .iter()
        .flat_map(|&p| pairs.iter().map(move |&q| vec![p, q]))
        .collect();
    assert_eq!(cases.len(), 784);
    let mut seed = 7503u32;
    let mut next = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed >> 8
    };
    for _ in 0..500 {
        let n = next() % 8;
        cases.push(
            (0..n)
                .map(|_| {
                    let (a, b) = ((next() % 21) as i32 - 10, (next() % 21) as i32 - 10);
                    (a.min(b), a.max(b))
                })
                .collect(),
        );
    }
    cases.push(vec![]);
    let mut args: Vec<_> = cases.iter().map(|v| json!([v])).collect();
    args.push(json!([[[2, 1]]]));
    let rows = calls(SOURCE, "interval_union_ns", &args);
    for (intervals, row) in cases.iter().zip(&rows) {
        let covered: BTreeSet<_> = intervals.iter().flat_map(|&(a, b)| a..b).collect();
        assert_eq!(row["ok"], covered.len(), "{intervals:?}");
    }
    let error = rows.last().unwrap();
    assert!(
        error["error"] == "ValueError" && error["message"].as_str().unwrap().contains("reversed")
    );
}
