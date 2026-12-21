//! Single-sequence text path. Optional block prefill is
//! separate from MTP. Routed weights and embedding rows are read on demand.
use super::{
    experts::relu2,
    grouped::{Cache, Mode},
    pipeline::Pipeline,
    tekken::Tekken,
    *,
};
use crate::{
    array::{self, Array, Dtype, Dtype::Float32},
    checkpoint::{self, Checkpoint},
    linear::{Exl3Linear, checkpoint_array, checkpoint_dtype, nemo::Plan},
};
use std::{collections::HashMap, time::Instant};

#[path = "coupled.rs"]
mod coupled;
#[path = "mtp.rs"]
mod mtp;
#[path = "sc_decode.rs"]
mod sc_decode;
#[path = "triple.rs"]
mod triple;
#[path = "window.rs"]
mod window;
use sc_decode::{Residual, ScDecode};

include!("embeddings.rs");
include!("prefill_shard.rs");
include!("prefill.rs");
include!("prefill_suffix.rs");
include!("prefill_cache.rs");

pub(super) struct Weights {
    embeddings: NanoEmbeddings,
    nano_shards: Vec<std::cell::OnceCell<NanoShard>>,
    mode: Mode,
    pub(super) reader: grouped::Reader,
    pub(super) pipeline: Pipeline,
    pub(super) profile: bool,
    pub(super) layer_limit: u64,
    pub(super) checkpoint: Checkpoint,
    projections: HashMap<String, Exl3Linear>,
    plans: HashMap<String, Plan>,
    sc_decode: Option<ScDecode>,
    window: HashMap<String, Plan>,
    triple: HashMap<String, Plan>,
    hybrid: bool,
    pub(super) shared_k2: bool,
    draft_plan: Option<Plan>,
    pub(super) parallel_reads: bool,
    pub(super) joint_experts: bool,
    coefficients: HashMap<String, Array>,
    fused_gdp: bool,
    pub(super) expert_rotations: bool,
    tensors: HashMap<String, Array>,
    router_bias: HashMap<String, Vec<f32>>,
}

// An explicit decode configuration retains its existing defaults, including
// the reference and fixed-capacity paths used for parity comparisons.
fn automatic_decode(mode: Mode, reader: &grouped::Reader, sc: bool) -> bool {
    let manual = [
        "MLXL3_NEMO_DECODE",
        "MLXL3_NEMO_PIPELINE",
        "MLXL3_NEMO_DENSE",
        "MLXL3_NEMO_GDP",
        "MLXL3_NEMO_EXPERT_ROTATIONS",
        "MLXL3_NEMO_READER",
    ]
    .iter()
    .any(|key| std::env::var_os(key).is_some())
        || (!sc && std::env::var_os("MLXL3_NEMO_MTP_HEAD").is_some());
    pipeline::m5_defaults(mode == Mode::Grouped(32), reader.packed_layers(), manual)
}

impl Weights {
    fn load(checkpoint: Checkpoint, paired: bool, depth_two: bool) -> Result<Self> {
        let sc = checkpoint.model_type == "nemochonk";
        ensure!(
            sc || checkpoint.model_type == "mistral_large5",
            "expected Mistral Large 5"
        );
        let embeddings = NanoEmbeddings::load(&checkpoint)?;
        let mut projections = HashMap::new();
        let mut tensors = HashMap::new();
        let mut router_bias = HashMap::new();
        let mut mode = Mode::configured()?;
        let (tag, other, multiplier) = if sc {
            ("mul1", "mcg", 0x83dcd12du32)
        } else {
            ("mcg", "mul1", 0xcbac1fedu32)
        };
        for prefix in &checkpoint.modules {
            let marker = checkpoint
                .tensors
                .get(&format!("{prefix}.{tag}"))
                .with_context(|| format!("missing {tag} marker for {prefix}"))?;
            ensure!(
                marker.dtype == "I32"
                    && marker.shape.is_empty()
                    && marker.read_bytes()? == multiplier.to_le_bytes()
                    && !checkpoint
                        .tensors
                        .contains_key(&format!("{prefix}.{other}")),
                "expected EXL3 {tag} at {prefix}"
            );
            if prefix.contains(".experts.") {
                if matches!(mode, Mode::Grouped(_)) && !grouped::supported(&checkpoint, prefix) {
                    mode = Mode::Reference;
                }
            } else {
                projections.insert(
                    prefix.clone(),
                    Exl3Linear::from_checkpoint(&checkpoint, prefix)?,
                );
            }
        }
        let reader = grouped::Reader::new(&checkpoint, mode)?;
        let tuned = automatic_decode(mode, &reader, sc);
        let fused_gdp = match std::env::var("MLXL3_NEMO_GDP").as_deref() {
            Err(std::env::VarError::NotPresent) if tuned => gdp_compatible()?,
            Ok("0") | Err(std::env::VarError::NotPresent) => false,
            Ok("1") => matches!(mode, Mode::Grouped(_)) && array::is_m5_gpu()? && gdp_compatible()?,
            _ => anyhow::bail!("MLXL3_NEMO_GDP expects 0 or 1"),
        };
        let tune_sc = sc && tuned && fused_gdp;
        ensure!(
            !sc || !paired || tune_sc,
            "bundled MTP requires automatic SC decode on M5 with 24 GiB or more"
        );
        for name in checkpoint.tensors.keys() {
            if name == NANO_EMBEDDINGS
                || (sc && name.starts_with("embed_tokens."))
                || name.contains(".experts.")
                || [".trellis", ".suh", ".svh", ".mcg", ".mul1"]
                    .iter()
                    .any(|s| name.ends_with(s))
            {
                continue;
            }
            let a = checkpoint_array(&checkpoint, name)?;
            let a = if tune_sc && sc_decode::mixed_weight(name, &a) {
                a
            } else {
                a.astype(Float32)?
            };
            a.eval()?;
            if let Some(p) = name.strip_suffix(".router_biases") {
                router_bias.insert(p.to_owned(), a.to_f32()?);
            }
            tensors.insert(name.clone(), a);
        }
        for (i, symbol) in PATTERN.bytes().enumerate() {
            if symbol != b'*' {
                continue;
            }
            for (key, shape) in [
                ("q_input_norm.weight", &[3072][..]),
                ("q_input_norm.bias", &[3072]),
                ("wq_b.weight", &[512, 3072]),
                ("wk.weight", &[128, 3072]),
                ("weights_proj.weight", &[4, 3072]),
                ("k_norm.weight", &[128]),
                ("k_norm.bias", &[128]),
            ] {
                let name = format!("layers.{i}.attention.indexer.{key}");
                ensure!(
                    tensors.get(&name).is_some_and(|t| t.shape() == shape),
                    "invalid indexer tensor {name}"
                );
            }
        }
        let (prepare, constants) = match std::env::var("MLXL3_NEMO_DENSE").as_deref() {
            Err(std::env::VarError::NotPresent) => (tuned, tuned),
            Ok("off") => (false, false),
            Ok("weights") => (false, true),
            Ok("qmv") => (true, false),
            Ok("both") => (true, true),
            _ => anyhow::bail!("MLXL3_NEMO_DENSE expects off, weights, qmv or both"),
        };
        let mut plans = HashMap::new();
        let mut coefficients = HashMap::new();
        if matches!(mode, Mode::Grouped(_)) {
            if prepare && array::is_m5_gpu()? {
                for (key, p) in &projections {
                    if let Some(plan) = Plan::new(p, tune_sc)? {
                        plans.insert(key.clone(), plan);
                    }
                }
            }
            if constants {
                for (name, t) in &tensors {
                    let value = if name.ends_with(".read_logit") {
                        t.sigmoid()?.reshape(&[1, 3])?
                    } else if name.ends_with(".writer.write_logit") {
                        t.sigmoid()?.scalar_mul(2.)?.reshape(&[3, 1])?
                    } else if name.ends_with(".writer.discount.retention_logit") {
                        t.negative()?
                            .sigmoid()?
                            .scalar_mul(-0.1)?
                            .scalar_add(1.)?
                            .reshape(&[3, 1])?
                    } else if name.ends_with(".decay.A_log") {
                        t.exp()?
                    } else {
                        continue;
                    };
                    coefficients.insert(name.clone(), value);
                }
                if !coefficients.is_empty() {
                    Array::eval_many(&coefficients.values().collect::<Vec<_>>())?;
                }
            }
        }
        let pipeline = match std::env::var("MLXL3_NEMO_PIPELINE") {
            Ok(s) => Pipeline::parse(&s).context(
                "MLXL3_NEMO_PIPELINE expects off, adaptive, scheduled, concurrent, warm, ahead, overlap or all",
            )?,
            Err(std::env::VarError::NotPresent) if tuned => Pipeline::Scheduled,
            Err(std::env::VarError::NotPresent) => Pipeline::Off,
            Err(e) => return Err(e.into()),
        };
        let pipeline = match mode {
            Mode::Grouped(decode_budget::SLOTS) => pipeline
                .for_budget()
                .context("NemoChonk budget supports off or scheduled")?,
            Mode::Grouped(32) => pipeline,
            _ if pipeline == Pipeline::Off => pipeline,
            _ => anyhow::bail!("NemoChonk pipeline requires grouped decode 32 or scheduled budget"),
        };
        ensure!(
            !pipeline.ahead() || reader.packed_layers() > 0,
            "NemoChonk prediction requires packed expert layouts"
        );
        let profile = std::env::var("MLXL3_NEMO_PROFILE").as_deref() == Ok("1");
        let sc_decode = tune_sc
            .then(|| ScDecode::new(&plans, &tensors, &coefficients))
            .transpose()?;
        let mut window = HashMap::new();
        let tune_pair = match std::env::var("MLXL3_NEMO_MTP_TILES").as_deref() {
            Ok("0") | Err(std::env::VarError::NotPresent) => false,
            Ok("1") if paired => true,
            _ => anyhow::bail!("MLXL3_NEMO_MTP_TILES expects 0 or 1 (1 requires a paired window)"),
        };
        if paired {
            ensure!(
                mode == Mode::Grouped(32)
                    && pipeline == Pipeline::Scheduled
                    && reader.packed_layers() == 28
                    && plans.len() == projections.len()
                    && !profile,
                "MTP window requires M5 grouped 32, scheduled, dense qmv or both and profiling off"
            );
            for (key, p) in &projections {
                window.insert(
                    key.clone(),
                    Plan::window(p, tune_pair)?.context("missing window plan")?,
                );
            }
        }
        let memory = array::memory_stats(false)?;
        let expert_rotations = match std::env::var("MLXL3_NEMO_EXPERT_ROTATIONS").as_deref() {
            Err(std::env::VarError::NotPresent) if tuned => true,
            Ok("0") | Err(std::env::VarError::NotPresent) => false,
            Ok("1") => matches!(mode, Mode::Grouped(_)) && array::is_m5_gpu()?,
            _ => anyhow::bail!("MLXL3_NEMO_EXPERT_ROTATIONS expects 0 or 1"),
        };
        let resident = memory
            .process_footprint_bytes
            .context("missing process footprint")?
            .max(
                memory
                    .mlx_active_bytes
                    .saturating_add(memory.mlx_cache_bytes),
            );
        // Each speculative row can stage 28 cold top-10s and a causal tail.
        let reserve = if depth_two {
            1024 << 20
        } else if paired {
            512 << 20
        } else {
            0
        };
        let layer_limit = decode_budget::layer_limit(resident.saturating_add(reserve))
            .context("NemoChonk weights leave insufficient space under 12 GB")?;
        if sc && checkpoint.bits == Some(2.60) && matches!(mode, Mode::Grouped(_)) {
            ensure!(
                layer_limit >= TOP as u64 * decode_budget::FRACTIONAL,
                "insufficient space for K2.5 experts"
            );
        }
        Ok(Self {
            embeddings,
            nano_shards: (0..PATTERN.len())
                .map(|_| std::cell::OnceCell::new())
                .collect(),
            mode,
            reader,
            pipeline,
            profile,
            layer_limit,
            checkpoint,
            projections,
            plans,
            sc_decode,
            window,
            triple: HashMap::new(),
            hybrid: false,
            shared_k2: false,
            draft_plan: None,
            parallel_reads: false,
            joint_experts: false,
            coefficients,
            fused_gdp,
            expert_rotations,
            tensors,
            router_bias,
        })
    }

