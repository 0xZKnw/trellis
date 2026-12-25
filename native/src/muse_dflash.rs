//! Muse-Glimmer 1.5 DFlash-2 drafter (EXL3 assistant checkpoint).
//!
//! Reference: ExLlamaV3/SGLang `DFlash2DraftModel` (5 layers, block 16,
//! 32Q/8KV, head_dim 128, conv taps 2 with groups of 16, 5 target taps,
//! top-16 candidate selector with rank-256 codebooks). The target verifies
//! every proposal; this module only proposes.
use crate::{
    array::{Array, Dtype},
    checkpoint::{self, Checkpoint},
    lfm2::Projection,
    linear::checkpoint_array,
};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{collections::VecDeque, fs::File, path::Path};

#[derive(Clone, Debug, Deserialize)]
struct DflashSection {
    block_size: usize,
    mask_token_id: u32,
    target_layer_ids: Vec<usize>,
    conv_kernel_size: i32,
    conv_group_size: i32,
    selector_rank: i32,
    selector_top_k: i32,
}

#[derive(Clone, Debug, Deserialize)]
struct DraftConfig {
    model_type: String,
    hidden_size: i32,
    intermediate_size: i32,
    num_hidden_layers: usize,
    num_attention_heads: i32,
    num_key_value_heads: i32,
    head_dim: i32,
    rms_norm_eps: f32,
    vocab_size: i32,
    sliding_window: i32,
    #[serde(default)]
    is_causal: Option<bool>,
    #[serde(default)]
    architectures: Vec<String>,
    #[serde(default)]
    rope_parameters: Option<RopeParameters>,
    dflash_config: DflashSection,
}

#[derive(Clone, Debug, Deserialize)]
struct RopeParameters {
    rope_theta: f32,
}

fn f32_vector(ckpt: &Checkpoint, name: &str, len: i32) -> Result<Array> {
    let w = checkpoint_array(ckpt, name)?;
    ensure!(w.shape() == [len], "{name}: shape {:?}", w.shape());
    let w = w.astype(Dtype::Float32)?;
    w.eval()?;
    Ok(w)
}

/// RMSNorm in FP32 with a weight, cast to F16 for the projections.
fn norm_weighted_f32(x: &Array, weight: &Array, eps: f32) -> Result<Array> {
    let cast = if x.dtype() == Dtype::Float32 {
        None
    } else {
        Some(x.astype(Dtype::Float32)?)
    };
    cast.as_ref()
        .unwrap_or(x)
        .rms_norm_without_weight(eps)?
        .mul(weight)
}

struct GroupedConv {
    base: Array,
    projection: Projection,
    taps: i32,
    groups: i32,
    group: i32,
}

impl GroupedConv {
    fn load(ckpt: &Checkpoint, prefix: &str, c: &DraftConfig) -> Result<Self> {
        let h = c.hidden_size;
        let taps = c.dflash_config.conv_kernel_size;
        let group = c.dflash_config.conv_group_size;
        ensure!(
            taps >= 1 && group > 0 && h % group == 0,
            "invalid Muse DFlash2 convolution geometry"
        );
        let groups = h / group;
        let base = checkpoint_array(ckpt, &format!("{prefix}.base_kernel"))?;
        ensure!(
            base.shape() == [2, taps, h],
            "{prefix}.base_kernel: shape {:?}",
            base.shape()
        );
        let base = base.astype(Dtype::Float32)?;
        base.eval()?;
        Ok(Self {
            base,
            projection: Projection::load_logical(
                ckpt,
                &format!("{prefix}.kernel_projection"),
                h,
                2 * taps * groups,
                false,
            )?,
            taps,
            groups,
            group,
        })
    }

    fn coefficients(&self, x: &Array) -> Result<Array> {
        let rows = x.shape()[0];
        let cast = if x.dtype() == Dtype::Float16 {
            None
        } else {
            Some(x.astype(Dtype::Float16)?)
        };
        let value = self
            .projection
            .forward_tensor_ops(cast.as_ref().unwrap_or(x))?;
        let value = if value.dtype() == Dtype::Float32 {
            value
        } else {
            value.astype(Dtype::Float32)?
        };
        value.reshape(&[rows, 2, self.taps, self.groups])
    }

