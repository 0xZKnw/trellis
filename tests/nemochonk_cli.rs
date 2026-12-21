use std::{fs, process::Command};

#[cfg(all(feature = "mlx", feature = "chat"))]
#[test]
#[ignore = "physical Apple GPU and Nano SC 2.12 or Henk0o 2.045 bpw snapshot required"]
fn desktop_bridge_recovers_and_streams_a_text_turn() -> anyhow::Result<()> {
    use serde_json::json;
    let path = std::env::var("NEMO_TEST_SNAPSHOT")?;
    let mtp = std::env::var_os("MLXL3_NEMO_MTP_HEAD").is_some();
    let depth = match std::env::var("MLXL3_NEMO_MTP_WINDOW").as_deref() {
        Ok("mtp2" | "mtp2-k2") => 2,
        _ => 1,
    };
    let requests = [
        json!({"type":"generate","request_id":"bad","messages":[{"role":"user","content":"describe","images":["x"]}]}),
        json!({"type":"generate","request_id":"ok","max_tokens":-1,"temperature":0.0,"reasoning_effort":"none",
            "mtp":true,"mtp_depth":depth,"repetition_penalty":1.0,
            "messages":[{"role":"user","content":"Quelle est la capitale de la France ?"}]}),
        json!({"type":"shutdown"}),
    ];
    let events = run_bridge(&path, "37", &requests)?;
    assert_eq!(events[1]["type"], "ready");
    assert_eq!(events[1]["context_limit"], 37);
    assert_eq!(events[1]["mtp_supported"], mtp);
    let mode = events
        .iter()
        .find(|e| e["type"] == "generation_mode" && e["request_id"] == "ok")
        .unwrap();
    assert_eq!(mode["mtp_active"], mtp);
    assert_eq!(mode["mtp_depth"], usize::from(mtp) * depth);
    assert_eq!(events[2]["type"], "error");
    assert_eq!(events[2]["request_id"], "bad");
    let answer: String = events
        .iter()
        .filter(|v| v["type"] == "delta" && v["request_id"] == "ok" && v["phase"] == "answer")
        .map(|v| v["text"].as_str().unwrap())
        .collect();
    assert!(answer.contains("Paris"), "{events:?}");
    let done = events.last().unwrap();
    assert_eq!(done["type"], "complete");
    assert_eq!(done["request_id"], "ok");
    assert_eq!(done["assistant_context"], answer);
    let prompt = done["stats"]["prompt_tokens"].as_u64().unwrap();
    assert_eq!(prompt, 25);
    let verified = done["stats"]["mtp_proposed"].as_u64().unwrap();
    let accepted = done["stats"]["mtp_accepted"].as_u64().unwrap();
    let windows = done["stats"]["mtp_windows"].as_u64().unwrap();
    let bonus = done["stats"]["mtp_bonus"].as_u64().unwrap();
    let bundled = std::env::var("MLXL3_NEMO_MTP_HEAD").as_deref() == Ok("bundled");
    let default_sc = bundled && std::env::var_os("MLXL3_NEMO_MTP_WINDOW").is_none();
    let paired = default_sc
        || matches!(
            std::env::var("MLXL3_NEMO_MTP_WINDOW").as_deref(),
            Ok("2" | "2-io" | "auto" | "compact" | "compact-io" | "hybrid" | "mtp2" | "mtp2-k2")
        );
    assert_eq!(windows > 0, paired);
    assert_eq!(
        done["stats"]["prefill_mode"],
        if paired { "paired" } else { "sequential" }
    );
    assert_eq!(done["stats"]["nano_new_block_tokens"], 0);
    let compact = default_sc
        || matches!(
            std::env::var("MLXL3_NEMO_MTP_WINDOW").as_deref(),
            Ok("compact" | "compact-io" | "hybrid" | "mtp2" | "mtp2-k2")
        );
    let vocab = if compact { 40960 } else { 262144 };
    assert_eq!(done["stats"]["mtp_draft_vocab"], vocab * usize::from(mtp));
    assert_eq!(bonus > 0, paired);
    assert_eq!(
        done["stats"]["mtp_prefill_pairs"],
        if paired { (prompt - 1) / 2 } else { 0 }
    );
    assert!(bonus <= depth as u64 * windows && windows <= verified && bonus <= accepted);
    if depth == 2 {
        let prefix = done["stats"]["mtp_triple_prefix"].as_array().unwrap();
        assert_eq!(prefix.len(), 3);
        assert!((1..=windows).contains(&prefix.iter().map(|n| n.as_u64().unwrap()).sum()));
    }
    assert!(accepted <= verified);
    assert_eq!(verified > 0, mtp);
    assert!((1..=24).contains(&done["stats"]["generated_tokens"].as_u64().unwrap()));
    Ok(())
}

