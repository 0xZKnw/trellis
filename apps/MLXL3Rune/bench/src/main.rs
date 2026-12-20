use serde_json::{Value, json};
use std::{env, fs, path::Path};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const SCENARIOS: [&str; 4] = ["home", "empty", "chat", "long"];

fn uid(n: usize) -> String {
    format!("5EED0000-0000-4000-8000-{n:012X}")
}

fn conversation(n: usize, title: &str, pairs: usize, day: usize) -> Value {
    let mut messages = Vec::new();
    for i in 0..pairs {
        let id = 10_000 + n * 1000 + 2 * i;
        let question = format!(
            "Question {}: how does {} behave on this machine?",
            i + 1,
            title.to_lowercase()
        );
        messages.push(json!({"id":uid(id),"role":"user","content":question,"thinking":"","wasStreaming":false}));
        messages.push(json!({"id":uid(id+1),"role":"assistant","content":include_str!("../answer.md"),"thinking":"Check the numbers first, then answer briefly.","wasStreaming":false}));
    }
    json!({"id":uid(n),"title":title,"messages":messages,
        "createdAt":format!("2026-12-{day:02}T09:00:00Z"),"updatedAt":format!("2026-12-{day:02}T10:00:00Z")})
}

fn seed(mode: &str) -> Result<Value> {
    let selected = match mode {
        "home" | "empty" => None,
        "chat" => Some(uid(1)),
        "long" => Some(uid(2)),
        _ => return Err("unknown scenario".into()),
    };
    let mut chats = Vec::new();
    if mode != "empty" {
        chats.push(conversation(1, "Rune for MLXL3 Desktop", 3, 8));
        chats.push(conversation(2, "Long design review", 100, 7));
        for (i, title) in [
            "Prefill sub-blocks",
            "EXL3 4bpw on the M5",
            "Windows installer",
            "MTP draft tuning",
            "LoRA adapters at runtime",
            "Release notes 2.5.20",
            "Qwen3.6 vision",
            "KV cache budget",
            "Sidebar density",
            "Bridge smoke test",
            "Speculative decoding",
            "Chat template tags",
            "Kani harness for router",
        ]
        .iter()
        .enumerate()
        {
            chats.push(conversation(10 + i, title, 1, 1 + i % 6));
        }
    }
    Ok(
        json!({"version":2,"selectedConversationID":selected,"selectedModelName":"Qwen3.6-35B-A3B-EXL3-4bpw",
        "conversations":chats,"temperature":0.2,"topK":80,"repetitionPenalty":1.05,"systemPrompt":""}),
    )
}

const METRICS: &[(&str, &str, &str)] = &[
    ("launch → window (s)", "", "launch_to_window_s"),
    ("footprint at window (MiB)", "", "footprint_mib_at_window"),
    ("idle: app CPU (%)", "idle", "cpu_pct"),
    ("idle: app power (mW)", "idle", "power_mw"),
    ("idle: app GPU (%)", "idle", "gpu_pct"),
    ("idle: footprint (MiB)", "idle", "footprint_mib_end"),
    (
        "idle: WindowServer CPU − baseline (pts)",
        "idle",
        "windowserver_cpu_pct",
    ),
    (
        "idle: WindowServer GPU − baseline (pts)",
        "idle",
        "windowserver_gpu_pct",
    ),
    ("stream: app CPU (%)", "stream", "cpu_pct"),
    ("stream: app CPU time (s)", "stream", "cpu_s"),
    ("stream: app instructions (G)", "stream", "instructions_g"),
    ("stream: app power (mW)", "stream", "power_mw"),
    ("stream: app GPU (%)", "stream", "gpu_pct"),
    ("stream: footprint max (MiB)", "stream", "footprint_mib_max"),
    ("stream: helpers CPU (%)", "stream", "helpers_cpu_pct"),
    (
        "stream: helpers footprint (MiB)",
        "stream",
        "helpers_footprint_mib_end",
    ),
    (
        "stream: WindowServer CPU − baseline (pts)",
        "stream",
        "windowserver_cpu_pct",
    ),
    (
        "stream: WindowServer GPU − baseline (pts)",
        "stream",
        "windowserver_gpu_pct",
    ),
    ("Return → complete (s)", "", "return_to_complete_s"),
    ("after reply: app CPU (%)", "after", "cpu_pct"),
    ("after reply: footprint (MiB)", "after", "footprint_mib_end"),
];