    fn apply(
        &self,
        x: &Array,
        coefficients: &Array,
        side: i32,
        residual: Option<&Array>,
    ) -> Result<Array> {
        let rows = x.shape()[0];
        let h = self.groups * self.group;
        ensure!(
            x.shape() == [rows, h]
                && coefficients.shape() == [rows, 2, self.taps, self.groups]
                && (0..2).contains(&side)
                && residual.is_none_or(|r| r.shape() == [rows, h]),
            "invalid Muse DFlash2 convolution operands"
        );
        let finish = i32::from(residual.is_some());
        let header = format!(
            "#define ROWS {rows}\n#define HIDDEN {h}\n#define GROUP {}\n#define GROUPS {}\n#define TAPS {}\n#define SIDE {side}\n#define FINISH {finish}\n",
            self.group, self.groups, self.taps
        );
        let name = format!(
            "mlxl3_muse_dflash2_conv_r{rows}_h{h}_g{}_t{}_s{side}_f{finish}_v1",
            self.group, self.taps
        );
        let x_cast = if x.dtype() == Dtype::Float32 {
            None
        } else {
            Some(x.astype(Dtype::Float32)?)
        };
        let x = x_cast.as_ref().unwrap_or(x);
        let coef_cast = if coefficients.dtype() == Dtype::Float32 {
            None
        } else {
            Some(coefficients.astype(Dtype::Float32)?)
        };
        let coef = coef_cast.as_ref().unwrap_or(coefficients);
        let residual_cast = match residual {
            Some(r) if r.dtype() != Dtype::Float32 => Some(r.astype(Dtype::Float32)?),
            _ => None,
        };
        let residual = match &residual_cast {
            Some(r) => Some(r),
            None => residual,
        };
        let mut names = vec!["x", "coef", "base"];
        let mut inputs = vec![x, coef, &self.base];
        if let Some(r) = residual {
            names.push("residual");
            inputs.push(r);
        }
        crate::array::metal_kernel(
            &name,
            &names,
            &["out"],
            &header,
            GROUPED_CONV_SOURCE,
            &inputs,
            &[vec![rows, h]],
            &[Dtype::Float32],
            [rows * h, 1, 1],
            [256, 1, 1],
        )?
        .pop()
        .context("grouped convolution output")
    }
}

const GROUPED_CONV_SOURCE: &str = r#"
    const uint i = thread_position_in_grid.x;
    if (i >= uint(ROWS) * uint(HIDDEN)) {
        return;
    }
    const uint row = i / uint(HIDDEN);
    const uint c = i % uint(HIDDEN);
    const uint g = c / uint(GROUP);
    float acc = 0.0f;
    for (uint t = 0; t < uint(TAPS); ++t) {
        if (row >= t) {
            const float k = base[(uint(SIDE) * uint(TAPS) + t) * uint(HIDDEN) + c]
                + coef[((row * 2u + uint(SIDE)) * uint(TAPS) + t) * uint(GROUPS) + g];
            acc += k * x[(row - t) * uint(HIDDEN) + c];
        }
    }
#if FINISH
    out[i] = residual[i] + acc;
#else
    out[i] = acc;
#endif
"#;

#[derive(Clone, Default)]
struct ContextCache {
    keys: Option<Array>,
    values: Option<Array>,
}

struct WindowMask {
    context_len: i32,
    mask: Array,
}

struct DraftLayer {
    input_norm: Array,
    post_norm: Array,
    attention_conv: GroupedConv,
    mlp_conv: GroupedConv,
    q: Projection,
    k: Projection,
    v: Projection,
    o: Projection,
    q_norm: Array,
    k_norm: Array,
    gate: Projection,
    up: Projection,
    down: Projection,
}

pub struct MuseDraft {
    config: DraftConfig,
    fc: Projection,
    hidden_norm: Array,
    layers: Vec<DraftLayer>,
    norm: Array,
    selector_projection: Projection,
    predecessor: Array,
    successor: Array,
    caches: Vec<ContextCache>,
    window_mask: Option<WindowMask>,
    offset: i32,
    pending: VecDeque<u32>,
    pub(crate) proposed: u64,
    pub(crate) accepted: u64,
    pub(crate) blocks: u64,
    pub(crate) block_seconds: f64,
    valid_vocab: i32,
}

