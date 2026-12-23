//! LFM3 Blood delegation.
//!
//! The `lfm3_blood` engine implements a text-only JSON-lines bridge for one
//! exact checkpoint layout: LFM3-1.7B EXL3 5 bpw. This module translates that
//! bridge to the native `mlxl3` protocol so the existing Desktop and CLI paths
//! can use it, while every unsupported model or failed pre-ready launch falls
//! back to the existing native path.

#![cfg_attr(not(feature = "mlx"), allow(dead_code))]

use anyhow::{Context, Result, anyhow, bail, ensure};
use mlxl3_native::streaming::{Channel, ThinkingSplitter};
use mlxl3_native::tokenizer::ChatTokenizer;
use mlxl3_native::tool_call::{self, StreamFilter};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use mlxl3_native::checkpoint::Checkpoint;

const ENV_BACKEND: &str = "MLXL3_LFM3_BACKEND";
const ENV_BINARY: &str = "MLXL3_LFM3_BLOOD";
const ENV_DFLASH2: &str = "TRELLIS_BLOOD_DFLASH2";
const ENV_Q5_DFLASH2: &str = "MLXL3_LFM3_Q5_DFLASH2";
const ENV_CLI_DFLASH2: &str = "MLXL3_LFM3_DFLASH2";
const ENV_WIDTH: &str = "MLXL3_LFM3_WIDTH";
const ENV_AGENT: &str = "MLXL3_LFM3_AGENT";

const LFM3_CONFIG_LIMIT: u64 = 1024 * 1024;
const LFM3_MAX_CONTEXT: u64 = 262_144;
const LFM3_DEFAULT_WIDTH: usize = 3;
const LFM3_MAX_WIDTH: usize = 6;
const LFM3_MANAGED_DRAFT_DIR: &str = "LFM3-1.7B-DFlash2-2e542886";
const LFM3_EOS_ID: f64 = 124900.0;
const LFM3_BOS_ID: f64 = 124894.0;
const TOOL_PROGRESS_INTERVAL: Duration = Duration::from_millis(500);

/// Reserved fields are always rebuilt by the proxy: a client-supplied
/// `rendered_prompt`, DFlash width/path or tool transport never reaches the
/// child unchanged.
const RESERVED_EXTERNAL_KEYS: &[&str] = &[
    "rendered_prompt",
    "rendered_prompt_supported",
    "dflash_sampling_supported",
    "lfm3_fixed_width",
    "lfm3_dflash_width",
    "dflash_draft_path",
    "dflash_mode",
    "client_tools",
    "parallel_tool_calls",
    "tools",
    "response_schema",
    "reasoning_effort",
    "preserve_thinking",
    "conversation_id",
    "reuse_prompt_cache",
    "memory_saver",
    "mcp_enabled",
    "allowed_tools",
    "tool_rounds",
    "reasoning_budget",
    "agent_status",
    "mtp",
    "mtp_head_path",
    "mtp_depth",
    "dspark",
    "lookup",
    "live_prompt_cache",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BackendMode {
    Auto,
    Blood,
    Rust,
}

fn parse_backend_value(value: Option<&str>) -> Result<BackendMode> {
    match value.map(str::trim) {
        None | Some("") | Some("auto") => Ok(BackendMode::Auto),
        Some("blood") => Ok(BackendMode::Blood),
        Some("rust") => Ok(BackendMode::Rust),
        Some(other) => bail!("{ENV_BACKEND} must be auto, blood or rust (got {other:?})"),
    }
}

fn backend_mode() -> Result<BackendMode> {
    parse_backend_value(std::env::var(ENV_BACKEND).ok().as_deref())
}

fn binary_override_present() -> bool {
    std::env::var_os(ENV_BINARY).is_some_and(|value| !value.is_empty())
}

fn is_executable_file(path: &Path) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn discover_binary_in(
    env_override: Option<&OsStr>,
    exe: &Path,
    cwd: Option<&Path>,
    manifest_dir: Option<&Path>,
) -> Result<Option<PathBuf>> {
    if let Some(raw) = env_override.filter(|value| !value.is_empty()) {
        let path = PathBuf::from(raw);
        ensure!(
            is_executable_file(&path),
            "{ENV_BINARY} must point to an executable lfm3_blood binary: {}",
            path.display()
        );
        return Ok(Some(path));
    }
    if let Some(parent) = exe.parent() {
        let candidates = [
            Some(parent.join("lfm3_blood")),
            parent.parent().map(|dir| dir.join("lfm3_blood")),
            parent
                .parent()
                .and_then(Path::parent)
                .map(|dir| dir.join("lfm3_blood")),
        ];
        for candidate in candidates.into_iter().flatten() {
            if is_executable_file(&candidate) {
                return Ok(Some(candidate));
            }
        }
    }
    for root in cwd.into_iter().chain(manifest_dir) {
        for ancestor in root.ancestors() {
            let Some(parent) = ancestor.parent() else {
                continue;
            };
            let candidate = parent.join("trellis-blood").join("lfm3_blood");
            if is_executable_file(&candidate) {
                return Ok(Some(candidate));
            }
        }
    }
    Ok(None)
}

fn discover_binary() -> Result<Option<PathBuf>> {
    let exe = std::env::current_exe().context("resolving current executable")?;
    let cwd = std::env::current_dir().ok();
    let override_value = std::env::var_os(ENV_BINARY);
    discover_binary_in(
        override_value.as_deref(),
        &exe,
        cwd.as_deref(),
        Some(Path::new(env!("CARGO_MANIFEST_DIR"))),
    )
}

fn choose_binary(mode: BackendMode) -> Result<Option<PathBuf>> {
    if mode == BackendMode::Rust {
        return Ok(None);
    }
    match discover_binary()? {
        Some(path) => Ok(Some(path)),
        None if mode == BackendMode::Blood => bail!(
            "lfm3_blood was not found; set {ENV_BINARY} to the lfm3_blood executable or {ENV_BACKEND}=rust"
        ),
        None => Ok(None),
    }
}

/// Blood supports the plain LFM3 5 bpw layout only. Extend this gate together
/// with `validate_lfm3_config` when another exact checkpoint layout qualifies.
pub(crate) fn checkpoint_eligible(checkpoint: &Checkpoint) -> bool {
    checkpoint.model_type == "lfm3" && checkpoint.bits == Some(5.0)
}

fn config_object<'a>(value: &'a Value, label: &str) -> Result<&'a Map<String, Value>, String> {
    value
        .as_object()
        .ok_or_else(|| format!("{label} must be a JSON object"))
}

fn config_text(object: &Map<String, Value>, field: &str, expected: &str) -> Result<(), String> {
    match object.get(field).and_then(Value::as_str) {
        Some(value) if value == expected => Ok(()),
        _ => Err(format!("unsupported or missing config.json field: {field}")),
    }
}

fn config_number(object: &Map<String, Value>, field: &str, expected: f64) -> Result<(), String> {
    match object.get(field).and_then(Value::as_f64) {
        Some(value) if value == expected => Ok(()),
        _ => Err(format!("unsupported or missing config.json field: {field}")),
    }
}

/// Validate the exact LFM3-1.7B geometry accepted by `lfm3_blood`
/// (`trellis-blood/lfm3/config.blood`). Returns the checkpoint context limit.
fn validate_lfm3_config(value: &Value) -> Result<u64, String> {
    let config = config_object(value, "config.json")?;
    config_text(config, "model_type", "lfm3")?;
    config_number(config, "hidden_size", 2048.0)?;
    config_number(config, "intermediate_size", 7680.0)?;
    config_number(config, "num_hidden_layers", 24.0)?;
    config_number(config, "num_attention_heads", 16.0)?;
    config_number(config, "num_key_value_heads", 4.0)?;
    config_number(config, "head_dim", 128.0)?;
    config_number(config, "conv_L_cache", 7.0)?;
    config_number(config, "vocab_size", 128000.0)?;
    config_number(config, "eos_token_id", LFM3_EOS_ID)?;
    config_number(config, "bos_token_id", LFM3_BOS_ID)?;
    config_number(config, "norm_eps", 0.00001)?;
    config_number(config, "sliding_window", 256.0)?;

    let layers = config
        .get("layer_types")
        .and_then(Value::as_array)
        .ok_or_else(|| "missing layer_types".to_owned())?;
    if layers.len() != 24 {
        return Err("invalid layer_types".to_owned());
    }
    for (index, layer) in layers.iter().enumerate() {
        let expected = if index == 0 || index % 2 == 1 {
            "conv"
        } else if index % 4 == 0 {
            "sliding_attention"
        } else {
            "full_attention"
        };
        if layer.as_str() != Some(expected) {
            return Err(format!("unsupported layer type at index {index}"));
        }
    }

    let rope = config
        .get("rope_parameters")
        .and_then(Value::as_object)
        .ok_or_else(|| "missing rope_parameters".to_owned())?;
    let full = rope
        .get("full_attention")
        .and_then(Value::as_object)
        .ok_or_else(|| "missing full_attention parameters".to_owned())?;
    let sliding = rope
        .get("sliding_attention")
        .and_then(Value::as_object)
        .ok_or_else(|| "missing sliding_attention parameters".to_owned())?;
    config_text(full, "rope_type", "default")?;
    config_text(sliding, "rope_type", "default")?;
    config_number(full, "partial_rotary_factor", 0.5)?;
    config_number(full, "rope_theta", 1_000_000.0)?;
    config_number(sliding, "rope_theta", 10_000.0)?;

    let max_position = match config.get("max_position_embeddings") {
        None => LFM3_MAX_CONTEXT,
        Some(value) => value
            .as_i64()
            .filter(|limit| *limit > 0)
            .map(|limit| limit as u64)
            .ok_or_else(|| "invalid max_position_embeddings".to_owned())?,
    };
    Ok(max_position)
}

fn read_lfm3_config(path: &Path) -> Result<Value, String> {
    let file_path = path.join("config.json");
    let file = File::open(&file_path)
        .map_err(|error| format!("cannot read config.json (1 MiB maximum): {error}"))?;
    let metadata = file
        .metadata()
        .map_err(|error| format!("cannot read config.json metadata: {error}"))?;
    if !metadata.is_file() || metadata.len() > LFM3_CONFIG_LIMIT {
        return Err("cannot read config.json (1 MiB maximum)".to_owned());
    }
    let mut bytes = Vec::new();
    file.take(LFM3_CONFIG_LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("cannot read config.json: {error}"))?;
    if bytes.len() as u64 > LFM3_CONFIG_LIMIT {
        return Err("cannot read config.json (1 MiB maximum)".to_owned());
    }
    serde_json::from_slice(&bytes).map_err(|error| format!("invalid config.json: {error}"))
}

fn preflight_model_dir(path: &Path) -> Result<u64, String> {
    let value = read_lfm3_config(path)?;
    validate_lfm3_config(&value)
}

fn validate_context_length(requested: i32, max_position: u64) -> Result<u64, String> {
    let limit = max_position.min(LFM3_MAX_CONTEXT);
    if requested < 0 {
        return Err(format!("context length must be 0 or between 1 and {limit}"));
    }
    let requested_u64 = requested as u64;
    let capacity = if requested_u64 == 0 {
        LFM3_MAX_CONTEXT
    } else {
        requested_u64
    };
    if requested_u64 > LFM3_MAX_CONTEXT || capacity > max_position || capacity > LFM3_MAX_CONTEXT {
        return Err(format!("context length must be 0 or between 1 and {limit}"));
    }
    Ok(capacity)
}

fn width_from_value(value: Option<&str>) -> Result<usize, String> {
    let Some(raw) = value.filter(|value| !value.is_empty()) else {
        return Ok(LFM3_DEFAULT_WIDTH);
    };
    let parsed: usize = raw
        .parse()
        .map_err(|_| format!("{ENV_WIDTH} must be an integer between 1 and {LFM3_MAX_WIDTH}"))?;
    if parsed == 0 {
        return Err(format!(
            "{ENV_WIDTH} must be an integer between 1 and {LFM3_MAX_WIDTH}"
        ));
    }
    if parsed > LFM3_MAX_WIDTH {
        eprintln!(
            "{ENV_WIDTH}={parsed} exceeds the LFM3 Blood proposal width {LFM3_MAX_WIDTH}; using {LFM3_MAX_WIDTH}"
        );
        return Ok(LFM3_MAX_WIDTH);
    }
    Ok(parsed)
}

fn fixed_width_capability(draft_loaded: bool, width: usize) -> Option<usize> {
    (draft_loaded && (1..=LFM3_MAX_WIDTH).contains(&width)).then_some(width)
}

fn dflash_active(
    draft_loaded: bool,
    draft_enabled: bool,
    requested: bool,
    greedy: bool,
    sampling_supported: bool,
) -> bool {
    draft_loaded && draft_enabled && requested && (greedy || sampling_supported)
}

fn valid_max_tokens(max_tokens: i64) -> bool {
    max_tokens == -1 || max_tokens > 0
}

#[cfg(kani)]
#[kani::proof]
fn blood_fixed_width_capability_is_bounded() {
    let draft_loaded: bool = kani::any();
    let width: usize = kani::any();
    let capability = fixed_width_capability(draft_loaded, width);
    assert_eq!(
        capability.is_some(),
        draft_loaded && width >= 1 && width <= LFM3_MAX_WIDTH
    );
    if let Some(width) = capability {
        assert!(width >= 1 && width <= LFM3_MAX_WIDTH);
    }
    kani::cover!(capability == Some(3));
    kani::cover!(draft_loaded && capability.is_none());
    kani::cover!(!draft_loaded);
}

#[cfg(kani)]
#[kani::proof]
fn blood_dflash_activation_respects_sampling_support() {
    let draft_loaded: bool = kani::any();
    let draft_enabled: bool = kani::any();
    let requested: bool = kani::any();
    let greedy: bool = kani::any();
    let sampling_supported: bool = kani::any();
    let active = dflash_active(
        draft_loaded,
        draft_enabled,
        requested,
        greedy,
        sampling_supported,
    );
    assert_eq!(
        active,
        draft_loaded && draft_enabled && requested && (greedy || sampling_supported)
    );
    if active && !greedy {
        assert!(sampling_supported);
    }
    kani::cover!(active && greedy && !sampling_supported);
    kani::cover!(active && !greedy && sampling_supported);
    kani::cover!(requested && draft_loaded && !active);
}

#[cfg(kani)]
#[kani::proof]
fn blood_max_tokens_accepts_minus_one_or_positive() {
    let max_tokens: i64 = kani::any();
    assert_eq!(
        valid_max_tokens(max_tokens),
        max_tokens == -1 || max_tokens > 0
    );
    kani::cover!(max_tokens == -1);
    kani::cover!(max_tokens == 0);
    kani::cover!(max_tokens == 1);
    kani::cover!(max_tokens == i64::MIN);
    kani::cover!(max_tokens == i64::MAX);
}

fn resolve_cli_draft(env_value: Option<&OsStr>) -> Result<Option<PathBuf>, String> {
    let Some(raw) = env_value.filter(|value| !value.is_empty() && *value != "0") else {
        return Ok(None);
    };
    let path = PathBuf::from(raw);
    if !path.is_dir() {
        return Err(format!(
            "{ENV_CLI_DFLASH2} must be an existing LFM3 DFlash2 draft directory: {}",
            path.display()
        ));
    }
    Ok(Some(path))
}

fn resolve_bridge_draft_env(env_value: Option<&OsStr>) -> Option<PathBuf> {
    let raw = env_value.filter(|value| !value.is_empty())?;
    let path = PathBuf::from(raw);
    if path.is_dir() {
        Some(path)
    } else {
        eprintln!(
            "{ENV_DFLASH2} is not an existing directory; ignoring {}",
            path.display()
        );
        None
    }
}

/// Mirrors Trellis' managed LFM3 draft gate: 8 bpw is offered directly, 5 bpw
/// only with the Q5 opt-in and an M5 GPU.
fn managed_draft_allowed(bits: Option<f64>, q5: bool, m5: bool) -> bool {
    let q5_m5 = q5 && bits == Some(5.0) && m5;
    mlxl3_native::lfm3::dflash_target(true, bits, q5_m5, q5)
}

fn existing_managed_draft(
    managed_drafts: &Path,
    bits: Option<f64>,
    q5: bool,
    m5: bool,
) -> Option<PathBuf> {
    if !managed_draft_allowed(bits, q5, m5) {
        return None;
    }
    let dir = managed_drafts.join(LFM3_MANAGED_DRAFT_DIR);
    (dir.join("config.json").is_file() && dir.join("model.safetensors").is_file()).then_some(dir)
}