fn metric(r: &Value, phase: &str, key: &str) -> Option<f64> {
    let source = if phase.is_empty() {
        r
    } else {
        r["phases"]
            .as_array()?
            .iter()
            .find(|p| p["name"] == phase)?
    };
    let mut value = source[key].as_f64()?;
    if key.starts_with("windowserver_") {
        value -= r["baseline"][key].as_f64()?
    }
    value.is_finite().then_some(value)
}

fn middle(n: usize) -> Option<(usize, usize)> {
    n.checked_sub(1).map(|last| (last / 2, n / 2))
}

#[cfg(kani)]
#[kani::proof]
fn median_indices() {
    let n: usize = kani::any();
    if let Some((a, b)) = middle(n) {
        assert!(a <= b && b < n && b - a == 1 - n % 2 && a == n - 1 - b);
        kani::cover!(n == usize::MAX);
        kani::cover!(a != b);
    } else {
        assert_eq!(n, 0);
        kani::cover!(n == 0);
    }
}

fn cell(mut values: Vec<f64>) -> String {
    let Some((a, b)) = middle(values.len()) else {
        return "—".into();
    };
    values.sort_by(f64::total_cmp);
    let median = values[a].midpoint(values[b]);
    let low = values[0];
    let high = values[values.len() - 1];
    let size = low.abs().max(high.abs());
    let d = if size < 10. {
        2
    } else if size < 1000. {
        1
    } else {
        0
    };
    format!("{median:.d$} [{low:.d$}–{high:.d$}] n={}", values.len())
}

fn load(path: &Path) -> Value {
    fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .filter(|r| r["ok"].is_boolean())
        .unwrap_or_else(|| json!({"ok":false,"error":"unreadable result.json"}))
}

fn summarize(root: &Path) -> Result<Value> {
    let mut paths = Vec::new();
    for e in root.read_dir()? {
        let path = e?.path();
        if path.is_dir() && (path.join("result.json").exists() || path.join("home").is_dir()) {
            paths.push(path)
        }
    }
    paths.sort();
    if paths.is_empty() {
        return Err("no runs".into());
    }
    let mut runs = Vec::new();
    let mut measured = Vec::new();
    println!("## Runs");
    for path in paths {
        let name = path.file_name().unwrap().to_string_lossy();
        let r = load(&path.join("result.json"));
        let ok = r["ok"] == true;
        let state = if ok {
            "ok".into()
        } else {
            format!("FAILED: {}", r["error"].as_str().unwrap_or("None"))
        };
        println!("- {name}: {state}");
        runs.push(json!({"dir":name,"ok":ok,"error":r["error"]}));
        if ok && name.split('-').next() != Some("warmup") {
            measured.push(r)
        }
    }
    let mut summary = json!({});
    for scenario in SCENARIOS {
        println!(
            "\n## {scenario}\n\n| metric | SwiftUI 2.5.20 (A) | Rune prototype (B) |\n|---|---|---|"
        );
        for &(name, phase, key) in METRICS {
            let [a, b] = ["swift", "rune"].map(|label| {
                let values: Vec<_> = measured
                    .iter()
                    .filter(|r| r["scenario"] == scenario && r["label"] == label)
                    .filter_map(|r| metric(r, phase, key))
                    .collect();
                summary[scenario][name][label] = json!(values);
                cell(values)
            });
            if a != "—" || b != "—" {
                println!("| {name} | {a} | {b} |")
            }
        }
    }
    Ok(json!({"runs":runs,"summary":summary}))
}

