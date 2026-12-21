use super::*;
const MODULE: &str = "quantize_lfm25_modal";

#[test]
fn recipe() {
    let source = "source with spaces; $(false)";
    let args = [false, true].map(|probe| json!([source, "work", "output", probe]));
    for (r, (h, w)) in calls(MODULE, "conversion_command", &args)
        .iter()
        .zip([("250", "2048"), ("16", "128")])
    {
        let argv = r["ok"].as_array().unwrap();
        for (flag, want) in [
            ("-i", source),
            ("-b", "4"),
            ("-hb", "16"),
            ("-cb", "mcg"),
            ("-cr", h),
            ("-cc", w),
            ("--out_scales", "auto"),
        ] {
            let i = argv.iter().position(|v| v == flag).unwrap();
            assert_eq!(argv[i + 1], want);
        }
        assert!(argv.contains(&json!("--hq")) && !argv.contains(&json!("--resume")));
    }
}

#[test]
fn approvals_and_sources() {
    let tmp = tempdir().unwrap();
    let mut args = Vec::new();
    let root = tmp.path();
    for name in ["v2", "v3"] {
        fs::create_dir(root.join(name)).unwrap();
        fs::write(root.join(name).join("original"), name).unwrap();
    }
    for name in ["v2", "v3", "../outside"] {
        args.push(json!([root, "convert", name]));
    }
    for (i, approval) in [
        Value::Null,
        json!([]),
        json!({"status":"failed"}),
        json!({"status":"passed","converter_commit":"wrong"}),
    ]
    .into_iter()
    .enumerate()
    {
        let dir = root.join(i.to_string());
        fs::create_dir(&dir).unwrap();
        if !approval.is_null() {
            save(&dir, "probe-approved.json", approval);
        }
        args.push(json!([dir, "convert", "v2"]));
    }
    let pinned = json!({"quantize.py":sha("pinned source")});
    for name in ["ok", "changed", "missing"] {
        let dir = root.join(name);
        fs::create_dir(&dir).unwrap();
        if name != "missing" {
            fs::write(
                dir.join("quantize.py"),
                if name == "ok" {
                    "pinned source"
                } else {
                    "different converter"
                },
            )
            .unwrap();
        }
        args.push(json!([dir, "source", pinned]));
    }
    let rows = batch(
        r#"
import json,sys,types
from pathlib import Path
sys.path.insert(0,'scripts')
import quantize_lfm25_modal as m
for folder,kind,arg in json.load(sys.stdin):
    commits=[]
    m.DATA=Path(folder)
    m.volume=types.SimpleNamespace(commit=lambda:commits.append(True))
    try:
        if kind=='source':
            m.SOURCE_HASHES=arg
            result=m.check_converter_sources(m.DATA)
        else: result=m.convert_model(candidate=arg)
    except (ValueError,AttributeError,FileNotFoundError,FileExistsError) as e: result=type(e).__name__
    print(json.dumps([result,len(commits)]))
"#,
        &args,
    );
    for (i, r) in rows.iter().enumerate() {
        if i == 7 {
            assert_eq!(r[0], pinned);
        } else {
            assert_eq!(
                r[0],
                match i {
                    0 | 1 => "FileExistsError",
                    3 | 9 => "FileNotFoundError",
                    4 => "AttributeError",
                    _ => "ValueError",
                }
            );
        }
        if (3..=6).contains(&i) {
            assert!(r[1].as_u64().unwrap() > 0);
            let dir = root.join((i - 3).to_string()).join("v2");
            let data = report(&dir.join("report.json"));
            assert_eq!(data["status"], "failed");
            assert_eq!(data["publication"], false);
            assert!(!dir.join("output").exists());
        }
    }
    for name in ["v2", "v3"] {
        assert_eq!(
            fs::read_to_string(root.join(name).join("original")).unwrap(),
            name
        );
    }
}

#[test]
fn live_log() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let literal = "literal 'quote' $(exit 8); `exit 9`";
    let log = dir.join("log 'literal'; $(false)");
    let script = r#"
import sys,subprocess
from pathlib import Path
sys.path.insert(0,'scripts')
from quantize_lfm25_modal import run_logged
try: run_logged(sys.argv[3:],Path(sys.argv[1]),float(sys.argv[2]))
except subprocess.CalledProcessError as e: sys.exit(e.returncode)
except subprocess.TimeoutExpired: sys.exit(124)
"#;
    let command = |args: &[&str], budget: &str| {
        run(
            python()
                .args(["-c", script])
                .arg(&log)
                .arg(budget)
                .args(args),
            12,
        )
    };
    let out = command(&["/bin/echo", literal], "5");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(fs::read_to_string(&log).unwrap().trim(), literal);
    let out = command(&["/bin/sh", "-c", "echo failed; exit 7"], "5");
    assert_eq!(out.status.code(), Some(7));
    assert_eq!(fs::read_to_string(&log).unwrap().trim(), "failed");
    let path = dir.join("pid");
    let out = command(
        &[
            "/bin/sh",
            "-c",
            "sleep 60 & echo $! > \"$1\"; wait",
            "sh",
            path.to_str().unwrap(),
        ],
        "1",
    );
    let pid = fs::read_to_string(path).unwrap().trim().parse().unwrap();
    let child = Pid::from_raw(pid).unwrap();
    let start = Instant::now();
    while test_kill_process(child) != Err(rustix::io::Errno::SRCH) {
        let state = run(
            Command::new("ps").args(["-o", "stat=", "-p", &pid.to_string()]),
            2,
        );
        if state.stdout.trim().starts_with('Z') {
            break;
        }
        if start.elapsed() >= Duration::from_secs(1) {
            let _ = rustix::process::kill_process(child, Signal::KILL);
            panic!("live descendant {pid}");
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(out.status.code(), Some(124), "{out:?}");
}