#[cfg(feature = "mlx")]
fn resolve_bridge_draft(bits: Option<f64>) -> Option<PathBuf> {
    if let Some(path) = resolve_bridge_draft_env(std::env::var_os(ENV_DFLASH2).as_deref()) {
        return Some(path);
    }
    let q5 = std::env::var(ENV_Q5_DFLASH2).as_deref() == Ok("1");
    let m5 = if q5 && bits == Some(5.0) {
        mlxl3_native::array::is_m5_gpu().unwrap_or(false)
    } else {
        false
    };
    if !managed_draft_allowed(bits, q5, m5) {
        return None;
    }
    let managed = mlxl3_native::hub::managed_drafts_path().ok()?;
    existing_managed_draft(&managed, bits, q5, m5)
}

fn oneshot_args(
    model_path: &Path,
    prompt: &str,
    max_tokens: usize,
    draft: Option<&Path>,
    width: usize,
) -> Vec<OsString> {
    let mut args = vec![
        model_path.as_os_str().to_owned(),
        OsString::from("--prompt"),
        OsString::from(prompt),
        OsString::from("--generate"),
        OsString::from(max_tokens.to_string()),
    ];
    if let Some(dir) = draft {
        args.push(OsString::from("--dflash2"));
        args.push(dir.as_os_str().to_owned());
        args.push(OsString::from("--draft-width"));
        args.push(OsString::from(width.to_string()));
    }
    args
}

fn bridge_args(
    model_path: &Path,
    context_length: i32,
    draft: Option<&Path>,
    width: usize,
) -> Vec<OsString> {
    let mut args = vec![
        OsString::from("bridge"),
        model_path.as_os_str().to_owned(),
        OsString::from("--context-length"),
        OsString::from(context_length.to_string()),
    ];
    if let Some(dir) = draft {
        args.push(OsString::from("--dflash2"));
        args.push(dir.as_os_str().to_owned());
        args.push(OsString::from("--draft-width"));
        args.push(OsString::from(width.to_string()));
    }
    args
}

/// The one-shot Blood CLI writes `PROMPT ...`, `GENERATED ...` and then the
/// decoded text. Keep only the decoded answer for the native-like layout.
fn extract_oneshot_answer(raw: &str) -> String {
    let mut rest = raw;
    let mut saw_prompt = false;
    if let Some(after) = rest.strip_prefix("PROMPT ") {
        saw_prompt = true;
        rest = match after.find('\n') {
            Some(index) => &after[index + 1..],
            None => "",
        };
    }
    if saw_prompt && let Some(after) = rest.strip_prefix("GENERATED ") {
        rest = match after.find('\n') {
            Some(index) => &after[index + 1..],
            None => "",
        };
    }
    rest.to_owned()
}

fn print_answer(answer: &str) -> Result<()> {
    let mut out = io::stdout().lock();
    write!(out, "\n— Answer —\n")?;
    out.write_all(answer.as_bytes())?;
    if !answer.ends_with('\n') {
        writeln!(out)?;
    }
    out.flush()?;
    Ok(())
}

/// One-shot `run` delegation for plain LFM3 5 bpw text prompts.
/// Returns `Ok(true)` when Blood printed the answer, `Ok(false)` to keep the
/// existing native chat path.
pub(crate) fn delegate_run(
    path: &Path,
    prompt: Option<&str>,
    max_tokens: usize,
    images: &[PathBuf],
) -> Result<bool> {
    let Some(prompt) = prompt else {
        return Ok(false);
    };
    if !images.is_empty() || max_tokens == 0 {
        return Ok(false);
    }
    let Ok(checkpoint) = mlxl3_native::checkpoint::inspect(path) else {
        return Ok(false);
    };
    if !checkpoint_eligible(&checkpoint) {
        return Ok(false);
    }
    let mode = backend_mode()?;
    if mode == BackendMode::Rust {
        return Ok(false);
    }
    let strict = mode == BackendMode::Blood || binary_override_present();
    if let Err(reason) = preflight_model_dir(path) {
        eprintln!("lfm3_blood one-shot skipped: {reason}");
        return Ok(false);
    }
    let Some(binary) = choose_binary(mode)? else {
        return Ok(false);
    };
    let draft = match resolve_cli_draft(std::env::var_os(ENV_CLI_DFLASH2).as_deref()) {
        Ok(draft) => draft,
        Err(reason) => return Err(anyhow!(reason)),
    };
    let width = width_from_value(std::env::var(ENV_WIDTH).ok().as_deref())
        .map_err(|reason| anyhow!(reason))?;
    let args = oneshot_args(path, prompt, max_tokens, draft.as_deref(), width);
    let mut command = Command::new(&binary);
    command
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    let output = match command.output() {
        Ok(output) => output,
        Err(error) if !strict => {
            eprintln!(
                "cannot start {} ({error}); falling back to the native engine",
                binary.display()
            );
            return Ok(false);
        }
        Err(error) => {
            return Err(error).with_context(|| format!("cannot start {}", binary.display()));
        }
    };
    if !output.status.success() {
        if strict {
            bail!("lfm3_blood failed with {}", output.status);
        }
        eprintln!(
            "lfm3_blood failed with {}; falling back to the native engine",
            output.status
        );
        return Ok(false);
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    print_answer(&extract_oneshot_answer(&stdout))?;
    Ok(true)
}

#[derive(Clone)]
struct ProxyConfig {
    model_name: String,
    modules: usize,
    resident_gb: f64,
    model_size_gb: f64,
    draft_loaded: bool,
    draft_path: Option<String>,
    draft_width: usize,
    /// The child advertised sampled DFlash2 verification (new sidecars only).
    dflash_sampling: bool,
    /// The proxy rendered the prompt and advertised `rendered_prompt_supported`.
    rendered_prompt: bool,
}

struct AgentRuntime {
    tokenizer: ChatTokenizer,
}

struct StreamInit {
    client_turn: bool,
    offered: Vec<String>,
    rendered_prompt: String,
}

struct RequestStream {
    client_turn: bool,
    offered: Vec<String>,
    splitter: ThinkingSplitter,
    filter: Option<StreamFilter>,
    raw_seen: String,
    tool_text: String,
    answer: String,
    last_tool_progress: Option<Instant>,
    last_tool_name: Option<String>,
}

impl RequestStream {
    fn new(init: StreamInit) -> Self {
        let filter = StreamFilter::for_prompt(init.client_turn, true, &init.rendered_prompt);
        Self {
            client_turn: init.client_turn,
            offered: init.offered,
            splitter: ThinkingSplitter::new(&init.rendered_prompt),
            filter,
            raw_seen: String::new(),
            tool_text: String::new(),
            answer: String::new(),
            last_tool_progress: None,
            last_tool_name: None,
        }
    }

    fn emit_visible(&mut self, request_id: &str, text: String, lines: &mut Vec<Value>) {
        if text.is_empty() {
            return;
        }
        self.answer.push_str(&text);
        lines.push(json!({
            "type":"delta", "request_id":request_id, "phase":"answer", "text":text
        }));
    }

    fn handle_fragment(
        &mut self,
        fragment: mlxl3_native::streaming::Fragment,
        request_id: &str,
        lines: &mut Vec<Value>,
    ) {
        match fragment.channel {
            Channel::Thinking => {
                if !fragment.text.is_empty() {
                    lines.push(json!({
                        "type":"delta", "request_id":request_id,
                        "phase":"thinking", "text":fragment.text
                    }));
                }
            }
            Channel::Answer => {
                self.tool_text.push_str(&fragment.text);
                let visible = if let Some(filter) = &mut self.filter {
                    filter.feed(&fragment.text)
                } else {
                    vec![fragment.text]
                };
                for text in visible {
                    self.emit_visible(request_id, text, lines);
                }
                self.emit_tool_progress(request_id, lines);
            }
        }
    }

    fn emit_tool_progress(&mut self, request_id: &str, lines: &mut Vec<Value>) {
        let Some(filter) = &self.filter else {
            return;
        };
        if !filter.is_preparing_tool() {
            return;
        }
        let name = filter.preparing_name(&self.tool_text).map(str::to_owned);
        let now = Instant::now();
        let due = self
            .last_tool_progress
            .is_none_or(|last| now.saturating_duration_since(last) >= TOOL_PROGRESS_INTERVAL);
        let new_name = name.is_some() && name != self.last_tool_name;
        if !due && !new_name {
            return;
        }
        let mut status = json!({
            "type":"generation_status", "request_id":request_id,
            "phase":"tool_preparation", "text":"Preparing tool call"
        });
        if let Some(name) = &name {
            status["tool_name"] = json!(name);
        }
        lines.push(status);
        self.last_tool_progress = Some(now);
        self.last_tool_name = name;
    }

    fn feed_raw(&mut self, text: &str, request_id: &str, lines: &mut Vec<Value>) {
        if text.is_empty() {
            return;
        }
        self.raw_seen.push_str(text);
        // Blood streams decoded text without token ids: split literal
        // thinking markers while holding partial markers across chunks.
        let fragments = self.splitter.feed(text);
        for fragment in fragments {
            self.handle_fragment(fragment, request_id, lines);
        }
    }

    fn finish(
        &mut self,
        complete_text: Option<&str>,
        request_id: &str,
        lines: &mut Vec<Value>,
    ) -> Vec<Value> {
        let tail = match complete_text {
            Some(text) if self.raw_seen.is_empty() && !text.is_empty() => Some(text.to_owned()),
            Some(text) => text
                .strip_prefix(self.raw_seen.as_str())
                .filter(|tail| !tail.is_empty())
                .map(str::to_owned),
            None => None,
        };
        if let Some(tail) = tail {
            self.feed_raw(&tail, request_id, lines);
        }
        for fragment in self.splitter.finish() {
            self.handle_fragment(fragment, request_id, lines);
        }
        let visible_tail = match &mut self.filter {
            Some(filter) => filter.finish_answer(&mut self.tool_text),
            None => Vec::new(),
        };
        for text in visible_tail {
            self.emit_visible(request_id, text, lines);
        }
        if !self.client_turn {
            return Vec::new();
        }
        let offered: Vec<&str> = self.offered.iter().map(String::as_str).collect();
        match tool_call::parse_answer(&self.tool_text) {
            Ok(calls) => calls
                .into_iter()
                .map(|mut call| {
                    if let Some(full) = tool_call::offered_name(&call.name, &offered) {
                        call.name = full.to_owned();
                    }
                    json!({"name": call.name, "arguments": call.arguments})
                })
                .collect(),
            Err(_) => Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default)]
struct RequestMeta {
    dflash_requested: bool,
    draft_enabled: bool,
    greedy: bool,
    width: usize,
}

struct ProxyState {
    draft_enabled: bool,
    metas: HashMap<String, RequestMeta>,
    mode_sent: HashSet<String>,
    streams: HashMap<String, RequestStream>,
}

impl ProxyState {
    fn new(config: &ProxyConfig) -> Self {
        Self {
            draft_enabled: config.draft_loaded,
            metas: HashMap::new(),
            mode_sent: HashSet::new(),
            streams: HashMap::new(),
        }
    }
}

type SharedWriter = Arc<Mutex<Box<dyn Write + Send>>>;

fn writer_lock(writer: &SharedWriter) -> std::sync::MutexGuard<'_, Box<dyn Write + Send>> {
    match writer.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn write_value(writer: &SharedWriter, value: &Value) -> Result<()> {
    let line = serde_json::to_string(value)?;
    write_raw_line(writer, &line)
}

fn write_raw_line(writer: &SharedWriter, line: &str) -> Result<()> {
    let mut out = writer_lock(writer);
    out.write_all(line.as_bytes())?;
    out.write_all(b"\n")?;
    out.flush()?;
    Ok(())
}

fn write_values(writer: &SharedWriter, values: &[Value]) -> Result<()> {
    let mut out = writer_lock(writer);
    for value in values {
        serde_json::to_writer(&mut *out, value)?;
        out.write_all(b"\n")?;
    }
    out.flush()?;
    Ok(())
}

fn value_object_mut(value: &mut Value) -> &mut Map<String, Value> {
    if !value.is_object() {
        *value = Value::Object(Map::new());
    }
    match value {
        Value::Object(object) => object,
        _ => unreachable!(),
    }
}

fn rewrite_loading(mut value: Value, config: &ProxyConfig) -> Value {
    let object = value_object_mut(&mut value);
    object.insert("type".to_owned(), json!("loading"));
    object.insert("model".to_owned(), json!(config.model_name));
    value
}

fn rewrite_ready(mut value: Value, config: &ProxyConfig) -> Value {
    let object = value_object_mut(&mut value);
    object.insert("type".to_owned(), json!("ready"));
    object.insert("model".to_owned(), json!(config.model_name));
    object.insert("modules".to_owned(), json!(config.modules));
    object.insert("resident_gb".to_owned(), json!(config.resident_gb));
    object.insert("backend".to_owned(), json!("metal"));
    object.insert("mlx_enabled".to_owned(), json!(false));
    object.insert("metal_enabled".to_owned(), json!(true));
    object.insert("chat_enabled".to_owned(), json!(true));
    object.insert("images_supported".to_owned(), json!(false));
    object.insert("reasoning_effort_supported".to_owned(), json!(false));
    object.insert("tool_rounds_supported".to_owned(), json!(false));
    object.insert("mcp_call_timeout_supported".to_owned(), json!(false));
    object.insert("agent_loop_supported".to_owned(), json!(false));
    object.insert("agent_yield_supported".to_owned(), json!(false));
    object.insert("agent_status_supported".to_owned(), json!(false));
    object.insert("live_prompt_cache_supported".to_owned(), json!(false));
    object.insert(
        "flash_dflash_live_prompt_cache_supported".to_owned(),
        json!(false),
    );
    object.insert("workspace_features".to_owned(), json!(false));
    object.insert("memory_saver_supported".to_owned(), json!(false));
    object.insert("mtp_supported".to_owned(), json!(false));
    object.insert("mtp_sampling_supported".to_owned(), json!(false));
    object.insert("mtp_auto_download_supported".to_owned(), json!(false));
    object.insert("mtp_configure_supported".to_owned(), json!(false));
    object.insert("mtp_tune_supported".to_owned(), json!(false));
    object.insert("mtp_max_depth".to_owned(), json!(0));
    object.insert("mtp_builtin".to_owned(), json!(false));
    object.insert("dspark_supported".to_owned(), json!(false));
    object.insert("dspark_default".to_owned(), json!(false));
    object.insert("mcp_servers".to_owned(), json!(0));
    object.insert("mcp_tools".to_owned(), json!(0));
    object.insert("mcp_errors".to_owned(), json!({}));

    if !object
        .get("runtime_version")
        .is_some_and(|value| value.as_str().is_some_and(|text| !text.is_empty()))
    {
        object.insert("runtime_version".to_owned(), json!("lfm3-blood"));
    }
    if !object.get("bridge_protocol").is_some_and(Value::is_number) {
        object.insert("bridge_protocol".to_owned(), json!(1));
    }
    if !object.get("context_limit").is_some_and(Value::is_number) {
        object.insert("context_limit".to_owned(), json!(LFM3_MAX_CONTEXT));
    }
    if !object
        .get("model_context_limit")
        .is_some_and(Value::is_number)
    {
        object.insert("model_context_limit".to_owned(), json!(LFM3_MAX_CONTEXT));
    }
    if !object.contains_key("dflash_active") {
        object.insert("dflash_active".to_owned(), json!(config.draft_loaded));
    }
    object.insert(
        "rendered_prompt_supported".to_owned(),
        json!(config.rendered_prompt),
    );
    object.insert(
        "lfm3_fixed_width".to_owned(),
        json!(fixed_width_capability(
            config.draft_loaded,
            config.draft_width
        )),
    );

    if config.draft_loaded {
        object.insert("dflash_supported".to_owned(), json!(true));
        object.insert("dflash_family".to_owned(), json!("lfm3"));
        object.insert(
            "dflash_draft_path".to_owned(),
            json!(config.draft_path.clone().unwrap_or_default()),
        );
        object.insert("dflash_configure_supported".to_owned(), json!(true));
        object.insert("dflash_tune_supported".to_owned(), json!(false));
        object.insert(
            "dflash_sampling_supported".to_owned(),
            json!(config.dflash_sampling),
        );
    } else {
        object.insert("dflash_supported".to_owned(), json!(false));
        object.insert("dflash_family".to_owned(), Value::Null);
        object.insert("dflash_draft_path".to_owned(), Value::Null);
        object.insert("dflash_configure_supported".to_owned(), json!(false));
        object.insert("dflash_tune_supported".to_owned(), json!(false));
        object.insert("dflash_sampling_supported".to_owned(), json!(false));
    }
    value
}

fn request_id_of(value: &Value) -> String {
    value
        .get("request_id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn synthetic_generation_mode(request_id: &str, meta: &RequestMeta, config: &ProxyConfig) -> Value {
    let active = dflash_active(
        config.draft_loaded,
        meta.draft_enabled,
        meta.dflash_requested,
        meta.greedy,
        config.dflash_sampling,
    );
    let width = if active { meta.width } else { 0 };
    json!({
        "type":"generation_mode",
        "request_id":request_id,
        "dflash_requested":meta.dflash_requested,
        "dflash_active":active,
        "mtp_requested":false,
        "mtp_active":false,
        "mtp_depth":0,
        "mtp_reason":Value::Null,
        "mtp_sampling":false,
        "dflash_proposals":width,
        "dflash_mode":width,
        "dflash_draft_path": if config.draft_loaded {
            json!(config.draft_path.clone())
        } else {
            Value::Null
        }
    })
}

fn number_f64(value: Option<&Value>) -> Option<f64> {
    value.and_then(Value::as_f64)
}

fn finite_or_zero(value: f64) -> f64 {
    if value.is_finite() { value } else { 0.0 }
}

fn rewrite_complete(mut value: Value, config: &ProxyConfig) -> Value {
    let context_full = value
        .get("context_full")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let mut stats = value.get("stats").cloned().unwrap_or_else(|| json!({}));
    if !stats.is_object() {
        stats = json!({});
    }
    if let Some(stats_object) = stats.as_object_mut() {
        let proposed = stats_object
            .get("dflash_proposed")
            .cloned()
            .unwrap_or_else(|| json!(0));
        let accepted = stats_object
            .get("dflash_accepted")
            .cloned()
            .unwrap_or_else(|| json!(0));
        stats_object.insert("dflash_proposed_tokens".to_owned(), proposed);
        stats_object.insert("dflash_accepted_tokens".to_owned(), accepted);
        stats_object.insert("model_size_gb".to_owned(), json!(config.model_size_gb));
        stats_object.insert("prepare_seconds".to_owned(), json!(0.0));

        let evaluated = number_f64(stats_object.get("evaluated_prompt_tokens")).unwrap_or(0.0);
        let prefill_tps = number_f64(stats_object.get("prefill_tps")).unwrap_or(0.0);
        let prefill_seconds = if prefill_tps > 0.0 {
            finite_or_zero(evaluated / prefill_tps)
        } else {
            0.0
        };
        stats_object.insert("prefill_seconds".to_owned(), json!(prefill_seconds));

        let generated = number_f64(stats_object.get("generated_tokens")).unwrap_or(0.0);
        let decode_tokens = if generated > 0.0 {
            (generated - 1.0).max(0.0)
        } else {
            0.0
        };
        let decode_tps = number_f64(stats_object.get("decode_tps")).unwrap_or(0.0);
        let decode_seconds = if decode_tps > 0.0 {
            finite_or_zero(decode_tokens / decode_tps)
        } else {
            0.0
        };
        stats_object.insert("decode_seconds".to_owned(), json!(decode_seconds));
        stats_object.insert("decode_tokens".to_owned(), json!(decode_tokens as i64));

        let ttft = stats_object
            .get("ttft_seconds")
            .cloned()
            .unwrap_or(Value::Null);
        stats_object.insert("end_to_end_ttft_seconds".to_owned(), ttft);
        stats_object.insert("tool_seconds".to_owned(), json!(0.0));
        stats_object.insert("draft_load_seconds".to_owned(), json!(0.0));
        stats_object.insert("tool_rounds".to_owned(), json!(0));
        stats_object.insert("round_count".to_owned(), json!(1));
        stats_object.insert("dflash_block_seconds".to_owned(), json!(0.0));
        stats_object.insert("dflash_lookup_blocks".to_owned(), json!(0));
    }

    let elapsed = stats
        .get("elapsed_seconds")
        .cloned()
        .unwrap_or_else(|| json!(0.0));
    let first_text = stats.get("ttft_seconds").cloned().unwrap_or(Value::Null);

    let object = value_object_mut(&mut value);
    if let Some(stop_reason) = object
        .get("stop_reason")
        .and_then(Value::as_str)
        .map(str::to_owned)
    {
        let mapped = match stop_reason.as_str() {
            "stop" => "eos",
            "length" => {
                if context_full {
                    "context_full"
                } else {
                    "max_tokens"
                }
            }
            other => other,
        };
        object.insert("stop_reason".to_owned(), json!(mapped));
    }
    object.insert("stats".to_owned(), stats.clone());
    object.insert("elapsed_seconds".to_owned(), elapsed);
    object.insert("first_text_seconds".to_owned(), first_text);
    object.insert("round_stats".to_owned(), json!([stats]));
    object.insert("tool_rounds".to_owned(), json!(0));
    object.insert("tool_calls".to_owned(), json!([]));
    object.insert("turn_context".to_owned(), Value::Null);
    value
}

fn ensure_error_request_id(mut value: Value) -> Value {
    if let Some(object) = value.as_object_mut() {
        object
            .entry("request_id".to_owned())
            .or_insert_with(|| json!(""));
    }
    value
}

enum RewrittenEvent {
    Lines(Vec<Value>),
    Raw(String),
}

fn rewrite_child_event(
    state: &mut ProxyState,
    config: &ProxyConfig,
    value: Value,
) -> RewrittenEvent {
    let Some(kind) = value.get("type").and_then(Value::as_str) else {
        return RewrittenEvent::Lines(vec![value]);
    };
    match kind {
        "loading" => RewrittenEvent::Lines(vec![rewrite_loading(value, config)]),
        "ready" => RewrittenEvent::Lines(vec![rewrite_ready(value, config)]),
        "context_usage" => {
            let request_id = request_id_of(&value);
            let mut lines = Vec::new();
            if state.mode_sent.insert(request_id.clone()) {
                let meta = state.metas.get(&request_id).cloned().unwrap_or_default();
                lines.push(synthetic_generation_mode(&request_id, &meta, config));
            }
            lines.push(value);
            RewrittenEvent::Lines(lines)
        }
        "delta" => {
            let request_id = request_id_of(&value);
            if let Some(stream) = state.streams.get_mut(&request_id) {
                let mut lines = Vec::new();
                let text = value
                    .get("text")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                stream.feed_raw(&text, &request_id, &mut lines);
                RewrittenEvent::Lines(lines)
            } else {
                RewrittenEvent::Lines(vec![value])
            }
        }
        "cancelled" => {
            let request_id = request_id_of(&value);
            state.metas.remove(&request_id);
            state.mode_sent.remove(&request_id);
            state.streams.remove(&request_id);
            RewrittenEvent::Lines(vec![value])
        }
        "complete" => {
            let request_id = request_id_of(&value);
            if let Some(mut stream) = state.streams.remove(&request_id) {
                let mut lines = Vec::new();
                let raw_complete = value
                    .get("assistant_context")
                    .and_then(Value::as_str)
                    .or_else(|| value.get("cache_context").and_then(Value::as_str))
                    .map(str::to_owned);
                let calls = stream.finish(raw_complete.as_deref(), &request_id, &mut lines);
                let answer = stream.answer.clone();
                let mut rewritten = rewrite_complete(value, config);
                if let Some(object) = rewritten.as_object_mut() {
                    object.insert("assistant_context".to_owned(), json!(answer));
                    object.insert("cache_context".to_owned(), json!(answer));
                    object.insert("tool_calls".to_owned(), Value::Array(calls.clone()));
                    if !calls.is_empty() {
                        object.insert("stop_reason".to_owned(), json!("tool_calls"));
                    }
                }
                state.metas.remove(&request_id);
                state.mode_sent.remove(&request_id);
                lines.push(rewritten);
                RewrittenEvent::Lines(lines)
            } else {
                let rewritten = rewrite_complete(value, config);
                state.metas.remove(&request_id);
                state.mode_sent.remove(&request_id);
                RewrittenEvent::Lines(vec![rewritten])
            }
        }
        "error" => {
            let value = ensure_error_request_id(value);
            let request_id = request_id_of(&value);
            if !request_id.is_empty() {
                state.metas.remove(&request_id);
                state.mode_sent.remove(&request_id);
                state.streams.remove(&request_id);
            }
            RewrittenEvent::Lines(vec![value])
        }
        _ => RewrittenEvent::Lines(vec![value]),
    }
}

#[derive(Deserialize)]
struct GenerateFields {
    #[serde(default)]
    request_id: String,
    #[serde(default = "default_max_tokens")]
    max_tokens: i64,
    #[serde(default)]
    temperature: f32,
    #[serde(default)]
    top_k: usize,
    #[serde(default = "unit_penalty")]
    repetition_penalty: f32,
    #[serde(default)]
    presence_penalty: f32,
    #[serde(default)]
    frequency_penalty: f32,
    #[serde(default)]
    mtp: bool,
    #[serde(default)]
    dflash2: Option<bool>,
}

fn unit_penalty() -> f32 {
    1.0
}

fn default_max_tokens() -> i64 {
    -1
}

fn tools_empty(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => true,
        Some(Value::Array(items)) => items.is_empty(),
        Some(_) => false,
    }
}

fn greedy_request(fields: &GenerateFields) -> bool {
    (fields.temperature == 0.0 || fields.top_k == 1)
        && fields.repetition_penalty == 1.0
        && fields.presence_penalty == 0.0
        && fields.frequency_penalty == 0.0
}

struct GenerateOutgoing {
    request_id: String,
    line: String,
    meta: RequestMeta,
    stream: Option<StreamInit>,
}

/// The bridge's own validation of `messages` (tool history, roles, content),
/// mirroring `validated_bridge_messages` in main.rs before rendering.
fn expand_bridge_messages(messages: &[Value]) -> Result<Vec<Value>> {
    let mut output = Vec::new();
    for message in messages {
        let mut message = message.clone();
        let object = message
            .as_object_mut()
            .context("each message must be an object")?;
        let role = object
            .get("role")
            .and_then(Value::as_str)
            .context("message requires a role")?
            .to_owned();
        ensure!(
            matches!(role.as_str(), "system" | "user" | "assistant" | "tool"),
            "invalid message role"
        );
        let turn = object.remove("turn_context");
        mlxl3_native::vision_input::validate_content(&message)?;
        if let Some(turn) = turn {
            ensure!(
                role == "assistant",
                "only assistant messages can contain tool history"
            );
            let encoded = turn.as_str().context("turn_context must be a string")?;
            let expanded: Vec<Value> =
                serde_json::from_str(encoded).context("invalid tool history")?;
            let expanded = expand_bridge_messages(&expanded)?;
            ensure!(
                expanded
                    .iter()
                    .all(|value| matches!(value["role"].as_str(), Some("assistant" | "tool"))),
                "tool history contains an invalid role"
            );
            output.extend(expanded);
        } else {
            output.push(message);
        }
    }
    ensure!(!output.is_empty(), "messages cannot be empty");
    Ok(output)
}

/// Renders the Agent prompt exactly as the native Trellis bridge does: the
/// model's real tokenizer and chat template, literal message/tool markers,
/// tool declarations and history, and the request's thinking settings.
fn render_agent_prompt(
    agent: &AgentRuntime,
    object: &Map<String, Value>,
    tools: &[Value],
) -> Result<String> {
    let messages = object
        .get("messages")
        .and_then(Value::as_array)
        .context("messages must be an array")?;
    ensure!(!messages.is_empty(), "messages cannot be empty");
    let expanded = expand_bridge_messages(messages)?;
    let preserve_thinking = match object.get("preserve_thinking") {
        None | Some(Value::Null) => None,
        Some(Value::Bool(value)) => Some(*value),
        Some(_) => bail!("preserve_thinking must be a boolean"),
    };
    let effort = match object.get("reasoning_effort") {
        None | Some(Value::Null) => None,
        Some(Value::String(level)) => {
            ensure!(
                mlxl3_native::tokenizer::accepts_reasoning_effort(level),
                "unsupported reasoning effort {level:?}"
            );
            Some(level.as_str())
        }
        Some(_) => bail!("reasoning_effort must be a string"),
    };
    let (literal, literal_tools) = agent.tokenizer.literal_messages(&expanded, tools)?;
    let (prepared, images) = mlxl3_native::vision_input::prepare_messages_as(&literal, None)?;
    ensure!(
        images.is_empty(),
        "images are not supported by the Blood LFM3 engine"
    );
    agent
        .tokenizer
        .render_values_with_template_options(
            &Value::Array(prepared),
            Some(literal_tools.as_slice()),
            effort,
            mlxl3_native::tokenizer::resolve_preserve_thinking(preserve_thinking),
        )
        .context("rendering chat template")
}

fn parse_client_tools(
    object: &Map<String, Value>,
    config: &ProxyConfig,
    agent: Option<&AgentRuntime>,
) -> Result<Vec<Value>, String> {
    match object.get("client_tools") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) if items.is_empty() => Ok(Vec::new()),
        Some(Value::Array(items)) => {
            if agent.is_none() || !config.rendered_prompt {
                return Err("client_tools are not supported by the Blood LFM3 engine".to_owned());
            }
            tool_call::client_tools(items).map_err(|error| error.to_string())
        }
        Some(_) => Err("client_tools are not supported by the Blood LFM3 engine".to_owned()),
    }
}