impl MuseDraft {
    pub fn load(dir: &Path, target_hidden: i32, target_vocab: i32) -> Result<Self> {
        let config: DraftConfig = serde_json::from_reader(File::open(dir.join("config.json"))?)?;
        let d = &config.dflash_config;
        ensure!(
            config
                .architectures
                .iter()
                .any(|a| a == "DFlash2DraftModel")
                && config.model_type == "qwen3"
                && config.hidden_size == target_hidden
                && config.vocab_size == target_vocab
                && config.num_hidden_layers == 5
                && config.num_attention_heads == 32
                && config.num_key_value_heads == 8
                && config.head_dim == 128
                && config.intermediate_size == 19968
                && config.sliding_window == 2048
                && config.is_causal == Some(false)
                && config.rms_norm_eps > 0.0
                && config.rms_norm_eps.is_finite()
                && d.block_size == 16
                && d.target_layer_ids == [1, 13, 25, 37, 49]
                && d.conv_kernel_size == 2
                && d.conv_group_size == 16
                && d.selector_rank == 256
                && d.selector_top_k == 16
                && (d.mask_token_id as i32) < target_vocab
                && config
                    .rope_parameters
                    .as_ref()
                    .is_some_and(|r| r.rope_theta == 500000.0),
            "unsupported Muse Glimmer DFlash2 assistant configuration"
        );
        ensure!(
            crate::array::supports_exl3_tensor_ops()?,
            "Muse Glimmer DFlash2 requires M5 TensorOps (macOS 26.3+)"
        );
        let ckpt = checkpoint::inspect(dir)?;
        let (h, q_dim, kv_dim, eps) = (
            config.hidden_size,
            config.num_attention_heads * config.head_dim,
            config.num_key_value_heads * config.head_dim,
            config.rms_norm_eps,
        );
        let _ = eps;
        let mut layers = Vec::with_capacity(config.num_hidden_layers);
        for i in 0..config.num_hidden_layers {
            let p = format!("layers.{i}");
            let lin = |name: &str, input: i32, output: i32| {
                Projection::load_logical(&ckpt, &format!("{p}.{name}"), input, output, false)
            };
            layers.push(DraftLayer {
                input_norm: f32_vector(&ckpt, &format!("{p}.input_layernorm.weight"), h)?,
                post_norm: f32_vector(&ckpt, &format!("{p}.post_attention_layernorm.weight"), h)?,
                attention_conv: GroupedConv::load(&ckpt, &format!("{p}.attention_conv"), &config)?,
                mlp_conv: GroupedConv::load(&ckpt, &format!("{p}.mlp_conv"), &config)?,
                q: lin("self_attn.q_proj", h, q_dim)?,
                k: lin("self_attn.k_proj", h, kv_dim)?,
                v: lin("self_attn.v_proj", h, kv_dim)?,
                o: lin("self_attn.o_proj", q_dim, h)?,
                q_norm: f32_vector(
                    &ckpt,
                    &format!("{p}.self_attn.q_norm.weight"),
                    config.head_dim,
                )?,
                k_norm: f32_vector(
                    &ckpt,
                    &format!("{p}.self_attn.k_norm.weight"),
                    config.head_dim,
                )?,
                gate: lin("mlp.gate_proj", h, config.intermediate_size)?,
                up: lin("mlp.up_proj", h, config.intermediate_size)?,
                down: lin("mlp.down_proj", config.intermediate_size, h)?,
            });
        }
        let codebook = |name: &str| -> Result<Array> {
            let w = checkpoint_array(&ckpt, name)?;
            ensure!(
                w.shape() == [config.vocab_size, d.selector_rank],
                "{name}: shape {:?}",
                w.shape()
            );
            let w = w.astype(Dtype::BFloat16)?;
            w.eval()?;
            Ok(w)
        };
        Ok(Self {
            fc: Projection::load_logical(&ckpt, "fc", 5 * h, h, false)?,
            hidden_norm: f32_vector(&ckpt, "hidden_norm.weight", h)?,
            layers,
            norm: f32_vector(&ckpt, "norm.weight", h)?,
            selector_projection: Projection::load_logical(
                &ckpt,
                "candidate_selector.hidden_projection",
                h,
                d.selector_rank,
                false,
            )?,
            predecessor: codebook("candidate_selector.predecessor_codebook")?,
            successor: codebook("candidate_selector.successor_codebook")?,
            caches: vec![ContextCache::default(); config.num_hidden_layers],
            window_mask: None,
            offset: 0,
            pending: VecDeque::new(),
            proposed: 0,
            accepted: 0,
            blocks: 0,
            block_seconds: 0.0,
            valid_vocab: target_vocab,
            config,
        })
    }