    fn embedding(&self, token: usize) -> Result<Array> {
        let NanoEmbeddings::Stored {
            dtype,
            file,
            modified,
            ..
        } = &self.embeddings
        else {
            return self.embeddings.rows(&[token]);
        };
        ensure!(
            file.metadata()?.modified()? == *modified,
            "Nano embedding shard changed"
        );
        let (_, base) = self.checkpoint.tensors[NANO_EMBEDDINGS].source()?;
        let offset = decode_budget::row_offset(base, token, dtype.item_size())
            .context("invalid embedding token or offset")?;
        Array::from_file(file, offset, &[1, HIDDEN as i32], *dtype)?.astype(Float32)
    }

    fn tensor(&self, key: &str) -> Result<&Array> {
        self.tensors
            .get(key)
            .with_context(|| format!("missing {key}"))
    }

    fn project(&self, key: &str, x: &Array) -> Result<Array> {
        if matches!(self.mode, Mode::Grouped(_))
            && matches!(x.shape(), [1, _])
            && let Some(plan) = self.plans.get(key)
        {
            return plan
                .forward(x)
                .with_context(|| format!("prepared projection {key}"));
        }
        let p = self
            .projections
            .get(key)
            .with_context(|| format!("missing projection {key}"))?;
        project(p, x).with_context(|| format!("projection {key}"))
    }

    fn dense(&self, key: &str, x: &Array) -> Result<Array> {
        let weight = self.tensor(key)?;
        if weight.dtype() == Dtype::Float16 {
            if self.sc_decode().is_some() && x.shape() == [1, 3072] && x.dtype() == Float32 {
                return sc_decode::gemv(x, weight);
            }
            return x.matmul(&weight.astype(Float32)?.transpose(&[1, 0])?);
        }
        x.matmul(&weight.transpose(&[1, 0])?)
    }

    fn coefficient(&self, key: &str, build: impl FnOnce(&Array) -> Result<Array>) -> Result<Array> {
        if matches!(self.mode, Mode::Grouped(_))
            && let Some(a) = self.coefficients.get(key)
        {
            return a.try_clone();
        }
        build(self.tensor(key)?)
    }

    fn read(&self, streams: &Array, reader: &str, norm: &str) -> Result<Array> {
        let mix = self
            .coefficient(reader, |a| a.sigmoid()?.reshape(&[1, 3]))?
            .matmul(streams)?;
        mix.rms_norm(self.tensor(norm)?, 1e-5)
    }

    fn write(&self, streams: &Array, p: &str, y: &Array) -> Result<Array> {
        let write = self.coefficient(&format!("{p}_connection.writer.write_logit"), |a| {
            a.sigmoid()?.scalar_mul(2.)?.reshape(&[3, 1])
        })?;
        let keep = self.coefficient(
            &format!("{p}_connection.writer.discount.retention_logit"),
            |a| {
                a.negative()?
                    .sigmoid()?
                    .scalar_mul(-0.1)?
                    .scalar_add(1.)?
                    .reshape(&[3, 1])
            },
        )?;
        streams.mul(&keep)?.add(&write.mul(y)?)
    }

    fn ffn(&self, p: &str, x: &Array) -> Result<Array> {
        let h = self.project(&format!("{p}.w1"), x)?;
        self.project(&format!("{p}.w2"), &relu2(&h, false)?)
    }

    // Both branches use the layer input. Submit the shortcut before building
    // the attention graph so that CPU graph construction can overlap the GPU.
    fn shortcut(&self, p: &str, row: &mut Residual) -> Result<(Array, Array)> {
        let shortcut = match row.shortcut.take() {
            Some(x) => x,
            None => self.read(
                &row.streams,
                &format!("{p}.shortcut_moe_reader.read_logit"),
                &format!("{p}.shortcut_moe_pre_norm.weight"),
            )?,
        };
        let scores = self
            .dense(&format!("{p}.gate.weight"), &shortcut)?
            .sigmoid()?;
        if matches!(self.mode, Mode::Grouped(_)) {
            Array::async_eval_all(&[&scores])?;
        }
        Ok((shortcut, scores))
    }

    fn routed(
        &self,
        p: &str,
        (shortcut, scores): (Array, Array),
        shared: &Array,
        cache: &mut Cache,
        prediction: Option<&Array>,
    ) -> Result<(Array, Option<grouped::ScPending>)> {
        // Scores have their own MLX event. The attention/shared graph and
        // latent projection only need the layer input, never the chosen IDs.
        let submit = || -> Result<Array> {
            let latent = self.project(&format!("{p}.routed_expert_down_proj"), &shortcut)?;
            if let Some(prediction) = prediction {
                Array::async_eval_all(&[shared, &latent, prediction])?;
            } else if self.mode != Mode::Reference {
                Array::async_eval_all(&[shared, &latent])?;
            }
            Ok(latent)
        };
        let submitted = if self
            .pipeline
            .submit_early(matches!(self.mode, Mode::Grouped(_)))
        {
            let latent = submit()?;
            cache.early_submissions += 1;
            Some(latent)
        } else {
            None
        };
        let start = self.profile.then(Instant::now);
        let scores = scores.to_f32()?;
        let original;
        let bias = if matches!(self.mode, Mode::Grouped(_)) {
            self.router_bias.get(p).context("missing router bias")?
        } else {
            original = self.tensor(&format!("{p}.router_biases"))?.to_f32()?;
            &original
        };
        let (ids, weights) = route(&scores, bias).with_context(|| format!("router {p}"))?;
        if let Some(t) = start {
            cache.profile.router_ns += t.elapsed().as_nanos() as u64;
        }
        let latent = match submitted {
            Some(latent) => latent,
            None => submit()?,
        };
        let (outputs, upload) = match self.mode {
            Mode::Grouped(capacity) => match cache.enqueue_sc(self, p, &latent, &ids)? {
                Some((output, pending)) => (output, Some(pending)),
                None => (cache.forward(self, p, &latent, &ids, capacity)?, None),
            },
            _ => (self.individual(p, &latent, ids)?, None),
        };
        let mixed = Array::from_f32(&weights, &[1, TOP as i32])?
            .matmul(&outputs)?
            .rms_norm(
                self.tensor(&format!("{p}.routed_expert_norm.weight"))?,
                1e-5,
            )?;
        Ok((
            self.project(&format!("{p}.routed_expert_up_proj"), &mixed)?,
            upload,
        ))
    }

    pub(super) fn individual(&self, p: &str, latent: &Array, ids: [u32; TOP]) -> Result<Array> {
        let mut outputs = Vec::with_capacity(TOP);
        for id in ids {
            // The individual trellises select K independently, including mixed
            // K1/K2 W2 within one layer. The eight tensors need not be adjacent.
            let expert = |w| {
                Exl3Linear::from_checkpoint(&self.checkpoint, &format!("{p}.experts.{id}.w{w}"))
            };
            let h = expert(1)?
                .nemo_expert_w1(&latent.astype(crate::array::Dtype::Float16)?)?
                .astype(Float32)?;
            outputs.push(project(&expert(2)?, &relu2(&h, true)?)?);
        }
        Array::concatenate(&outputs.iter().collect::<Vec<_>>(), 0)
    }
}

fn project(p: &Exl3Linear, x: &Array) -> Result<Array> {
    p.forward(&x.astype(crate::array::Dtype::Float16)?)?
        .astype(Float32)
}

#[derive(Default)]
struct Mixer {
    cache: Cache,
    history: [Option<Array>; 3],
    state: Option<Array>,
    kv: Option<(Array, Array)>,
    dsa: Option<DsaCache>,
}

fn conv(history: &mut Option<Array>, x: &Array, weight: &Array, eager: bool) -> Result<Array> {
    let channels = x.shape()[1];
    let old = match history.take() {
        Some(old) => old,
        None => Array::zeros_dtype(&[3, channels], Float32)?,
    };
    let window = Array::concatenate(&[&old, x], 0)?;
    let next = window.slice(0, 1, 4)?;
    if eager {
        next.eval()?;
    }
    *history = Some(next);
    window
        .mul(&weight.transpose(&[1, 0])?)?
        .sum(0, false)?
        .silu()
}

fn unit(x: &Array) -> Result<Array> {
    x.mul(&x.mul(x)?.sum(-1, true)?.scalar_add(1e-6)?.rsqrt()?)
}

// State layout [head, key, value]. Decay once per token, read after
// all three ordered Householder updates (Mistral gdp.py).
fn delta(
    mut state: Array,
    q: &Array,
    k: &Array,
    v: &Array,
    beta: &Array,
) -> Result<(Array, Array)> {
    for j in 0..3 {
        let key = k.slice(1, j, j + 1)?;
        let error = v.slice(1, j, j + 1)?.sub(&key.matmul(&state)?)?;
        let correction =
            key.transpose(&[0, 2, 1])?
                .matmul(&error.mul(&beta.slice(1, j, j + 1)?)?)?;
        state = state.add(&correction)?;
    }
    let y = q.matmul(&state)?.scalar_mul(1. / 128f32.sqrt())?;
    Ok((state, y))
}

// Check the actual MLX backend, including any override of its TF32 policy.
fn gdp_compatible() -> Result<bool> {
    let a = Array::from_f32(&vec![1.0008; 24 * 128], &[24, 128, 1])?;
    let b = Array::from_f32(&vec![-1.0018; 24 * 64], &[24, 1, 64])?;
    let result = a.matmul(&b)?.to_f32()?;
    Ok(result.len() == 24 * 128 * 64 && result.iter().all(|&x| x == -1. - 1. / 1024.))
}

fn fused_delta(
    state: &Array,
    q: &Array,
    k: &Array,
    v: &Array,
    beta: &Array,
    decay: Option<&Array>,
) -> Result<(Array, Array)> {
    let grid = super::gdp_grid(state.shape()).context("invalid GDP state")?;
    let inputs = [state, q, k, v, beta, decay.unwrap_or(beta)];
    let count = 5 + usize::from(decay.is_some());
    ensure!(
        inputs.iter().all(|a| a.dtype() == Float32)
            && q.shape() == [24, 1, 128]
            && k.shape() == [24, 3, 128]
            && v.shape() == [24, 3, 64]
            && beta.shape() == [24, 3, 1]
            && decay.is_none_or(|d| d.shape() == [24, 1, 1]),
        "invalid GDP inputs"
    );
    let mut key = [0; 16];
    key[0] = i64::from(decay.is_some());
    let kernel = array::prepared_kernel("nemo_gdp", key, || {
        array::PreparedKernel::new(
            if decay.is_some() {
                "nemo_gdp_decay"
            } else {
                "nemo_gdp"
            },
            &["state", "q", "k", "v", "beta", "decay"][..count],
            &["updated", "y"],
            &format!(
                "#define SCALE_BITS {}u\n#define NEMO_GDP_DECAY {}\n",
                (1. / 128f32.sqrt()).to_bits(),
                key[0]
            ),
            include_str!("../../shaders/nemo_gdp.metal"),
        )
    })?;
    let mut result = kernel
        .run(
            &inputs[..count],
            &[state.shape(), &[24, 1, 64]],
            &[Float32, Float32],
            [grid, 1, 1],
            [32, 1, 1],
        )?
        .into_iter();
    Ok((
        result.next().context("missing GDP state")?,
        result.next().context("missing GDP output")?,
    ))
}

struct GdpRow {
    q: Array,
    k: Array,
    v: Array,
    beta: Array,
    decay: Array,
}

impl Mixer {
    fn gdp(&mut self, w: &Weights, p: &str, x: &Array, defer: bool) -> Result<Array> {
        let project = |name| w.project(&format!("{p}.w{name}"), x);
        let projections = if let Some(plan) = w.sc_decode().and_then(|d| d.gdp.get(p)) {
            plan.run(x)?
        } else {
            [
                project("q")?,
                project("k")?,
                project("v")?,
                project("o_gate")?,
            ]
        };
        let y = self.gdp_row(w, p, x, projections, !defer && w.mode == Mode::Reference)?;
        w.project(&format!("{p}.wo"), &y)
    }