#[cfg(test)]
fn sanitize_generate(
    value: &Value,
    config: &ProxyConfig,
    draft_enabled: bool,
) -> Result<GenerateOutgoing, String> {
    sanitize_generate_with(value, config, draft_enabled, None)
}

fn sanitize_generate_with(
    value: &Value,
    config: &ProxyConfig,
    draft_enabled: bool,
    agent: Option<&AgentRuntime>,
) -> Result<GenerateOutgoing, String> {
    let object = config_object(value, "generate request")?;
    let fields: GenerateFields = serde_json::from_value(value.clone())
        .map_err(|error| format!("invalid bridge request: {error}"))?;
    if fields.request_id.is_empty() {
        return Err("request_id must be a non-empty string".to_owned());
    }
    if fields.request_id.len() > 512 {
        return Err("request_id is too long".to_owned());
    }
    if !tools_empty(object.get("tools")) {
        return Err("tools are not supported by the Blood LFM3 engine".to_owned());
    }
    if agent.is_some() && !config.rendered_prompt {
        return Err("Agent mode requires rendered prompt support from lfm3_blood".to_owned());
    }
    let client_tools = parse_client_tools(object, config, agent)?;
    if object
        .get("response_schema")
        .is_some_and(|schema| !schema.is_null())
    {
        return Err("response_schema is not supported by the Blood LFM3 engine".to_owned());
    }
    if fields.mtp {
        return Err("MTP requires a supported Qwen target".to_owned());
    }
    if fields.frequency_penalty != 0.0 {
        return Err("frequency_penalty is not supported by the Blood LFM3 engine".to_owned());
    }
    if !valid_max_tokens(fields.max_tokens) {
        return Err("max_tokens must be positive, or -1".to_owned());
    }
    let requested = fields.dflash2.unwrap_or(false);
    if requested {
        if !config.draft_loaded {
            return Err("Unsupported DFlash2 target".to_owned());
        }
        if !draft_enabled {
            return Err("DFlash2 is disabled".to_owned());
        }
    }
    let mut stream = None;
    let rendered_prompt = if let Some(agent) = agent.filter(|_| config.rendered_prompt) {
        let rendered = render_agent_prompt(agent, object, &client_tools)
            .map_err(|error| format!("{error:#}"))?;
        let offered: Vec<String> = client_tools
            .iter()
            .filter_map(|tool| {
                tool.pointer("/function/name")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .collect();
        stream = Some(StreamInit {
            client_turn: !client_tools.is_empty(),
            offered,
            rendered_prompt: rendered.clone(),
        });
        Some(rendered)
    } else {
        None
    };
    let mut outgoing = value.clone();
    if let Some(outgoing_object) = outgoing.as_object_mut() {
        for key in RESERVED_EXTERNAL_KEYS {
            outgoing_object.remove(*key);
        }
        if let Some(prompt) = rendered_prompt {
            outgoing_object.insert("rendered_prompt".to_owned(), json!(prompt));
        }
        outgoing_object.insert("dflash2".to_owned(), json!(requested));
        if config.draft_loaded {
            outgoing_object.insert("dflash_mode".to_owned(), json!(config.draft_width));
        }
    }
    let line = serde_json::to_string(&outgoing)
        .map_err(|error| format!("cannot serialize generate request: {error}"))?;
    let greedy = greedy_request(&fields);
    Ok(GenerateOutgoing {
        request_id: fields.request_id,
        line,
        meta: RequestMeta {
            dflash_requested: requested,
            draft_enabled,
            greedy,
            width: config.draft_width,
        },
        stream,
    })
}

enum RequestAction {
    Continue,
    Shutdown,
}

fn handle_request_line(
    line: &str,
    config: &ProxyConfig,
    state: &Arc<Mutex<ProxyState>>,
    writer: &SharedWriter,
    child_stdin: &mut Option<ChildStdin>,
    agent: Option<&AgentRuntime>,
) -> Result<RequestAction> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Ok(RequestAction::Continue);
    }
    let value: Value = match serde_json::from_str(trimmed) {
        Ok(value) => value,
        Err(error) => {
            write_value(
                writer,
                &json!({"type":"error","request_id":"","message":format!("invalid bridge request: {error}")}),
            )?;
            return Ok(RequestAction::Continue);
        }
    };
    let Some(object) = value.as_object() else {
        write_value(
            writer,
            &json!({"type":"error","request_id":"","message":"invalid bridge request: expected a JSON object"}),
        )?;
        return Ok(RequestAction::Continue);
    };
    let Some(kind) = object.get("type").and_then(Value::as_str) else {
        write_value(
            writer,
            &json!({"type":"error","request_id":"","message":"invalid bridge request: missing field `type`"}),
        )?;
        return Ok(RequestAction::Continue);
    };
    let request_id = request_id_of(&value);
    match kind {
        "shutdown" => Ok(RequestAction::Shutdown),
        "ping" => {
            write_value(
                writer,
                &json!({"type":"pong","request_id":request_id,"memory":{}}),
            )?;
            Ok(RequestAction::Continue)
        }
        "set_mcp" => {
            write_value(
                writer,
                &json!({
                    "type":"mcp_status","request_id":request_id,
                    "mcp_servers":0,"mcp_tools":0,"mcp_errors":{},"mcp_tool_catalog":[]
                }),
            )?;
            Ok(RequestAction::Continue)
        }
        "set_dflash" => {
            let enabled = object
                .get("enabled")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if enabled && !config.draft_loaded {
                write_value(
                    writer,
                    &json!({
                        "type":"error","request_id":request_id,
                        "message":"Unsupported DFlash2 target","dflash_active":false
                    }),
                )?;
                return Ok(RequestAction::Continue);
            }
            {
                let mut state = state.lock().unwrap_or_else(|error| error.into_inner());
                state.draft_enabled = enabled;
            }
            write_value(
                writer,
                &json!({
                    "type":"dflash_status","request_id":request_id,
                    "dflash_active":enabled && config.draft_loaded,"memory":{}
                }),
            )?;
            Ok(RequestAction::Continue)
        }
        "tune_dflash" => {
            write_value(
                writer,
                &json!({
                    "type":"error","request_id":request_id,
                    "message":"Set the LFM3 proposal count manually"
                }),
            )?;
            Ok(RequestAction::Continue)
        }
        "set_mtp" => {
            write_value(
                writer,
                &json!({
                    "type":"error","request_id":request_id,
                    "message":"MTP requires a supported Qwen target",
                    "mtp_active":false,"memory":{}
                }),
            )?;
            Ok(RequestAction::Continue)
        }
        "tune_mtp" => {
            write_value(
                writer,
                &json!({
                    "type":"error","request_id":request_id,
                    "message":"Tune MTP supports Qwen3.5/3.6/3.8 targets and Qwen4 checkpoints with an MTP head"
                }),
            )?;
            Ok(RequestAction::Continue)
        }
        "flash_memory" => {
            write_value(
                writer,
                &json!({
                    "type":"error","request_id":request_id,
                    "message":"flash_memory requires Flash Next"
                }),
            )?;
            Ok(RequestAction::Continue)
        }
        "generate" => {
            let draft_enabled = {
                let guard = state.lock().unwrap_or_else(|error| error.into_inner());
                guard.draft_enabled
            };
            let outgoing = match sanitize_generate_with(&value, config, draft_enabled, agent) {
                Ok(outgoing) => outgoing,
                Err(message) => {
                    write_value(
                        writer,
                        &json!({"type":"error","request_id":request_id,"message":message}),
                    )?;
                    return Ok(RequestAction::Continue);
                }
            };
            let GenerateOutgoing {
                request_id: outgoing_id,
                line,
                meta,
                stream,
            } = outgoing;
            {
                let mut guard = state.lock().unwrap_or_else(|error| error.into_inner());
                guard.metas.insert(outgoing_id.clone(), meta);
                if let Some(init) = stream {
                    guard
                        .streams
                        .insert(outgoing_id.clone(), RequestStream::new(init));
                }
            }
            let Some(stdin) = child_stdin.as_mut() else {
                let mut guard = state.lock().unwrap_or_else(|error| error.into_inner());
                guard.metas.remove(&outgoing_id);
                guard.streams.remove(&outgoing_id);
                drop(guard);
                write_value(
                    writer,
                    &json!({
                        "type":"error","request_id":request_id,
                        "message":"lfm3_blood input is closed"
                    }),
                )?;
                return Ok(RequestAction::Continue);
            };
            stdin.write_all(line.as_bytes())?;
            stdin.write_all(b"\n")?;
            stdin.flush()?;
            Ok(RequestAction::Continue)
        }
        other => {
            write_value(
                writer,
                &json!({
                    "type":"error","request_id":request_id,
                    "message":format!("unsupported request type: {other}")
                }),
            )?;
            Ok(RequestAction::Continue)
        }
    }
}