#[cfg(all(feature = "mlx", feature = "chat"))]
#[test]
#[ignore = "physical Apple GPU and Nano SC 2.12 or Henk0o 2.045 bpw snapshot required"]
fn nemo_answers_in_french() -> anyhow::Result<()> {
    let path = std::env::var_os("NEMO_TEST_SNAPSHOT")
        .ok_or_else(|| anyhow::anyhow!("set NEMO_TEST_SNAPSHOT to the local checkpoint"))?;
    let out = Command::new(env!("CARGO_BIN_EXE_trellis"))
        .arg("nemo")
        .arg(path)
        .args(["-p", "Quelle est la capitale de la France ?", "-n", "24"])
        .output()?;
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let answer = String::from_utf8(out.stdout)?;
    assert!(answer.contains("Paris"), "{answer}");
    let stats: serde_json::Value = serde_json::from_slice(&out.stderr)?;
    assert_eq!(stats["prompt_tokens"], 13);
    let expected = if std::env::var("MLXL3_NEMO_MTP_HEAD").as_deref() == Ok("bundled") {
        assert_eq!(stats["mtp_active"], true);
        assert!(stats["mtp_windows"].as_u64().unwrap() > 0);
        [0, 313, 0]
    } else if std::env::var("MLXL3_NEMO_MTP_TILES").as_deref() == Ok("1") {
        [169, 144, 0]
    } else if stats["mtp_prefill_pairs"] == 6 {
        [0, 1, 312]
    } else {
        [0, 0, 0]
    };
    assert_eq!(stats["mtp_tile_counts"], serde_json::json!(expected));
    let ids = stats["ids"].as_array().unwrap();
    assert!(!ids.is_empty() && ids.len() <= 24);
    assert_eq!(stats["tokens"], ids.len());
    assert!(ids.iter().all(|id| id.as_u64().unwrap() < 262144));
    Ok(())
}

#[cfg(all(feature = "mlx", feature = "chat"))]
#[test]
#[ignore = "physical Apple GPU and pinned Henk0o 2.045 bpw snapshot required"]
fn rainbow_continues_after_final_ffn_overflow() -> anyhow::Result<()> {
    use std::{
        thread,
        time::{Duration, Instant},
    };
    let path = std::env::var("NEMO_TEST_SNAPSHOT")?;
    let dir = tempfile::tempdir()?;
    let out = dir.path().join("answer");
    let log = dir.path().join("stats");
    let prompt =
        "Explique en français, en trois paragraphes détaillés, comment se forme un arc-en-ciel.";
    let mut child = Command::new(env!("CARGO_BIN_EXE_mlxl3-rs"))
        .env("MLXL3_HOME", dir.path())
        .env("MLXL3_NEMO_DECODE", "32")
        .env("MLXL3_NEMO_PIPELINE", "off")
        .args(["nemo", &path, "-p", prompt, "-n", "64"])
        .stdout(fs::File::create(&out)?)
        .stderr(fs::File::create(&log)?)
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                anyhow::ensure!(status.success(), "{}", fs::read_to_string(&log)?);
                break;
            }
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(50)),
            other => {
                let _ = child.kill();
                child.wait()?;
                anyhow::bail!("rainbow decode stopped: {other:?}");
            }
        }
    }
    let stats: serde_json::Value =
        serde_json::from_str(fs::read_to_string(log)?.lines().last().unwrap())?;
    assert_eq!(stats["prompt_tokens"], 26);
    assert_eq!(stats["tokens"], 64);
    assert_eq!(stats["ids"].as_array().unwrap().len(), 64);
    assert_eq!(stats["expert_slots"], 32);
    assert_eq!(stats["expert_cached"], 896);
    assert_eq!(stats["expert_layer_slots"], serde_json::json!(vec![32; 28]));
    for key in [
        "expert_prefetched",
        "expert_prefetch_hits",
        "expert_overlaps",
    ] {
        assert_eq!(stats[key], 0);
    }
    assert_eq!(stats["kv_bytes"], 89 * 8 * 2 * 256 * 2);
    assert_eq!(stats["ram_budget_bytes"], 12_000_000_000_u64);
    let peak = stats["memory"]["process_lifetime_peak_bytes"]
        .as_u64()
        .unwrap();
    assert!((1..=12_000_000_000).contains(&peak));
    assert!(stats["expert_hits"].as_u64().unwrap() > 0);
    assert!(stats["readout_retries"].as_u64().unwrap() > 0);
    let answer = fs::read(out)?;
    let prefix = "Un arc-en-ciel se forme lorsque la lumière du Soleil rencontre des gouttes d'eau suspendues dans l'atmosphère";
    assert!(answer.starts_with(prefix.as_bytes()) && answer.len() > prefix.len() + 40);
    Ok(())
}