    fn prepare_gdp(
        &mut self,
        w: &Weights,
        p: &str,
        x: &Array,
        qkv: [&Array; 3],
        eager: bool,
    ) -> Result<GdpRow> {
        let mut filtered = |i: usize, name: &str| {
            conv(
                &mut self.history[i],
                qkv[i],
                w.tensor(&format!("{p}.{name}_conv1d.weight"))?,
                eager,
            )
        };
        let q = unit(&filtered(0, "q")?.reshape(&[24, 1, 128])?)?;
        let k = unit(&filtered(1, "k")?.reshape(&[24, 3, 128])?)?;
        let v = filtered(2, "v")?.reshape(&[24, 3, 64])?;
        let beta = w
            .dense(&format!("{p}.w_beta.weight"), x)?
            .sigmoid()?
            .reshape(&[24, 3, 1])?;
        let d = w
            .dense(&format!("{p}.w_decay.weight"), x)?
            .add(w.tensor(&format!("{p}.decay.dt_bias"))?)?;
        // softplus(d) = max(d,0) + log(1 + exp(-abs(d)))
        let positive = d.maximum(&Array::from_f32(&[0.], &[1])?)?;
        let dt = positive.add(&d.minimum(&d.negative()?)?.exp()?.scalar_add(1.)?.log()?)?;
        let decay = w
            .coefficient(&format!("{p}.decay.A_log"), Array::exp)?
            .mul(&dt)?
            .negative()?
            .exp()?
            .reshape(&[24, 1, 1])?;
        Ok(GdpRow {
            q,
            k,
            v,
            beta,
            decay,
        })
    }

    fn gdp_row(
        &mut self,
        w: &Weights,
        p: &str,
        x: &Array,
        [q, k, v, gate]: [Array; 4],
        eager: bool,
    ) -> Result<Array> {
        if w.sc_decode().is_some() {
            return self.sc_gdp_row(w, p, x, [&q, &k, &v], &gate);
        }
        let GdpRow {
            q,
            k,
            v,
            beta,
            decay,
        } = self.prepare_gdp(w, p, x, [&q, &k, &v], eager)?;
        let state = match self.state.take() {
            Some(s) => s.mul(&decay)?,
            None => Array::zeros_dtype(&[24, 128, 64], Float32)?,
        };
        let (state, y) = if w.fused_gdp && matches!(w.mode, Mode::Grouped(_)) {
            fused_delta(&state, &q, &k, &v, &beta, None)?
        } else {
            delta(state, &q, &k, &v, &beta)?
        };
        if eager {
            state.eval()?;
        }
        self.state = Some(state);
        Self::gdp_output(w, p, &gate, &y)
    }

    fn gdp_output(w: &Weights, p: &str, gate: &Array, y: &Array) -> Result<Array> {
        y.reshape(&[1, 1536])?
            .mul(&gate.silu()?)?
            .reshape(&[24, 64])?
            .rms_norm_without_weight(1e-5)?
            .reshape(&[1, 1536])?
            .mul(w.tensor(&format!("{p}.o_norm.weight"))?)
    }

    fn mqa(&mut self, w: &Weights, p: &str, x: &Array) -> Result<Array> {
        let q = w.project(&format!("{p}.wq"), x)?.reshape(&[16, 256])?;
        // Store the actual projection result. No narrowing: the previous
        // implementation immediately widened this half vector to float.
        let project_kv = |name: &str| {
            let key = format!("{p}.{name}");
            if w.mode == Mode::Reference {
                return w.project(&key, x);
            }
            if matches!(w.mode, Mode::Grouped(_))
                && let Some(plan) = w.plans.get(&key)
            {
                return plan.forward(x)?.astype(Dtype::Float16);
            }
            w.projections
                .get(&key)
                .with_context(|| format!("missing projection {key}"))?
                .forward(&x.astype(Dtype::Float16)?)
        };
        let k = project_kv("wk")?;
        let v = project_kv("wv")?;
        let y = match self.long_attention(w, p, x, &q, &k, &v)? {
            Some(y) => y,
            None => self.mqa_row(q, k, v)?,
        };
        w.project(&format!("{p}.wo"), &y)
    }

    // Cache the dense prefix too: the first sparse query can select any
    // earlier token, including one from a previous complete prompt block.
    fn long_attention(
        &mut self,
        w: &Weights,
        p: &str,
        x: &Array,
        q: &Array,
        k: &Array,
        v: &Array,
    ) -> Result<Option<Array>> {
        let Some(cache) = &mut self.dsa else {
            return Ok(None);
        };
        let idx = format!("{p}.indexer");
        let norm = |a: &Array, name: &str| {
            a.layer_norm_without_weight(1e-6)?
                .mul(w.tensor(&format!("{idx}.{name}.weight"))?)?
                .add(w.tensor(&format!("{idx}.{name}.bias"))?)
        };
        let key = norm(&w.dense(&format!("{idx}.wk.weight"), x)?, "k_norm")?;
        let packed = Array::concatenate(
            &[
                &k.astype(Dtype::Float16)?,
                &v.astype(Dtype::Float16)?,
                &key.astype(Dtype::Float16)?,
            ],
            1,
        )?;
        cache.append(&packed)?;
        if cache.positions() <= 2048 {
            // The dense graph does not depend on these arrays yet.
            cache.submit_tail()?;
            return Ok(None);
        }
        self.kv = None;
        let query = w.dense(&format!("{idx}.wq_b.weight"), &norm(x, "q_input_norm")?)?;
        let weights = w.dense(&format!("{idx}.weights_proj.weight"), x)?;
        Ok(Some(cache.sparse(q, &query, &weights)?))
    }

    fn mqa_row(&mut self, q: Array, mut k: Array, mut v: Array) -> Result<Array> {
        if let Some((old_k, old_v)) = self.kv.take() {
            k = Array::concatenate(&[&old_k, &k], 0)?;
            v = Array::concatenate(&[&old_v, &v], 0)?;
        }
        let a = q
            .matmul(&k.astype(Float32)?.transpose(&[1, 0])?)?
            .scalar_mul(1. / 16.)?
            .softmax_precise()?;
        let y = a.matmul(&v.astype(Float32)?)?.reshape(&[1, 4096])?;
        self.kv = Some((k, v));
        Ok(y)
    }
}

// The final dense block has no persistent state. Keep its input so a retry
// never advances the convolution history, GDP or KV a second time.
fn step(w: &Weights, mixers: &mut [Mixer], token: usize) -> Result<Array> {
    let _scope = w.kernel_scope();
    let mut row = Residual::new(w.embedding(token)?.broadcast_to(&[3, 3072])?);
    let mut previous: Option<(usize, grouped::ScPending)> = None;
    for (i, symbol) in PATTERN.bytes().take(PATTERN.len() - 1).enumerate() {
        if symbol == b'E' {
            continue;
        }
        let p = format!("layers.{i}");
        if symbol == b'-' {
            let ffn = format!("{p}.ffn");
            let y = w.ffn(&format!("{ffn}.ffn"), &row.input(w, &ffn)?)?;
            row = row.write(w, &ffn, &y, None)?;
        } else {
            let shortcut = if PATTERN.as_bytes().get(i + 1) == Some(&b'E') {
                let start = w.profile.then(Instant::now);
                let pair = w.shortcut(&p, &mut row)?;
                if let Some(t) = start {
                    mixers[i].cache.profile.router_ns += t.elapsed().as_nanos() as u64;
                }
                Some(pair)
            } else {
                None
            };
            // When fenced the next scores have just been submitted behind
            // the wait. Check the read before using those scores on the CPU.
            if let Some((j, upload)) = previous.take() {
                mixers[j].cache.complete_sc(upload, w.layer_limit)?;
            }
            let attn = format!("{p}.attention");
            let x = row.input(w, &attn)?;
            let y = if symbol == b'M' {
                mixers[i].gdp(w, &attn, &x, false)?
            } else {
                mixers[i].mqa(w, &attn, &x)?
            };
            row = row.write(w, &attn, &y, None)?;
            if let Some(shortcut) = shortcut {
                let ffn = format!("{p}.ffn");
                let shared = w.ffn(&format!("{p}.shared_experts"), &row.input(w, &ffn)?)?;
                // Use the current attention output only as a guess. A future
                // layer always recomputes its gate on the true residual.
                let prediction = if w.pipeline.ahead() && matches!(w.mode, Mode::Grouped(_)) {
                    if let Some(j) = moe_layers().filter(|&j| j > i).nth(1) {
                        let future = format!("layers.{j}");
                        let x = w.read(
                            &row.streams,
                            &format!("{future}.shortcut_moe_reader.read_logit"),
                            &format!("{future}.shortcut_moe_pre_norm.weight"),
                        )?;
                        let scores = w.dense(&format!("{future}.gate.weight"), &x)?.sigmoid()?;
                        Some((j, future, scores))
                    } else {
                        None
                    }
                } else {
                    None
                };
                let (routed, upload) = w.routed(
                    &p,
                    shortcut,
                    &shared,
                    &mut mixers[i].cache,
                    prediction.as_ref().map(|p| &p.2),
                )?;
                if let Some((j, future, scores)) = prediction {
                    let bias = w.router_bias.get(&future).context("missing router bias")?;
                    if let Ok((guess, _)) = scores.to_f32().and_then(|row| route(&row, bias)) {
                        mixers[j].cache.predict(&w.reader, &future, &guess)?;
                    }
                }
                row = row.write(w, &ffn, &shared, Some(&routed))?;
                if let Some(upload) = upload {
                    previous = Some((i, upload));
                }
            }
        }
        if w.mode == Mode::Reference {
            row.streams
                .eval()
                .with_context(|| format!("evaluating layer {i}"))?;
        }
    }
    if let Some((j, upload)) = previous {
        mixers[j].cache.complete_sc(upload, w.layer_limit)?;
    }
    Ok(row.streams)
}

fn readout(w: &Weights, streams: &Array, retry: bool) -> Result<Array> {
    let x = w.read(
        streams,
        "layers.71.ffn_connection.reader.read_logit",
        "layers.71.ffn_norm.weight",
    )?;
    let y = if retry {
        let h = w.project("layers.71.ffn.ffn.w1", &x)?;
        w.projections
            .get("layers.71.ffn.ffn.w2")
            .context("missing readout W2")?
            .nemo_readout_retry(&relu2(&h, false)?)?
    } else {
        w.ffn("layers.71.ffn.ffn", &x)?
    };
    let updated = w.write(streams, "layers.71.ffn", &y)?;
    w.read(&updated, "wide_residual_readout.read_logit", "norm.weight")
}

fn logits(w: &Weights, streams: &Array) -> Result<(Vec<f32>, bool, Array)> {
    let _scope = w.kernel_scope();
    for retry in [false, true] {
        let hidden = readout(w, streams, retry)?;
        let values = w.project("output", &hidden)?.to_f32()?;
        ensure!(values.len() == 262144, "invalid NemoChonk logits shape");
        if values.iter().all(|v| v.is_finite()) {
            return Ok((values, retry, hidden));
        }
    }
    anyhow::bail!("invalid NemoChonk logits after FP32 readout retry")
}

fn begin_hybrid(w: &Weights, mixers: &mut [Mixer]) -> Result<()> {
    if !w.hybrid {
        return Ok(());
    }
    for i in moe_layers() {
        let c = &mut mixers[i].cache;
        ensure!(c.len() == 0, "expected a fresh expert cache");
        c.window_slots = Some(72);
        c.hybrid = Some(Box::new(hybrid::History::new()));
        c.share = w.shared_k2;
    }
    Ok(())
}

fn end_prompt(w: &Weights, mixers: &mut [Mixer]) -> Result<()> {
    if !w.hybrid {
        return Ok(());
    }
    let limit = sc_io::window_slots(w.layer_limit).context("invalid SC cache budget")?;
    let mut diversity = [0; 28];
    for (j, i) in moe_layers().enumerate() {
        let h = mixers[i]
            .cache
            .hybrid
            .as_ref()
            .context("missing prompt history")?;
        diversity[j] = h.diversity();
    }
    for (i, n) in moe_layers().zip(hybrid::divide(diversity)) {
        mixers[i].cache.resize_hybrid(n.min(limit))?;
    }
    Ok(())
}

fn greedy(logits: &[f32]) -> Result<usize> {
    ensure!(
        logits.len() == 262144 && logits.iter().all(|v| v.is_finite()),
        "invalid NemoChonk logits"
    );
    Ok((1..logits.len()).fold(0, |best, i| if logits[i] > logits[best] { i } else { best }))
}

pub fn generate(
    path: &Path,
    prompt: &str,
    max_tokens: usize,
    raw: bool,
    think: bool,
    mut emit: impl FnMut(&[u8]) -> Result<()>,
) -> Result<Value> {
    let start = Instant::now();
    ensure!(
        (1..TEXT_CONTEXT).contains(&max_tokens),
        "invalid token budget: use 1..={}",
        TEXT_CONTEXT - 1
    );
    let model = TextModel::load(checkpoint::inspect(path)?)?;
    let mut ids = model.tokenizer.encode(prompt, raw)?;
    if !raw && !think {
        ids.extend([34, 35]);
    }
    let load_s = start.elapsed().as_secs_f64();
    let mut stats = model.decode_inner(
        &ids,
        max_tokens,
        &std::sync::atomic::AtomicBool::new(false),
        model
            .mtp
            .as_ref()
            .map_or(Prompt::Block(model.block), Prompt::Mtp),
        |values| greedy(&values),
        |_, bytes| emit(bytes),
    )?;
    stats["load_s"] = json!(load_s);
    Ok(stats)
}