struct ChildGuard {
    child: Option<Child>,
}

impl ChildGuard {
    fn new(child: Child) -> Self {
        Self { child: Some(child) }
    }

    fn pid(&self) -> Option<u32> {
        self.child.as_ref().map(Child::id)
    }

    fn finish(&mut self, grace: Duration) -> Option<ExitStatus> {
        let mut child = self.child.take()?;
        wait_child(&mut child, grace)
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            match child.try_wait() {
                Ok(Some(_)) => {}
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
        }
    }
}

fn wait_child(child: &mut Child, grace: Duration) -> Option<ExitStatus> {
    let deadline = Instant::now() + grace;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) => {
                if Instant::now() >= deadline {
                    break;
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            Err(_) => {
                let _ = child.kill();
                return child.wait().ok();
            }
        }
    }
    #[cfg(unix)]
    unsafe {
        libc::kill(child.id() as i32, libc::SIGTERM);
    }
    let term_deadline = Instant::now() + Duration::from_millis(500);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) => {
                if Instant::now() >= term_deadline {
                    break;
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            Err(_) => break,
        }
    }
    let _ = child.kill();
    child.wait().ok()
}

fn status_label(status: Option<ExitStatus>) -> String {
    match status {
        Some(status) => status.to_string(),
        None => "unknown status".to_owned(),
    }
}

#[derive(Debug)]
struct SignalGuard {
    handle: signal_hook::iterator::Handle,
    join: Option<JoinHandle<()>>,
}

impl SignalGuard {
    fn install(child_pid: u32, events: mpsc::Sender<LoopEvent>) -> Result<Self> {
        use signal_hook::consts::{SIGINT, SIGTERM, SIGUSR1};
        use signal_hook::iterator::Signals;
        let mut signals = Signals::new([SIGUSR1, SIGTERM, SIGINT])?;
        let handle = signals.handle();
        let join = std::thread::spawn(move || {
            for signal in signals.forever() {
                match signal {
                    SIGUSR1 => unsafe {
                        libc::kill(child_pid as i32, SIGUSR1);
                    },
                    SIGTERM | SIGINT => {
                        unsafe {
                            libc::kill(child_pid as i32, SIGTERM);
                        }
                        let _ = events.send(LoopEvent::Terminate);
                    }
                    _ => {}
                }
            }
        });
        Ok(Self {
            handle,
            join: Some(join),
        })
    }
}

impl Drop for SignalGuard {
    fn drop(&mut self) {
        self.handle.close();
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

enum LoopEvent {
    Line(String),
    StdinClosed,
    StdinError(String),
    ChildClosed,
    ChildReadError(String),
    ChildWriteError(String),
    Terminate,
}

#[derive(Debug)]
enum ProxyOutcome {
    Served,
    NotReady(String),
    AgentUnsupported(String),
}

#[allow(clippy::too_many_arguments)]
fn session_proxy(
    guard: &mut ChildGuard,
    stdin: Option<ChildStdin>,
    reader: BufReader<ChildStdout>,
    writer: SharedWriter,
    state: Arc<Mutex<ProxyState>>,
    config: &ProxyConfig,
    input: Box<dyn BufRead + Send>,
    forward_signals: bool,
    agent: Option<&AgentRuntime>,
) -> Result<ProxyOutcome> {
    let (sender, receiver) = mpsc::channel::<LoopEvent>();
    let mut signals = if forward_signals {
        guard
            .pid()
            .and_then(|pid| match SignalGuard::install(pid, sender.clone()) {
                Ok(signal) => Some(signal),
                Err(error) => {
                    eprintln!("lfm3_blood signal forwarding unavailable: {error}");
                    None
                }
            })
    } else {
        None
    };

    let input_eof = Arc::new(AtomicBool::new(false));
    let input_eof_thread = Arc::clone(&input_eof);
    let input_sender = sender.clone();
    std::thread::spawn(move || {
        let mut reader = input;
        let mut line = String::new();
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) => {
                    input_eof_thread.store(true, Ordering::SeqCst);
                    let _ = input_sender.send(LoopEvent::StdinClosed);
                    break;
                }
                Ok(_) => {
                    let trimmed = line.trim_end_matches(['\r', '\n']).to_owned();
                    if input_sender.send(LoopEvent::Line(trimmed)).is_err() {
                        break;
                    }
                }
                Err(error) => {
                    let _ = input_sender.send(LoopEvent::StdinError(error.to_string()));
                    break;
                }
            }
        }
    });

    let relay_sender = sender.clone();
    let relay_writer = Arc::clone(&writer);
    let relay_state = Arc::clone(&state);
    let relay_config = config.clone();
    let relay_join = std::thread::spawn(move || {
        let mut reader = reader;
        let mut line = String::new();
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) => {
                    let _ = relay_sender.send(LoopEvent::ChildClosed);
                    break;
                }
                Ok(_) => {
                    let trimmed = line.trim_end_matches(['\r', '\n']);
                    if trimmed.is_empty() {
                        continue;
                    }
                    let rewritten = match serde_json::from_str::<Value>(trimmed) {
                        Ok(value) => {
                            let mut state = relay_state
                                .lock()
                                .unwrap_or_else(|error| error.into_inner());
                            rewrite_child_event(&mut state, &relay_config, value)
                        }
                        Err(_) => RewrittenEvent::Raw(trimmed.to_owned()),
                    };
                    let write_result = match rewritten {
                        RewrittenEvent::Lines(values) => write_values(&relay_writer, &values),
                        RewrittenEvent::Raw(text) => write_raw_line(&relay_writer, &text),
                    };
                    if let Err(error) = write_result {
                        let _ = relay_sender.send(LoopEvent::ChildWriteError(error.to_string()));
                        break;
                    }
                }
                Err(error) => {
                    let _ = relay_sender.send(LoopEvent::ChildReadError(error.to_string()));
                    break;
                }
            }
        }
    });
    drop(sender);

    let mut stdin = stdin;
    let mut stdin_closed = false;
    let result: Result<ProxyOutcome> = loop {
        let event = if stdin_closed {
            match receiver.recv_timeout(Duration::from_secs(10)) {
                Ok(event) => Ok(event),
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    let _ = write_value(
                        &writer,
                        &json!({
                            "type":"error","request_id":"",
                            "message":"lfm3_blood did not exit after the bridge input closed"
                        }),
                    );
                    break Ok(ProxyOutcome::Served);
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => Err(()),
            }
        } else {
            receiver.recv().map_err(|_| ())
        };
        let Ok(event) = event else {
            break Err(anyhow!("lfm3_blood bridge event loop closed"));
        };
        match event {
            LoopEvent::Line(line) => {
                match handle_request_line(&line, config, &state, &writer, &mut stdin, agent) {
                    Ok(RequestAction::Continue) => {}
                    Ok(RequestAction::Shutdown) => break Ok(ProxyOutcome::Served),
                    Err(error) => break Err(error),
                }
            }
            LoopEvent::StdinClosed => {
                stdin_closed = true;
                drop(stdin.take());
            }
            LoopEvent::StdinError(error) => {
                break Err(anyhow!("reading bridge input failed: {error}"));
            }
            LoopEvent::ChildClosed => {
                let status = guard.finish(Duration::from_millis(500));
                if !stdin_closed && !input_eof.load(Ordering::SeqCst) {
                    let message = format!(
                        "lfm3_blood bridge exited unexpectedly ({})",
                        status_label(status)
                    );
                    let _ = write_value(
                        &writer,
                        &json!({"type":"error","request_id":"","message":message}),
                    );
                    break Err(anyhow!(message));
                }
                break Ok(ProxyOutcome::Served);
            }
            LoopEvent::ChildReadError(error) => {
                let message = format!("reading lfm3_blood output failed: {error}");
                let _ = write_value(
                    &writer,
                    &json!({"type":"error","request_id":"","message":message}),
                );
                break Err(anyhow!(message));
            }
            LoopEvent::ChildWriteError(error) => {
                break Err(anyhow!("writing bridge output failed: {error}"));
            }
            LoopEvent::Terminate => break Ok(ProxyOutcome::Served),
        }
    };

    drop(signals.take());
    drop(stdin.take());
    let _ = guard.finish(Duration::from_millis(2000));
    let _ = relay_join.join();
    result
}

fn startup_event(value: Value, config: &ProxyConfig) -> Value {
    match value.get("type").and_then(Value::as_str) {
        Some("loading") => rewrite_loading(value, config),
        Some("ready") => rewrite_ready(value, config),
        _ => value,
    }
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
fn run_proxy_core(
    binary: &Path,
    model_path: &Path,
    requested: i32,
    config: &ProxyConfig,
    draft: Option<&Path>,
    input: Box<dyn BufRead + Send>,
    writer: SharedWriter,
    forward_signals: bool,
) -> Result<ProxyOutcome> {
    run_proxy_core_with_agent(
        binary,
        model_path,
        requested,
        config,
        draft,
        input,
        writer,
        forward_signals,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
fn run_proxy_core_with_agent(
    binary: &Path,
    model_path: &Path,
    requested: i32,
    config: &ProxyConfig,
    draft: Option<&Path>,
    input: Box<dyn BufRead + Send>,
    writer: SharedWriter,
    forward_signals: bool,
    agent: Option<&AgentRuntime>,
) -> Result<ProxyOutcome> {
    let args = bridge_args(model_path, requested, draft, config.draft_width);
    let mut command = Command::new(binary);
    command
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            return Ok(ProxyOutcome::NotReady(format!(
                "cannot start {}: {error}",
                binary.display()
            )));
        }
    };
    let mut stdin = child.stdin.take();
    let Some(stdout) = child.stdout.take() else {
        drop(stdin.take());
        let status = wait_child(&mut child, Duration::from_millis(500));
        return Ok(ProxyOutcome::NotReady(format!(
            "lfm3_blood bridge has no standard output ({})",
            status_label(status)
        )));
    };
    let mut reader = BufReader::new(stdout);
    let mut buffered: Vec<Value> = Vec::new();
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) => {
                drop(stdin.take());
                let status = wait_child(&mut child, Duration::from_millis(1000));
                return Ok(ProxyOutcome::NotReady(format!(
                    "lfm3_blood exited before ready ({})",
                    status_label(status)
                )));
            }
            Ok(_) => {
                let trimmed = line.trim_end_matches(['\r', '\n']);
                if trimmed.is_empty() {
                    continue;
                }
                let Ok(value) = serde_json::from_str::<Value>(trimmed) else {
                    continue;
                };
                let is_ready = value.get("type").and_then(Value::as_str) == Some("ready");
                if is_ready {
                    let child_rendered = value
                        .get("rendered_prompt_supported")
                        .and_then(Value::as_bool)
                        == Some(true);
                    let child_sampling = value
                        .get("dflash_sampling_supported")
                        .and_then(Value::as_bool)
                        == Some(true);
                    if agent.is_some() && !child_rendered {
                        drop(stdin.take());
                        let status = wait_child(&mut child, Duration::from_millis(200));
                        return Ok(ProxyOutcome::AgentUnsupported(format!(
                            "lfm3_blood sidecar does not advertise rendered_prompt_supported ({})",
                            status_label(status)
                        )));
                    }
                    buffered.push(value);
                    let mut runtime_config = config.clone();
                    runtime_config.dflash_sampling = config.draft_loaded && child_sampling;
                    runtime_config.rendered_prompt = agent.is_some() && child_rendered;
                    let config = &runtime_config;
                    let mut guard = ChildGuard::new(child);
                    let outcome = (|| -> Result<ProxyOutcome> {
                        for event in buffered {
                            let value = startup_event(event, config);
                            write_value(&writer, &value)?;
                        }
                        let state = Arc::new(Mutex::new(ProxyState::new(config)));
                        session_proxy(
                            &mut guard,
                            stdin.take(),
                            reader,
                            writer,
                            state,
                            config,
                            input,
                            forward_signals,
                            agent,
                        )
                    })();
                    return outcome;
                }
                buffered.push(value);
                if buffered.len() > 256 {
                    drop(stdin.take());
                    let status = wait_child(&mut child, Duration::from_millis(500));
                    return Ok(ProxyOutcome::NotReady(format!(
                        "lfm3_blood emitted too many events before ready ({})",
                        status_label(status)
                    )));
                }
            }
            Err(error) => {
                drop(stdin.take());
                let _ = wait_child(&mut child, Duration::from_millis(500));
                return Ok(ProxyOutcome::NotReady(format!(
                    "cannot read lfm3_blood startup output: {error}"
                )));
            }
        }
    }
}