#[cfg(all(feature = "mlx", feature = "chat"))]
#[test]
fn generation_rejects_bad_budgets_before_opening_weights() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    for n in ["0", "327680"] {
        let out = Command::new(env!("CARGO_BIN_EXE_mlxl3-rs"))
            .current_dir(dir.path())
            .args(["nemo", ".", "-p", "hello", "-n", n])
            .output()?;
        assert!(!out.status.success() && out.stdout.is_empty());
        assert!(String::from_utf8_lossy(&out.stderr).contains("invalid token budget"));
    }
    Ok(())
}

#[test]
fn plans_without_weights_and_never_falls_back_on_invalid_exl3() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    fs::write(
        dir.path().join("params.json"),
        include_bytes!("fixtures/nemochonk-params.json"),
    )?;
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_mlxl3-rs"))
            .current_dir(dir.path())
            .args(["plan-nemochonk", "."])
            .args(args)
            .output()
    };
    let automatic = run(&[])?;
    assert!(automatic.status.success());
    let p: serde_json::Value = serde_json::from_slice(&automatic.stdout)?;
    assert_eq!(p["ram_budget_bytes"], 12_000_000_000u64);
    assert_eq!(p["context"], 327680);
    assert_eq!(p["attention_format"], "e4m3fn_128_pow2_f32");
    assert_eq!(p["attention_bytes_per_token"], 5280);
    assert_eq!(p["attention_page_tokens"], 20480);
    assert_eq!(p["cache_bytes"], 4_617_751_200u64);
    assert_eq!(p["attention_payload_bytes"], 1_730_150_400);
    assert_eq!(p["attention_reserve_bytes"], 1_946_419_200);
    assert_eq!(p["slots_per_layer"], 103);
    assert_eq!(p["estimated_total_bytes"], 11_999_988_384u64);
    assert_eq!(p["total_slots"], 2900);
    let layers = p["layers"].as_array().unwrap();
    assert_eq!(layers.len(), 28);
    for (i, layer) in layers.iter().enumerate() {
        assert_eq!(layer["slots"], if i < 16 { 104 } else { 103 });
    }
    let long = run(&["--context", "131072", "--cache-mib", "12288"])?;
    assert!(long.status.success());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&long.stdout)?["slots_per_layer"],
        125
    );
    let out = run(&["--cache-mib", "426"])?;
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let plan: serde_json::Value = serde_json::from_slice(&out.stdout)?;
    assert_eq!(plan["slots_per_layer"], 10);
    assert_eq!(plan["layout"], "assumed_exl3_mul1_k2");
    assert_eq!(plan["source_index_checked"], false);
    for args in [
        ["--cache-mib", "425"],
        ["--exl3", "."],
        ["--context", "0"],
        ["--context", "1048577"],
    ] {
        let out = run(&args)?;
        assert!(!out.status.success() && out.stdout.is_empty() && !out.stderr.is_empty());
    }
    let path = dir.path().join("params.json");
    let params: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;
    for field in [
        "/dsa/fp8_indexer",
        "/dsa/fp8_kv_cache",
        "/dsa/head_dim",
        "/n_kv_heads",
        "/head_dim",
    ] {
        let mut bad = params.clone();
        *bad.pointer_mut(field).unwrap() = serde_json::json!(false);
        fs::write(&path, bad.to_string())?;
        let out = run(&[])?;
        assert!(!out.status.success() && out.stdout.is_empty());
        assert!(String::from_utf8_lossy(&out.stderr).contains("FP8 DSA"));
    }
    Ok(())
}