    pub fn reset(&mut self) {
        for cache in &mut self.caches {
            cache.keys = None;
            cache.values = None;
        }
        self.window_mask = None;
        self.offset = 0;
        self.pending.clear();
        self.proposed = 0;
        self.accepted = 0;
        self.blocks = 0;
        self.block_seconds = 0.0;
    }

    pub fn offset(&self) -> i32 {
        self.offset
    }

    pub fn pending_pop(&mut self) -> Option<u32> {
        self.pending.pop_front()
    }

    pub fn queue(&mut self, tokens: impl IntoIterator<Item = u32>) {
        self.pending.extend(tokens);
    }

    pub fn max_proposals(&self) -> usize {
        self.config.dflash_config.block_size - 1
    }

    pub fn mask_token_id(&self) -> u32 {
        self.config.dflash_config.mask_token_id
    }

    /// Feeds committed target tap features `[T, 5*H]` at positions `start..start+T`.
    pub fn append_context(&mut self, features: &Array, start: i32) -> Result<()> {
        ensure!(
            start == self.offset && features.shape().len() == 2,
            "Muse DFlash2 context position mismatch"
        );
        let rows = features.shape()[0];
        let c = &self.config;
        ensure!(
            rows >= 1 && features.shape()[1] == c.target_taps() * c.hidden_size,
            "Muse DFlash2 context feature shape {:?}",
            features.shape()
        );
        let eps = c.rms_norm_eps;
        let context = self
            .fc
            .forward_tensor_ops(&features.astype(Dtype::Float16)?)?;
        let context =
            norm_weighted_f32(&context, &self.hidden_norm, eps)?.astype(Dtype::Float16)?;
        let theta = c
            .rope_parameters
            .as_ref()
            .context("missing DFlash2 rope parameters")?
            .rope_theta;
        let (kv, d) = (c.num_key_value_heads, c.head_dim);
        let window = c.sliding_window;
        for (layer, cache) in self.layers.iter().zip(self.caches.iter_mut()) {
            let k = layer.k.forward_tensor_ops(&context)?;
            let k = k.reshape(&[rows, kv, d])?;
            let k = norm_weighted_f32(&k, &layer.k_norm, eps)?
                .astype(Dtype::Float16)?
                .transpose(&[1, 0, 2])?
                .reshape(&[1, kv, rows, d])?
                .rope(d, theta, start)?;
            let v = layer
                .v
                .forward_tensor_ops(&context)?
                .reshape(&[rows, kv, d])?
                .transpose(&[1, 0, 2])?
                .reshape(&[1, kv, rows, d])?;
            let mut keys = match &cache.keys {
                Some(previous) => Array::concatenate(&[previous, &k], 2)?,
                None => k,
            };
            let mut values = match &cache.values {
                Some(previous) => Array::concatenate(&[previous, &v], 2)?,
                None => v,
            };
            let total = keys.shape()[2];
            if total > window {
                keys = keys.slice(2, total - window, total)?;
                values = values.slice(2, total - window, total)?;
            }
            cache.keys = Some(keys);
            cache.values = Some(values);
        }
        self.offset = start + rows;
        Ok(())
    }

    fn norm_f32(&self, x: &Array, weight: &Array) -> Result<Array> {
        norm_weighted_f32(x, weight, self.config.rms_norm_eps)
    }

    fn heads(
        &self,
        x: &Array,
        heads: i32,
        norm: Option<&Array>,
        theta: f32,
        position: i32,
    ) -> Result<Array> {
        let rows = x.shape()[0];
        let d = self.config.head_dim;
        let x = x.reshape(&[rows, heads, d])?;
        let x = match norm {
            Some(w) => self.norm_f32(&x, w)?.astype(Dtype::Float16)?,
            None => x,
        };
        x.transpose(&[1, 0, 2])?
            .reshape(&[1, heads, rows, d])?
            .rope(d, theta, position)
    }

    fn value_heads(&self, x: &Array, heads: i32) -> Result<Array> {
        let rows = x.shape()[0];
        let d = self.config.head_dim;
        x.reshape(&[rows, heads, d])?
            .transpose(&[1, 0, 2])?
            .reshape(&[1, heads, rows, d])
    }