/// Bridge delegation for plain LFM3 5 bpw checkpoints.
/// Returns `Ok(true)` when Blood handled the bridge session and `Ok(false)`
/// when the caller must continue with the existing native bridge.
#[cfg(feature = "mlx")]
pub(crate) fn delegate_bridge(
    path: &Path,
    name: &str,
    requested: i32,
    checkpoint: &Checkpoint,
) -> Result<bool> {
    if !checkpoint_eligible(checkpoint) {
        return Ok(false);
    }
    let mode = backend_mode()?;
    if mode == BackendMode::Rust {
        return Ok(false);
    }
    let strict = mode == BackendMode::Blood || binary_override_present();
    let max_position = match preflight_model_dir(path) {
        Ok(limit) => limit,
        Err(reason) => {
            eprintln!("lfm3_blood delegation skipped for {name}: {reason}");
            return Ok(false);
        }
    };
    validate_context_length(requested, max_position).map_err(|reason| anyhow!(reason))?;
    let Some(binary) = choose_binary(mode)? else {
        return Ok(false);
    };
    let draft = resolve_bridge_draft(checkpoint.bits);
    let width = width_from_value(std::env::var(ENV_WIDTH).ok().as_deref())
        .map_err(|reason| anyhow!(reason))?;
    let agent_enabled = std::env::var(ENV_AGENT).as_deref() == Ok("1");
    let agent = if agent_enabled {
        match ChatTokenizer::load(path) {
            Ok(tokenizer) => Some(AgentRuntime { tokenizer }),
            Err(error) => {
                eprintln!(
                    "lfm3_blood Agent skipped: cannot load the model chat template: {error:#}"
                );
                return Ok(false);
            }
        }
    } else {
        None
    };
    let resident_gb = checkpoint.size_bytes as f64 / 1e9;
    let config = ProxyConfig {
        model_name: name.to_owned(),
        modules: checkpoint.modules.len(),
        resident_gb,
        model_size_gb: resident_gb,
        draft_loaded: draft.is_some(),
        draft_path: draft
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned()),
        draft_width: width,
        dflash_sampling: false,
        rendered_prompt: false,
    };
    let input = Box::new(io::BufReader::new(io::stdin()));
    let writer: SharedWriter = Arc::new(Mutex::new(Box::new(io::stdout())));
    let outcome = run_proxy_core_with_agent(
        &binary,
        path,
        requested,
        &config,
        draft.as_deref(),
        input,
        writer,
        true,
        agent.as_ref(),
    )?;
    match outcome {
        ProxyOutcome::Served => Ok(true),
        ProxyOutcome::AgentUnsupported(reason) => {
            eprintln!("lfm3_blood Agent unsupported ({reason}); falling back to the native engine");
            Ok(false)
        }
        ProxyOutcome::NotReady(reason) if strict => Err(anyhow!(reason)),
        ProxyOutcome::NotReady(reason) => {
            eprintln!(
                "lfm3_blood unavailable before ready ({reason}); falling back to the native engine"
            );
            Ok(false)
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use tempfile::tempdir;

    fn write_executable(path: &Path, contents: &str) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, contents).unwrap();
        let mut permissions = std::fs::metadata(path).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(path, permissions).unwrap();
    }

    fn valid_config() -> Value {
        let layer_types: Vec<&str> = (0..24)
            .map(|index| {
                if index == 0 || index % 2 == 1 {
                    "conv"
                } else if index % 4 == 0 {
                    "sliding_attention"
                } else {
                    "full_attention"
                }
            })
            .collect();
        json!({
            "model_type":"lfm3",
            "hidden_size":2048,
            "intermediate_size":7680,
            "num_hidden_layers":24,
            "num_attention_heads":16,
            "num_key_value_heads":4,
            "head_dim":128,
            "conv_L_cache":7,
            "vocab_size":128000,
            "eos_token_id":124900,
            "bos_token_id":124894,
            "norm_eps":0.00001,
            "sliding_window":256,
            "layer_types":layer_types,
            "max_position_embeddings":262144,
            "rope_parameters":{
                "full_attention":{
                    "rope_type":"default",
                    "partial_rotary_factor":0.5,
                    "rope_theta":1000000.0
                },
                "sliding_attention":{
                    "rope_type":"default",
                    "rope_theta":10000
                }
            }
        })
    }

    fn checkpoint(model_type: &str, bits: Option<f64>) -> Checkpoint {
        Checkpoint {
            path: PathBuf::from("/nonexistent"),
            model_type: model_type.to_owned(),
            bits,
            size_bytes: 2_500_000_000,
            modules: vec!["model".to_owned(), "lm_head".to_owned()],
            tensors: Default::default(),
        }
    }

    fn proxy_config(draft: Option<&Path>, width: usize, model_size_gb: f64) -> ProxyConfig {
        ProxyConfig {
            model_name: "demo-model".to_owned(),
            modules: 7,
            resident_gb: model_size_gb,
            model_size_gb,
            draft_loaded: draft.is_some(),
            draft_path: draft.map(|path| path.to_string_lossy().into_owned()),
            draft_width: width,
            dflash_sampling: false,
            rendered_prompt: false,
        }
    }

    fn proxy_config_with(
        draft: Option<&Path>,
        width: usize,
        model_size_gb: f64,
        dflash_sampling: bool,
        rendered_prompt: bool,
    ) -> ProxyConfig {
        ProxyConfig {
            dflash_sampling,
            rendered_prompt,
            ..proxy_config(draft, width, model_size_gb)
        }
    }

    fn agent_runtime(template: &str) -> (tempfile::TempDir, AgentRuntime) {
        let root = tempdir().unwrap();
        let tokenizer = json!({
            "version":"1.0","truncation":null,"padding":null,
            "added_tokens":[
                {"id":0,"content":"<bos>","special":true,"single_word":false,"lstrip":false,"rstrip":false,"normalized":false},
                {"id":1,"content":"<eos>","special":true,"single_word":false,"lstrip":false,"rstrip":false,"normalized":false}
            ],
            "normalizer":null,"pre_tokenizer":{"type":"WhitespaceSplit"},
            "post_processor":null,"decoder":null,
            "model":{"type":"WordLevel","vocab":{"<bos>":0,"<eos>":1,"<unk>":2,"hello":3},"unk_token":"<unk>"}
        });
        std::fs::write(root.path().join("tokenizer.json"), tokenizer.to_string()).unwrap();
        std::fs::write(
            root.path().join("tokenizer_config.json"),
            json!({"bos_token":{"content":"<bos>"},"eos_token":"<eos>","chat_template":template})
                .to_string(),
        )
        .unwrap();
        let tokenizer = ChatTokenizer::load(root.path()).unwrap();
        (root, AgentRuntime { tokenizer })
    }

    const AGENT_TEMPLATE: &str = concat!(
        "<|startoftext|>",
        "{% if enable_thinking is defined and not enable_thinking %}THINK_OFF{% else %}THINK_ON{% endif %}",
        "|PRESERVE={{ preserve_thinking }}|TOOLS=",
        "{% for t in tools %}{{ t.function.name }},{% endfor %}|",
        "{% for m in messages %}[{{ m.role }}:{{ m.content }}",
        "{% if m.reasoning_content %}:R={{ m.reasoning_content }}{% endif %}",
        "{% if m.tool_calls %}:CALLS={% for c in m.tool_calls %}{{ c.function.name }}={{ c.function.arguments | tojson }}{% endfor %}{% endif %}",
        "]{% endfor %}",
        "<|im_start|>assistant\n{% if enable_thinking is defined and not enable_thinking %}{% else %}<think>{% endif %}"
    );

    #[derive(Clone)]
    struct BufferWriter(Arc<Mutex<Vec<u8>>>);

    impl Write for BufferWriter {
        fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buffer);
            Ok(buffer.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn shared_buffer() -> (SharedWriter, Arc<Mutex<Vec<u8>>>) {
        let buffer = Arc::new(Mutex::new(Vec::new()));
        let writer: SharedWriter =
            Arc::new(Mutex::new(Box::new(BufferWriter(Arc::clone(&buffer)))));
        (writer, buffer)
    }

    fn buffer_lines(buffer: &Arc<Mutex<Vec<u8>>>) -> Vec<Value> {
        let bytes = buffer.lock().unwrap().clone();
        String::from_utf8(bytes)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn fake_bridge_script() -> &'static str {
        r#"#!/bin/sh
printf '%s\n' "$@" > "$0.args"
dflash_active=false
for arg in "$@"; do
  if [ "$arg" = "--dflash2" ]; then
    dflash_active=true
  fi
done
printf '{"type":"loading","model":"child-name"}\n'
printf '{"type":"ready","model":"child-name","bridge_protocol":1,"dflash_active":%s,"context_limit":4096,"model_context_limit":262144,"runtime_version":"lfm3-blood","backend":"metal","load_seconds":0.1}\n' "$dflash_active"
while IFS= read -r line; do
  case "$line" in
    *'"type":"generate"'*)
      id=$(printf '%s' "$line" | sed -nE 's/.*"request_id"[[:space:]]*:[[:space:]]*"([^"]*)".*/\1/p')
      printf '{"type":"context_usage","request_id":"%s","used_tokens":3,"context_limit":4096}\n' "$id"
      printf '{"type":"delta","request_id":"%s","phase":"answer","text":"hello"}\n' "$id"
      printf '{"type":"complete","request_id":"%s","assistant_context":"hello","cache_context":"hello","context_full":false,"stop_reason":"stop","stats":{"prompt_tokens":3,"cached_prompt_tokens":0,"evaluated_prompt_tokens":3,"generated_tokens":2,"context_used":5,"context_limit":4096,"ttft_seconds":0.5,"elapsed_seconds":1.25,"prefill_tps":10.0,"decode_tps":5.0,"dflash_blocks":0,"dflash_proposed":0,"dflash_accepted":0}}\n' "$id"
      ;;
  esac
done
printf 'exited\n' > "$0.exited"
"#
    }

    fn find_event<'a>(events: &'a [Value], kind: &str, request_id: &str) -> Vec<&'a Value> {
        events
            .iter()
            .filter(|event| {
                event.get("type").and_then(Value::as_str) == Some(kind)
                    && event
                        .get("request_id")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        == request_id
            })
            .collect()
    }

    #[test]
    fn backend_values_and_binary_discovery_precedence() {
        assert_eq!(parse_backend_value(None).unwrap(), BackendMode::Auto);
        assert_eq!(parse_backend_value(Some("")).unwrap(), BackendMode::Auto);
        assert_eq!(
            parse_backend_value(Some("auto")).unwrap(),
            BackendMode::Auto
        );
        assert_eq!(
            parse_backend_value(Some("blood")).unwrap(),
            BackendMode::Blood
        );
        assert_eq!(
            parse_backend_value(Some("rust")).unwrap(),
            BackendMode::Rust
        );
        assert!(parse_backend_value(Some("other")).is_err());

        let temp = tempdir().unwrap();
        let root = temp.path();
        let runtime = root.join("Contents/Resources/runtime");
        let exe = runtime.join("mlxl3");
        write_executable(&exe, "#!/bin/sh\n");
        let parent_binary = runtime.join("lfm3_blood");
        let resources_binary = root.join("Contents/Resources/lfm3_blood");
        let contents_binary = root.join("Contents/lfm3_blood");
        let override_binary = root.join("override/lfm3_blood");
        let dev_workspace = root.join("dev/trellis-blood/lfm3_blood");
        let cwd = root.join("dev/repo/native");
        std::fs::create_dir_all(&cwd).unwrap();

        write_executable(&parent_binary, "#!/bin/sh\n");
        assert_eq!(
            discover_binary_in(None, &exe, Some(&cwd), None).unwrap(),
            Some(parent_binary.clone())
        );

        std::fs::remove_file(&parent_binary).unwrap();
        write_executable(&resources_binary, "#!/bin/sh\n");
        assert_eq!(
            discover_binary_in(None, &exe, Some(&cwd), None).unwrap(),
            Some(resources_binary.clone())
        );

        std::fs::remove_file(&resources_binary).unwrap();
        write_executable(&contents_binary, "#!/bin/sh\n");
        assert_eq!(
            discover_binary_in(None, &exe, Some(&cwd), None).unwrap(),
            Some(contents_binary.clone())
        );

        std::fs::remove_file(&contents_binary).unwrap();
        write_executable(&dev_workspace, "#!/bin/sh\n");
        assert_eq!(
            discover_binary_in(None, &exe, Some(&cwd), None).unwrap(),
            Some(dev_workspace.clone())
        );
        // The Cargo manifest root also finds its sibling checkout.
        let manifest_root = root.join("dev/repo");
        assert_eq!(
            discover_binary_in(None, &exe, None, Some(&manifest_root)).unwrap(),
            Some(dev_workspace.clone())
        );

        write_executable(&override_binary, "#!/bin/sh\n");
        assert_eq!(
            discover_binary_in(Some(override_binary.as_os_str()), &exe, Some(&cwd), None).unwrap(),
            Some(override_binary.clone())
        );
        let missing = root.join("missing/lfm3_blood");
        assert!(discover_binary_in(Some(missing.as_os_str()), &exe, Some(&cwd), None).is_err());
        let not_executable = root.join("not-executable");
        std::fs::write(&not_executable, "#!/bin/sh\n").unwrap();
        assert!(
            discover_binary_in(Some(not_executable.as_os_str()), &exe, Some(&cwd), None).is_err()
        );
    }

    #[test]
    fn checkpoint_and_config_gating() {
        assert!(checkpoint_eligible(&checkpoint("lfm3", Some(5.0))));
        assert!(!checkpoint_eligible(&checkpoint("lfm3", Some(8.0))));
        assert!(!checkpoint_eligible(&checkpoint("lfm3", None)));
        assert!(!checkpoint_eligible(&checkpoint("lfm3_vl", Some(5.0))));
        assert!(!checkpoint_eligible(&checkpoint("lfm3_omni", Some(5.0))));
        assert!(!checkpoint_eligible(&checkpoint("qwen3", Some(5.0))));

        let config = valid_config();
        assert_eq!(validate_lfm3_config(&config).unwrap(), 262144);
        for (field, value) in [
            ("model_type", json!("lfm3_vl")),
            ("model_type", json!("lfm3_omni")),
            ("hidden_size", json!(4096)),
            ("intermediate_size", json!(6144)),
            ("num_hidden_layers", json!(23)),
            ("num_attention_heads", json!(8)),
            ("num_key_value_heads", json!(2)),
            ("head_dim", json!(64)),
            ("conv_L_cache", json!(6)),
            ("vocab_size", json!(127999)),
            ("eos_token_id", json!(124901)),
            ("bos_token_id", json!(124893)),
            ("norm_eps", json!(0.0001)),
            ("sliding_window", json!(128)),
            ("max_position_embeddings", json!(0)),
            ("max_position_embeddings", json!("262144")),
        ] {
            let mut mutated = config.clone();
            mutated[field] = value;
            assert!(
                validate_lfm3_config(&mutated).is_err(),
                "accepted {mutated}"
            );
        }
        let mut mutated = config.clone();
        mutated["layer_types"][4] = json!("full_attention");
        assert!(validate_lfm3_config(&mutated).is_err());
        let mut mutated = config.clone();
        mutated["layer_types"].as_array_mut().unwrap().pop();
        assert!(validate_lfm3_config(&mutated).is_err());
        let mut mutated = config.clone();
        mutated["rope_parameters"]["full_attention"]["partial_rotary_factor"] = json!(1.0);
        assert!(validate_lfm3_config(&mutated).is_err());
        let mut mutated = config.clone();
        mutated["rope_parameters"]["full_attention"]["rope_theta"] = json!(10000);
        assert!(validate_lfm3_config(&mutated).is_err());
        let mut mutated = config.clone();
        mutated["rope_parameters"]["sliding_attention"]["rope_theta"] = json!(1000000);
        assert!(validate_lfm3_config(&mutated).is_err());
        let mut mutated = config.clone();
        mutated["rope_parameters"]["full_attention"]["rope_type"] = json!("linear");
        assert!(validate_lfm3_config(&mutated).is_err());

        let temp = tempdir().unwrap();
        assert!(preflight_model_dir(temp.path()).is_err());
        std::fs::write(
            temp.path().join("config.json"),
            serde_json::to_vec(&config).unwrap(),
        )
        .unwrap();
        assert_eq!(preflight_model_dir(temp.path()).unwrap(), 262144);
        // A config above 1 MiB is refused without parsing.
        let oversized = vec![b' '; (LFM3_CONFIG_LIMIT + 1) as usize];
        std::fs::write(temp.path().join("config.json"), oversized).unwrap();
        assert!(preflight_model_dir(temp.path()).is_err());

        assert_eq!(validate_context_length(0, 262144).unwrap(), 262144);
        assert_eq!(validate_context_length(4096, 262144).unwrap(), 4096);
        assert_eq!(validate_context_length(1, 262144).unwrap(), 1);
        assert_eq!(validate_context_length(262144, 262144).unwrap(), 262144);
        assert!(validate_context_length(-1, 262144).is_err());
        assert!(validate_context_length(262145, 262144).is_err());
        assert!(validate_context_length(4096, 4095).is_err());
        assert!(validate_context_length(0, 4096).is_err());
    }

    #[test]
    fn draft_resolution_and_argument_mapping() {
        assert_eq!(width_from_value(None).unwrap(), 3);
        assert_eq!(width_from_value(Some("")).unwrap(), 3);
        assert_eq!(width_from_value(Some("1")).unwrap(), 1);
        assert_eq!(width_from_value(Some("6")).unwrap(), 6);
        assert_eq!(width_from_value(Some("15")).unwrap(), 6);
        assert!(width_from_value(Some("0")).is_err());
        assert!(width_from_value(Some("nope")).is_err());

        let temp = tempdir().unwrap();
        let draft = temp.path().join("draft");
        std::fs::create_dir_all(&draft).unwrap();
        assert_eq!(
            resolve_cli_draft(Some(draft.as_os_str())).unwrap(),
            Some(draft.clone())
        );
        assert_eq!(resolve_cli_draft(None).unwrap(), None);
        assert_eq!(resolve_cli_draft(Some(OsStr::new(""))).unwrap(), None);
        assert_eq!(resolve_cli_draft(Some(OsStr::new("0"))).unwrap(), None);
        let missing = temp.path().join("missing");
        assert!(resolve_cli_draft(Some(missing.as_os_str())).is_err());
        assert_eq!(
            resolve_bridge_draft_env(Some(draft.as_os_str())),
            Some(draft.clone())
        );
        assert_eq!(resolve_bridge_draft_env(None), None);
        assert_eq!(resolve_bridge_draft_env(Some(missing.as_os_str())), None);

        assert!(managed_draft_allowed(Some(8.0), false, false));
        assert!(!managed_draft_allowed(Some(5.0), false, true));
        assert!(!managed_draft_allowed(Some(5.0), true, false));
        assert!(managed_draft_allowed(Some(5.0), true, true));
        assert!(!managed_draft_allowed(Some(4.0), true, true));
        let managed = temp.path().join("Drafts");
        let lfm3_dir = managed.join(LFM3_MANAGED_DRAFT_DIR);
        std::fs::create_dir_all(&lfm3_dir).unwrap();
        assert!(existing_managed_draft(&managed, Some(5.0), true, true).is_none());
        std::fs::write(lfm3_dir.join("config.json"), "{}").unwrap();
        std::fs::write(lfm3_dir.join("model.safetensors"), "").unwrap();
        assert_eq!(
            existing_managed_draft(&managed, Some(5.0), true, true),
            Some(lfm3_dir.clone())
        );
        assert!(existing_managed_draft(&managed, Some(5.0), true, false).is_none());

        let model = Path::new("/models/lfm3");
        let args = oneshot_args(model, "hi", 32, Some(draft.as_path()), 4);
        assert_eq!(
            args,
            vec![
                OsString::from("/models/lfm3"),
                OsString::from("--prompt"),
                OsString::from("hi"),
                OsString::from("--generate"),
                OsString::from("32"),
                OsString::from("--dflash2"),
                draft.as_os_str().to_owned(),
                OsString::from("--draft-width"),
                OsString::from("4"),
            ]
        );
        let args = oneshot_args(model, "hi", 32, None, 3);
        assert_eq!(args.len(), 5);
        let args = bridge_args(model, 4096, Some(draft.as_path()), 4);
        assert_eq!(args[0], OsString::from("bridge"));
        assert!(args.contains(&OsString::from("--dflash2")));
        assert!(args.contains(&OsString::from("--draft-width")));
        assert_eq!(args[args.len() - 1], OsString::from("4"));
        let args = bridge_args(model, 0, None, 3);
        assert_eq!(args.len(), 4);
        assert_eq!(args[3], OsString::from("0"));

        assert_eq!(
            extract_oneshot_answer("PROMPT 1,2\nGENERATED 3\nBonjour\n"),
            "Bonjour\n"
        );
        assert_eq!(extract_oneshot_answer("plain answer\n"), "plain answer\n");
    }

    #[test]
    fn request_validation_sanitization_and_metadata() {
        let no_draft = proxy_config(None, 3, 2.5);
        let draft_dir = PathBuf::from("/drafts/lfm3");
        let with_draft = proxy_config(Some(draft_dir.as_path()), 4, 2.5);
        let base = json!({
            "type":"generate","request_id":"r1",
            "messages":[{"role":"user","content":"hi"}],
            "max_tokens":16,"temperature":0,"stop":"</s>"
        });
        let outgoing = sanitize_generate(&base, &no_draft, true).unwrap();
        assert!(!outgoing.meta.dflash_requested);
        assert!(outgoing.meta.greedy);
        assert_eq!(outgoing.meta.width, 3);
        let line: Value = serde_json::from_str(&outgoing.line).unwrap();
        assert_eq!(line["dflash2"], json!(false));
        assert_eq!(line["stop"], json!("</s>"));

        let mut greedy = base.clone();
        greedy["request_id"] = json!("r2");
        greedy["temperature"] = json!(0.5);
        greedy["top_k"] = json!(1);
        assert!(
            sanitize_generate(&greedy, &no_draft, true)
                .unwrap()
                .meta
                .greedy
        );
        greedy["top_k"] = json!(2);
        assert!(
            !sanitize_generate(&greedy, &no_draft, true)
                .unwrap()
                .meta
                .greedy
        );
        greedy["temperature"] = json!(0.0);
        greedy["repetition_penalty"] = json!(1.1);
        assert!(
            !sanitize_generate(&greedy, &no_draft, true)
                .unwrap()
                .meta
                .greedy
        );
        greedy["repetition_penalty"] = json!(1.0);
        greedy["presence_penalty"] = json!(-0.1);
        assert!(
            !sanitize_generate(&greedy, &no_draft, true)
                .unwrap()
                .meta
                .greedy
        );

        let mut with_tools = base.clone();
        with_tools["tools"] = json!([{"name":"x"}]);
        assert!(sanitize_generate(&with_tools, &no_draft, true).is_err());
        with_tools["tools"] = json!([]);
        assert!(sanitize_generate(&with_tools, &no_draft, true).is_ok());
        let mut with_client_tools = base.clone();
        with_client_tools["client_tools"] = json!([{"name":"x"}]);
        assert!(sanitize_generate(&with_client_tools, &no_draft, true).is_err());
        let mut with_schema = base.clone();
        with_schema["response_schema"] = json!("{\"type\":\"object\"}");
        assert!(sanitize_generate(&with_schema, &no_draft, true).is_err());
        with_schema["response_schema"] = Value::Null;
        assert!(sanitize_generate(&with_schema, &no_draft, true).is_ok());
        let mut with_mtp = base.clone();
        with_mtp["mtp"] = json!(true);
        assert!(sanitize_generate(&with_mtp, &no_draft, true).is_err());
        let mut with_freq = base.clone();
        with_freq["frequency_penalty"] = json!(0.5);
        assert!(sanitize_generate(&with_freq, &no_draft, true).is_err());
        with_freq["frequency_penalty"] = json!(0);
        assert!(sanitize_generate(&with_freq, &no_draft, true).is_ok());
        for max_tokens in [json!(0), json!(-2), json!(1.5)] {
            let mut invalid = base.clone();
            invalid["max_tokens"] = max_tokens;
            assert!(sanitize_generate(&invalid, &no_draft, true).is_err());
        }
        for max_tokens in [json!(-1), json!(1)] {
            let mut valid = base.clone();
            valid["max_tokens"] = max_tokens;
            assert!(sanitize_generate(&valid, &no_draft, true).is_ok());
        }
        let mut empty_id = base.clone();
        empty_id["request_id"] = json!("");
        assert!(sanitize_generate(&empty_id, &no_draft, true).is_err());

        let mut dflash = base.clone();
        dflash["dflash2"] = json!(true);
        assert!(sanitize_generate(&dflash, &no_draft, true).is_err());
        let outgoing = sanitize_generate(&dflash, &with_draft, true).unwrap();
        assert!(outgoing.meta.dflash_requested);
        assert_eq!(outgoing.meta.width, 4);
        let line: Value = serde_json::from_str(&outgoing.line).unwrap();
        assert_eq!(line["dflash2"], json!(true));
        assert!(sanitize_generate(&dflash, &with_draft, false).is_err());
        let outgoing = sanitize_generate(&base, &with_draft, true).unwrap();
        let line: Value = serde_json::from_str(&outgoing.line).unwrap();
        assert_eq!(line["dflash2"], json!(false));
    }

    #[test]
    fn ready_and_complete_event_rewriting() {
        let no_draft = proxy_config(None, 3, 2.5);
        let draft_dir = PathBuf::from("/drafts/lfm3");
        let with_draft = proxy_config(Some(draft_dir.as_path()), 4, 2.5);
        let loading = rewrite_loading(json!({"type":"loading","model":"child"}), &no_draft);
        assert_eq!(loading["model"], json!("demo-model"));
        let child_ready = json!({
            "type":"ready","model":"child","runtime_version":"lfm3-blood",
            "context_limit":4096,"model_context_limit":262144,"dflash_active":false,
            "backend":"metal","mlx_enabled":false,"chat_enabled":true
        });
        let ready = rewrite_ready(child_ready.clone(), &no_draft);
        assert_eq!(ready["model"], json!("demo-model"));
        assert_eq!(ready["modules"], json!(7));
        assert_eq!(ready["resident_gb"], json!(2.5));
        assert_eq!(ready["runtime_version"], json!("lfm3-blood"));
        assert_eq!(ready["context_limit"], json!(4096));
        assert_eq!(ready["model_context_limit"], json!(262144));
        assert_eq!(ready["backend"], json!("metal"));
        assert_eq!(ready["mlx_enabled"], json!(false));
        assert_eq!(ready["metal_enabled"], json!(true));
        assert_eq!(ready["chat_enabled"], json!(true));
        for field in [
            "images_supported",
            "reasoning_effort_supported",
            "tool_rounds_supported",
            "mcp_call_timeout_supported",
            "agent_loop_supported",
            "agent_yield_supported",
            "agent_status_supported",
            "live_prompt_cache_supported",
            "flash_dflash_live_prompt_cache_supported",
            "workspace_features",
            "memory_saver_supported",
            "mtp_supported",
            "mtp_sampling_supported",
            "mtp_auto_download_supported",
            "mtp_configure_supported",
            "mtp_tune_supported",
            "mtp_builtin",
            "dspark_supported",
            "dspark_default",
            "dflash_supported",
            "dflash_configure_supported",
            "dflash_tune_supported",
            "dflash_sampling_supported",
        ] {
            assert_eq!(ready[field], json!(false), "{field}");
        }
        assert_eq!(ready["mtp_max_depth"], json!(0));
        assert_eq!(ready["mcp_servers"], json!(0));
        assert_eq!(ready["mcp_tools"], json!(0));
        assert_eq!(ready["mcp_errors"], json!({}));
        assert_eq!(ready["dflash_family"], Value::Null);
        assert_eq!(ready["dflash_draft_path"], Value::Null);
        assert_eq!(ready["dflash_active"], json!(false));

        let mut child_ready_with_dflash = child_ready;
        child_ready_with_dflash["dflash_active"] = json!(true);
        let ready = rewrite_ready(child_ready_with_dflash, &with_draft);
        assert_eq!(ready["dflash_supported"], json!(true));
        assert_eq!(ready["dflash_family"], json!("lfm3"));
        assert_eq!(ready["dflash_draft_path"], json!("/drafts/lfm3"));
        assert_eq!(ready["dflash_configure_supported"], json!(true));
        assert_eq!(ready["dflash_tune_supported"], json!(false));
        assert_eq!(ready["dflash_sampling_supported"], json!(false));
        assert_eq!(ready["dflash_active"], json!(true));
        let fallback = rewrite_ready(json!({"type":"ready","model":"child"}), &no_draft);
        assert_eq!(fallback["context_limit"], json!(262144));
        assert_eq!(fallback["model_context_limit"], json!(262144));
        assert_eq!(fallback["runtime_version"], json!("lfm3-blood"));
        assert_eq!(fallback["dflash_active"], json!(false));

        let complete = json!({
            "type":"complete","request_id":"r1",
            "assistant_context":"hello","cache_context":"hello",
            "context_full":false,"stop_reason":"stop",
            "stats":{
                "prompt_tokens":3,"cached_prompt_tokens":0,
                "evaluated_prompt_tokens":3,"generated_tokens":2,
                "context_used":5,"context_limit":4096,
                "ttft_seconds":0.5,"elapsed_seconds":1.25,
                "prefill_tps":10.0,"decode_tps":5.0,
                "dflash_blocks":1,"dflash_proposed":4,"dflash_accepted":2
            }
        });
        let rewritten = rewrite_complete(complete, &with_draft);
        assert_eq!(rewritten["stop_reason"], json!("eos"));
        assert_eq!(rewritten["request_id"], json!("r1"));
        assert_eq!(rewritten["assistant_context"], json!("hello"));
        assert_eq!(rewritten["cache_context"], json!("hello"));
        assert_eq!(rewritten["context_full"], json!(false));
        assert_eq!(rewritten["token_hash"], Value::Null);
        assert_eq!(rewritten["elapsed_seconds"], json!(1.25));
        assert_eq!(rewritten["first_text_seconds"], json!(0.5));
        assert_eq!(rewritten["tool_rounds"], json!(0));
        assert_eq!(rewritten["tool_calls"], json!([]));
        assert_eq!(rewritten["turn_context"], Value::Null);
        let stats = &rewritten["stats"];
        assert_eq!(stats["dflash_proposed"], json!(4));
        assert_eq!(stats["dflash_accepted"], json!(2));
        assert_eq!(stats["dflash_proposed_tokens"], json!(4));
        assert_eq!(stats["dflash_accepted_tokens"], json!(2));
        assert_eq!(stats["model_size_gb"], json!(2.5));
        assert_eq!(stats["prepare_seconds"], json!(0.0));
        assert!((stats["prefill_seconds"].as_f64().unwrap() - 0.3).abs() < 1e-12);
        assert!((stats["decode_seconds"].as_f64().unwrap() - 0.2).abs() < 1e-12);
        assert_eq!(stats["decode_tokens"], json!(1));
        assert_eq!(stats["end_to_end_ttft_seconds"], json!(0.5));
        assert_eq!(stats["tool_seconds"], json!(0.0));
        assert_eq!(stats["draft_load_seconds"], json!(0.0));
        assert_eq!(stats["tool_rounds"], json!(0));
        assert_eq!(stats["round_count"], json!(1));
        assert_eq!(stats["dflash_block_seconds"], json!(0.0));
        assert_eq!(stats["dflash_lookup_blocks"], json!(0));
        let round_stats = rewritten["round_stats"].as_array().unwrap();
        assert_eq!(round_stats, &vec![stats.clone()]);

        let mut length_complete = json!({
            "type":"complete","request_id":"r2","context_full":false,
            "stop_reason":"length","stats":{"generated_tokens":1,"prefill_tps":0,"decode_tps":0}
        });
        let rewritten = rewrite_complete(length_complete.clone(), &with_draft);
        assert_eq!(rewritten["stop_reason"], json!("max_tokens"));
        assert_eq!(rewritten["stats"]["prefill_seconds"], json!(0.0));
        assert_eq!(rewritten["stats"]["decode_seconds"], json!(0.0));
        assert_eq!(rewritten["stats"]["decode_tokens"], json!(0));
        length_complete["context_full"] = json!(true);
        assert_eq!(
            rewrite_complete(length_complete, &with_draft)["stop_reason"],
            json!("context_full")
        );
        let custom =
            json!({"type":"complete","request_id":"r3","stop_reason":"tool_calls","stats":{}});
        assert_eq!(
            rewrite_complete(custom, &with_draft)["stop_reason"],
            json!("tool_calls")
        );
        let error = ensure_error_request_id(json!({"type":"error","message":"bad"}));
        assert_eq!(error["request_id"], json!(""));
        let error =
            ensure_error_request_id(json!({"type":"error","request_id":"r1","message":"bad"}));
        assert_eq!(error["request_id"], json!("r1"));
    }

    #[test]
    fn generation_mode_synthesis() {
        let draft_dir = PathBuf::from("/drafts/lfm3");
        let config = proxy_config(Some(draft_dir.as_path()), 4, 2.5);
        let greedy = RequestMeta {
            dflash_requested: true,
            draft_enabled: true,
            greedy: true,
            width: 4,
        };
        let mode = synthetic_generation_mode("r1", &greedy, &config);
        assert_eq!(mode["type"], json!("generation_mode"));
        assert_eq!(mode["request_id"], json!("r1"));
        assert_eq!(mode["dflash_requested"], json!(true));
        assert_eq!(mode["dflash_active"], json!(true));
        assert_eq!(mode["dflash_proposals"], json!(4));
        assert_eq!(mode["dflash_mode"], json!(4));
        assert_eq!(mode["dflash_draft_path"], json!("/drafts/lfm3"));
        assert_eq!(mode["mtp_requested"], json!(false));
        assert_eq!(mode["mtp_active"], json!(false));
        assert_eq!(mode["mtp_depth"], json!(0));
        assert_eq!(mode["mtp_reason"], Value::Null);
        assert_eq!(mode["mtp_sampling"], json!(false));
        let sampled = RequestMeta {
            greedy: false,
            ..greedy.clone()
        };
        let mode = synthetic_generation_mode("r2", &sampled, &config);
        assert_eq!(mode["dflash_active"], json!(false));
        assert_eq!(mode["dflash_proposals"], json!(0));
        assert_eq!(mode["dflash_mode"], json!(0));
        assert_eq!(mode["dflash_draft_path"], json!("/drafts/lfm3"));
        let disabled = RequestMeta {
            draft_enabled: false,
            ..greedy.clone()
        };
        let disabled = synthetic_generation_mode("r3", &disabled, &config);
        assert_eq!(disabled["dflash_active"], json!(false));
        let no_draft = synthetic_generation_mode("r4", &greedy, &proxy_config(None, 3, 2.5));
        assert_eq!(no_draft["dflash_active"], json!(false));
        assert_eq!(no_draft["dflash_draft_path"], Value::Null);
    }

    fn proxy_input(lines: &[&str]) -> Box<dyn BufRead + Send> {
        Box::new(io::Cursor::new(lines.join("\n").into_bytes()))
    }

    #[test]
    fn proxy_end_to_end_controls_errors_and_events() {
        let temp = tempdir().unwrap();
        let script = temp.path().join("fake_blood.sh");
        write_executable(&script, fake_bridge_script());
        let model = temp.path().join("model");
        std::fs::create_dir_all(&model).unwrap();
        let config = proxy_config(None, 3, 2.5);
        let (writer, buffer) = shared_buffer();
        let input = proxy_input(&[
            "not-json",
            r#"{"type":"ping","request_id":"p1"}"#,
            r#"{"type":"set_mcp","request_id":"m1","enabled":true}"#,
            r#"{"type":"tune_dflash","request_id":"t1"}"#,
            r#"{"type":"set_mtp","request_id":"a1","enabled":true}"#,
            r#"{"type":"tune_mtp","request_id":"a2"}"#,
            r#"{"type":"flash_memory","request_id":"f1"}"#,
            r#"{"type":"nope","request_id":"u1"}"#,
            r#"{"type":"set_dflash","request_id":"d1","enabled":true}"#,
            r#"{"type":"generate","request_id":"r1","messages":[{"role":"user","content":"hi"}],"max_tokens":8}"#,
            r#"{"type":"generate","request_id":"r2","messages":[{"role":"user","content":"hi"}],"max_tokens":8,"dflash2":true}"#,
            r#"{"type":"generate","request_id":"r3","messages":[{"role":"user","content":"hi"}],"max_tokens":8,"tools":[{"name":"x"}]}"#,
            r#"{"type":"generate","request_id":"r4","messages":[{"role":"user","content":"hi"}],"max_tokens":8,"response_schema":"{}"}"#,
            r#"{"type":"generate","request_id":"r5","messages":[{"role":"user","content":"hi"}],"max_tokens":8,"frequency_penalty":0.2}"#,
            r#"{"type":"generate","request_id":"r6","messages":[{"role":"user","content":"hi"}],"max_tokens":0}"#,
            r#"{"type":"shutdown","request_id":"s1"}"#,
        ]);
        let outcome =
            run_proxy_core(&script, &model, 4096, &config, None, input, writer, false).unwrap();
        assert!(matches!(outcome, ProxyOutcome::Served), "{outcome:?}");
        let events = buffer_lines(&buffer);

        assert_eq!(find_event(&events, "pong", "p1").len(), 1);
        assert_eq!(find_event(&events, "pong", "p1")[0]["memory"], json!({}));
        let mcp = find_event(&events, "mcp_status", "m1");
        assert_eq!(mcp.len(), 1);
        assert_eq!(mcp[0]["mcp_servers"], json!(0));
        assert_eq!(mcp[0]["mcp_tools"], json!(0));
        assert_eq!(mcp[0]["mcp_errors"], json!({}));
        assert_eq!(mcp[0]["mcp_tool_catalog"], json!([]));
        let invalid = find_event(&events, "error", "");
        assert_eq!(invalid.len(), 1, "{invalid:?}");
        assert!(
            invalid[0]["message"]
                .as_str()
                .unwrap()
                .starts_with("invalid bridge request")
        );
        assert_eq!(
            find_event(&events, "error", "t1")[0]["message"],
            json!("Set the LFM3 proposal count manually")
        );
        assert_eq!(
            find_event(&events, "error", "a1")[0]["message"],
            json!("MTP requires a supported Qwen target")
        );
        assert_eq!(
            find_event(&events, "error", "a2")[0]["type"],
            json!("error")
        );
        assert_eq!(
            find_event(&events, "error", "f1")[0]["message"],
            json!("flash_memory requires Flash Next")
        );
        assert_eq!(
            find_event(&events, "error", "u1")[0]["message"],
            json!("unsupported request type: nope")
        );
        assert_eq!(
            find_event(&events, "error", "d1")[0]["message"],
            json!("Unsupported DFlash2 target")
        );
        assert!(
            find_event(&events, "error", "r2")[0]["message"]
                .as_str()
                .unwrap()
                .contains("DFlash2")
        );
        assert!(
            find_event(&events, "error", "r3")[0]["message"]
                .as_str()
                .unwrap()
                .contains("tools")
        );
        assert!(
            find_event(&events, "error", "r4")[0]["message"]
                .as_str()
                .unwrap()
                .contains("response_schema")
        );
        assert!(
            find_event(&events, "error", "r5")[0]["message"]
                .as_str()
                .unwrap()
                .contains("frequency_penalty")
        );
        assert_eq!(
            find_event(&events, "error", "r6")[0]["message"],
            json!("max_tokens must be positive, or -1")
        );

        assert_eq!(find_event(&events, "loading", "").len(), 1);
        assert_eq!(find_event(&events, "ready", "").len(), 1);
        let loading_index = events
            .iter()
            .position(|event| event["type"] == "loading")
            .unwrap();
        let ready_index = events
            .iter()
            .position(|event| event["type"] == "ready")
            .unwrap();
        assert!(loading_index < ready_index);
        assert_eq!(events[loading_index]["model"], json!("demo-model"));
        let ready = find_event(&events, "ready", "")[0];
        assert_eq!(ready["model"], json!("demo-model"));
        assert_eq!(ready["modules"], json!(7));
        assert_eq!(ready["resident_gb"], json!(2.5));
        assert_eq!(ready["dflash_supported"], json!(false));
        assert_eq!(ready["dflash_draft_path"], Value::Null);
        assert_eq!(ready["context_limit"], json!(4096));
        assert_eq!(ready["model_context_limit"], json!(262144));
        assert_eq!(ready["mtp_supported"], json!(false));
        assert_eq!(ready["images_supported"], json!(false));

        let mode = find_event(&events, "generation_mode", "r1");
        assert_eq!(mode.len(), 1);
        let mode_index = events
            .iter()
            .position(|event| event["type"] == "generation_mode" && event["request_id"] == "r1")
            .unwrap();
        let usage_index = events
            .iter()
            .position(|event| event["type"] == "context_usage" && event["request_id"] == "r1")
            .unwrap();
        assert!(mode_index + 1 == usage_index);
        assert_eq!(mode[0]["dflash_requested"], json!(false));
        assert_eq!(mode[0]["dflash_active"], json!(false));
        assert_eq!(mode[0]["dflash_proposals"], json!(0));
        assert_eq!(mode[0]["dflash_draft_path"], Value::Null);
        assert!(find_event(&events, "generation_mode", "r2").is_empty());
        assert!(find_event(&events, "context_usage", "r2").is_empty());
        assert_eq!(find_event(&events, "delta", "r1").len(), 1);
        assert_eq!(
            find_event(&events, "delta", "r1")[0]["text"],
            json!("hello")
        );
        let complete = find_event(&events, "complete", "r1")[0];
        assert_eq!(complete["stop_reason"], json!("eos"));
        assert_eq!(complete["elapsed_seconds"], json!(1.25));
        assert_eq!(complete["first_text_seconds"], json!(0.5));
        assert_eq!(complete["tool_rounds"], json!(0));
        assert_eq!(complete["tool_calls"], json!([]));
        assert_eq!(complete["turn_context"], Value::Null);
        assert!(complete.get("token_hash").is_none());
        assert_eq!(complete["stats"]["dflash_proposed_tokens"], json!(0));
        assert_eq!(complete["stats"]["dflash_accepted_tokens"], json!(0));
        assert_eq!(complete["stats"]["decode_tokens"], json!(1));
        assert_eq!(complete["round_stats"].as_array().unwrap().len(), 1);

        let args: Vec<String> = std::fs::read_to_string(format!("{}.args", script.display()))
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(args[0], "bridge");
        assert_eq!(args[1], model.to_string_lossy());
        assert_eq!(args[2], "--context-length");
        assert_eq!(args[3], "4096");
        assert!(!args.iter().any(|arg| arg == "--dflash2"));
        assert!(
            std::fs::read_to_string(format!("{}.exited", script.display()))
                .unwrap()
                .contains("exited")
        );
    }

    #[test]
    fn proxy_end_to_end_dflash_state_and_partial_failure_fallback() {
        let temp = tempdir().unwrap();
        let script = temp.path().join("fake_blood.sh");
        write_executable(&script, fake_bridge_script());
        let model = temp.path().join("model");
        std::fs::create_dir_all(&model).unwrap();
        let draft = temp.path().join("draft");
        std::fs::create_dir_all(&draft).unwrap();
        let config = proxy_config(Some(draft.as_path()), 4, 2.5);
        let (writer, buffer) = shared_buffer();
        let input = proxy_input(&[
            r#"{"type":"generate","request_id":"r1","messages":[{"role":"user","content":"hi"}],"max_tokens":8,"dflash2":true,"temperature":0}"#,
            r#"{"type":"generate","request_id":"r2","messages":[{"role":"user","content":"hi"}],"max_tokens":8,"dflash2":true,"temperature":0.7,"top_k":40}"#,
            r#"{"type":"set_dflash","request_id":"d1","enabled":true}"#,
            r#"{"type":"set_dflash","request_id":"d2","enabled":false}"#,
            r#"{"type":"generate","request_id":"r3","messages":[{"role":"user","content":"hi"}],"max_tokens":8,"dflash2":true,"temperature":0}"#,
            r#"{"type":"shutdown","request_id":"s1"}"#,
        ]);
        let outcome = run_proxy_core(
            &script,
            &model,
            8192,
            &config,
            Some(&draft),
            input,
            writer,
            false,
        )
        .unwrap();
        assert!(matches!(outcome, ProxyOutcome::Served), "{outcome:?}");
        let events = buffer_lines(&buffer);
        let ready = find_event(&events, "ready", "")[0];
        assert_eq!(ready["dflash_supported"], json!(true));
        assert_eq!(ready["dflash_family"], json!("lfm3"));
        assert_eq!(ready["dflash_draft_path"], json!(draft.to_string_lossy()));
        assert_eq!(ready["dflash_configure_supported"], json!(true));
        assert_eq!(ready["dflash_tune_supported"], json!(false));
        assert_eq!(ready["dflash_sampling_supported"], json!(false));
        assert_eq!(ready["dflash_active"], json!(true));

        let mode = find_event(&events, "generation_mode", "r1")[0];
        assert_eq!(mode["dflash_requested"], json!(true));
        assert_eq!(mode["dflash_active"], json!(true));
        assert_eq!(mode["dflash_proposals"], json!(4));
        assert_eq!(mode["dflash_mode"], json!(4));
        assert_eq!(mode["dflash_draft_path"], json!(draft.to_string_lossy()));
        let mode = find_event(&events, "generation_mode", "r2")[0];
        assert_eq!(mode["dflash_requested"], json!(true));
        assert_eq!(mode["dflash_active"], json!(false));
        assert_eq!(mode["dflash_proposals"], json!(0));
        assert_eq!(mode["dflash_mode"], json!(0));
        assert_eq!(mode["dflash_draft_path"], json!(draft.to_string_lossy()));
        let status = find_event(&events, "dflash_status", "d1");
        assert_eq!(status[0]["dflash_active"], json!(true));
        assert_eq!(status[0]["memory"], json!({}));
        let status = find_event(&events, "dflash_status", "d2");
        assert_eq!(status[0]["dflash_active"], json!(false));
        let r3_error = find_event(&events, "error", "r3");
        assert_eq!(r3_error[0]["message"], json!("DFlash2 is disabled"));
        assert!(find_event(&events, "context_usage", "r3").is_empty());
        assert_eq!(find_event(&events, "complete", "r1").len(), 1);
        assert_eq!(find_event(&events, "complete", "r2").len(), 1);

        let args: Vec<String> = std::fs::read_to_string(format!("{}.args", script.display()))
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(args[0], "bridge");
        assert_eq!(args[3], "8192");
        assert_eq!(args.iter().position(|arg| arg == "--dflash2"), Some(4));
        assert_eq!(args[5], draft.to_string_lossy());
        assert_eq!(args[6], "--draft-width");
        assert_eq!(args[7], "4");

        // A child that exits before ready produces no stdout and reports NotReady.
        let early = temp.path().join("fail_early.sh");
        write_executable(
            &early,
            "#!/bin/sh\nprintf '{\"type\":\"loading\",\"model\":\"child\"}\\n'\nexit 7\n",
        );
        let (writer, buffer) = shared_buffer();
        let outcome = run_proxy_core(
            &early,
            &model,
            4096,
            &proxy_config(None, 3, 2.5),
            None,
            proxy_input(&["{\"type\":\"ping\",\"request_id\":\"p1\"}"]),
            writer,
            false,
        )
        .unwrap();
        match outcome {
            ProxyOutcome::NotReady(reason) => assert!(reason.contains("before ready"), "{reason}"),
            other => panic!("expected NotReady, got {other:?}"),
        }
        assert!(buffer.lock().unwrap().is_empty());
        // Spawn failure is also a pre-ready failure without stdout output.
        let (writer, buffer) = shared_buffer();
        let outcome = run_proxy_core(
            &temp.path().join("does-not-exist"),
            &model,
            4096,
            &proxy_config(None, 3, 2.5),
            None,
            proxy_input(&[]),
            writer,
            false,
        )
        .unwrap();
        assert!(matches!(outcome, ProxyOutcome::NotReady(_)));
        assert!(buffer.lock().unwrap().is_empty());
    }

    #[test]
    fn proxy_eof_without_shutdown_exits_cleanly() {
        let temp = tempdir().unwrap();
        let script = temp.path().join("fake_blood.sh");
        write_executable(&script, fake_bridge_script());
        let model = temp.path().join("model");
        std::fs::create_dir_all(&model).unwrap();
        let (writer, buffer) = shared_buffer();
        let outcome = run_proxy_core(
            &script,
            &model,
            4096,
            &proxy_config(None, 3, 2.5),
            None,
            proxy_input(&[
                r#"{"type":"generate","request_id":"r1","messages":[{"role":"user","content":"hi"}],"max_tokens":4}"#,
            ]),
            writer,
            false,
        )
        .unwrap();
        assert!(matches!(outcome, ProxyOutcome::Served), "{outcome:?}");
        let events = buffer_lines(&buffer);
        assert_eq!(find_event(&events, "complete", "r1").len(), 1);
        assert_eq!(find_event(&events, "error", "").len(), 0);
    }

    fn agent_bridge_script() -> &'static str {
        r#"#!/bin/sh