#[cfg(all(feature = "mlx", feature = "chat"))]
fn run_bridge(
    path: &str,
    limit: &str,
    requests: &[serde_json::Value],
) -> anyhow::Result<Vec<serde_json::Value>> {
    run_bridge_with_timeout(path, limit, requests, 300)
}

#[cfg(all(feature = "mlx", feature = "chat"))]
fn run_bridge_with_timeout(
    path: &str,
    limit: &str,
    requests: &[serde_json::Value],
    timeout_s: u64,
) -> anyhow::Result<Vec<serde_json::Value>> {
    use serde_json::Value;
    use std::{
        thread,
        time::{Duration, Instant},
    };
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("requests");
    let output = dir.path().join("events");
    fs::write(
        &input,
        requests
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join("\n"),
    )?;
    let mut child = Command::new(env!("CARGO_BIN_EXE_mlxl3-rs"))
        .env("MLXL3_HOME", dir.path())
        .args(["bridge", path, "--context-length", limit])
        .stdin(fs::File::open(input)?)
        .stdout(fs::File::create(&output)?)
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(timeout_s);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                assert!(status.success());
                break;
            }
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(50)),
            other => {
                let _ = child.kill();
                child.wait()?;
                anyhow::bail!("bridge timed out or failed: {other:?}");
            }
        }
    }
    let events: Vec<Value> = fs::read_to_string(output)?
        .lines()
        .map(serde_json::from_str::<Value>)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(events)
}

#[cfg(all(feature = "mlx", feature = "chat"))]
#[test]
#[ignore = "extended M5 retrieval test, local Nano snapshot required; up to two hours"]
fn desktop_retrieves_key_across_300k_fp8_tokens() -> anyhow::Result<()> {
    check_fp8_retrieval(&[("half", 25000), ("full", 50000)], 7200)
}

#[cfg(all(feature = "mlx", feature = "chat"))]
#[test]
#[ignore = "physical Apple M5 and local Nano snapshot, one full FP8 page plus a tail"]
fn desktop_retrieves_key_across_fp8_page_boundary() -> anyhow::Result<()> {
    check_fp8_retrieval(&[("page", 3420)], 600)
}

#[cfg(all(feature = "mlx", feature = "chat"))]
fn check_fp8_retrieval(turns: &[(&str, usize)], timeout: u64) -> anyhow::Result<()> {
    use serde_json::json;
    let path = std::env::var("NEMO_TEST_SNAPSHOT")?;
    let turn = |id: &str, lines: usize| {
        let text = format!(
            "Remember the key CEDAR-42. Here is a list of colors. {}What was the key at the beginning? Reply with only the key.",
            "Red green blue orange purple. ".repeat(lines)
        );
        json!({"type":"generate","request_id":id,"max_tokens":12,"temperature":0.0,
            "reasoning_effort":"none","repetition_penalty":1.0,
            "messages":[{"role":"user","content":text}]})
    };
    assert!(!turns.is_empty());
    let mut requests: Vec<_> = turns.iter().map(|&(id, lines)| turn(id, lines)).collect();
    requests.push(json!({"type":"ping","request_id":"memory"}));
    requests.push(json!({"type":"shutdown"}));
    let events = run_bridge_with_timeout(&path, "0", &requests, timeout)?;
    assert!(
        !events
            .iter()
            .any(|e| e["type"] == "error" || e["type"] == "cancelled")
    );
    let mut expected_cache = 0;
    for &(id, lines) in turns {
        let target = 6 * lines as u64;
        let done = events
            .iter()
            .find(|e| e["type"] == "complete" && e["request_id"] == id)
            .ok_or_else(|| anyhow::anyhow!("missing reply for {id}"))?;
        let stats = &done["stats"];
        eprintln!("{id}: {stats}");
        let prompt = stats["prompt_tokens"].as_u64().unwrap();
        let cached = stats["cached_prompt_tokens"].as_u64().unwrap();
        let packed = stats["dsa_fp8_tokens"].as_u64().unwrap();
        assert!((target..target + 128).contains(&prompt));
        assert_eq!(stats["context_limit"], 327680);
        assert_eq!(stats["evaluated_prompt_tokens"], prompt - cached);
        let blocked = stats["nano_prefill_tokens"].as_u64().unwrap();
        assert!((prompt - 11..=prompt - 8).contains(&blocked));
        assert_eq!(cached, expected_cache);
        assert_eq!(stats["prefill_mode"], "blocked");
        assert_eq!(stats["nano_new_block_tokens"], blocked - cached);
        expected_cache = blocked / 128 * 128;
        assert!((prompt..prompt + 12).contains(&packed));
        assert_eq!(stats["kv_bytes"], 5280 * packed);
        assert_eq!(
            done["assistant_context"].as_str().unwrap().trim(),
            "CEDAR-42"
        );
    }
    let peak = events.last().unwrap()["memory"]["process_lifetime_peak_bytes"]
        .as_u64()
        .unwrap();
    eprintln!("process_lifetime_peak_bytes={peak}");
    assert!((1..=12_000_000_000).contains(&peak));
    Ok(())
}

