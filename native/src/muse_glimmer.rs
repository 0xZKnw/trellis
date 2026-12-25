//! Native Muse-Glimmer 1.5 text decoder using serialized EXL3 weights.
//!
//! Architecture follows `MuseGlimmerForConditionalGeneration`'s text backbone:
//! a 52-layer dense SwiGLU transformer with 3:1 sliding-window (RoPE) and
//! global (NoPE) gated GQA, centred RMSNorms, qk scaling, an output-gated
//! attention branch and a logit softcap with output multiplier. Vision is not
//! part of this text path.
use crate::{
    array::{Array, Dtype},
    checkpoint::{self, Checkpoint},
    lfm2::{Projection, half_weight},
    linear::checkpoint_array,
};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{fs::File, path::Path};

pub(crate) const DRAFT_TAPS: [usize; 5] = [1, 13, 25, 37, 49];

/// Prefill chunk length for Muse-Glimmer. The default stays 256; the
/// `MLXL3_MUSE_PREFILL_CHUNK` env accepts only 256, 512 or 1024.
fn muse_prefill_chunk_setting(raw: Option<&str>) -> i32 {
    match raw {
        Some("512") => 512,
        Some("1024") => 1024,
        _ => 256,
    }
}

/// Splits `len > 0` tokens into non-empty chunks of at most `step` tokens,
/// flagging only the final chunk (the sole one whose logits are needed).
fn prefill_chunk_ranges(
    len: usize,
    step: usize,
) -> impl Iterator<Item = (std::ops::Range<usize>, bool)> {
    let step = step.max(1);
    let last_start = len.saturating_sub(1) / step * step;
    (0..len)
        .step_by(step)
        .map(move |start| (start..(start + step).min(len), start == last_start))
}

#[derive(Deserialize)]
struct RootConfig {
    model_type: String,
    text_config: TextConfig,
}

#[derive(Deserialize)]
struct TextConfig {
    hidden_size: i32,
    intermediate_size: i32,
    num_hidden_layers: usize,
    num_attention_heads: i32,
    num_key_value_heads: i32,
    head_dim: i32,
    vocab_size: i32,
    max_position_embeddings: i32,
    rms_norm_eps: f32,
    post_norm_eps: f32,
    sliding_window: i32,
    final_logit_softcapping: f32,
    output_multiplier: f32,
    qk_scale_factor: f32,
    hidden_activation: String,
    layer_types: Vec<String>,
    layer_rope_theta: Vec<f32>,
}

fn norm_weight_f32(checkpoint: &Checkpoint, name: &str, width: i32) -> Result<Array> {
    let weight = half_weight(checkpoint, name, Some(&[width]))?;
    let weight = weight.astype(Dtype::Float32)?;
    weight.eval()?;
    Ok(weight)
}

/// `MuseGlimmerTextCenteredRMSNorm`: fp32 norm, fp32 `(1 + weight)` gain, cast
/// back to the activation dtype.
fn centered_rms(x: &Array, gain: &Array, eps: f32) -> Result<Array> {
    x.astype(Dtype::Float32)?
        .rms_norm_without_weight(eps)?
        .mul(gain)?
        .astype(x.dtype())
}

/// `MuseGlimmerRMSNorm` with scale, used for the final decoder norm and
/// (without scale) for embeddings and Q/K.
fn scaled_rms(x: &Array, weight: &Array, eps: f32) -> Result<Array> {
    x.astype(Dtype::Float32)?
        .rms_norm_without_weight(eps)?
        .mul(weight)?
        .astype(x.dtype())
}

fn weightless_rms(x: &Array, eps: f32) -> Result<Array> {
    x.astype(Dtype::Float32)?
        .rms_norm_without_weight(eps)?
        .astype(x.dtype())
}

/// Additive `[1, 1, time, old_len + time]` attention mask for a chunk starting
/// at absolute position `offset`, over `old_len` cached keys followed by `time`
/// new keys; `window` restricts each row to its last `window` keys (the sliding
/// caches hold only `min(offset, window)` keys, so key positions start at
/// `offset - old_len`).
fn additive_mask(offset: i32, old_len: i32, time: i32, window: Option<i32>) -> Result<Array> {
    ensure!(
        offset >= 0 && old_len >= 0 && time > 0 && old_len <= offset,
        "invalid attention mask geometry"
    );
    let total = old_len.checked_add(time).context("mask length overflow")?;
    let rows = usize::try_from(time)?;
    let cols = usize::try_from(total)?;
    let mut values =
        vec![half::f16::NEG_INFINITY.to_bits(); rows.checked_mul(cols).context("mask overflow")?];
    let first_key = offset - old_len;
    let last_key = first_key + total - 1;
    for row in 0..rows {
        let query = offset + i32::try_from(row)?;
        // Visible keys are exactly the contiguous range
        // [max(first_key, query - window + 1), min(last_key, query)].
        let lo = window.map_or(first_key, |w| first_key.max(query - w + 1));
        let hi = last_key.min(query);
        if lo <= hi {
            let start = usize::try_from(lo - first_key)?;
            let end = usize::try_from(hi - first_key + 1)?;
            values[row * cols + start..row * cols + end].fill(0);
        }
    }
    Array::from_f16_bits(&values, &[1, 1, time, total])
}

fn verify_qmv_enabled() -> bool {
    static VALUE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *VALUE.get_or_init(|| std::env::var_os("MLXL3_MUSE_VERIFY_QMV").is_some())
}

fn project(projection: &Projection, x: &Array, tensor: bool) -> Result<Array> {
    if tensor {
        projection.forward_tensor_ops(x)
    } else {
        projection.forward(x)
    }
}

struct Attention {
    q: Projection,
    k: Projection,
    v: Projection,
    gate: Projection,
    output: Projection,
    heads: i32,
    kv_heads: i32,
    head_dim: i32,
    eps: f32,
    qk_scale_factor: f32,
    rope_theta: Option<f32>,
    window: Option<i32>,
    keys: Option<Array>,
    values: Option<Array>,
}