    /// Final hidden `[useful_rows, H]` F16 (rows `1..=useful_rows`) of the full trained block at `self.offset`.
    fn block_hidden(&mut self, embeds: &Array, useful_rows: i32) -> Result<Array> {
        let c = &self.config;
        let d = &c.dflash_config;
        let rows = d.block_size as i32;
        let h = c.hidden_size;
        let eps = c.rms_norm_eps;
        let window = c.sliding_window;
        let theta = c
            .rope_parameters
            .as_ref()
            .context("missing DFlash2 rope parameters")?
            .rope_theta;
        let (heads, kv, head_dim) = (c.num_attention_heads, c.num_key_value_heads, c.head_dim);
        ensure!(
            embeds.shape() == [rows, h] && (1..rows).contains(&useful_rows),
            "invalid Muse DFlash2 block embeddings"
        );
        let position = self.offset;
        let context_len = self.caches[0]
            .keys
            .as_ref()
            .map_or(0, |keys| keys.shape()[2]);
        let window_mask = if context_len + rows > window {
            let cached = self
                .window_mask
                .as_ref()
                .filter(|cached| cached.context_len == context_len)
                .map(|cached| cached.mask.try_clone())
                .transpose()?;
            if let Some(mask) = cached {
                Some(mask)
            } else {
                let mut mask = vec![0f32; (rows as usize) * ((context_len + rows) as usize)];
                for j in 0..rows {
                    let end = (j + context_len - window + 1).clamp(0, context_len);
                    for i in 0..end {
                        mask[(j * (context_len + rows) + i) as usize] = f32::NEG_INFINITY;
                    }
                }
                let mask = Array::from_f32(&mask, &[1, 1, rows, context_len + rows])?
                    .astype(Dtype::Float16)?;
                self.window_mask = Some(WindowMask {
                    context_len,
                    mask: mask.try_clone()?,
                });
                Some(mask)
            }
        } else {
            None
        };
        let mut residual = embeds.astype(Dtype::Float32)?;
        for (index, layer) in self.layers.iter().enumerate() {
            let cache = &self.caches[index];
            let hidden = self
                .norm_f32(&residual, &layer.input_norm)?
                .astype(Dtype::Float16)?;
            let coefficients = layer.attention_conv.coefficients(&hidden)?;
            let x = layer
                .attention_conv
                .apply(&hidden, &coefficients, 0, None)?
                .astype(Dtype::Float16)?;
            let q = layer.q.forward_tensor_ops(&x)?;
            let q = self.heads(&q, heads, Some(&layer.q_norm), theta, position)?;
            let k = layer.k.forward_tensor_ops(&x)?;
            let k = self.heads(&k, kv, Some(&layer.k_norm), theta, position)?;
            let v = self.value_heads(&layer.v.forward_tensor_ops(&x)?, kv)?;
            let (keys, values) = match (&cache.keys, &cache.values) {
                (Some(ck), Some(cv)) => (
                    Array::concatenate(&[ck, &k], 2)?,
                    Array::concatenate(&[cv, &v], 2)?,
                ),
                _ => (k, v),
            };
            let scale = (head_dim as f32).powf(-0.5);
            let attended = match &window_mask {
                Some(mask) => Array::sdpa_mask(&q, &keys, &values, scale, mask)?,
                None => Array::sdpa(&q, &keys, &values, scale, false)?,
            };
            let attended = attended
                .reshape(&[heads, rows, head_dim])?
                .transpose(&[1, 0, 2])?
                .reshape(&[rows, heads * head_dim])?;
            let out = layer
                .o
                .forward_tensor_ops(&attended)?
                .astype(Dtype::Float32)?;
            residual = layer
                .attention_conv
                .apply(&out, &coefficients, 1, Some(&residual))?;
            let hidden = self
                .norm_f32(&residual, &layer.post_norm)?
                .astype(Dtype::Float16)?;
            let coefficients = layer.mlp_conv.coefficients(&hidden)?;
            let x = layer
                .mlp_conv
                .apply(&hidden, &coefficients, 0, None)?
                .astype(Dtype::Float16)?;
            let gate = layer.gate.forward_tensor_ops(&x)?;
            let up = layer.up.forward_tensor_ops(&x)?;
            let activated = gate.precise_swiglu(&up)?;
            let down = layer
                .down
                .forward_tensor_ops(&activated)?
                .astype(Dtype::Float32)?;
            residual = layer
                .mlp_conv
                .apply(&down, &coefficients, 1, Some(&residual))?;
        }
        let _ = eps;
        let residual = residual.slice(0, 1, useful_rows + 1)?;
        self.norm_f32(&residual, &self.norm)?.astype(Dtype::Float16)
    }