printf '%s\n' "$@" > "$0.args"
dflash=false
for arg in "$@"; do
  if [ "$arg" = "--dflash2" ]; then dflash=true; fi
done
printf '%s\n' '{"type":"loading","model":"child-name"}'
printf '%s\n' "{\"type\":\"ready\",\"model\":\"child-name\",\"bridge_protocol\":1,\"dflash_active\":$dflash,\"context_limit\":4096,\"model_context_limit\":262144,\"runtime_version\":\"lfm3-blood\",\"backend\":\"metal\",\"load_seconds\":0.1,\"rendered_prompt_supported\":true,\"dflash_sampling_supported\":true}"
while IFS= read -r line; do
  case "$line" in
    *'"type":"generate"'*)
      printf '%s\n' "$line" >> "$0.requests"
      id=$(printf '%s' "$line" | sed -nE 's/.*"request_id"[[:space:]]*:[[:space:]]*"([^"]*)".*/\1/p')
      printf '%s\n' "{\"type\":\"context_usage\",\"request_id\":\"$id\",\"used_tokens\":10,\"context_limit\":4096}"
      printf '%s\n' "{\"type\":\"delta\",\"request_id\":\"$id\",\"phase\":\"answer\",\"text\":\"Plan.\"}"
      printf '%s\n' "{\"type\":\"delta\",\"request_id\":\"$id\",\"phase\":\"answer\",\"text\":\"</think>Let me check.\"}"
      printf '%s\n' "{\"type\":\"delta\",\"request_id\":\"$id\",\"phase\":\"answer\",\"text\":\"<tool_call><function=read><parameter=path>code.txt</parameter></function></tool_call>\"}"
      printf '%s\n' "{\"type\":\"complete\",\"request_id\":\"$id\",\"assistant_context\":\"Plan.</think>Let me check.<tool_call><function=read><parameter=path>code.txt</parameter></function></tool_call>\",\"cache_context\":\"Plan.</think>Let me check.<tool_call><function=read><parameter=path>code.txt</parameter></function></tool_call>\",\"context_full\":false,\"stop_reason\":\"stop\",\"stats\":{\"prompt_tokens\":10,\"cached_prompt_tokens\":0,\"evaluated_prompt_tokens\":10,\"generated_tokens\":6,\"context_used\":16,\"context_limit\":4096,\"ttft_seconds\":0.5,\"elapsed_seconds\":1.25,\"prefill_tps\":20.0,\"decode_tps\":4.0,\"dflash_blocks\":0,\"dflash_proposed\":0,\"dflash_accepted\":0}}"
      ;;
  esac