enum Prompt<'a> {
    Block(usize),
    Mtp(&'a mtp::Head),
    Coupled(&'a mtp::Head),
}

pub struct TextModel {
    prefix: Option<std::cell::Cell<Option<NanoSnapshots>>>,
    block: usize,
    tokenizer: Tekken,
    weights: Weights,
    mtp: Option<mtp::Head>,
    adaptive_mtp: bool,
    coupled: bool,
}

impl TextModel {
    pub fn load(mut checkpoint: Checkpoint) -> Result<Self> {
        let block = match std::env::var("TRELLIS_NANO_BLOCK") {
            Ok(s) => s.parse::<usize>().context("invalid TRELLIS_NANO_BLOCK")?,
            Err(std::env::VarError::NotPresent) => 0,
            Err(e) => return Err(e.into()),
        };
        let head = std::env::var_os("MLXL3_NEMO_MTP_HEAD");
        let sc = checkpoint.model_type == "nemochonk";
        let bundled = sc && head.as_deref() == Some(std::ffi::OsStr::new("bundled"));
        if sc {
            ensure!(
                matches!(block, 0 | 128)
                    && (head.is_none() || (bundled && checkpoint.bits == Some(2.12))),
                "Nano EXL3-SC requires TRELLIS_NANO_BLOCK=0 or 128; only 2.12 supports MLXL3_NEMO_MTP_HEAD=bundled"
            );
        }
        ensure!(
            nano_block_allowed(block, head.is_some()),
            "TRELLIS_NANO_BLOCK must be in 0..=128 and must be 0 with MLXL3_NEMO_MTP_HEAD"
        );
        let block = if block > 0 && array::supports_exl3_tensor_ops()? {
            block
        } else {
            0
        };
        let path = &checkpoint.path;
        let params = if sc {
            Value::Null
        } else {
            let params: Value = serde_json::from_slice(&fs::read(path.join("params.json"))?)?;
            check_params(&params)?;
            ensure!(
                params["dsa"]["topk"] == 2048
                    && params["dsa"]["n_heads"] == 4
                    && params["dsa"]["norm_eps"].as_f64() == Some(1e-6)
                    && params["dsa"]["rope_head_dim"] == 0
                    && params["dsa"]["ssmax_scaling"] == false
                    && params["max_position_embeddings"]
                        .as_u64()
                        .unwrap_or_default()
                        >= TEXT_CONTEXT as u64
                    && params["gdp"]["num_householder"] == 3
                    && params["n_heads"] == 16,
                "unsupported attention configuration"
            );
            params
        };
        let tokenizer = Tekken::load(path)?;
        array::set_default_cache_limit(512 << 20)?;
        // Charge the resident draft weights before computing the target's
        // per-layer expert cache allowance.
        let mtp = if bundled {
            Some(mtp::Head::bundled(&checkpoint)?)
        } else {
            head.map(|path| mtp::Head::load(Path::new(&path), &params))
                .transpose()?
        };
        if sc {
            sc::adapt(&mut checkpoint)?;
        }
        let setting = std::env::var("MLXL3_NEMO_MTP_WINDOW");
        let coupled = match std::env::var("MLXL3_NEMO_MTP_COUPLED").as_deref() {
            Ok("0") | Err(std::env::VarError::NotPresent) => false,
            Ok("1") if bundled && matches!(setting.as_deref(), Ok("hybrid" | "mtp2-k2")) => true,
            _ => anyhow::bail!(
                "MLXL3_NEMO_MTP_COUPLED expects 0 or 1 (1 requires bundled hybrid or mtp2-k2)"
            ),
        };
        let hybrid = matches!(setting.as_deref(), Ok("hybrid" | "mtp2" | "mtp2-k2"));
        let depth_two = matches!(setting.as_deref(), Ok("mtp2" | "mtp2-k2"));
        let window = match setting.as_deref() {
            Ok(_) if hybrid && bundled => "compact-io",
            Err(std::env::VarError::NotPresent) if bundled => "compact-io",
            Ok("1") | Err(std::env::VarError::NotPresent) => "1",
            Ok(mode @ ("2" | "2-io" | "auto" | "compact" | "compact-io")) if mtp.is_some() => mode,
            _ => anyhow::bail!(
                "MLXL3_NEMO_MTP_WINDOW expects 1, 2, 2-io, auto, compact, compact-io, hybrid, mtp2 or mtp2-k2 (last three require bundled SC 2.12)"
            ),
        };
        ensure!(
            !bundled || matches!(window, "2" | "2-io" | "compact" | "compact-io"),
            "bundled MTP requires 2, 2-io, compact or compact-io"
        );
        let mut weights = Weights::load(checkpoint, window != "1", depth_two)?;
        weights.parallel_reads = matches!(window, "2-io" | "compact-io");
        weights.joint_experts = match std::env::var("MLXL3_NEMO_MTP_JOINT").as_deref() {
            Ok("0") | Err(std::env::VarError::NotPresent) => false,
            Ok("1") if !sc && !weights.window.is_empty() && weights.expert_rotations => true,
            _ => anyhow::bail!(
                "MLXL3_NEMO_MTP_JOINT expects 0 or 1 (1 requires a paired MCG window and expert rotations)"
            ),
        };
        if matches!(window, "compact" | "compact-io") {
            let output = weights
                .projections
                .get("output")
                .context("missing draft projection")?;
            weights.draft_plan =
                Some(Plan::draft(output)?.context("unsupported draft projection")?);
        }
        if hybrid {
            ensure!(
                weights.sc_decode().is_some()
                    && weights.checkpoint.bits == Some(2.12)
                    && weights.pipeline.adaptive()
                    && weights.expert_rotations
                    && sc_io::window_slots(weights.layer_limit).is_some_and(|n| n >= 72),
                "hybrid MTP requires scheduled SC 2.12 and space for 72 experts per layer"
            );
            weights.hybrid = true;
            weights.shared_k2 = setting.as_deref() == Ok("mtp2-k2");
        }
        if depth_two {
            for (name, p) in &weights.projections {
                weights
                    .triple
                    .insert(name.clone(), Plan::triple(p)?.context("triple plan")?);
            }
            ensure!(weights.triple.len() == 313, "incomplete triple plans");
        }
        Ok(Self {
            prefix: None,
            block,
            tokenizer,
            weights,
            mtp,
            adaptive_mtp: window == "auto",
            coupled,
        })
    }

    pub fn with_prefix_reuse(mut self) -> Self {
        self.prefix = Some(std::cell::Cell::new(None));
        self
    }

    pub fn conversation(&self, messages: &[Value]) -> Result<Vec<usize>> {
        self.tokenizer.conversation(messages)
    }

    pub fn conversation_with_tools(
        &self,
        messages: &[Value],
        tools: &[Value],
        effort: &str,
    ) -> Result<Vec<usize>> {
        self.tokenizer.with_tools(messages, tools, Some(effort))
    }

    pub fn mtp_supported(&self) -> bool {
        self.mtp.is_some()
    }

    pub fn mtp_coupled(&self) -> bool {
        self.coupled
    }

    pub fn mtp_depth(&self) -> usize {
        1 + usize::from(!self.weights.triple.is_empty())
    }

    pub fn decode_mtp(
        &self,
        ids: &[usize],
        max_tokens: usize,
        cancelled: &std::sync::atomic::AtomicBool,
        mut emit: impl FnMut(&[u8]) -> Result<()>,
    ) -> Result<Value> {
        let head = self.mtp.as_ref().context("missing NemoChonk MTP head")?;
        self.decode_inner(
            ids,
            max_tokens,
            cancelled,
            Prompt::Mtp(head),
            |values| greedy(&values),
            |_, bytes| emit(bytes),
        )
    }

    pub fn decode(
        &self,
        ids: &[usize],
        max_tokens: usize,
        cancelled: &std::sync::atomic::AtomicBool,
        choose: impl FnMut(Vec<f32>) -> Result<usize>,
        emit: impl FnMut(&[u8]) -> Result<()>,
    ) -> Result<Value> {
        self.decode_with_block(ids, max_tokens, cancelled, self.block, choose, emit)
    }

    fn decode_with_block(
        &self,
        ids: &[usize],
        max_tokens: usize,
        cancelled: &std::sync::atomic::AtomicBool,
        size: usize,
        choose: impl FnMut(Vec<f32>) -> Result<usize>,
        mut emit: impl FnMut(&[u8]) -> Result<()>,
    ) -> Result<Value> {
        self.decode_inner(
            ids,
            max_tokens,
            cancelled,
            Prompt::Block(size),
            choose,
            |_, bytes| emit(bytes),
        )
    }

    pub fn decode_tokens(
        &self,
        ids: &[usize],
        max_tokens: usize,
        cancelled: &std::sync::atomic::AtomicBool,
        choose: impl FnMut(Vec<f32>) -> Result<usize>,
        emit: impl FnMut(usize, &[u8]) -> Result<()>,
    ) -> Result<Value> {
        self.decode_inner(
            ids,
            max_tokens,
            cancelled,
            Prompt::Block(self.block),
            choose,
            emit,
        )
    }

    pub fn decode_coupled(
        &self,
        ids: &[usize],
        max_tokens: usize,
        cancelled: &std::sync::atomic::AtomicBool,
        choose: impl FnMut(Vec<f32>) -> Result<usize>,
        emit: impl FnMut(usize, &[u8]) -> Result<()>,
    ) -> Result<Value> {
        ensure!(self.coupled, "coupled verification disabled");
        let head = self.mtp.as_ref().context("missing NemoChonk MTP head")?;
        self.decode_inner(
            ids,
            max_tokens,
            cancelled,
            Prompt::Coupled(head),
            choose,
            emit,
        )
    }

    fn decode_inner(
        &self,
        ids: &[usize],
        max_tokens: usize,
        cancelled: &std::sync::atomic::AtomicBool,
        prompt: Prompt<'_>,
        mut choose: impl FnMut(Vec<f32>) -> Result<usize>,
        mut emit: impl FnMut(usize, &[u8]) -> Result<()>,
    ) -> Result<Value> {
        let check = || -> Result<()> {
            ensure!(
                !cancelled.load(std::sync::atomic::Ordering::Relaxed),
                "generation cancelled"
            );
            Ok(())
        };
        ensure!(
            text_context(ids.len(), max_tokens) && ids.iter().all(|&id| id < 262144),
            "prompt plus output must fit {TEXT_CONTEXT} tokens"
        );
        let w = &self.weights;
        let loaded = Instant::now();
        let long = ids.len() + max_tokens > MTP_CONTEXT;
        let coupled = matches!(prompt, Prompt::Coupled(_)) && !long && max_tokens > 1;
        let (size, head) = match prompt {
            _ if nano_auto_block(
                ids.len(),
                self.block,
                std::env::var_os("TRELLIS_NANO_BLOCK").is_some(),
            ) && array::supports_exl3_tensor_ops()?
                && w.supports_auto_prefill() =>
            {
                (128, None)
            }
            Prompt::Mtp(_) | Prompt::Coupled(_) if long => (0, None),
            Prompt::Coupled(_) if !coupled => (0, None),
            Prompt::Block(size) => (size, None),
            Prompt::Mtp(head) | Prompt::Coupled(head) => (0, Some(head)),
        };
        let batched = nano_prefix(ids.len(), size, if ids.len() < 32 { 4 } else { 8 });
        let serial = size == 0 && head.is_none() && w.checkpoint.model_type == "nemochonk";
        let boundary = if self.prefix.is_none() {
            0
        } else if serial {
            nano_serial_boundary(ids.len())
        } else {
            nano_checkpoint_end(batched, size)
        };
        let saved = self
            .prefix
            .as_ref()
            .and_then(std::cell::Cell::take)
            .and_then(|saved| saved.resume(&ids[..boundary], long, serial));
        let (offset, mut mixers, mut anchor) = match saved {
            Some((entry, anchor)) => (entry.ids.len(), entry.mixers, anchor),
            None => (
                0,
                PATTERN
                    .bytes()
                    .map(|symbol| Mixer {
                        dsa: (long && symbol == b'*').then(DsaCache::long),
                        ..Mixer::default()
                    })
                    .collect(),
                None,
            ),
        };
        let mut pending = None;
        let mut prompt_output = None;
        if batched > 0 {
            let guard = || {
                check()?;
                check_memory(w)
            };
            guard()?;
            if boundary > 0 {
                pending = Some(NanoPrefix::capture(&ids[..boundary], &mixers)?);
            }
            let fresh = &ids[offset..batched];
            {
                let _staging = NanoStaging;
                if size == 128 {
                    // Each native staging call accepts at most sixteen blocks.
                    // Capture only the span containing the last full block.
                    let mut at = offset;
                    for span in fresh.chunks(2048) {
                        if nano_save_anchor(long, boundary, at) {
                            anchor = Some(NanoPrefix::capture(&ids[..at], &mixers)?);
                        }
                        let end = at + span.len();
                        let snapshot = if at < boundary && boundary <= end {
                            pending.as_mut()
                        } else {
                            None
                        };
                        prefill_span(w, &mut mixers, span, snapshot, &guard)?;
                        at = end;
                    }
                } else {
                    for part in fresh.chunks(size) {
                        prefill_span(w, &mut mixers, part, None, &guard)?;
                    }
                }
            }
            prompt_output = Some(prefill_suffix(w, &mut mixers, &ids[batched..], &guard)?);
        }
        // SC uses the same one-token step on both sides of the snapshot.
        // Re-capture also when the previous entry already ends at boundary.
        let start = if serial && boundary > 0 {
            for (i, &id) in ids[offset..boundary].iter().enumerate() {
                check()?;
                check_memory(w)?;
                let at = offset + i;
                if nano_save_anchor(long, boundary, at) {
                    anchor = Some(NanoPrefix::capture(&ids[..at], &mixers)?);
                }
                step(w, &mut mixers, id)?.eval()?;
            }
            pending = Some(NanoPrefix::capture(&ids[..boundary], &mixers)?);
            boundary
        } else {
            0
        };
        let mut token = ids[start];
        let mut state = mtp::State::default();
        let mut proposal = None;
        let mut bonus = None;
        let mut windows = 0usize;
        let mut bonuses = 0usize;
        let mut bonus_id = None;
        let mut depth = triple::Depth::default();
        let mut queued: Option<coupled::Batch> = None;
        let mut reductions = 0usize;
        let mut history = DraftHistory::default();
        let (mut verified, mut accepted) = (0usize, 0usize);
        let mut paired = 0;
        if let Some(head) = head
            && !w.window.is_empty()
        {
            paired = paired_prefix(ids.len());
            begin_hybrid(w, &mut mixers)?;
            for &[next, after] in ids[1..=paired].as_chunks::<2>().0 {
                check()?;
                check_memory(w)?;
                let [a, b] = window::prefill(w, &mut mixers, [token, next])?;
                state.prime(head, w, &a, next)?;
                check()?;
                state.prime(head, w, &b, after)?;
                token = after;
            }
        }
        let consumed = if batched > 0 {
            ids.len()
        } else {
            start + paired + 1
        };
        for &next in &ids[consumed..] {
            check()?;
            check_memory(w)?;
            let streams = step(w, &mut mixers, token)?;
            if let Some(head) = head {
                state.prime(head, w, &streams, next)?;
            } else {
                streams.eval()?;
            }
            token = next;
        }
        let mut output = Vec::new();
        let mut first = None;
        let mut last = None;
        let mut retries = 0;
        let mut profile = None;
        for pos in 0..max_tokens {
            check()?;
            check_memory(w)?;
            if pos == 1 && head.is_some() {
                end_prompt(w, &mut mixers)?;
            }
            let mut verified_id = None;
            let from_bonus = bonus.is_some();
            if coupled {
                if queued.is_some() {
                    ensure!(proposal.is_none(), "draft while sampling a bonus");
                    bonuses += 1;
                } else if let Some(draft) = proposal
                    && draft != 2
                    && max_tokens - pos >= 2
                {
                    queued = Some(coupled::Batch::prepare(
                        w,
                        &mut mixers,
                        token,
                        draft,
                        state.second.take(),
                        max_tokens - pos,
                    )?);
                    windows += 1;
                    proposal = None;
                }
            }
            let (values, retry, hidden) = if let Some(batch) = queued.as_ref() {
                batch.read(w)?
            } else if let Some(row) = bonus.take() {
                bonuses += 1;
                row
            } else if let Some(draft) = proposal
                && !w.window.is_empty()
                && draft != 2
                && max_tokens - pos >= 2
            {
                let result = depth.run(
                    w,
                    &mut mixers,
                    [token, draft],
                    state.second.take(),
                    max_tokens - pos,
                )?;
                windows += 1;
                verified_id = Some(result.winner);
                // Only a matching first proposal lets the target verify the second.
                verified += usize::from(result.bonus.is_some() && depth.last_double);
                accepted += usize::from(depth.third.is_some());
                bonus_id = result.bonus_id;
                reductions += usize::from(result.reduced);
                bonus = result.bonus;
                result.first
            } else {
                let streams = match prompt_output.take() {
                    Some(streams) => streams,
                    None => step(w, &mut mixers, token)?,
                };
                logits(w, &streams)?
            };
            retries += usize::from(retry);
            token = if coupled {
                let winner = choose(values)?;
                ensure!(winner < 262144, "invalid target token");
                let comparison = if let Some(batch) = queued.as_mut() {
                    let hit =
                        batch.selected(winner, &mut mixers, w.layer_limit, &mut depth.counts)?;
                    if batch.done() {
                        queued = None;
                    }
                    hit
                } else {
                    proposal.take().map(|id| id == winner)
                };
                if let Some(hit) = comparison {
                    verified += 1;
                    accepted += usize::from(hit);
                }
                winner
            } else if let Some(id) = proposal.take() {
                let winner = verified_id
                    .or_else(|| verify_draft(&values, id))
                    .context("invalid MTP verification")?;
                verified += 1;
                accepted += usize::from(winner == id);
                if self.adaptive_mtp {
                    history.record(winner == id);
                }
                winner
            } else if let Some(id) = bonus_id.take() {
                ensure!(from_bonus && head.is_some(), "unpaired bonus winner");
                id
            } else {
                choose(values)?
            };
            if from_bonus && let Some((third, id)) = depth.third.take() {
                ensure!(
                    bonus.is_none() && bonus_id.is_none() && token != 2,
                    "invalid third row"
                );
                bonus = Some(third);
                bonus_id = Some(id);
            }
            #[cfg(test)]
            coupled::trace::observe(
                &mixers,
                ids.len() + pos,
                queued.is_some() || bonus.is_some(),
            )?;
            check()?;
            if token == 2 {
                break;
            }
            output.push(token);
            emit(token, self.tokenizer.bytes(token)?)?;
            let now = Instant::now();
            if w.profile {
                if first.is_none() {
                    for m in &mut mixers {
                        m.cache.profile = grouped::Profile::default();
                    }
                } else {
                    // Snapshot only emitted intervals, excluding the EOS pass.
                    profile = Some(mixers.iter().map(|m| m.cache.profile).collect::<Vec<_>>());
                }
            }
            first.get_or_insert(now);
            last = Some(now);
            if let Some(head) = head
                && output.len() < max_tokens
                && (!self.adaptive_mtp
                    || (!history.stop() && (bonus.is_some() || max_tokens - output.len() >= 2)))
            {
                check()?;
                if bonus.is_some() || queued.is_some() {
                    // This token was verified together with the next logits.
                    // Advance the draft KV without another FFN or vocab read.
                    state.advance(head, w, &hidden, token)?;
                } else if !coupled || max_tokens - output.len() >= 2 {
                    proposal =
                        Some(state.draft(head, w, &hidden, token, max_tokens - output.len())?);
                }
            }
        }
        let decode = first
            .zip(last)
            .map(|(start, end)| (end - start).as_secs_f64());
        let rate = decode
            .filter(|&s| s > 0. && output.len() > 1)
            .map(|s| (output.len() - 1) as f64 / s);
        check_memory(w)?;
        let kv_bytes: usize = mixers
            .iter()
            .filter_map(|m| m.kv.as_ref())
            .map(|(k, v)| {
                k.shape()[0] as usize * 256 * (k.dtype().item_size() + v.dtype().item_size())
            })
            .sum();
        let dsa_tokens = mixers
            .iter()
            .find_map(|m| m.dsa.as_ref().map(DsaCache::positions))
            .unwrap_or_default();
        let kv_bytes = kv_bytes + dsa_tokens as usize * ATTENTION_PER_TOKEN as usize;
        let slots = if let Mode::Grouped(n) = w.mode { n } else { 0 };
        let layer_slots: Vec<_> = moe_layers().map(|i| mixers[i].cache.slots(slots)).collect();
        let max_slots = if w.pipeline.adaptive() {
            mixers
                .iter()
                .filter_map(|m| m.cache.window_slots)
                .max()
                .unwrap_or(pipeline::MAX_SLOTS)
        } else {
            slots
        };
        let tile_counts =
            [1, 2, 4].map(|nt| w.window.values().filter(|p| p.tile_width() == nt).count());
        let (prefill_mode, new_rows) = nano_prefill_stats(batched, offset, paired);
        let mut stats = json!({"prompt_tokens":ids.len(),"tokens":output.len(),
        "dsa_fp8_tokens":dsa_tokens, "nano_prefill_tokens":batched,"nano_reused_tokens":offset,
        "mtp_active":head.is_some(),"mtp_proposed":verified,"mtp_accepted":accepted,
        "mtp_windows":windows,"mtp_bonus":bonuses,
        "mtp_prefill_pairs":paired/2,
        "mtp_draft_vocab":if head.is_none(){0}else if w.draft_plan.is_some(){DRAFT_BLOCKS*128}else{262144},
        "mtp_stopped":history.stop(),
        "readout_retries":retries,"expert_hits":mixers.iter().map(|m|m.cache.hits).sum::<usize>(),
        "expert_slots":max_slots,
        "expert_layer_slots":layer_slots,
        "dense_plans":w.plans.len(),"fixed_coefficients":w.coefficients.len(),
        "mtp_tile_counts":tile_counts,
        "fused_gdp":w.fused_gdp,
        "expert_rotations":w.expert_rotations,
        "expert_prefetched":mixers.iter().map(|m|m.cache.prefetched).sum::<usize>(),
        "expert_prefetch_hits":mixers.iter().map(|m|m.cache.useful).sum::<usize>(),
        "expert_overlaps":mixers.iter().map(|m|m.cache.overlaps).sum::<usize>(),
        "mtp_joint_batches":mixers.iter().map(|m|m.cache.joint_batches).sum::<usize>(),
        "early_submissions":mixers.iter().map(|m|m.cache.early_submissions).sum::<usize>(),
        "expert_cached":mixers.iter().map(|m|m.cache.len()).sum::<usize>(),
        "expert_seeded":mixers.iter().map(|m|m.cache.seeded).sum::<usize>(),
        "expert_charged_bytes":mixers.iter().map(|m|m.cache.charged).sum::<u64>(),
        "packed_layers":w.reader.packed_layers(),"decode_profile":profile,
        "expert_layer_limit_bytes":w.layer_limit,"kv_bytes":kv_bytes,"ram_budget_bytes":decode_budget::PROCESS_LIMIT,
        "memory":array::memory_stats(false)?,
        "first_token_s":first.map(|t|(t-loaded).as_secs_f64()),"decode_s":decode,
        "decode_tok_s":rate,"ids":output,"eos":token==2});
        stats["prefill_mode"] = json!(prefill_mode);
        stats["nano_new_block_tokens"] = json!(new_rows);
        if w.hybrid && head.is_some() {
            stats["mtp_reductions"] = json!(reductions);
            stats["mtp_recovered"] = json!(mixers.iter().map(|m| m.cache.recovered).sum::<usize>());
        }
        if !w.triple.is_empty() && head.is_some() {
            stats["mtp_triple_prefix"] = json!(depth.counts);
            stats["mtp_double_drafts"] = json!(state.double_drafts);
            stats["mtp_shared_banks"] =
                json!(mixers.iter().map(|m| m.cache.shared_banks).sum::<usize>());
            stats["mtp_third_reads"] = json!(mixers.iter().map(|m| m.cache.c_reads).sum::<usize>());
            stats["mtp_third_reused"] = json!(
                mixers
                    .iter()
                    .map(|m| m.cache.c_saved_a + m.cache.c_saved_b)
                    .sum::<usize>()
            );
        }
        if let Some(slot) = &self.prefix {
            check()?;
            slot.set(pending.map(|latest| NanoSnapshots {
                serial,
                latest,
                anchor,
            }));
        }
        Ok(stats)
    }
}

// Check at token boundaries, before admitting up to 28 cold top-10s. The
// per-layer admission limit is the primary guard; this catches external
// allocations and allocator overhead beyond the initial estimate.
fn check_memory(w: &Weights) -> Result<()> {
    let memory = array::memory_stats(false)?;
    let current = memory
        .process_footprint_bytes
        .context("missing process footprint")?
        .max(
            memory
                .mlx_active_bytes
                .saturating_add(memory.mlx_cache_bytes),
        );
    let fractional = w.checkpoint.model_type == "nemochonk"
        && w.checkpoint.bits == Some(2.60)
        && matches!(w.mode, Mode::Grouped(_));
    ensure!(
        decode_budget::token_fits(
            current.saturating_add(if w.triple.is_empty() { 0 } else { 512 << 20 }),
            fractional
        ) && memory
            .process_lifetime_peak_bytes
            .is_some_and(|peak| peak <= decode_budget::PROCESS_LIMIT),
        "NemoChonk 12 GB memory budget exhausted"
    );
    Ok(())
}

#[test]
#[ignore = "physical M5 24 GiB, default settings and Henk0o 2.045 bpw snapshot required"]
fn automatic_decode_preserves_sparse_logits() -> Result<()> {
    let path = std::env::var("NEMO_TEST_SNAPSHOT")?;
    let mut model = TextModel::load(checkpoint::inspect(Path::new(&path))?)?;
    let w = &model.weights;
    assert_eq!(w.mode, Mode::Grouped(32));
    assert_eq!(w.pipeline, Pipeline::Scheduled);
    assert_eq!((w.plans.len(), w.coefficients.len()), (313, 277));
    assert!(w.fused_gdp && w.expert_rotations);
    let prompt = format!(
        "{}Explique en français, en trois paragraphes détaillés, comment se forme un arc-en-ciel.",
        "Red green blue orange purple. ".repeat(380)
    );
    let ids = model.conversation(&[json!({"role":"user","content":prompt})])?;
    assert!(ids.len() > MTP_CONTEXT);
    let run = |m: &TextModel| -> Result<_> {
        let mut logits = Vec::new();
        let stats = m.decode(
            &ids,
            64,
            &std::sync::atomic::AtomicBool::new(false),
            |values| {
                assert_eq!(values.len(), 262144);
                assert!(values.iter().all(|v| v.is_finite()));
                let id = greedy(&values)?;
                logits.push(values.into_iter().map(f32::to_bits).collect::<Vec<_>>());
                Ok(id)
            },
            |_| Ok(()),
        )?;
        assert_eq!(stats["tokens"], 64);
        assert_eq!(logits.len(), 64);
        assert_eq!(stats["dsa_fp8_tokens"], ids.len() + 63);
        assert_eq!(stats["nano_reused_tokens"], 0);
        Ok((stats, logits))
    };
    let (fast, actual) = run(&model)?;
    assert_eq!(fast["early_submissions"], 28 * 63);
    model.weights.pipeline = Pipeline::Concurrent;
    let (split, concurrent) = run(&model)?;
    assert_eq!(split["early_submissions"], 28 * 63);
    assert!(split["expert_overlaps"].as_u64().unwrap() > 0);
    assert_eq!(split["ids"], fast["ids"]);
    assert_eq!(split["expert_hits"], fast["expert_hits"]);
    assert!(actual == concurrent);
    drop(concurrent);
    model.weights.pipeline = Pipeline::Warm;
    let (warm, seeded) = run(&model)?;
    assert_eq!(warm["early_submissions"], 28 * 63);
    assert_eq!(warm["ids"], fast["ids"]);
    assert_eq!(split["expert_seeded"], 0);
    assert!((280..=896).contains(&warm["expert_seeded"].as_u64().unwrap()));
    assert!(warm["expert_hits"].as_u64().unwrap() > fast["expert_hits"].as_u64().unwrap());
    assert!(warm["expert_overlaps"].as_u64().unwrap() > 0);
    assert!(actual == seeded);
    drop(seeded);
    model.weights.mode = Mode::Grouped(decode_budget::SLOTS);
    model.weights.pipeline = Pipeline::ScheduledBudget;
    let (large, resident) = run(&model)?;
    assert_eq!(large["early_submissions"], 28 * 63);
    assert_eq!(large["ids"], fast["ids"]);
    assert_eq!(large["expert_slots"], decode_budget::SLOTS);
    assert!(large["expert_hits"].as_u64().unwrap() > fast["expert_hits"].as_u64().unwrap());
    assert!(actual == resident);
    drop(resident);
    // Same cold prompt, original grouped decoder. No prefix or mixer survives run().
    let w = &mut model.weights;
    w.pipeline = Pipeline::Off;
    w.mode = Mode::Grouped(32);
    w.plans.clear();
    w.coefficients.clear();
    w.fused_gdp = false;
    w.expert_rotations = false;
    let (base, expected) = run(&model)?;
    assert_eq!(base["early_submissions"], 0);
    assert_eq!(base["ids"], fast["ids"]);
    for (i, (a, b)) in actual.iter().zip(&expected).enumerate() {
        assert!(a == b, "different FP32 logits at output {i}");
    }
    Ok(())
}

#[test]
fn logits_must_be_complete_and_finite() {
    let mut logits = vec![-1.; 262144];
    assert!(greedy(&logits[1..]).is_err());
    logits[13125] = 3.;
    logits[262143] = 3.;
    assert_eq!(greedy(&logits).unwrap(), 13125);
    logits[10] = f32::NAN;
    assert!(greedy(&logits).is_err());
}

#[cfg(test)]
pub(super) fn identical(a: &Array, b: &Array, shape: &[i32]) -> Result<()> {
    assert_eq!(a.shape(), shape);
    assert_eq!(b.shape(), shape);
    let (a, b) = (a.to_f32()?, b.to_f32()?);
    assert_eq!(a.len(), shape.iter().product::<i32>() as usize);
    assert_eq!(a.len(), b.len());
    assert!(!a.is_empty());
    for (i, (x, y)) in a.iter().zip(b).enumerate() {
        assert!(
            x.is_finite() && y.is_finite() && x.to_bits() == y.to_bits(),
            "element {i}: {x} != {y}"
        );
    }
    Ok(())
}

#[test]
#[ignore = "physical Apple GPU and pinned Henk0o MCG checkpoint"]
fn full_expert_cache_and_native_kv_fit_together() -> Result<()> {
    let path = std::env::var("NEMO_TEST_SNAPSHOT")?;
    let mut model = TextModel::load(checkpoint::inspect(Path::new(&path))?)?;
    let w = &mut model.weights;
    {
        let resident = checkpoint_array(&w.checkpoint, "tok_embeddings.weight")?;
        for id in [0, 1, 34, 3988, 131071, 262143] {
            identical(
                &resident.slice(0, id, id + 1)?.astype(Float32)?,
                &w.embedding(id as usize)?,
                &[1, 3072],
            )?;
        }
        assert!(w.embedding(262144).is_err());
    }
    array::clear_cache()?;
    w.mode = Mode::Grouped(decode_budget::SLOTS);
    let mut mixers: Vec<_> = (0..PATTERN.len()).map(|_| Mixer::default()).collect();
    step(w, &mut mixers, 1)?.eval()?;
    let latent = Array::from_f32(&[0.125; LATENT], &[1, LATENT as i32])?;
    for i in moe_layers() {
        let cache = &mut mixers[i].cache;
        // Force capacity and eviction even on a highly repetitive prompt.
        for start in (0..240).step_by(TOP) {
            let ids = std::array::from_fn(|j| (start + j) as u32);
            cache
                .forward(
                    w,
                    &format!("layers.{i}"),
                    &latent,
                    &ids,
                    decode_budget::SLOTS,
                )?
                .eval()?;
            assert!(cache.charged <= w.layer_limit);
        }
        assert!(cache.charged + decode_budget::LARGE > w.layer_limit);
        assert!(cache.len() >= (w.layer_limit / decode_budget::LARGE) as usize);
        check_memory(w)?;
    }
    // Fill each history with exactly representable, nonconstant half values.
    // Append a real projected token and compare full-length FP32 attention.
    let data: Vec<_> = (0..2047 * 256)
        .map(|i| ((i % 509) as f32 - 254.) / 256.)
        .collect();
    let x = w.embedding(3988)?;
    let mut kv_bytes = 0;
    for (i, _) in PATTERN.match_indices('*') {
        let p = format!("layers.{i}.attention");
        let k = Array::from_f32(&data, &[2047, 256])?;
        let v = k.negative()?;
        mixers[i].kv = Some((k.astype(Dtype::Float16)?, v.astype(Dtype::Float16)?));
        let mut reference = Mixer {
            kv: Some((k, v)),
            ..Mixer::default()
        };
        w.mode = Mode::Reference;
        let expected = reference.mqa(w, &p, &x)?;
        w.mode = Mode::Grouped(decode_budget::SLOTS);
        let actual = mixers[i].mqa(w, &p, &x)?;
        identical(&expected, &actual, &[1, 3072])?;
        let (ak, av) = reference.kv.as_ref().unwrap();
        let (bk, bv) = mixers[i].kv.as_ref().unwrap();
        for (a, b) in [(ak, bk), (av, bv)] {
            assert_eq!(b.dtype(), Dtype::Float16);
            identical(a, &b.astype(Float32)?, &[2048, 256])?;
            kv_bytes += b.to_bytes()?.len();
        }
    }
    assert_eq!(kv_bytes, 16 << 20);
    check_memory(w)?;
    let counts: Vec<_> = moe_layers().map(|i| mixers[i].cache.len()).collect();
    let charged: u64 = mixers.iter().map(|m| m.cache.charged).sum();
    let gdp: usize = mixers.iter().filter(|m| m.state.is_some()).count();
    assert_eq!(gdp, 32);
    assert_eq!(counts.len(), 28);
    eprintln!(
        "{}",
        json!({"expert_counts":counts,"charged":charged,"limit":w.layer_limit,
        "kv_bytes":kv_bytes,"gdp_layers":gdp,"memory":array::memory_stats(false)?})
    );
    Ok(())
}

#[test]
#[ignore = "physical Apple GPU and pinned Henk0o MCG checkpoint"]
fn joint_experts_match_individual_in_router_order() -> Result<()> {
    let path = std::env::var("NEMO_TEST_SNAPSHOT")?;
    let model = TextModel::load(checkpoint::inspect(Path::new(&path))?)?;
    let w = &model.weights;
    assert!(w.joint_experts && w.parallel_reads && w.expert_rotations);
    let latent = Array::from_f32(
        &(0..2 * LATENT)
            .map(|i| (i as f32 * 0.125).sin())
            .collect::<Vec<_>>(),
        &[2, LATENT as i32],
    )?;
    let x = latent.slice(0, 0, 1)?;
    let y = latent.slice(0, 1, 2)?;
    for i in moe_layers() {
        let p = format!("layers.{i}");
        let mut ids = [Vec::new(), Vec::new()];
        for id in 0..EXPERTS as u32 {
            let key = format!("{p}.experts.{id}.w2.trellis");
            let bits = w.checkpoint.tensors[&key].shape[2] / 16;
            ids[bits - 1].push(id);
        }
        if ids.iter().any(|v| v.len() < 2 * TOP) {
            continue;
        }
        for count in 0..=2 * TOP {
            // Coprime stride puts both widths on both sides of the row boundary.
            let pick = |j: usize| {
                let rank = (7 * j) % (2 * TOP);
                ids[usize::from(rank >= count)][rank]
            };
            let a = std::array::from_fn(pick);
            let b = std::array::from_fn(|j| pick(TOP + j));
            let expected = [w.individual(&p, &x, a)?, w.individual(&p, &y, b)?];
            let mut cache = Cache::default();
            let (out, pending) = cache.window(w, &p, &latent, a, b)?;
            for j in 0..2 {
                identical(&expected[j], &out[j], &[TOP as i32, LATENT as i32])?;
            }
            assert_ne!(expected[0].to_bytes()?, out[1].to_bytes()?);
            assert_eq!(cache.len(), TOP);
            assert_eq!(cache.joint_batches, 1);
            cache.commit(pending, w.layer_limit)?;
            assert_eq!(cache.len(), 2 * TOP);
            // Reuse every matrix in a different order with a different latent.
            let (hot, _) = cache.window(w, &p, &latent, b, a)?;
            identical(
                &w.individual(&p, &x, b)?,
                &hot[0],
                &[TOP as i32, LATENT as i32],
            )?;
            identical(
                &w.individual(&p, &y, a)?,
                &hot[1],
                &[TOP as i32, LATENT as i32],
            )?;
            assert_eq!(cache.hits, TOP);
            assert_eq!(cache.joint_batches, 2);
            if count == TOP {
                assert!(cache.window(w, &p, &x, a, b).is_err());
                assert!(
                    cache
                        .window(w, &p, &latent.astype(Dtype::Float16)?, a, b)
                        .is_err()
                );
                let (same, _) = cache.window(w, &p, &latent, a, a)?;
                identical(&expected[0], &same[0], &[TOP as i32, LATENT as i32])?;
                identical(&hot[1], &same[1], &[TOP as i32, LATENT as i32])?;
                assert_ne!(same[0].to_bytes()?, same[1].to_bytes()?);
            }
            check_memory(w)?;
        }
        eprintln!("21 mixed-width layouts, hot/cold and shared experts at {p}");
        return Ok(());
    }
    anyhow::bail!("no layer covers both widths")
}

#[test]
#[ignore = "physical Apple GPU and pinned Henk0o MCG checkpoint"]
fn grouped_decode_matches_scalar_and_recovers_readout() -> Result<()> {
    let path = std::env::var("NEMO_TEST_SNAPSHOT")?;
    let mut model = TextModel::load(checkpoint::inspect(Path::new(&path))?)?;
    let w = &mut model.weights;
    assert_eq!(
        w.expert_rotations,
        automatic_decode(w.mode, &w.reader, false)
            || std::env::var("MLXL3_NEMO_EXPERT_ROTATIONS").as_deref() == Ok("1")
    );
    let latent = Array::from_f32(
        &(0..LATENT)
            .map(|i| (i as f32 * 0.125).sin())
            .collect::<Vec<_>>(),
        &[1, LATENT as i32],
    )?;
    let mut groups = [false; TOP + 1];
    for i in moe_layers() {
        let p = format!("layers.{i}");
        let mut ids = [Vec::new(), Vec::new()];
        for id in 0..EXPERTS as u32 {
            let name = format!("{p}.experts.{id}.w2.trellis");
            let k = w.checkpoint.tensors[&name].shape[2] / 16;
            ids[k - 1].push(id);
        }
        for count in 0..=TOP {
            if groups[count] || ids[0].len() < count || ids[1].len() < TOP - count {
                continue;
            }
            let mut selected = [0; TOP];
            selected[..count].copy_from_slice(&ids[0][..count]);
            selected[count..].copy_from_slice(&ids[1][..TOP - count]);
            selected.reverse();
            let expected = w.individual(&p, &latent, selected)?;
            let mut cache = Cache::default();
            for _ in 0..2 {
                let actual = cache.forward(w, &p, &latent, &selected, TOP)?;
                identical(&expected, &actual, &[TOP as i32, LATENT as i32])?;
            }
            assert_eq!(cache.hits, TOP);
            // Interleave hits and misses, including both split boundaries.
            for hot in 1..TOP {
                let mut warm = std::array::from_fn(|i| selected[(i * 3) % TOP]);
                let mut other = (0..EXPERTS as u32).filter(|id| !selected.contains(id));
                for id in &mut warm[hot..] {
                    *id = other.next().unwrap();
                }
                for plan in [Pipeline::Overlap, Pipeline::Concurrent] {
                    let mut cache = Cache::default();
                    cache.forward(w, &p, &latent, &warm, TOP)?.eval()?;
                    w.pipeline = plan;
                    let actual = cache.forward(w, &p, &latent, &selected, TOP)?;
                    identical(&expected, &actual, &[TOP as i32, LATENT as i32])?;
                    assert_eq!(cache.hits, hot);
                    assert_eq!(cache.overlaps, usize::from((2..=8).contains(&hot)));
                    w.pipeline = Pipeline::Off;
                }
            }
            groups[count] = true;
        }
        if groups.iter().all(|v| *v) {
            break;
        }
    }
    assert!(groups.iter().all(|v| *v));
    compare_decode(
        &mut model,
        [Mode::Reference, Mode::Grouped(decode_budget::SLOTS)],
    )
}

#[test]
#[ignore = "physical Apple GPU, MLX 0.32.2"]
fn gdp_updates_match_mlx() -> Result<()> {
    let sample = |dims: &[i32], seed| Array::random_uniform(dims, seed)?.scalar_add(-0.5);
    let mut s = Array::zeros_dtype(&[24, 128, 64], Float32)?;
    for step in 0..8 {
        let q = unit(&sample(&[24, 1, 128], step * 4)?)?;
        let k = unit(&sample(&[24, 3, 128], step * 4 + 1)?)?;
        let v = sample(&[24, 3, 64], step * 4 + 2)?;
        let beta = sample(&[24, 3, 1], step * 4 + 3)?.sigmoid()?;
        if step == 0 {
            assert!(fused_delta(&s, &k, &q, &v, &beta, None).is_err());
            assert!(fused_delta(&s, &q, &k, &v, &beta.astype(Dtype::Float16)?, None).is_err());
            assert!(fused_delta(&s, &q, &k, &v, &beta, Some(&beta)).is_err());
        }
        let (next, y) = fused_delta(&s, &q, &k, &v, &beta, None)?;
        let (expected, read) = delta(s, &q, &k, &v, &beta)?;
        identical(&expected, &next, &[24, 128, 64])?;
        identical(&read, &y, &[24, 1, 64])?;
        s = next.scalar_mul(0.91)?;
    }
    Ok(())
}

#[test]
#[ignore = "physical Apple M5, 24 GiB and turboderp SC 2.12 or 2.60"]
fn sc_grouped_matches_individual() -> Result<()> {
    let path = std::env::var("NEMO_TEST_SNAPSHOT")?;
    let mut model = TextModel::load(checkpoint::inspect(Path::new(&path))?)?;
    let w = &mut model.weights;
    assert!(matches!(w.checkpoint.bits, Some(2.12 | 2.60)));
    assert!(matches!(w.embeddings, NanoEmbeddings::Trellis(_)));
    assert_eq!(w.mode, Mode::Grouped(32));
    assert!(automatic_decode(w.mode, &w.reader, true));
    assert_eq!(w.window.len(), if model.mtp.is_some() { 313 } else { 0 });
    assert_eq!(w.pipeline, Pipeline::Scheduled);
    assert!(w.fused_gdp && w.expert_rotations);
    assert_eq!(w.plans.len(), 313);
    assert_eq!(w.projections.len(), 313);
    assert_eq!(
        w.plans["output"].tile_width(),
        if w.checkpoint.bits == Some(2.60) {
            2
        } else {
            4
        }
    );
    sc_decode::check_plans(w)?;
    w.mode = Mode::Reference;
    assert!(w.sc_decode().is_none());
    w.mode = Mode::Grouped(32);
    for (name, plan) in &w.plans {
        let p = &w.projections[name];
        let x = Array::from_f32(
            &(0..p.input_dims())
                .map(|i| (i as f32 * 0.173).cos() * 0.125)
                .collect::<Vec<_>>(),
            &[1, p.input_dims()],
        )?;
        identical(&project(p, &x)?, &plan.forward(&x)?, &[1, p.output_dims()])?;
        if let Some(pair) = w.window.get(name) {
            let other = x.scalar_mul(-0.75)?.scalar_add(0.01)?;
            let expected = Array::concatenate(&[&project(p, &x)?, &project(p, &other)?], 0)?;
            let actual = pair.forward(&Array::concatenate(&[&x, &other], 0)?)?;
            identical(&expected, &actual, &[2, p.output_dims()])?;
            assert_eq!(pair.tile_width(), 2);
            assert!(pair.forward(&x).is_err());
            if !w.triple.is_empty() {
                let triple = &w.triple[name];
                let c = x.scalar_add(-0.02)?;
                let expected = Array::concatenate(&[&expected, &project(p, &c)?], 0)?;
                identical(
                    &expected,
                    &triple.forward(&Array::concatenate(&[&x, &other, &c], 0)?)?,
                    &[3, p.output_dims()],
                )?;
                assert!(triple.forward(&x).is_err());
                assert_eq!(triple.tile_width(), 1);
            }
        }
    }
    let x = Array::from_f32(
        &(0..LATENT)
            .map(|i| (i as f32 * 0.125).sin())
            .collect::<Vec<_>>(),
        &[1, LATENT as i32],
    )?;
    let ids = [511, 2, 14, 0, 298, 77, 3, 425, 5, 21];
    let p = "layers.5";
    let expected = w.individual(p, &x, ids)?;
    if w.checkpoint.bits == Some(2.12) {
        grouped::check_sc_upload(w, p, &x, ids, &expected)?;
    }
    for packed in [true, false] {
        if !packed {
            w.reader = grouped::Reader::default();
        }
        let mut cache = Cache::default();
        w.profile = true;
        for rotations in [false, true] {
            w.expert_rotations = rotations;
            identical(
                &expected,
                &cache.forward(w, p, &x, &ids, 32)?,
                &[TOP as i32, LATENT as i32],
            )?;
        }
        assert_eq!(cache.hits, TOP);
        assert_eq!(cache.profile.records, TOP * w.reader.records_per_pair(p));
    }
    w.profile = false;
    w.reader = grouped::Reader::new(&w.checkpoint, w.mode)?;
    assert_eq!(w.reader.packed_layers(), 28);
    compare_decode(&mut model, [Mode::Reference, Mode::Grouped(32)])
}

#[test]
#[ignore = "physical Apple GPU and pinned Henk0o MCG checkpoint"]
fn pipeline_decode_matches_scalar_and_exercises_schedule() -> Result<()> {
    let path = std::env::var("NEMO_TEST_SNAPSHOT")?;
    let mut model = TextModel::load(checkpoint::inspect(Path::new(&path))?)?;
    assert_eq!(model.weights.reader.packed_layers(), 28);
    assert_ne!(model.weights.pipeline, Pipeline::Off);
    let w = &model.weights;
    assert!(!w.tensors.contains_key(NANO_EMBEDDINGS));
    assert!(matches!(w.embeddings, NanoEmbeddings::Stored { .. }));
    let tuned = automatic_decode(w.mode, &w.reader, false);
    assert_eq!(
        w.fused_gdp,
        (tuned || std::env::var("MLXL3_NEMO_GDP").as_deref() == Ok("1")) && gdp_compatible()?
    );
    let setting = std::env::var("MLXL3_NEMO_DENSE")
        .unwrap_or_else(|_| if tuned { "both" } else { "off" }.into());
    if matches!(setting.as_str(), "qmv" | "both") {
        assert_eq!(w.plans.len(), 313);
        assert_eq!(w.plans.len(), w.projections.len());
        for (name, p) in &w.projections {
            let input = p.input_dims();
            let x = Array::from_f32(
                &(0..input)
                    .map(|i| (i as f32 * 0.173).cos() * 0.125)
                    .collect::<Vec<_>>(),
                &[1, input],
            )?;
            let expected = project(p, &x)?;
            let result = w.project(name, &x)?;
            identical(&expected, &result, &[1, p.output_dims()])
                .with_context(|| format!("projection {name}"))?;
            if let Some(plan) = w.window.get(name) {
                let other = x.scalar_mul(-0.75)?.scalar_add(0.01)?;
                let expected = Array::concatenate(&[&expected, &project(p, &other)?], 0)?;
                let actual = plan.forward(&Array::concatenate(&[&x, &other], 0)?)?;
                identical(&expected, &actual, &[2, p.output_dims()])?;
                assert!(plan.forward(&x).is_err());
            }
            assert!(w.plans[name].forward(&x.astype(Dtype::Float16)?).is_err());
        }
    } else {
        assert!(w.plans.is_empty());
    }
    assert_eq!(
        !w.coefficients.is_empty(),
        matches!(setting.as_str(), "weights" | "both")
    );
    eprintln!(
        "plans {} coefficients {}",
        w.plans.len(),
        w.coefficients.len()
    );
    compare_decode(&mut model, [Mode::Reference, Mode::Grouped(32)])
}

#[test]
#[ignore = "physical Apple GPU and pinned Henk0o MCG checkpoint"]
fn bounded_decode_matches_scalar_and_recovers_readout() -> Result<()> {
    let path = std::env::var("NEMO_TEST_SNAPSHOT")?;
    let mut model = TextModel::load(checkpoint::inspect(Path::new(&path))?)?;
    compare_decode(
        &mut model,
        [Mode::Reference, Mode::Grouped(32), Mode::Grouped(64)],
    )
}

#[cfg(test)]
fn compare_decode<const N: usize>(model: &mut TextModel, modes: [Mode; N]) -> Result<()> {
    let w = &mut model.weights;
    let mut prompt = model.tokenizer.encode(
        "Explique en français, en trois paragraphes détaillés, comment se forme un arc-en-ciel.",
        false,
    )?;
    prompt.extend([34, 35]);
    assert_eq!(prompt.len(), 26);
    assert!(N >= 2 && modes[0] == Mode::Reference);
    let mut runs = modes.map(|_| {
        (0..PATTERN.len())
            .map(|_| Mixer::default())
            .collect::<Vec<_>>()
    });
    let mut token = prompt[0];
    let mut state = mtp::State::default();
    let mut proposal = None;
    let mut accepted = 0;
    let mut bonus = None;
    let mut committed = 0;
    let mut depth = triple::Depth::default();
    let mut rejected = 0;
    let mut prefill_tail = None;
    let mut history = DraftHistory::default();
    let mut verified = 0;
    if model.mtp.is_some() && !w.window.is_empty() {
        begin_hybrid(w, &mut runs[1])?;
    }
    for pos in 0..89 {
        if pos == prompt.len() {
            end_prompt(w, &mut runs[1])?;
        }
        let mut reference: Option<(Vec<u32>, usize)> = None;
        for (index, mode) in modes.iter().enumerate() {
            w.mode = *mode;
            sc_decode::counts(true);
            // A cached second row has already run in the preceding pair.
            let cached_row = index == 1 && (prefill_tail.is_some() || bonus.is_some());
            let (values, retry, hidden) =
                if index == 1 && !w.window.is_empty() && pos < paired_prefix(prompt.len()) {
                    let streams = if let Some(row) = prefill_tail.take() {
                        row
                    } else {
                        let [first, second] =
                            window::prefill(w, &mut runs[index], [token, prompt[pos + 1]])?;
                        prefill_tail = Some(second);
                        first
                    };
                    state.prime(model.mtp.as_ref().unwrap(), w, &streams, prompt[pos + 1])?;
                    logits(w, &streams)?
                } else if index == 1 && bonus.is_some() {
                    let value = bonus.take().unwrap();
                    if let Some((next, id)) = depth.third.take() {
                        assert_eq!(greedy(&next.0)?, id);
                        bonus = Some(next);
                    }
                    value
                } else if index == 1
                    && !w.window.is_empty()
                    && pos < 88
                    && let Some(draft) = proposal
                    && draft != 2
                {
                    let result = depth.run(
                        w,
                        &mut runs[index],
                        [token, draft],
                        state.second.take(),
                        89 - pos,
                    )?;
                    let keep = reference.as_ref().unwrap().1 == draft;
                    assert_eq!(result.winner, reference.as_ref().unwrap().1);
                    assert_eq!(result.reduced, w.hybrid);
                    if let Some(id) = result.bonus_id {
                        assert_eq!(greedy(&result.bonus.as_ref().unwrap().0)?, id);
                    }
                    assert_eq!(result.bonus.is_some(), keep);
                    committed += usize::from(keep) + usize::from(depth.third.is_some());
                    rejected += usize::from(!keep);
                    bonus = result.bonus;
                    result.first
                } else {
                    let streams = step(w, &mut runs[index], token)
                        .with_context(|| format!("position {}", pos + 1))?;
                    if index == 1
                        && let Some(head) = &model.mtp
                        && let Some(&next) = prompt.get(pos + 1)
                    {
                        state.prime(head, w, &streams, next)?;
                    }
                    logits(w, &streams)?
                };
            if w.checkpoint.model_type == "nemochonk" {
                // The pinned 2.60 export needs one FP32 readout at position
                // 49 even with individual experts. The 2.12 export needs none.
                assert_eq!(
                    retry,
                    w.checkpoint.bits == Some(2.60) && pos == 48,
                    "unexpected SC readout at {pos} with {mode:?}"
                );
            } else if pos <= 48 {
                assert_eq!(retry, pos == 48, "unexpected retry at {pos} with {mode:?}");
            }
            assert_eq!(values.len(), 262144);
            assert!(values.iter().all(|v| v.is_finite()));
            let counts = sc_decode::counts(false);
            // Prefill still runs the single-row readout, bonus rows do not.
            if cached_row && pos >= prompt.len() {
                assert_eq!(counts, [0; 4]);
            } else {
                assert!(
                    sc::geometry::reuse_valid(w.reuse_mode(), counts),
                    "counts {counts:?}"
                );
            }
            if !cached_row && w.reuse_mode() == 2 {
                assert!(counts[0] >= 1000);
                assert!(counts[1] >= 900, "reuse at {pos}: {counts:?}");
                if pos == 0 || pos == 88 {
                    eprintln!("reuse {} position {pos}: {counts:?}", w.reuse_mode());
                }
            }
            let bits: Vec<_> = values.iter().map(|v| v.to_bits()).collect();
            if index == 0 {
                reference = Some((bits, greedy(&values)?));
            } else {
                assert!(
                    reference.as_ref().unwrap().0 == bits,
                    "logits at {pos}, {mode:?}"
                );
                if index == 1
                    && let Some(head) = &model.mtp
                {
                    let winner = reference.as_ref().unwrap().1;
                    if let Some(id) = proposal.take() {
                        assert_eq!(verify_draft(&values, id), Some(winner));
                        accepted += usize::from(id == winner);
                        verified += 1;
                        if model.adaptive_mtp {
                            history.record(id == winner);
                        }
                    }
                    if bonus.is_some() {
                        state.advance(head, w, &hidden, winner)?;
                    } else if pos + 1 >= prompt.len()
                        && pos < 88
                        && (!model.adaptive_mtp || (!history.stop() && pos < 87))
                    {
                        proposal = Some(state.draft(head, w, &hidden, winner, 88 - pos)?);
                    }
                }
                if bonus.is_none()
                    && prefill_tail.is_none()
                    && (matches!(pos, 0 | 25 | 48 | 64 | 88) || !w.window.is_empty())
                {
                    for (i, symbol) in PATTERN.bytes().enumerate() {
                        let (a, b) = (&runs[0][i], &runs[index][i]);
                        if symbol == b'M' {
                            identical(
                                a.state.as_ref().unwrap(),
                                b.state.as_ref().unwrap(),
                                &[24, 128, 64],
                            )?;
                            for (j, width) in [3072, 9216, 4608].into_iter().enumerate() {
                                identical(
                                    a.history[j].as_ref().unwrap(),
                                    b.history[j].as_ref().unwrap(),
                                    &[3, width],
                                )?;
                            }
                        } else if symbol == b'*' {
                            let ((ak, av), (bk, bv)) =
                                (a.kv.as_ref().unwrap(), b.kv.as_ref().unwrap());
                            assert_eq!((ak.dtype(), av.dtype()), (Float32, Float32));
                            assert_eq!((bk.dtype(), bv.dtype()), (Dtype::Float16, Dtype::Float16));
                            identical(ak, &bk.astype(Float32)?, &[pos as i32 + 1, 256])?;
                            identical(av, &bv.astype(Float32)?, &[pos as i32 + 1, 256])?;
                        }
                    }
                }
            }
        }
        token = prompt.get(pos + 1).copied().unwrap_or(reference.unwrap().1);
    }
    if model.mtp.is_some() {
        eprintln!(
            "MTP accepted {accepted}/{}; committed {committed}, rejected {rejected}",
            verified
        );
        if model.adaptive_mtp {
            assert!(history.stop() && rejected >= 2 && verified + committed < 63);
        } else {
            assert_eq!(verified + committed, 63);
            assert!((1..verified).contains(&accepted));
        }
        if !w.window.is_empty() && !model.adaptive_mtp {
            assert!(committed > 0 && rejected > 0 && bonus.is_none());
        }
        if !w.triple.is_empty() {
            assert!(depth.third.is_none() && depth.counts.iter().all(|n| *n > 0));
            let calls = runs[1].iter().map(|m| m.cache.c_calls).sum::<usize>();
            assert_eq!(calls, 28 * depth.counts.iter().sum::<usize>());
            eprintln!("Triple prefix {:?} calls {calls}", depth.counts);
            let rescued = runs[1].iter().map(|m| m.cache.c_saved_a).sum::<usize>();
            let late = runs[1].iter().map(|m| m.cache.c_saved_b).sum::<usize>();
            assert!(rescued > 0);
            assert!(
                runs[1]
                    .iter()
                    .all(|m| m.cache.c_reads == m.cache.c_prefetch)
            );
            eprintln!("C saved A {rescued} B {late}");
            let banks = runs[1].iter().map(|m| m.cache.shared_banks).sum::<usize>();
            let jobs = runs[1].iter().map(|m| m.cache.shared_jobs).sum::<usize>();
            if w.shared_k2 {
                assert!(banks >= TOP * calls && banks < 3 * TOP * calls);
                assert!(jobs >= banks);
            } else {
                assert_eq!((banks, jobs), (0, 0));
            }
            eprintln!("Shared K2 banks {banks} jobs {jobs}");
        }
    }
    if w.pipeline != Pipeline::Off {
        let caches: Vec<_> = moe_layers().map(|i| &runs[1][i].cache).collect();
        assert_eq!(caches.len(), 28);
        for c in &caches {
            assert_eq!(c.hybrid.is_some(), w.hybrid);
            if w.hybrid {
                assert!(c.hybrid.as_ref().unwrap().decoding);
                assert!((40..=96).contains(&c.window_slots.unwrap()));
            }
            assert_eq!(
                c.joint_batches,
                if w.joint_experts {
                    paired_prefix(prompt.len()) / 2 + committed + rejected
                } else {
                    0
                }
            );
            assert_eq!(
                c.early_submissions,
                if w.pipeline.submit_early(true) { 89 } else { 0 }
            );
        }
        assert!(runs[0].iter().all(|m| m.cache.early_submissions == 0));
        let slots: Vec<_> = caches.iter().map(|c| c.slots(32)).collect();
        if caches[0].hybrid.is_some() {
            let cap = sc_io::window_slots(w.layer_limit).unwrap();
            assert!(slots.iter().all(|&s| s <= cap));
            assert!(slots.iter().sum::<usize>() <= 2016);
            let held = caches.iter().map(|c| c.recovered).sum::<usize>();
            assert!(held > 0);
            eprintln!("Recovered {held} pairs");
        }
        let total: usize = caches.iter().map(|c| c.prefetched).sum();
        let useful: usize = caches.iter().map(|c| c.useful).sum();
        let overlaps: usize = caches.iter().map(|c| c.overlaps).sum();
        eprintln!(
            "pipeline {:?}: slots {slots:?}, useful {useful}/{total}, overlaps {overlaps}",
            w.pipeline
        );
        assert_eq!(slots.iter().any(|&s| s != 32), w.pipeline.adaptive());
        if w.parallel_reads {
            assert!(total > 0 && total <= 89 * 28 * TOP);
            assert_eq!(total, useful);
        } else {
            assert_eq!(total > 0, w.pipeline.ahead());
            assert_eq!(useful > 0, w.pipeline.ahead());
            assert!(useful <= total && total <= 89 * 26 * pipeline::AHEAD);
        }
        assert_eq!(overlaps > 0, w.pipeline.overlap());
        for c in caches {
            assert!(c.len() <= c.slots(32) && c.charged <= w.layer_limit);
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires a physical Apple GPU"]
fn ordered_updates_and_causal_conv() -> Result<()> {
    // Three writes to the same key: 0 -> 4 -> 6 -> 5. The second row
    // is orthogonal to that key and must survive the entire step.
    let a = Array::from_f32;
    let (state, y) = delta(
        a(&[0., 9.], &[1, 2, 1])?,
        &a(&[1., 1.], &[1, 1, 2])?,
        &a(&[1., 0., 1., 0., 1., 0.], &[1, 3, 2])?,
        &a(&[4., 8., 2.], &[1, 3, 1])?,
        &a(&[1., 0.5, 0.25], &[1, 3, 1])?,
    )?;
    assert_eq!(state.to_f32()?, [5., 9.]);
    assert!((y.to_f32()?[0] - 14. / 128f32.sqrt()).abs() < 1e-6);
    let mut history = None;
    let kernel = a(&[0., 0., 1., -1.], &[1, 4])?;
    for (x, expected) in [(1., -1f32), (3., -2.), (2., 1.)] {
        let y = conv(&mut history, &a(&[x], &[1, 1])?, &kernel, true)?.to_f32()?;
        assert_eq!(y.len(), 1);
        assert!((y[0] - expected / (1. + (-expected).exp())).abs() < 1e-5);
    }
    Ok(())
}