    fn selector_stage(&self, n: i32, stage: i32) -> String {
        format!(
            "#define DFLASH_FLOAT_IO 1\n#define DFLASH_STAGE {stage}\n#define DFLASH_VOCABULARY {}u\n#define DFLASH_POSITIONS {n}u\n#define DFLASH_EDGE_SCALE 1.0f\n{}",
            self.valid_vocab,
            include_str!("../shaders/dflash_select.h")
        )
    }

    fn selector_proposals(
        &self,
        logits: &Array,
        selector: &Array,
        anchor: u32,
        n: i32,
    ) -> Result<Vec<u32>> {
        use crate::array::metal_kernel;
        let source = include_str!("../shaders/dflash_select.metal");
        let v = self.valid_vocab;
        let mut partial = metal_kernel(
            &format!("mlxl3_muse_dflash2_select_top16_p{n}_v{v}_v1"),
            &["logits"],
            &["partial_ids", "partial_values"],
            &self.selector_stage(n, 1),
            source,
            &[logits],
            &[vec![n * 8, 16], vec![n * 8, 16]],
            &[Dtype::UInt32, Dtype::Float32],
            [n * 8 * 256, 1, 1],
            [256, 1, 1],
        )?;
        let partial_values = partial.pop().context("selector partial values")?;
        let partial_ids = partial.pop().context("selector partial ids")?;
        let anchor_array = Array::from_u32(&[anchor], &[1])?;
        let mut scored = metal_kernel(
            &format!("mlxl3_muse_dflash2_select_edges_p{n}_v{v}_v1"),
            &[
                "partial_ids",
                "partial_values",
                "selector",
                "predecessor",
                "successor",
                "anchor",
            ],
            &["candidates", "unary", "edges"],
            &self.selector_stage(n, 2),
            source,
            &[
                &partial_ids,
                &partial_values,
                selector,
                &self.predecessor,
                &self.successor,
                &anchor_array,
            ],
            &[vec![n, 16], vec![n, 16], vec![n, 16, 16]],
            &[Dtype::UInt32, Dtype::Float32, Dtype::Float32],
            [n * 256, 1, 1],
            [256, 1, 1],
        )?;
        let edges = scored.pop().context("selector edges")?;
        let unary = scored.pop().context("selector unary")?;
        let candidates = scored.pop().context("selector candidates")?;
        let tokens = metal_kernel(
            &format!("mlxl3_muse_dflash2_select_greedy_p{n}_v{v}_v1"),
            &["candidates", "unary", "edges"],
            &["tokens"],
            &self.selector_stage(n, 3),
            source,
            &[&candidates, &unary, &edges],
            &[vec![n]],
            &[Dtype::UInt32],
            [1, 1, 1],
            [1, 1, 1],
        )?
        .remove(0);
        tokens.to_u32()
    }

    /// Proposes `count` tokens after `anchor` (already delivered, not yet in the target).
    pub fn propose(
        &mut self,
        target: &crate::muse_glimmer::MuseGlimmer,
        anchor: u32,
        count: usize,
    ) -> Result<Vec<u32>> {
        let started = std::time::Instant::now();
        let c = &self.config;
        let d = &c.dflash_config;
        ensure!(
            count >= 1 && count < d.block_size && (anchor as i32) < self.valid_vocab,
            "invalid Muse DFlash2 proposal request"
        );
        ensure!(
            self.offset == target.position(),
            "Muse DFlash2 drafter and target positions differ ({} vs {})",
            self.offset,
            target.position()
        );
        let rows = d.block_size as i32;
        let mut ids = vec![d.mask_token_id; d.block_size];
        ids[0] = anchor;
        let embeds = target.draft_embed_raw(&ids)?;
        let n = i32::try_from(count)?;
        let predicted = self.block_hidden(&embeds, n)?;
        let logits = target.draft_head_raw(&predicted)?.astype(Dtype::Float32)?;
        let selector = self
            .selector_projection
            .forward_tensor_ops(&predicted)?
            .astype(Dtype::Float32)?;
        let proposals = self.selector_proposals(&logits, &selector, anchor, n)?;
        ensure!(
            proposals.len() == count && proposals.iter().all(|&t| (t as i32) < self.valid_vocab),
            "invalid Muse DFlash2 proposals"
        );
        self.proposed += count as u64;
        self.blocks += 1;
        self.block_seconds += started.elapsed().as_secs_f64();
        let _ = rows;
        Ok(proposals)
    }
}

impl DraftConfig {
    fn target_taps(&self) -> i32 {
        self.dflash_config.target_layer_ids.len() as i32
    }
}