#[cfg(all(feature = "mlx", feature = "chat"))]
#[test]
#[ignore = "physical Apple M5 and local Nano SC or MCG snapshot required"]
fn desktop_sparse_context_reuses_prefix_and_recovers() -> anyhow::Result<()> {
    use serde_json::json;
    let path = std::env::var("NEMO_TEST_SNAPSHOT")?;
    let prompt = format!(
        "Remember the key CEDAR-42. Here is a list of colors. {}What was the key at the beginning? Reply with only the key.",
        "Red green blue orange purple. ".repeat(380)
    );
    let turn = |id: &str, text: &str| {
        // The eight-token retrieval budget is for the answer alone.
        json!({"type":"generate","request_id":id,"max_tokens":8,"temperature":0.0,
        "mtp":true,"mtp_depth":1,"repetition_penalty":1.0,"reasoning_effort":"none",
        "messages":[{"role":"user","content":text}]})
    };
    // Change a token inside the final full block, before the scalar suffix.
    let mut branch = prompt.clone();
    let start = branch.match_indices("purple").nth(354).unwrap().0;
    branch.replace_range(start..start + 6, "yellow");
    let events = run_bridge(
        &path,
        "0",
        &[
            turn("overflow", &" red".repeat(327680)),
            turn("first", &prompt),
            turn("repeat", &prompt),
            turn("branch", &branch),
            json!({"type":"ping","request_id":"memory"}),
            json!({"type":"shutdown"}),
        ],
    )?;
    assert_eq!(events[1]["context_limit"], 327680);
    assert_eq!(events[1]["model_context_limit"], 327680);
    assert_eq!(events[2]["type"], "error");
    assert_eq!(events[2]["request_id"], "overflow");
    for id in ["first", "repeat", "branch"] {
        let find = |kind: &str| {
            events
                .iter()
                .find(|e| e["request_id"] == id && e["type"] == kind)
        };
        assert!(find("error").is_none(), "{:?}", find("error"));
        assert_eq!(find("generation_mode").unwrap()["mtp_active"], false);
        let done = find("complete").unwrap();
        assert_eq!(
            done["assistant_context"].as_str().unwrap().trim(),
            "CEDAR-42"
        );
        let s = &done["stats"];
        let n = s["prompt_tokens"].as_u64().unwrap();
        assert!(n > 2048);
        assert!(s["dsa_fp8_tokens"].as_u64().unwrap() >= n);
        assert_eq!(s["ram_budget_bytes"], 12_000_000_000u64);
        let expected = match id {
            "first" => 0,
            "repeat" => (n - 8) / 128 * 128,
            _ => 2048,
        };
        assert_eq!(s["nano_reused_tokens"], expected);
        assert_eq!(s["cached_prompt_tokens"], expected);
    }
    let peak = events.last().unwrap()["memory"]["process_lifetime_peak_bytes"]
        .as_u64()
        .unwrap();
    assert!((1..=12_000_000_000).contains(&peak));
    Ok(())
}