done
printf 'exited\n' > "$0.exited"
"#
    }

    fn old_sidecar_script() -> &'static str {
        r#"#!/bin/sh
printf '%s\n' "$@" > "$0.args"
printf '%s\n' '{"type":"loading","model":"child-name"}'
printf '%s\n' '{"type":"ready","model":"child-name","bridge_protocol":1,"dflash_active":false,"context_limit":4096,"model_context_limit":262144,"runtime_version":"lfm3-blood","backend":"metal","load_seconds":0.1}'
while IFS= read -r line; do
  printf '%s\n' "$line" >> "$0.received"
done
"#
    }

    #[test]
    fn ready_advertises_fixed_width_and_honest_dflash_sampling() {
        let draft = PathBuf::from("/drafts/lfm3");
        let old = proxy_config(Some(draft.as_path()), 4, 2.5);
        let ready = rewrite_ready(json!({"type":"ready","model":"child"}), &old);
        assert_eq!(ready["dflash_supported"], json!(true));
        assert_eq!(ready["dflash_family"], json!("lfm3"));
        assert_eq!(ready["dflash_configure_supported"], json!(true));
        assert_eq!(ready["lfm3_fixed_width"], json!(4));
        assert_eq!(ready["dflash_sampling_supported"], json!(false));
        assert_eq!(ready["rendered_prompt_supported"], json!(false));
        let sampled = RequestMeta {
            dflash_requested: true,
            draft_enabled: true,
            greedy: false,
            width: 4,
        };
        let mode = synthetic_generation_mode("old-sampled", &sampled, &old);
        assert_eq!(mode["dflash_active"], json!(false));
        assert_eq!(mode["dflash_proposals"], json!(0));

        let new = proxy_config_with(Some(draft.as_path()), 4, 2.5, true, true);
        let ready = rewrite_ready(json!({"type":"ready","model":"child"}), &new);
        assert_eq!(ready["dflash_sampling_supported"], json!(true));
        assert_eq!(ready["lfm3_fixed_width"], json!(4));
        assert_eq!(ready["rendered_prompt_supported"], json!(true));
        let mode = synthetic_generation_mode("new-sampled", &sampled, &new);
        assert_eq!(mode["dflash_active"], json!(true));
        assert_eq!(mode["dflash_proposals"], json!(4));
        assert_eq!(mode["dflash_mode"], json!(4));
        let greedy = RequestMeta {
            greedy: true,
            ..sampled
        };
        let mode = synthetic_generation_mode("new-greedy", &greedy, &new);
        assert_eq!(mode["dflash_active"], json!(true));

        let no_draft = proxy_config_with(None, 4, 2.5, true, true);
        let ready = rewrite_ready(json!({"type":"ready","model":"child"}), &no_draft);
        assert_eq!(ready["dflash_supported"], json!(false));
        assert_eq!(ready["dflash_sampling_supported"], json!(false));
        assert_eq!(ready["lfm3_fixed_width"], Value::Null);
        let mode = synthetic_generation_mode("none", &sampled, &no_draft);
        assert_eq!(mode["dflash_active"], json!(false));
    }

    #[test]
    fn agent_prompt_renders_tools_history_thinking_and_strips_reserved_keys() {
        let (_root, agent) = agent_runtime(AGENT_TEMPLATE);
        let draft = PathBuf::from("/drafts/lfm3");
        let config = proxy_config_with(Some(draft.as_path()), 3, 2.5, true, true);
        let request = json!({
            "type":"generate","request_id":"a1",
            "messages":[
                {"role":"system","content":"Be brief."},
                {"role":"user","content":"read code.txt"},
                {"role":"assistant","content":"","reasoning_content":"need read","tool_calls":[{"type":"function","function":{"name":"read","arguments":{"path":"code.txt"}}}]},
                {"role":"tool","tool_call_id":"c1","name":"read","content":"POMME"},
                {"role":"user","content":"what is in it?"}
            ],
            "max_tokens":-1,"temperature":0.7,"top_k":20,
            "dflash2":true,"dflash_mode":15,
            "client_tools":[{"type":"function","function":{"name":"read","description":"Read a file","parameters":{"type":"object"}}}],
            "parallel_tool_calls":true,
            "seed":18446744073709551615u64,
            "reasoning_effort":"none","preserve_thinking":false,
            "rendered_prompt":"EXTERNAL",
            "rendered_prompt_supported":true,"lfm3_fixed_width":6,
            "lfm3_dflash_width":15,"tools":[],"response_schema":null
        });
        let outgoing = sanitize_generate_with(&request, &config, true, Some(&agent)).unwrap();
        assert_eq!(outgoing.request_id, "a1");
        assert!(outgoing.stream.is_some());
        let line: Value = serde_json::from_str(&outgoing.line).unwrap();
        assert_eq!(line["seed"].as_u64(), Some(u64::MAX));
        assert_eq!(line["max_tokens"], json!(-1));
        assert_eq!(line["dflash2"], json!(true));
        assert_eq!(line["dflash_mode"], json!(3));
        assert_eq!(line["temperature"], json!(0.7));
        assert_eq!(line["top_k"], json!(20));
        assert!(line.get("client_tools").is_none());
        assert!(line.get("parallel_tool_calls").is_none());
        assert!(line.get("rendered_prompt_supported").is_none());
        assert!(line.get("lfm3_fixed_width").is_none());
        assert!(line.get("lfm3_dflash_width").is_none());
        assert!(line.get("tools").is_none());
        assert!(line.get("reasoning_effort").is_none());
        assert!(line.get("preserve_thinking").is_none());
        let rendered = line["rendered_prompt"].as_str().unwrap();
        assert_ne!(rendered, "EXTERNAL");
        assert!(rendered.contains("THINK_OFF"), "{rendered}");
        assert!(rendered.contains("PRESERVE=False"), "{rendered}");
        assert!(rendered.contains("TOOLS=read,"), "{rendered}");
        assert!(rendered.contains("[system:Be brief.]"), "{rendered}");
        assert!(rendered.contains("[user:read code.txt]"), "{rendered}");
        assert!(rendered.contains("CALLS=read={"), "{rendered}");
        assert!(rendered.contains("\"path\""), "{rendered}");
        assert!(rendered.contains("[tool:POMME]"), "{rendered}");
        assert!(rendered.contains("[user:what is in it?]"), "{rendered}");
        assert_eq!(line["messages"].as_array().unwrap().len(), 5);

        let mut default_thinking = request.clone();
        default_thinking
            .as_object_mut()
            .unwrap()
            .remove("reasoning_effort");
        default_thinking
            .as_object_mut()
            .unwrap()
            .remove("preserve_thinking");
        let outgoing =
            sanitize_generate_with(&default_thinking, &config, true, Some(&agent)).unwrap();
        let line: Value = serde_json::from_str(&outgoing.line).unwrap();
        let rendered = line["rendered_prompt"].as_str().unwrap();
        assert!(rendered.contains("THINK_ON"), "{rendered}");
        assert!(rendered.contains("PRESERVE=True"), "{rendered}");
        assert!(
            rendered.trim_end().ends_with("<think>"),
            "the fixture appends the literal open-thinking marker for default thinking: {rendered:?}"
        );

        for (field, value) in [
            ("reasoning_effort", json!("bogus")),
            ("reasoning_effort", json!(3)),
            ("preserve_thinking", json!("yes")),
            ("client_tools", json!([{"type":"function"}])),
        ] {
            let mut invalid = request.clone();
            invalid[field] = value;
            assert!(
                sanitize_generate_with(&invalid, &config, true, Some(&agent)).is_err(),
                "{field}"
            );
        }
        // Without the Agent runtime, tools and rendered prompts stay unavailable.
        assert!(sanitize_generate(&request, &config, true).is_err());
        let mut plain = request.clone();
        plain.as_object_mut().unwrap().remove("client_tools");
        let outgoing = sanitize_generate(&plain, &config, true).unwrap();
        assert!(outgoing.stream.is_none());
        let line: Value = serde_json::from_str(&outgoing.line).unwrap();
        assert!(line.get("rendered_prompt").is_none());
        assert!(line.get("client_tools").is_none());
    }

    #[test]
    fn agent_end_to_end_splits_thinking_filters_tool_calls_and_preserves_fixed_width() {
        let temp = tempdir().unwrap();
        let (_root, agent) = agent_runtime(AGENT_TEMPLATE);
        let script = temp.path().join("agent_blood.sh");
        write_executable(&script, agent_bridge_script());
        let model = temp.path().join("model");
        std::fs::create_dir_all(&model).unwrap();
        let draft = temp.path().join("draft");
        std::fs::create_dir_all(&draft).unwrap();
        let config = proxy_config(Some(draft.as_path()), 3, 2.5);
        let (writer, buffer) = shared_buffer();
        let request = json!({
            "type":"generate","request_id":"a1",
            "messages":[{"role":"user","content":"read code.txt"}],
            "max_tokens":-1,"temperature":0.7,"top_k":20,
            "dflash2":true,"dflash_mode":15,
            "client_tools":[{"type":"function","function":{"name":"read","description":"Read a file","parameters":{"type":"object"}}}],
            "parallel_tool_calls":true,
            "seed":18446744073709551615u64,
            "rendered_prompt":"EXTERNAL"
        });
        let lines = [
            request.to_string(),
            r#"{"type":"shutdown","request_id":"s1"}"#.to_owned(),
        ];
        let input = proxy_input(&lines.iter().map(String::as_str).collect::<Vec<_>>());
        let outcome = run_proxy_core_with_agent(
            &script,
            &model,
            4096,
            &config,
            Some(draft.as_path()),
            input,
            writer,
            false,
            Some(&agent),
        )
        .unwrap();
        assert!(matches!(outcome, ProxyOutcome::Served), "{outcome:?}");
        let events = buffer_lines(&buffer);
        let ready = find_event(&events, "ready", "")[0];
        assert_eq!(ready["dflash_supported"], json!(true));
        assert_eq!(ready["dflash_family"], json!("lfm3"));
        assert_eq!(ready["dflash_sampling_supported"], json!(true));
        assert_eq!(ready["rendered_prompt_supported"], json!(true));
        assert_eq!(ready["lfm3_fixed_width"], json!(3));

        let mode = find_event(&events, "generation_mode", "a1")[0];
        assert_eq!(mode["dflash_requested"], json!(true));
        assert_eq!(mode["dflash_active"], json!(true));
        assert_eq!(mode["dflash_proposals"], json!(3));
        assert_eq!(mode["dflash_mode"], json!(3));

        let deltas: Vec<&Value> = events
            .iter()
            .filter(|event| event["type"] == "delta" && event["request_id"] == "a1")
            .collect();
        let thinking: String = deltas
            .iter()
            .filter(|event| event["phase"] == "thinking")
            .map(|event| event["text"].as_str().unwrap())
            .collect();
        let answer: String = deltas
            .iter()
            .filter(|event| event["phase"] == "answer")
            .map(|event| event["text"].as_str().unwrap())
            .collect();
        assert_eq!(thinking, "Plan.");
        assert_eq!(answer, "Let me check.");
        assert!(deltas.iter().all(|event| {
            let text = event["text"].as_str().unwrap();
            !text.contains("<tool_call>")
                && !text.contains("<function=")
                && !text.contains("</function>")
                && !text.contains("</think>")
        }));

        let preparation: Vec<&Value> = events
            .iter()
            .filter(|event| {
                event["type"] == "generation_status" && event["phase"] == "tool_preparation"
            })
            .collect();
        assert!(!preparation.is_empty(), "{events:?}");
        assert!(
            preparation
                .iter()
                .any(|event| event["tool_name"] == json!("read")),
            "{preparation:?}"
        );

        let complete = find_event(&events, "complete", "a1")[0];
        assert_eq!(complete["stop_reason"], json!("tool_calls"));
        assert_eq!(
            complete["tool_calls"],
            json!([{"name":"read","arguments":{"path":"code.txt"}}])
        );
        assert_eq!(complete["assistant_context"], json!("Let me check."));
        assert_eq!(complete["cache_context"], json!("Let me check."));
        assert_eq!(complete["tool_rounds"], json!(0));
        assert_eq!(complete["turn_context"], Value::Null);
        assert!(!complete.to_string().contains("<tool_call>"));
        assert!(!complete.to_string().contains("<function="));
        // DFlash sampling counters and mapped stop reason still flow through.
        assert_eq!(complete["stats"]["dflash_proposed_tokens"], json!(0));
        assert_eq!(complete["stats"]["round_count"], json!(1));

        let logged = std::fs::read_to_string(format!("{}.requests", script.display())).unwrap();
        let logged: Vec<&str> = logged.lines().collect();
        assert_eq!(logged.len(), 1);
        let request: Value = serde_json::from_str(logged[0]).unwrap();
        assert_eq!(request["seed"].as_u64(), Some(u64::MAX));
        assert_eq!(request["max_tokens"], json!(-1));
        assert_eq!(request["dflash2"], json!(true));
        assert_eq!(request["dflash_mode"], json!(3));
        assert_eq!(request["temperature"], json!(0.7));
        assert_eq!(request["top_k"], json!(20));
        assert!(request.get("client_tools").is_none());
        assert!(request.get("parallel_tool_calls").is_none());
        assert!(request.get("lfm3_fixed_width").is_none());
        assert!(request.get("rendered_prompt_supported").is_none());
        let rendered = request["rendered_prompt"].as_str().unwrap();
        assert_ne!(rendered, "EXTERNAL");
        assert!(rendered.contains("TOOLS=read,"), "{rendered}");
        assert!(rendered.contains("[user:read code.txt]"), "{rendered}");
        assert!(rendered.trim_end().ends_with("<think>"), "{rendered:?}");
        let args: Vec<String> = std::fs::read_to_string(format!("{}.args", script.display()))
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(args.iter().position(|arg| arg == "--draft-width"), Some(6));
        assert_eq!(args[7], "3");
    }

    #[test]
    fn agent_never_reaches_an_old_sidecar_and_falls_back_before_ready() {
        let temp = tempdir().unwrap();
        let (_root, agent) = agent_runtime(AGENT_TEMPLATE);
        let script = temp.path().join("old_blood.sh");
        write_executable(&script, old_sidecar_script());
        let model = temp.path().join("model");
        std::fs::create_dir_all(&model).unwrap();
        let config = proxy_config(None, 3, 2.5);
        let (writer, buffer) = shared_buffer();
        let input = proxy_input(&[
            r#"{"type":"generate","request_id":"a1","messages":[{"role":"user","content":"hi"}],"max_tokens":4}"#,
        ]);
        let outcome = run_proxy_core_with_agent(
            &script,
            &model,
            4096,
            &config,
            None,
            input,
            writer,
            false,
            Some(&agent),
        )
        .unwrap();
        match outcome {
            ProxyOutcome::AgentUnsupported(reason) => {
                assert!(reason.contains("rendered_prompt_supported"), "{reason}")
            }
            other => panic!("expected AgentUnsupported, got {other:?}"),
        }
        assert!(
            buffer.lock().unwrap().is_empty(),
            "no loading/ready event may reach the caller before fallback"
        );
        assert!(
            !temp.path().join("old_blood.sh.received").exists(),
            "the old sidecar received an Agent request"
        );
        assert!(
            temp.path().join("old_blood.sh.args").exists(),
            "the sidecar was probed before ready"
        );
    }
}