#[cfg(target_os = "macos")]
fn trace(seconds: f64, out: &str, cmd: &[String]) -> Result<()> {
    use std::{
        process::{Command, Stdio},
        thread,
        time::{Duration, Instant},
    };
    if !seconds.is_finite() || !(0.0..=86400.).contains(&seconds) || seconds == 0. || cmd.is_empty()
    {
        return Err("invalid duration or command".into());
    }
    let mut child = Command::new(&cmd[0])
        .args(&cmd[1..])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let start = Instant::now();
    let mut rows = Vec::new();
    let pid = child.id() as i32;
    let result = loop {
        match child.try_wait() {
            Ok(Some(_)) => break Ok(()),
            Err(e) => break Err(e),
            Ok(None) => {}
        }
        if start.elapsed().as_secs_f64() >= seconds {
            break Ok(());
        }
        let mut buf = std::mem::MaybeUninit::<libc::rusage_info_v0>::uninit();
        // Darwin writes a complete rusage_info_v0 only on a successful call.
        if unsafe { libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V0, buf.as_mut_ptr().cast()) } == 0
        {
            let bytes = unsafe { buf.assume_init() }.ri_phys_footprint;
            rows.push((
                (start.elapsed().as_secs_f64() * 1000.).round() / 1000.,
                (bytes as f64 / 1048576. * 10.).round() / 10.,
            ));
        }
        thread::sleep(Duration::from_millis(50));
    };
    if matches!(child.try_wait(), Ok(None)) {
        // The unreaped child still owns this pid.
        unsafe { libc::kill(pid, libc::SIGTERM) };
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline && matches!(child.try_wait(), Ok(None)) {
            thread::sleep(Duration::from_millis(20))
        }
    }
    let _ = child.kill();
    let exit = child.wait()?;
    result?;
    let Some(peak) = rows.iter().reduce(|a, b| if b.1 > a.1 { b } else { a }) else {
        fs::write(
            out,
            json!({"ok":false,"error":"no samples","exit":exit.code()}).to_string(),
        )?;
        return Err("no samples".into());
    };
    let end = rows.last().unwrap();
    fs::write(
        out,
        json!({"ok":true,"cmd":cmd,"samples":rows,"peak":peak,"end":end}).to_string(),
    )?;
    println!(
        "peak {} MiB at {} s, end {} MiB at {} s, {} samples",
        peak.1,
        peak.0,
        end.1,
        end.0,
        rows.len()
    );
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.as_slice() {
        [op, path, mode] if op == "seed" => fs::write(path, serde_json::to_vec_pretty(&seed(mode)?)?)?,
        [op, path] if op == "status" => {
            let r = load(Path::new(path));
            println!("{} {}", if r["ok"] == true {"True"} else {"False"}, r["error"].as_str().unwrap_or(""));
        }
        [op, path, rest @ ..] if op == "summarize" && rest.len() <= 1 => {
            let report = summarize(Path::new(path))?;
            if let Some(out) = rest.first() {
                fs::write(out, serde_json::to_vec_pretty(&report)?)?;
            }
        }
        #[cfg(target_os = "macos")]
        [op, secs, path, sep, cmd @ ..] if op == "trace" && sep == "--" => trace(secs.parse()?, path, cmd)?,
        _ => return Err("expected seed OUT MODE | status FILE | summarize DIR [OUT] | trace SECONDS OUT -- EXE [ARGS...]".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn incomplete_runs_and_warmups_do_not_enter_the_median() {
        let dir = env::temp_dir().join(format!("rune-bench-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        assert!(summarize(&dir).is_err());
        for (name, value) in [("warmup-a", 123), ("1-a", 5)] {
            fs::create_dir(dir.join(name)).unwrap();
            let report =
                json!({"ok":true,"scenario":"chat","label":"rune","launch_to_window_s":value});
            fs::write(dir.join(name).join("result.json"), report.to_string()).unwrap();
        }
        fs::create_dir_all(dir.join("2-a/home")).unwrap();
        let result = summarize(&dir).unwrap();
        fs::remove_dir_all(dir).unwrap();
        assert_eq!(result["runs"][1]["ok"], false);
        assert_eq!(
            result["summary"]["chat"]["launch → window (s)"]["rune"],
            json!([5.0])
        );
    }
    #[test]
    fn histories() {
        assert!(seed("other").is_err());
        assert_eq!(seed("empty").unwrap()["conversations"], json!([]));
        for (mode, i, n) in [("chat", 0, 6), ("long", 1, 200)] {
            let ws = seed(mode).unwrap();
            let chat = &ws["conversations"][i];
            assert_eq!(ws["selectedConversationID"], chat["id"]);
            assert_eq!(chat["messages"].as_array().unwrap().len(), n);
        }
    }
    #[test]
    fn statistics() {
        assert_eq!(cell(vec![]), "—");
        assert_eq!(cell(vec![5., 1., 4., 3.]), "3.50 [1.00–5.00] n=4");
        let r = json!({"phases":[{"name":"idle","windowserver_cpu_pct":2}],"baseline":{"windowserver_cpu_pct":5}});
        assert_eq!(metric(&r, "idle", "windowserver_cpu_pct"), Some(-3.));
        assert_eq!(metric(&r, "stream", "windowserver_cpu_pct"), None);
    }
}