#[cfg(all(feature = "mlx", feature = "chat"))]
#[test]
#[ignore = "physical Apple M5 and local Nano SC snapshot required, default block policy"]
fn desktop_reuses_long_prompt_after_tool_result() -> anyhow::Result<()> {
    sc_tool_turn(true)
}

#[cfg(all(feature = "mlx", feature = "chat"))]
#[test]
#[ignore = "physical Apple GPU and local Nano SC snapshot required"]
fn desktop_reuses_short_prompt_after_tool_result() -> anyhow::Result<()> {
    sc_tool_turn(false)
}

#[cfg(all(feature = "mlx", feature = "chat"))]
fn sc_tool_turn(long: bool) -> anyhow::Result<()> {
    use serde_json::json;
    let path = std::env::var("NEMO_TEST_SNAPSHOT")?;
    let mut messages = if long {
        let files = (0..592)
            .map(|n| format!("src/example_{n:04}.rs\n"))
            .collect::<String>();
        vec![
            json!({"role":"system","content":format!(
                "You are a coding agent. Use read for file contents. Project files:\n{files}key.txt")}),
            json!({"role":"user","content":"Call read with path key.txt. Then reply with only the exact file contents."}),
        ]
    } else {
        vec![json!({"role":"user","content":format!(
            "Here are sample colors: {} Read key.txt with read and reply with only its contents.",
            "Red green blue orange purple. ".repeat(25))})]
    };
    let tool = json!({"type":"function","function":{"name":"read","description":"Read a file",
        "parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"]}}});
    let turn = |id: &str, messages: &[serde_json::Value]| {
        json!({"type":"generate","request_id":id,"max_tokens":48,"temperature":0.0,
            "repetition_penalty":1.0,"reasoning_effort":"none","client_tools":[tool],
            "messages":messages})
    };
    let before = turn("before", &messages);
    messages.push(
        json!({"role":"assistant","content":"","tool_calls":[{"id":"abc123xyz","type":"function",
        "function":{"name":"read","arguments":{"path":"key.txt"}}}]}),
    );
    messages.push(json!({"role":"tool","tool_call_id":"abc123xyz","content":"CEDAR-42"}));
    let events = run_bridge(
        &path,
        "0",
        &[before, turn("after", &messages), json!({"type":"shutdown"})],
    )?;
    let blocks = long && std::env::var("TRELLIS_NANO_BLOCK").as_deref() != Ok("0");
    let mut cached = 0;
    for id in ["before", "after"] {
        let done = events
            .iter()
            .find(|e| e["request_id"] == id && e["type"] == "complete")
            .unwrap_or_else(|| panic!("missing completion: {events:?}"));
        eprintln!("{id}: {done}");
        let stats = &done["stats"];
        let n = stats["prompt_tokens"].as_u64().unwrap();
        assert!(n > 128 && n > cached);
        assert_eq!(n > 4096, long);
        let blocked = stats["nano_prefill_tokens"].as_u64().unwrap();
        if blocks {
            assert!((n - 11..=n - 8).contains(&blocked));
            assert_eq!(stats["prefill_mode"], "blocked");
            assert_eq!(stats["nano_new_block_tokens"], blocked - cached);
        } else {
            assert_eq!(blocked, 0);
            assert_eq!(stats["prefill_mode"], "sequential");
            assert_eq!(stats["nano_new_block_tokens"], 0);
        }
        assert_eq!(stats["cached_prompt_tokens"], cached);
        assert_eq!(stats["nano_reused_tokens"], cached);
        assert_eq!(stats["evaluated_prompt_tokens"], n - cached);
        let seconds = stats["prefill_seconds"].as_f64().unwrap();
        let rate = stats["prefill_tps"].as_f64().unwrap();
        assert!(seconds > 0. && ((n - cached) as f64 - seconds * rate).abs() < 1e-6);
        if id == "before" {
            assert_eq!(
                done["tool_calls"],
                json!([{"name":"read","arguments":{"path":"key.txt"}}])
            );
            let tail = if blocks { 8 } else { 1 };
            cached = (n - tail) / 128 * 128;
        } else {
            assert_eq!(
                done["assistant_context"].as_str().unwrap().trim(),
                "CEDAR-42"
            );
        }
    }
    Ok(())
}