impl Attention {
    fn load(
        checkpoint: &Checkpoint,
        prefix: &str,
        config: &TextConfig,
        index: usize,
    ) -> Result<Self> {
        let sliding = config.layer_types[index] == "sliding_attention";
        let theta = config.layer_rope_theta[index];
        ensure!(
            theta >= 0.0 && theta.is_finite(),
            "invalid Muse-Glimmer layer RoPE base"
        );
        let hidden = config.hidden_size;
        let query_width = config.num_attention_heads * config.head_dim;
        let kv_width = config.num_key_value_heads * config.head_dim;
        Ok(Self {
            q: Projection::load_logical(
                checkpoint,
                &format!("{prefix}.q_proj"),
                hidden,
                query_width,
                false,
            )?,
            k: Projection::load_logical(
                checkpoint,
                &format!("{prefix}.k_proj"),
                hidden,
                kv_width,
                false,
            )?,
            v: Projection::load_logical(
                checkpoint,
                &format!("{prefix}.v_proj"),
                hidden,
                kv_width,
                false,
            )?,
            gate: Projection::load_logical(
                checkpoint,
                &format!("{prefix}.gate_proj"),
                hidden,
                query_width,
                false,
            )?,
            output: Projection::load_logical(
                checkpoint,
                &format!("{prefix}.o_proj"),
                query_width,
                hidden,
                false,
            )?,
            heads: config.num_attention_heads,
            kv_heads: config.num_key_value_heads,
            head_dim: config.head_dim,
            eps: config.rms_norm_eps,
            qk_scale_factor: config.qk_scale_factor,
            rope_theta: (theta > 0.0).then_some(theta),
            window: sliding.then_some(config.sliding_window),
            keys: None,
            values: None,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn forward(
        &mut self,
        x: &Array,
        offset: i32,
        time: i32,
        mask: Option<&Array>,
        tensor: bool,
        trim: bool,
    ) -> Result<Array> {
        let q = project(&self.q, x, tensor)?.reshape(&[1, time, self.heads, self.head_dim])?;
        let q = weightless_rms(&q, self.eps)?;
        let q = if self.qk_scale_factor != 1.0 {
            q.scalar_mul(self.qk_scale_factor)?
        } else {
            q
        }
        .transpose(&[0, 2, 1, 3])?;
        let k = project(&self.k, x, tensor)?.reshape(&[1, time, self.kv_heads, self.head_dim])?;
        let k = weightless_rms(&k, self.eps)?.transpose(&[0, 2, 1, 3])?;
        let v = project(&self.v, x, tensor)?
            .reshape(&[1, time, self.kv_heads, self.head_dim])?
            .transpose(&[0, 2, 1, 3])?;
        let (q, k) = match self.rope_theta {
            Some(theta) => (
                q.rope(self.head_dim, theta, offset)?,
                k.rope(self.head_dim, theta, offset)?,
            ),
            None => (q, k),
        };
        let mut keys = match &self.keys {
            Some(previous) => Array::concatenate(&[previous, &k], 2)?,
            None => k,
        };
        let mut values = match &self.values {
            Some(previous) => Array::concatenate(&[previous, &v], 2)?,
            None => v,
        };
        // During decode (one query) the windowed layers only need their last
        // `window` keys; prefill attends over the chunk and trims afterwards.
        if let Some(window) = self.window
            && keys.shape()[2] > window
            && time == 1
            && trim
        {
            let start = keys.shape()[2] - window;
            keys = keys.slice(2, start, keys.shape()[2])?;
            values = values.slice(2, start, values.shape()[2])?;
        }
        let scale = (self.head_dim as f32).powf(-0.5);
        let attended = match mask {
            Some(mask) => Array::sdpa_mask(&q, &keys, &values, scale, mask)?,
            None => Array::sdpa(&q, &keys, &values, scale, false)?,
        }
        .transpose(&[0, 2, 1, 3])?
        .reshape(&[1, time, self.heads * self.head_dim])?;
        let gate =
            project(&self.gate, x, tensor)?.reshape(&[1, time, self.heads * self.head_dim])?;
        let gated = attended.mul(&gate.sigmoid()?)?;
        let output = project(&self.output, &gated, tensor)?;
        if let Some(window) = self.window
            && keys.shape()[2] > window
            && trim
        {
            let start = keys.shape()[2] - window;
            keys = keys.slice(2, start, keys.shape()[2])?;
            values = values.slice(2, start, values.shape()[2])?;
        }
        self.keys = Some(keys);
        self.values = Some(values);
        Ok(output)
    }

    fn reset(&mut self) {
        self.keys = None;
        self.values = None;
    }

    fn eval_state(&self) -> Result<()> {
        if let Some(keys) = &self.keys {
            keys.eval()?;
        }
        if let Some(values) = &self.values {
            values.eval()?;
        }
        Ok(())
    }
}

struct Layer {
    input_norm: Array,
    post_attention_norm: Array,
    pre_feedforward_norm: Array,
    post_feedforward_norm: Array,
    attention: Attention,
    gate: Projection,
    up: Projection,
    down: Projection,
    eps: f32,
    post_eps: f32,
    window: Option<i32>,
}

impl Layer {
    fn load(checkpoint: &Checkpoint, index: usize, config: &TextConfig) -> Result<Self> {
        let prefix = format!("model.language_model.layers.{index}");
        let hidden = config.hidden_size;
        let gain = |name: &str| -> Result<Array> {
            norm_weight_f32(checkpoint, &format!("{prefix}.{name}.weight"), hidden)?.scalar_add(1.0)
        };
        Ok(Self {
            input_norm: gain("input_layernorm")?,
            post_attention_norm: gain("post_attention_layernorm")?,
            pre_feedforward_norm: gain("pre_feedforward_layernorm")?,
            post_feedforward_norm: gain("post_feedforward_layernorm")?,
            attention: Attention::load(checkpoint, &format!("{prefix}.self_attn"), config, index)?,
            gate: Projection::load_logical(
                checkpoint,
                &format!("{prefix}.mlp.gate_proj"),
                hidden,
                config.intermediate_size,
                false,
            )?,
            up: Projection::load_logical(
                checkpoint,
                &format!("{prefix}.mlp.up_proj"),
                hidden,
                config.intermediate_size,
                false,
            )?,
            down: Projection::load_logical(
                checkpoint,
                &format!("{prefix}.mlp.down_proj"),
                config.intermediate_size,
                hidden,
                false,
            )?,
            eps: config.rms_norm_eps,
            post_eps: config.post_norm_eps,
            window: (config.layer_types[index] == "sliding_attention")
                .then_some(config.sliding_window),
        })
    }

    fn forward(
        &mut self,
        hidden: &Array,
        offset: i32,
        time: i32,
        mask: Option<&Array>,
        tensor: bool,
        trim: bool,
    ) -> Result<Array> {
        let residual = hidden;
        let normed = centered_rms(hidden, &self.input_norm, self.eps)?;
        let attention = self
            .attention
            .forward(&normed, offset, time, mask, tensor, trim)?;
        let attention = centered_rms(&attention, &self.post_attention_norm, self.post_eps)?;
        let hidden = residual.add(&attention)?;
        let residual = &hidden;
        let ff_in = centered_rms(&hidden, &self.pre_feedforward_norm, self.eps)?;
        let gate = project(&self.gate, &ff_in, tensor)?;
        let up = project(&self.up, &ff_in, tensor)?;
        let activated = gate.precise_swiglu(&up)?;
        let down = project(&self.down, &activated, tensor)?;
        let down = centered_rms(&down, &self.post_feedforward_norm, self.post_eps)?;
        residual.add(&down)
    }
}

/// Muse input embeddings: either the resident BF16/F16 table or rows read on
/// demand from the checkpoint. Lazy mode returns the same values as
/// `table.take(ids, 0)?.astype(F16)` while avoiding the 2.7 GB resident table.
enum MuseEmbedding {
    Resident(Array),
    Lazy {
        info: checkpoint::TensorInfo,
        dtype: Dtype,
        rows: u32,
        dim: i32,
    },
}

fn muse_embed_lazy_enabled() -> bool {
    static VALUE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *VALUE.get_or_init(|| std::env::var("MLXL3_MUSE_EMBED_LAZY").as_deref() != Ok("0"))
}

impl MuseEmbedding {
    fn load(checkpoint: &Checkpoint, name: &str, vocab: i32, dim: i32) -> Result<Self> {
        Self::load_mode(checkpoint, name, vocab, dim, muse_embed_lazy_enabled())
    }

    fn load_mode(
        checkpoint: &Checkpoint,
        name: &str,
        vocab: i32,
        dim: i32,
        lazy: bool,
    ) -> Result<Self> {
        if lazy {
            let info = checkpoint
                .tensors
                .get(name)
                .with_context(|| format!("missing {name}"))
                .cloned()?;
            ensure!(
                info.shape == [vocab as usize, dim as usize],
                "{name}: invalid shape {:?}",
                info.shape
            );
            let dtype = match info.dtype.as_str() {
                "F16" => Dtype::Float16,
                "BF16" => Dtype::BFloat16,
                other => anyhow::bail!("{name}: unsupported dtype {other}"),
            };
            let row_bytes = usize::try_from(dim)? * dtype.item_size();
            let expected = u64::try_from(row_bytes)?
                .checked_mul(u64::from(vocab as u32))
                .context("embedding byte size overflow")?;
            ensure!(
                info.data_offsets[1].checked_sub(info.data_offsets[0]) == Some(expected),
                "{name}: embedding byte size does not match shape"
            );
            // Verify the shard handle early so a moved checkpoint fails at load.
            info.source()
                .with_context(|| format!("{name}: unreadable rows"))?;
            return Ok(Self::Lazy {
                info,
                dtype,
                rows: vocab as u32,
                dim,
            });
        }
        let embed = checkpoint_array(checkpoint, name)?;
        ensure!(
            embed.shape() == [vocab, dim],
            "{name}: invalid shape {:?}",
            embed.shape()
        );
        ensure!(
            matches!(embed.dtype(), Dtype::Float16 | Dtype::BFloat16),
            "{name}: unsupported dtype {:?}",
            embed.dtype()
        );
        embed.eval()?;
        Ok(Self::Resident(embed))
    }

    fn dim(&self) -> i32 {
        match self {
            Self::Resident(table) => table.shape()[1],
            Self::Lazy { dim, .. } => *dim,
        }
    }

    /// F16 rows `[1, tokens, dim]`; same values as resident `take` + F16 cast.
    fn take_f16(&self, tokens: &[u32]) -> Result<Array> {
        ensure!(!tokens.is_empty(), "empty Muse embedding lookup");
        match self {
            Self::Resident(table) => {
                let ids = Array::from_i32(
                    &tokens
                        .iter()
                        .map(|&token| i32::try_from(token).context("token id overflow"))
                        .collect::<Result<Vec<_>>>()?,
                    &[1, i32::try_from(tokens.len())?],
                )?;
                table.take(&ids, 0)?.astype(Dtype::Float16)
            }
            Self::Lazy {
                info,
                dtype,
                rows,
                dim,
            } => {
                use std::os::unix::fs::FileExt;
                ensure!(
                    tokens.iter().all(|&token| token < *rows),
                    "Muse embedding token outside the vocabulary"
                );
                let row_bytes = usize::try_from(*dim)? * dtype.item_size();
                let (file, start) = info.source()?;
                let mut bytes = vec![0u8; row_bytes * tokens.len()];
                for (&id, row) in tokens.iter().zip(bytes.chunks_exact_mut(row_bytes)) {
                    let offset = u64::from(id)
                        .checked_mul(row_bytes as u64)
                        .and_then(|offset| offset.checked_add(start))
                        .context("Muse embedding row offset overflow")?;
                    file.read_exact_at(row, offset)?;
                }
                Array::from_bytes(&bytes, &[1, i32::try_from(tokens.len())?, *dim], *dtype)?
                    .astype(Dtype::Float16)
            }
        }
    }
}

pub struct MuseGlimmer {
    embed: MuseEmbedding,
    embed_eps: f32,
    final_norm: Array,
    head: Projection,
    layers: Vec<Layer>,
    vocab: i32,
    context_limit: i32,
    softcap: f32,
    output_multiplier: f32,
    sliding_window: i32,
    tensor_batch: bool,
    offset: i32,
    mask_chunk: i32,
    draft: Option<Box<crate::muse_dflash::MuseDraft>>,
}

/// Snapshots taken before a multi-row target verification; commit keeps the
/// first `retained` appended rows, abort restores the pre-verification caches.
pub(crate) struct MuseVerification {
    base_offset: i32,
    rows: i32,
    old: Vec<(Option<Array>, Option<Array>)>,
}

/// Bounds of the rows kept when committing `retained` verified rows onto an
/// `old_len`-row cache. Verification leaves the cache as `old + all verified
/// rows` (`trim = false`), so commit is a slice of it: the first
/// `old_len + retained` rows, trimmed to the trailing `window` rows when the
/// sliding layer overflows.
fn committed_kv_bounds(old_len: i32, retained: i32, window: Option<i32>) -> Result<(i32, i32)> {
    ensure!(
        old_len >= 0 && retained > 0 && window.is_none_or(|window| window > 0),
        "invalid Muse Glimmer cache bounds"
    );
    let end = old_len
        .checked_add(retained)
        .context("Muse Glimmer cache length overflow")?;
    let start = match window {
        Some(window) if end > window => end - window,
        _ => 0,
    };
    Ok((start, end))
}

impl MuseGlimmer {
    pub fn load(path: &Path) -> Result<Self> {
        let checkpoint = checkpoint::inspect(path)?;
        Self::from_checkpoint(&checkpoint)
    }

    pub fn from_checkpoint(checkpoint: &Checkpoint) -> Result<Self> {
        crate::array::set_default_cache_limit(128 << 20)?;
        let path = &checkpoint.path;
        let root: RootConfig = serde_json::from_reader(File::open(path.join("config.json"))?)?;
        ensure!(root.model_type == "muse_glimmer", "expected Muse Glimmer");
        let c = root.text_config;
        ensure!(
            c.hidden_size > 0
                && c.intermediate_size > 0
                && c.num_hidden_layers > 0
                && c.num_attention_heads > 0
                && c.num_key_value_heads > 0
                && c.num_attention_heads % c.num_key_value_heads == 0
                && c.head_dim > 0
                && c.head_dim % 2 == 0
                && c.vocab_size > 0
                && c.max_position_embeddings > 0
                && c.rms_norm_eps.is_finite()
                && c.rms_norm_eps > 0.0
                && c.post_norm_eps.is_finite()
                && c.post_norm_eps > 0.0
                && c.sliding_window > 0
                && c.final_logit_softcapping.is_finite()
                && c.final_logit_softcapping > 0.0
                && c.output_multiplier.is_finite()
                && c.qk_scale_factor.is_finite()
                && c.hidden_activation == "silu"
                && c.layer_types.len() == c.num_hidden_layers
                && c.layer_rope_theta.len() == c.num_hidden_layers
                && c.layer_types
                    .iter()
                    .all(|kind| matches!(kind.as_str(), "sliding_attention" | "full_attention")),
            "unsupported Muse Glimmer text configuration"
        );
        let embed = MuseEmbedding::load(
            checkpoint,
            "model.language_model.embed_tokens.weight",
            c.vocab_size,
            c.hidden_size,
        )?;
        let final_norm = norm_weight_f32(
            checkpoint,
            "model.language_model.norm.weight",
            c.hidden_size,
        )?;
        let head =
            Projection::load_logical(checkpoint, "lm_head", c.hidden_size, c.vocab_size, false)?;
        let mut layers = Vec::with_capacity(c.num_hidden_layers);
        for index in 0..c.num_hidden_layers {
            layers.push(Layer::load(checkpoint, index, &c)?);
        }
        let tensor_batch = crate::array::supports_exl3_tensor_ops().unwrap_or(false);
        Ok(Self {
            embed,
            embed_eps: c.rms_norm_eps,
            final_norm,
            head,
            layers,
            vocab: c.vocab_size,
            context_limit: c.max_position_embeddings,
            softcap: c.final_logit_softcapping,
            output_multiplier: c.output_multiplier,
            sliding_window: c.sliding_window,
            tensor_batch,
            offset: 0,
            mask_chunk: muse_prefill_chunk_setting(
                std::env::var("MLXL3_MUSE_PREFILL_CHUNK").ok().as_deref(),
            ),
            draft: None,
        })
    }

    pub fn context_limit(&self) -> i32 {
        self.context_limit
    }

    pub fn prefill_chunk_size(&self) -> usize {
        self.mask_chunk as usize
    }

    pub fn position(&self) -> i32 {
        self.offset
    }

    pub fn configure_dflash2(&mut self, dir: Option<&Path>) -> Result<bool> {
        match dir {
            Some(dir) => {
                if self.draft.is_none() {
                    let hidden = self.embed.dim();
                    let draft = crate::muse_dflash::MuseDraft::load(dir, hidden, self.vocab)?;
                    self.draft = Some(Box::new(draft));
                    crate::array::synchronize()?;
                    crate::array::clear_cache()?;
                }
                Ok(true)
            }
            None => {
                self.draft = None;
                crate::array::synchronize()?;
                crate::array::clear_cache()?;
                Ok(false)
            }
        }
    }

    pub fn dflash2_active(&self) -> bool {
        self.draft.is_some()
    }

    pub fn draft_stats(&self) -> (u64, u64, u64, f64) {
        self.draft
            .as_ref()
            .map(|draft| {
                (
                    draft.proposed,
                    draft.accepted,
                    draft.blocks,
                    draft.block_seconds,
                )
            })
            .unwrap_or((0, 0, 0, 0.0))
    }

    pub fn reset(&mut self) {
        self.offset = 0;
        for layer in &mut self.layers {
            layer.attention.reset();
        }
        if let Some(draft) = &mut self.draft {
            draft.reset();
        }
    }

    pub fn eval_state(&self) -> Result<()> {
        for layer in &self.layers {
            layer.attention.eval_state()?;
        }
        Ok(())
    }

    pub fn forward(&mut self, token: u32) -> Result<Array> {
        if std::env::var_os("MLXL3_MUSE_PROFILE").is_some() {
            self.profile_step(token)?;
            // Return a dummy finite logits row for callers that only need the profile run.
            return Array::zeros_dtype(&[1, 1, self.vocab], Dtype::Float16);
        }
        self.forward_tokens(&[token])
    }

    /// Diagnostic timing of one decode token, forced to completion after each stage.
    pub fn profile_step(&mut self, token: u32) -> Result<()> {
        use std::time::Instant;
        fn done(a: &Array) -> Result<()> {
            a.eval()?;
            crate::array::synchronize()
        }
        let mut totals = [0f64; 20];
        let mark = |slot: usize, start: Instant, totals: &mut [f64; 20]| {
            totals[slot] += start.elapsed().as_secs_f64() * 1e3;
        };
        let offset = self.offset;
        let time = 1i32;
        let total_start = Instant::now();
        let t = Instant::now();
        let embedding = self.embed.take_f16(&[token])?;
        let mut hidden = weightless_rms(&embedding, self.embed_eps)?;
        done(&hidden)?;
        mark(0, t, &mut totals);
        for layer in &mut self.layers {
            let t = Instant::now();
            let residual = hidden.try_clone()?;
            let normed = centered_rms(&hidden, &layer.input_norm, layer.eps)?;
            done(&normed)?;
            mark(1, t, &mut totals);

            let a = &mut layer.attention;
            let t = Instant::now();
            let q =
                a.q.forward(&normed)?
                    .reshape(&[1, time, a.heads, a.head_dim])?;
            done(&q)?;
            mark(2, t, &mut totals);
            let t = Instant::now();
            let q = weightless_rms(&q, a.eps)?;
            let q = if a.qk_scale_factor != 1.0 {
                q.scalar_mul(a.qk_scale_factor)?
            } else {
                q
            }
            .transpose(&[0, 2, 1, 3])?;
            let k = weightless_rms(
                &a.k.forward(&normed)?
                    .reshape(&[1, time, a.kv_heads, a.head_dim])?,
                a.eps,
            )?
            .transpose(&[0, 2, 1, 3])?;
            done(&q)?;
            done(&k)?;
            mark(3, t, &mut totals);
            let t = Instant::now();
            let v =
                a.v.forward(&normed)?
                    .reshape(&[1, time, a.kv_heads, a.head_dim])?
                    .transpose(&[0, 2, 1, 3])?;
            done(&v)?;
            mark(4, t, &mut totals);
            let t = Instant::now();
            let (q, k) = match a.rope_theta {
                Some(theta) => (
                    q.rope(a.head_dim, theta, offset)?,
                    k.rope(a.head_dim, theta, offset)?,
                ),
                None => (q, k),
            };
            done(&q)?;
            mark(5, t, &mut totals);
            let t = Instant::now();
            let mut keys = match &a.keys {
                Some(previous) => Array::concatenate(&[previous, &k], 2)?,
                None => k,
            };
            let mut values = match &a.values {
                Some(previous) => Array::concatenate(&[previous, &v], 2)?,
                None => v,
            };
            if let Some(window) = a.window
                && keys.shape()[2] > window
            {
                let start = keys.shape()[2] - window;
                keys = keys.slice(2, start, keys.shape()[2])?;
                values = values.slice(2, start, values.shape()[2])?;
            }
            done(&keys)?;
            mark(6, t, &mut totals);
            let t = Instant::now();
            let scale = (a.head_dim as f32).powf(-0.5);
            let attended = Array::sdpa(&q, &keys, &values, scale, false)?
                .transpose(&[0, 2, 1, 3])?
                .reshape(&[1, time, a.heads * a.head_dim])?;
            done(&attended)?;
            mark(7, t, &mut totals);
            let t = Instant::now();
            let gate = a
                .gate
                .forward(&normed)?
                .reshape(&[1, time, a.heads * a.head_dim])?;
            done(&gate)?;
            mark(8, t, &mut totals);
            let t = Instant::now();
            let gated = attended.mul(&gate.sigmoid()?)?;
            done(&gated)?;
            mark(9, t, &mut totals);
            let t = Instant::now();
            let attention = a.output.forward(&gated)?;
            done(&attention)?;
            mark(10, t, &mut totals);
            a.keys = Some(keys);
            a.values = Some(values);

            let t = Instant::now();
            let attention = centered_rms(&attention, &layer.post_attention_norm, layer.post_eps)?;
            hidden = residual.add(&attention)?;
            done(&hidden)?;
            mark(11, t, &mut totals);

            let t = Instant::now();
            let residual2 = hidden.try_clone()?;
            let ff_in = centered_rms(&hidden, &layer.pre_feedforward_norm, layer.eps)?;
            done(&ff_in)?;
            mark(12, t, &mut totals);
            let t = Instant::now();
            let gate = layer.gate.forward(&ff_in)?;
            done(&gate)?;
            mark(13, t, &mut totals);
            let t = Instant::now();
            let up = layer.up.forward(&ff_in)?;
            done(&up)?;
            mark(14, t, &mut totals);
            let t = Instant::now();
            let activated = gate.precise_swiglu(&up)?;
            done(&activated)?;
            mark(15, t, &mut totals);
            let t = Instant::now();
            let down = layer.down.forward(&activated)?;
            done(&down)?;
            mark(16, t, &mut totals);
            let t = Instant::now();
            let down = centered_rms(&down, &layer.post_feedforward_norm, layer.post_eps)?;
            hidden = residual2.add(&down)?;
            done(&hidden)?;
            mark(17, t, &mut totals);
        }
        let t = Instant::now();
        let normalized = scaled_rms(&hidden, &self.final_norm, self.embed_eps)?;
        done(&normalized)?;
        let raw = self.head.forward(&normalized)?;
        let logits = raw
            .scalar_mul(self.output_multiplier)?
            .softcap(self.softcap)?;
        done(&logits)?;
        mark(18, t, &mut totals);
        let total = total_start.elapsed().as_secs_f64() * 1e3;
        let names = [
            "embed",
            "input_norm",
            "q",
            "k_norm",
            "v",
            "rope",
            "kv_concat",
            "sdpa",
            "gate",
            "sigmoid_mul",
            "o",
            "post_attn_norm_add",
            "ff_norm",
            "mlp_gate",
            "mlp_up",
            "swiglu",
            "mlp_down",
            "post_ff_norm_add",
            "final_norm_head",
        ];
        let mut line = format!("MUSE_PROFILE total={total:.1}ms");
        for (name, value) in names.iter().zip(totals) {
            line.push_str(&format!(" {name}={value:.1}"));
        }
        eprintln!("{line}");
        self.offset += 1;
        Ok(())
    }

    fn run(
        &mut self,
        tokens: &[u32],
        full_mask: Option<&Array>,
        window_mask: Option<&Array>,
        tensor: bool,
        capture: bool,
        compute_logits: bool,
    ) -> Result<(Option<Array>, Option<Array>)> {
        let time = i32::try_from(tokens.len()).context("Muse Glimmer batch is too large")?;
        let next_offset = self
            .offset
            .checked_add(time)
            .context("Muse Glimmer position overflow")?;
        ensure!(
            next_offset <= self.context_limit,
            "Muse Glimmer context is full"
        );
        let embedding = self.embed.take_f16(tokens)?;
        let mut hidden = weightless_rms(&embedding, self.embed_eps)?;
        let mut taps = Vec::with_capacity(DRAFT_TAPS.len());
        for (index, layer) in self.layers.iter_mut().enumerate() {
            let mask = if layer.window.is_some() {
                window_mask
            } else {
                full_mask
            };
            hidden = layer.forward(&hidden, self.offset, time, mask, tensor, true)?;
            if capture && DRAFT_TAPS.contains(&index) {
                taps.push(hidden.try_clone()?);
            }
        }
        let features = if capture {
            let hidden_size = self.embed.dim();
            let joined = Array::concatenate(&taps.iter().collect::<Vec<_>>(), 2)?;
            Some(joined.reshape(&[time, DRAFT_TAPS.len() as i32 * hidden_size])?)
        } else {
            None
        };
        let logits = if compute_logits {
            let hidden = hidden.slice(1, time - 1, time)?;
            let normalized = scaled_rms(&hidden, &self.final_norm, self.embed_eps)?;
            let raw = self.head.forward(&normalized)?;
            Some(
                raw.scalar_mul(self.output_multiplier)?
                    .softcap(self.softcap)?,
            )
        } else {
            None
        };
        self.offset = next_offset;
        Ok((logits, features))
    }

    pub fn forward_tokens(&mut self, tokens: &[u32]) -> Result<Array> {
        ensure!(
            !tokens.is_empty() && tokens.iter().all(|&token| token < self.vocab as u32),
            "invalid Muse Glimmer tokens"
        );
        let mut output = None;
        let step = usize::try_from(self.mask_chunk)?;
        for (range, last) in prefill_chunk_ranges(tokens.len(), step) {
            let chunk = &tokens[range];
            let time = i32::try_from(chunk.len()).context("Muse Glimmer chunk is too large")?;
            let start = self.offset;
            let total = start
                .checked_add(time)
                .context("Muse Glimmer position overflow")?;
            ensure!(total <= self.context_limit, "Muse Glimmer context is full");
            let (full_mask, window_mask) = if time > 1 {
                let full_old = start;
                let window_old = start.min(self.sliding_window);
                (
                    Some(additive_mask(start, full_old, time, None)?),
                    Some(additive_mask(
                        start,
                        window_old,
                        time,
                        Some(self.sliding_window),
                    )?),
                )
            } else {
                (None, None)
            };
            let tensor = self.tensor_batch && time > 1;
            let capture = self.draft.is_some();
            let result = self.run(
                chunk,
                full_mask.as_ref(),
                window_mask.as_ref(),
                tensor,
                capture,
                last,
            );
            match result {
                Ok((logits, features)) => {
                    if let (Some(draft), Some(features)) = (self.draft.as_deref_mut(), features)
                        && let Err(error) = draft.append_context(&features, start)
                    {
                        self.reset();
                        return Err(error.context(
                            "Muse Glimmer DFlash2 context append failed; its cache was reset",
                        ));
                    }
                    if let Some(logits) = logits {
                        output = Some(logits);
                    }
                }
                Err(error) => {
                    self.reset();
                    return Err(error.context("Muse Glimmer forward failed; its cache was reset"));
                }
            }
        }
        output.context("empty Muse Glimmer token sequence")
    }

    pub(crate) fn draft_embed_raw(&self, tokens: &[u32]) -> Result<Array> {
        ensure!(
            !tokens.is_empty() && tokens.iter().all(|&token| token < self.vocab as u32),
            "invalid Muse Glimmer drafter tokens"
        );
        let rows = i32::try_from(tokens.len())?;
        let dim = self.embed.dim();
        self.embed.take_f16(tokens)?.reshape(&[rows, dim])
    }

    pub(crate) fn draft_head_raw(&self, hidden: &Array) -> Result<Array> {
        self.head
            .forward_tensor_ops(&hidden.astype(Dtype::Float16)?)
    }

    /// Runs `rows` (1..=16) tokens through the target without committing them:
    /// appends their K/V to the caches, captures the five draft tap features,
    /// and returns logits for every row plus the verification snapshot.
    pub(crate) fn verify_rows_capture(
        &mut self,
        tokens: &[u32],
    ) -> Result<(Array, Array, MuseVerification)> {
        let rows = i32::try_from(tokens.len()).context("Muse Glimmer verify batch is too large")?;
        let base_offset = self.offset;
        let next_offset = base_offset
            .checked_add(rows)
            .context("Muse Glimmer position overflow")?;
        ensure!(
            (1..=64).contains(&rows)
                && tokens.iter().all(|&token| token < self.vocab as u32)
                && next_offset <= self.context_limit,
            "invalid Muse Glimmer verification request"
        );
        let old: Vec<(Option<Array>, Option<Array>)> = self
            .layers
            .iter()
            .map(|layer| {
                Ok((
                    layer
                        .attention
                        .keys
                        .as_ref()
                        .map(Array::try_clone)
                        .transpose()?,
                    layer
                        .attention
                        .values
                        .as_ref()
                        .map(Array::try_clone)
                        .transpose()?,
                ))
            })
            .collect::<Result<_>>()?;
        let operation = (|| -> Result<(Array, Array)> {
            let embedding = self.embed.take_f16(tokens)?;
            let mut hidden = weightless_rms(&embedding, self.embed_eps)?;
            let full_mask = if rows > 1 {
                Some(additive_mask(base_offset, base_offset, rows, None)?)
            } else {
                None
            };
            let sliding_old = self
                .layers
                .iter()
                .find_map(|layer| {
                    layer
                        .window
                        .is_some()
                        .then(|| layer.attention.keys.as_ref().map_or(0, |k| k.shape()[2]))
                })
                .unwrap_or(0);
            let window_mask = if rows > 1 || sliding_old + rows > self.sliding_window {
                Some(additive_mask(
                    base_offset,
                    sliding_old,
                    rows,
                    Some(self.sliding_window),
                )?)
            } else {
                None
            };
            let trace = std::env::var_os("MLXL3_MUSE_DRAFT_TRACE").is_some();
            let layers_started = std::time::Instant::now();
            let mut taps = Vec::with_capacity(DRAFT_TAPS.len());
            for (index, layer) in self.layers.iter_mut().enumerate() {
                let mask = if layer.window.is_some() {
                    window_mask.as_ref()
                } else {
                    full_mask.as_ref()
                };
                hidden = layer.forward(
                    &hidden,
                    base_offset,
                    rows,
                    mask,
                    self.tensor_batch && !verify_qmv_enabled(),
                    false,
                )?;
                if DRAFT_TAPS.contains(&index) {
                    taps.push(hidden.try_clone()?);
                }
            }
            let layers_ms = layers_started.elapsed().as_secs_f64() * 1e3;
            if trace {
                hidden.eval()?;
                crate::array::synchronize()?;
                eprintln!(
                    "MUSE_VERIFY rows={rows} layers={layers_ms:.1}ms layers_eval={:.1}ms",
                    layers_started.elapsed().as_secs_f64() * 1e3
                );
            }
            let head_started = std::time::Instant::now();
            let hidden_size = self.embed.dim();
            let features = Array::concatenate(&taps.iter().collect::<Vec<_>>(), 2)?
                .reshape(&[rows, DRAFT_TAPS.len() as i32 * hidden_size])?;
            let normalized = scaled_rms(&hidden, &self.final_norm, self.embed_eps)?;
            let raw = self.head.forward_tensor_ops(&normalized)?;
            let logits = raw
                .scalar_mul(self.output_multiplier)?
                .softcap(self.softcap)?
                .reshape(&[rows, self.vocab])?;
            if trace {
                logits.eval()?;
                crate::array::synchronize()?;
                eprintln!(
                    "MUSE_VERIFY rows={rows} head_eval={:.1}ms",
                    head_started.elapsed().as_secs_f64() * 1e3
                );
            }
            Ok((logits, features))
        })();
        match operation {
            Ok((logits, features)) => Ok((
                logits,
                features,
                MuseVerification {
                    base_offset,
                    rows,
                    old,
                },
            )),
            Err(error) => {
                for (layer, (keys, values)) in self.layers.iter_mut().zip(old) {
                    layer.attention.keys = keys;
                    layer.attention.values = values;
                }
                self.offset = base_offset;
                Err(error)
            }
        }
    }

    fn commit_verification(
        &mut self,
        verification: MuseVerification,
        retained: usize,
    ) -> Result<()> {
        let MuseVerification {
            base_offset,
            rows,
            old,
        } = verification;
        ensure!(
            retained >= 1 && retained <= usize::try_from(rows)?,
            "invalid Muse Glimmer verification retention"
        );
        let retained = i32::try_from(retained)?;
        for (layer, (old_keys, _old_values)) in self.layers.iter_mut().zip(old) {
            let old_len = old_keys.as_ref().map_or(0, |keys| keys.shape()[2]);
            let current_keys = layer
                .attention
                .keys
                .take()
                .context("missing Muse Glimmer verification keys")?;
            let current_values = layer
                .attention
                .values
                .take()
                .context("missing Muse Glimmer verification values")?;
            // `verify_rows_capture` forwards with `trim = false`, so the
            // current caches are exactly `old + all rows`. Slicing them gives
            // `old + retained` (or its trailing window) without copying the
            // cached prefix through a second concatenation.
            debug_assert_eq!(current_keys.shape()[2], old_len + rows);
            debug_assert_eq!(current_values.shape()[2], old_len + rows);
            let (start, end) = committed_kv_bounds(old_len, retained, layer.window)?;
            layer.attention.keys = Some(if start == 0 && end == current_keys.shape()[2] {
                current_keys
            } else {
                current_keys.slice(2, start, end)?
            });
            layer.attention.values = Some(if start == 0 && end == current_values.shape()[2] {
                current_values
            } else {
                current_values.slice(2, start, end)?
            });
        }
        self.offset = base_offset + retained;
        Ok(())
    }

    fn abort_verification(&mut self, verification: MuseVerification) {
        for (layer, (keys, values)) in self.layers.iter_mut().zip(verification.old) {
            layer.attention.keys = keys;
            layer.attention.values = values;
        }
        self.offset = verification.base_offset;
    }

    /// Greedy DFlash-2 step after the already delivered `anchor`: returns the next
    /// token to deliver (from the pending queue or a fresh verified block).
    pub fn advance_dflash2_greedy(&mut self, anchor: u32, remaining: usize) -> Result<u32> {
        let mut draft = self
            .draft
            .take()
            .context("Muse Glimmer DFlash2 drafter is not loaded")?;
        let result = (|| -> Result<u32> {
            if let Some(token) = draft.pending_pop() {
                return Ok(token);
            }
            let base = self.offset;
            let room = usize::try_from(self.context_limit - base).unwrap_or(0);
            ensure!(room >= 1, "Muse Glimmer context is full");
            let count = draft
                .max_proposals()
                .min(room.saturating_sub(1))
                .min(remaining.max(1));
            if count == 0 {
                let (logits, features, verification) = self.verify_rows_capture(&[anchor])?;
                let target_ids = logits.chat_greedy_ids()?;
                let bonus = *target_ids
                    .first()
                    .context("empty Muse Glimmer verify logits")?;
                self.commit_verification(verification, 1)?;
                draft.append_context(&features.slice(0, 0, 1)?, base)?;
                ensure!(
                    draft.offset() == self.offset,
                    "Muse Glimmer drafter/target position mismatch after single row"
                );
                return Ok(bonus);
            }
            let trace = std::env::var_os("MLXL3_MUSE_DRAFT_TRACE").is_some();
            let t_verify = std::time::Instant::now();
            let (proposals, propose_ms) = {
                let started = std::time::Instant::now();
                let proposals = draft.propose(self, anchor, count)?;
                (proposals, started.elapsed().as_secs_f64() * 1e3)
            };
            let t0 = std::time::Instant::now();
            let verify_tokens = {
                let mut tokens = Vec::with_capacity(count + 1);
                tokens.push(anchor);
                tokens.extend_from_slice(&proposals);
                let pad = std::env::var("MLXL3_MUSE_VERIFY_PAD")
                    .ok()
                    .and_then(|value| value.parse::<usize>().ok())
                    .filter(|pad| matches!(pad, 16 | 32 | 64))
                    .unwrap_or(16);
                let padded = tokens.len().div_ceil(pad).max(1) * pad;
                tokens.resize(padded, anchor);
                tokens
            };
            let (logits, features, verification) = self.verify_rows_capture(&verify_tokens)?;
            let build_ms = t0.elapsed().as_secs_f64() * 1e3;
            let eval_started = std::time::Instant::now();
            let target_ids = match logits.chat_greedy_ids() {
                Ok(ids) => ids,
                Err(error) => {
                    self.abort_verification(verification);
                    return Err(error);
                }
            };
            let verify_eval_ms = eval_started.elapsed().as_secs_f64() * 1e3;
            let acceptance = match crate::speculative::greedy_accept(
                &proposals,
                &target_ids[..proposals.len() + 1],
            ) {
                Some(acceptance) => acceptance,
                None => {
                    self.abort_verification(verification);
                    anyhow::bail!("invalid Muse Glimmer greedy verification");
                }
            };
            let accepted = acceptance.accepted_draft_tokens;
            let bonus = acceptance.target_token;
            let retained = accepted + 1;
            self.commit_verification(verification, retained)?;
            draft.append_context(&features.slice(0, 0, i32::try_from(retained)?)?, base)?;
            draft.accepted += accepted as u64;
            ensure!(
                draft.offset() == self.offset,
                "Muse Glimmer drafter/target position mismatch after verification"
            );
            for &token in &proposals[..accepted] {
                draft.queue([token]);
            }
            draft.queue([bonus]);
            if trace {
                eprintln!(
                    "MUSE_DFLASH count={count} accepted={accepted} retained={retained} base={base} propose={propose_ms:.1}ms verify_build={build_ms:.1}ms verify_eval={verify_eval_ms:.1}ms total={:.1}ms",
                    t_verify.elapsed().as_secs_f64() * 1e3
                );
            }
            draft
                .pending_pop()
                .context("empty Muse Glimmer DFlash2 proposal queue")
        })();
        self.draft = Some(draft);
        if result.is_err() {
            self.reset();
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefill_chunk_setting_accepts_only_supported_values() {
        assert_eq!(muse_prefill_chunk_setting(None), 256);
        assert_eq!(muse_prefill_chunk_setting(Some("")), 256);
        assert_eq!(muse_prefill_chunk_setting(Some("256")), 256);
        assert_eq!(muse_prefill_chunk_setting(Some("512")), 512);
        assert_eq!(muse_prefill_chunk_setting(Some("1024")), 1024);
        for rejected in ["128", "2048", "abc", "512 ", " 512", "0512", "-512"] {
            assert_eq!(
                muse_prefill_chunk_setting(Some(rejected)),
                256,
                "rejected value {rejected:?}"
            );
        }
    }

    #[test]
    fn prefill_chunk_ranges_cover_tokens_and_flag_only_the_last_chunk() {
        for step in [256, 512, 1024] {
            for len in [1, 2, 255, 256, 257, 511, 512, 513, 1024, 1025, 2500] {
                let chunks: Vec<_> = prefill_chunk_ranges(len, step).collect();
                assert_eq!(chunks.len(), len.div_ceil(step), "len={len} step={step}");
                let mut next = 0;
                for (index, (range, last)) in chunks.iter().enumerate() {
                    assert_eq!(range.start, next, "len={len} step={step}");
                    assert!(range.end > range.start && range.end - range.start <= step);
                    assert_eq!(*last, index + 1 == chunks.len(), "len={len} step={step}");
                    assert_eq!(*last, range.end == len, "len={len} step={step}");
                    next = range.end;
                }
                assert_eq!(next, len);
            }
        }
    }

    #[test]
    fn committed_kv_bounds_match_prefix_and_window_trim() {
        for window in [None, Some(7), Some(2048)] {
            for old_len in [0, 1, 6, 7, 8, 2047, 2048, 2049, 4096] {
                for rows in [1, 2, 16, 64] {
                    for retained in 1..=rows {
                        let (start, end) = committed_kv_bounds(old_len, retained, window).unwrap();
                        let current: Vec<i32> = (0..old_len + rows).collect();
                        let mut expected: Vec<i32> = (0..old_len + retained).collect();
                        if let Some(window) = window
                            && expected.len() > window as usize
                        {
                            let trim = expected.len() - window as usize;
                            expected = expected[trim..].to_vec();
                        }
                        assert_eq!(&current[start as usize..end as usize], expected.as_slice());
                    }
                }
            }
        }
    }

    #[test]
    #[ignore = "requires Muse-Glimmer checkpoint (set MLXL3_MUSE_BENCH_ROOT)"]
    fn lazy_embedding_matches_resident() -> Result<()> {
        let root = std::path::PathBuf::from(
            std::env::var("MLXL3_MUSE_BENCH_ROOT")
                .context("set MLXL3_MUSE_BENCH_ROOT to the checkpoint directory")?,
        );
        let checkpoint = checkpoint::inspect(&root)?;
        let name = "model.language_model.embed_tokens.weight";
        let info = checkpoint
            .tensors
            .get(name)
            .with_context(|| format!("missing {name}"))?;
        let shape = &info.shape;
        ensure!(shape.len() == 2, "embedding rank");
        let (rows, dim) = (shape[0] as u32, shape[1] as i32);
        let resident = MuseEmbedding::load_mode(&checkpoint, name, rows as i32, dim, false)?;
        let lazy = MuseEmbedding::load_mode(&checkpoint, name, rows as i32, dim, true)?;
        let batches: Vec<Vec<u32>> = vec![
            vec![0],
            vec![1, 2, 3, 4, 5, 6, 7, 8],
            vec![rows - 1, 0, 1, rows - 2, 1],
            (0..64).map(|i| i * 1999 % rows).collect(),
            (0..153).map(|i| i * 131 % rows).collect(),
        ];
        for tokens in batches {
            let a = resident.take_f16(&tokens)?;
            let b = lazy.take_f16(&tokens)?;
            assert_eq!(a.shape(), b.shape());
            assert_eq!(a.dtype(), Dtype::Float16);
            assert!(a.to_f32()?.iter().all(|v| v.is_finite()));
            assert_eq!(a.to_bytes()?, b.to_bytes()?, "lazy embedding bits differ");
        }
        ensure!(
            lazy.take_f16(&[rows]).is_err(),
            "row past the embedding table accepted"
        );
        Ok(())
    }

    #[test]
    fn mask_window_is_causal_and_bounded() {
        let mask = additive_mask(4, 4, 3, Some(3)).unwrap();
        let values = mask.to_f32().unwrap();
        assert_eq!(mask.shape(), &[1, 1, 3, 7]);
        for row in 0..3 {
            let query = 4 + row;
            for col in 0..7 {
                let allowed = col <= query && col > query - 3;
                let value = values[row * 7 + col];
                if allowed {
                    assert_eq!(value, 0.0);
                } else {
                    assert!(value.is_infinite() && value.is_sign_negative());
                }
            }
        }
        // A sliding cache trimmed to its last window holds keys 952..2999 at offset 3000.
        let mask = additive_mask(3000, 2048, 2, Some(2048)).unwrap();
        let values = mask.to_f32().unwrap();
        assert_eq!(mask.shape(), &[1, 1, 2, 2050]);
        for (col, &value) in values.iter().enumerate().take(2050) {
            let key = 952 + col as i32;
            let allowed_row0 = (953..=3000).contains(&key);
            if allowed_row0 {
                assert_eq!(value, 0.0, "col {col} key {key}");
            } else {
                assert!(value.is_infinite() && value.is_sign_negative(), "col {col}");
            }
        }
    }
}
