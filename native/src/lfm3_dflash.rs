//! LiquidAI/LFM3-1.7B-DFlash2. The proposal path follows Liquid4All/lfm3-metal
//! (18ba8fc8); Trellis verifies reachable subtrees in groups of four by default.
//! The caller always samples the target logits, once, in normal stream order.
use super::{DRAFT_LAYERS, Lfm3, draft_width};
use crate::{
    array::{Array, Dtype},
    checkpoint::{TensorInfo, read_header},
    dflash::DraftSelector,
    lfm2::{LFM3_VERIFY_MAX_ROWS, Lfm2, Lfm3Verification},
    sampling::{History, Sampler},
    speculative::DraftTree,
};
use anyhow::{Context, Result, ensure};
use std::{collections::BTreeMap, fs::File, io::Read, path::Path, time::Instant};

const H: i32 = 2048;
const VOCAB: i32 = 128000;
const MASK: u32 = 124893;
const LIMIT: i32 = 32768;
const EPS: f32 = 1e-5;

#[path = "lfm3_queue.rs"]
mod queue;

#[cfg(all(test, feature = "chat"))]
#[path = "lfm3_acceptance_tests.rs"]
mod acceptance;

struct Linear(Array, Array, Array);
impl Linear {
    fn dense(w: &Array) -> Result<Self> {
        ensure!(w.dtype() == Dtype::Float16, "expected half draft weights");
        w.eval()?;
        // Keep row-compatible placeholders for the joined context-KV views.
        Ok(Self(w.try_clone()?, w.slice(1, 0, 1)?, w.slice(1, 0, 1)?))
    }
    fn pack(w: &Array) -> Result<Self> {
        #[cfg(all(test, feature = "chat"))]
        if acceptance::DENSE.get() {
            return Self::dense(w);
        }
        let (w, s, b) = w.quantize4()?;
        Array::eval_many(&[&w, &s, &b])?;
        Ok(Self(w, s, b))
    }
    fn apply(&self, x: &Array) -> Result<Array> {
        if self.0.dtype() == Dtype::Float16 {
            return x.matmul(&self.0.transpose(&[1, 0])?);
        }
        x.affine(&self.0, &self.1, &self.2, None)
    }
}

struct Loader(BTreeMap<String, TensorInfo>);
impl Loader {
    fn tensor(&mut self, name: &str, dims: &[i32]) -> Result<Array> {
        let info = self
            .0
            .remove(name)
            .with_context(|| format!("missing {name}"))?;
        ensure!(
            info.dtype == "BF16"
                && info
                    .shape
                    .iter()
                    .copied()
                    .eq(dims.iter().map(|&n| n as usize)),
            "invalid LFM3 DFlash2 tensor {name}"
        );
        let (file, offset) = info.source()?;
        Array::from_file(file, offset, dims, Dtype::BFloat16)
    }
    fn weight(&mut self, name: &str, dims: &[i32]) -> Result<Array> {
        self.tensor(name, dims)?.astype(Dtype::Float16)
    }
    fn linear(&mut self, name: &str, out: i32, input: i32) -> Result<Linear> {
        Linear::pack(&self.weight(&format!("{name}.weight"), &[out, input])?)
    }
    fn conv(&mut self, name: &str) -> Result<Conv> {
        Ok(Conv {
            base: self.weight(&format!("{name}.base_kernel"), &[2, 2, H])?,
            projection: self.linear(&format!("{name}.kernel_projection"), 512, H)?,
        })
    }
    fn layer(&mut self, i: usize) -> Result<Layer> {
        let p = format!("layers.{i}");
        let a = format!("{p}.self_attn");
        let q = self.weight(&format!("{a}.q_proj.weight"), &[H, H])?;
        let k = self.weight(&format!("{a}.k_proj.weight"), &[512, H])?;
        let v = self.weight(&format!("{a}.v_proj.weight"), &[512, H])?;
        let kv = Array::concatenate(&[&k, &v], 0)?;
        let gate = self.weight(&format!("{p}.mlp.w1.weight"), &[6144, H])?;
        let up = self.weight(&format!("{p}.mlp.w3.weight"), &[6144, H])?;
        Ok(Layer {
            input: self.weight(&format!("{p}.input_layernorm.weight"), &[H])?,
            attn_conv: self.conv(&format!("{p}.attention_conv"))?,
            qkv: Linear::pack(&Array::concatenate(&[&q, &kv], 0)?)?,
            q_norm: self.weight(&format!("{a}.q_layernorm.weight"), &[128])?,
            k_norm: self.weight(&format!("{a}.k_layernorm.weight"), &[128])?,
            out: self.linear(&format!("{a}.out_proj"), H, H)?,
            post: self.weight(&format!("{p}.post_attention_layernorm.weight"), &[H])?,
            mlp_conv: self.conv(&format!("{p}.mlp_conv"))?,
            gate_up: Linear::pack(&Array::concatenate(&[&gate, &up], 0)?)?,
            down: self.linear(&format!("{p}.mlp.w2"), H, 6144)?,
            cache: None,
        })
    }
}

struct Conv {
    base: Array,
    projection: Linear,
}

fn wide_residual() -> bool {
    #[cfg(all(test, feature = "chat"))]
    if acceptance::PROBE.get() {
        return acceptance::PRECISE.get();
    }
    static ACTIVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ACTIVE.get_or_init(|| std::env::var("MLXL3_LFM3_DRAFT_F32").as_deref() == Ok("1"))
}

fn draft_norm(h: &Array, norm: &Array) -> Result<Array> {
    let x = h.rms_norm(norm, EPS)?;
    if x.dtype() == Dtype::Float16 {
        Ok(x)
    } else {
        x.astype(Dtype::Float16)
    }
}

impl Conv {
    // Side 1 can exceed half range even with entirely finite projections.
    // Keep both products and the residual in float until the next RMSNorm.
    fn add_f32(&self, h: &Array, y: &Array, dynamic: &Array) -> Result<Array> {
        let n = *h.shape().first().context("missing residual rows")?;
        let size = super::draft_residual_grid(n).context("invalid residual rows")?;
        ensure!(
            h.shape() == [n, H]
                && y.shape() == [n, H]
                && dynamic.shape() == [n, 512]
                && self.base.shape() == [2, 2, H]
                && matches!(h.dtype(), Dtype::Float16 | Dtype::Float32)
                && [y, dynamic, &self.base]
                    .iter()
                    .all(|a| a.dtype() == Dtype::Float16),
            "invalid draft residual"
        );
        let h = h.astype(Dtype::Float32)?;
        Ok(crate::array::metal_kernel(
            "lfm3_draft_add_f32_v1",
            &["h", "y", "coeff", "base"],
            &["out"],
            "",
            r#"
                uint i=thread_position_in_grid.x, d=i%2048;
                uint c=(i/2048)*512+256+d/16, b=4096+d;
                float v=float(y[i])*(float(coeff[c])+float(base[b]));
                if(i>=2048) v+=float(y[i-2048])*(float(coeff[c+128])+float(base[b+2048]));
                out[i]=h[i]+v;
            "#,
            &[&h, y, dynamic, &self.base],
            &[vec![n, H]],
            &[Dtype::Float32],
            [size, 1, 1],
            [256, 1, 1],
        )?
        .remove(0))
    }
    fn apply(&self, x: &Array, dynamic: &Array, side: i32) -> Result<Array> {
        let n = x.shape()[0];
        ensure!(
            (1..=16).contains(&n)
                && x.shape() == [n, H]
                && dynamic.shape() == [n, 512]
                && self.base.shape() == [2, 2, H]
                && (0..=1).contains(&side)
                && [x, dynamic, &self.base]
                    .iter()
                    .all(|a| a.dtype() == Dtype::Float16),
            "invalid draft convolution"
        );
        Ok(crate::array::metal_kernel(
            &format!("lfm3_draft_conv_s{side}"),
            &["x", "coeff", "base"],
            &["out"],
            &format!("#define SIDE {side}u\n"),
            r#"
                uint i=thread_position_in_grid.x, d=i%2048;
                uint c=(i/2048)*512+SIDE*256+d/16;
                uint b=SIDE*4096+d;
                half prev=i>=2048 ? x[i-2048] : half(0);
                // MLX materializes both half products before adding.
                volatile half a=x[i]*(coeff[c]+base[b]);
                volatile half z=prev*(coeff[c+128]+base[b+2048]);
                out[i]=a+z;
            "#,
            &[x, dynamic, &self.base],
            &[vec![n, H]],
            &[Dtype::Float16],
            [n * H, 1, 1],
            [256, 1, 1],
        )?
        .remove(0))
    }

    #[cfg(test)]
    fn reference(&self, x: &Array, dynamic: &Array, side: i32) -> Result<Array> {
        let n = x.shape()[0];
        let coeff = dynamic
            .reshape(&[n, 2, 2, 128, 1])?
            .slice(1, side, side + 1)?
            .broadcast_to(&[n, 1, 2, 128, 16])?
            .reshape(&[n, 2, H])?
            .add(&self.base.slice(0, side, side + 1)?)?;
        let prev = Array::concatenate(
            &[
                &Array::zeros_dtype(&[1, H], x.dtype())?,
                &x.slice(0, 0, n - 1)?,
            ],
            0,
        )?;
        x.mul(&coeff.slice(1, 0, 1)?.reshape(&[n, H])?)?
            .add(&prev.mul(&coeff.slice(1, 1, 2)?.reshape(&[n, H])?)?)
    }

    fn residual(
        &self,
        h: &Array,
        norm: &Array,
        f: impl FnOnce(&Array) -> Result<Array>,
    ) -> Result<Array> {
        let x = draft_norm(h, norm)?;
        let dynamic = self.projection.apply(&x)?;
        let input = self.apply(&x, &dynamic, 0)?;
        let y = f(&input)?;
        #[cfg(all(test, feature = "chat"))]
        {
            acceptance::probe("coeff", &dynamic)?;
            acceptance::probe("input", &input)?;
            acceptance::probe("projected", &y)?;
        }
        if wide_residual() {
            let sum = self.add_f32(h, &y, &dynamic)?;
            #[cfg(all(test, feature = "chat"))]
            acceptance::probe("sum", &sum)?;
            return Ok(sum);
        }
        let out = self.apply(&y, &dynamic, 1)?;
        let sum = h.add(&out)?;
        #[cfg(all(test, feature = "chat"))]
        {
            acceptance::probe("out", &out)?;
            acceptance::probe("sum", &sum)?;
        }
        Ok(sum)
    }
}

struct Layer {
    input: Array,
    attn_conv: Conv,
    qkv: Linear,
    q_norm: Array,
    k_norm: Array,
    out: Linear,
    post: Array,
    mlp_conv: Conv,
    gate_up: Linear,
    down: Linear,
    cache: Option<DraftKv>,
}

#[derive(Clone)]
struct DraftKv {
    k: Array,
    v: Array,
    valid: i32,
}

fn reserve_kv() -> bool {
    static RESERVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *RESERVE.get_or_init(|| std::env::var("MLXL3_LFM3_DRAFT_RESERVE").as_deref() == Ok("1"))
}

impl DraftKv {
    // Drop the input handle after the update so MLX can donate its storage.
    // Speculative writes only touch the suffix; only append advances valid.
    fn write(
        slot: &mut Option<Self>,
        start: i32,
        k: Array,
        v: Array,
        commit: bool,
        reserve: bool,
    ) -> Result<(Array, Array)> {
        ensure!(
            slot.as_ref().map_or(0, |c| c.valid) == start,
            "stale LFM3 DFlash2 KV"
        );
        let rows = k.shape()[2];
        let cap = super::draft_capacity(start, rows).context("draft KV beyond context")?;
        ensure!(v.shape() == k.shape() && k.shape() == [1, 4, rows, 128]);
        let end = start + rows;
        if !reserve {
            let (k, v) = match slot.as_ref() {
                Some(c) => (
                    Array::concatenate(&[&c.k, &k], 2)?,
                    Array::concatenate(&[&c.v, &v], 2)?,
                ),
                None => (k, v),
            };
            if commit {
                *slot = Some(Self {
                    k: k.try_clone()?,
                    v: v.try_clone()?,
                    valid: end,
                });
            }
            return Ok((k, v));
        }
        let put = |old: Option<&Array>, src: &Array| -> Result<Array> {
            let offset = &[0, 0, start, 0];
            if let Some(buf) = old
                && buf.shape()[2] >= end
            {
                return buf.slice_update(src, offset);
            }
            let mut buf = Array::zeros_dtype(&[1, 4, cap, 128], src.dtype())?;
            if let Some(prev) = old
                && start > 0
            {
                buf = buf.slice_update(&prev.slice(2, 0, start)?, &[0; 4])?;
            }
            buf.slice_update(src, offset)
        };
        let k = put(slot.as_ref().map(|c| &c.k), &k)?;
        let v = put(slot.as_ref().map(|c| &c.v), &v)?;
        let view = (k.slice(2, 0, end)?, v.slice(2, 0, end)?);
        *slot = Some(Self {
            k,
            v,
            valid: if commit { end } else { start },
        });
        Ok(view)
    }
}

// MLX uses split halves. Put even/odd channels in separate halves after
// normalization. Q and K keep the same permutation, preserving their dot product.
fn rotary(x: &Array, norm: &Array, heads: i32, start: i32) -> Result<Array> {
    let rows = x.shape()[0];
    x.reshape(&[1, rows, heads, 128])?
        .rms_norm(norm, EPS)?
        .reshape(&[1, rows, heads, 64, 2])?
        .transpose(&[0, 2, 1, 4, 3])?
        .reshape(&[1, heads, rows, 128])?
        .rope(128, 1_000_000., start)
}

impl Layer {
    fn kv(norm: &Array, x: &Array, start: i32) -> Result<(Array, Array)> {
        let k = rotary(&x.slice(1, 0, 512)?, norm, 4, start)?;
        let v = x
            .slice(1, 512, 1024)?
            .reshape(&[1, x.shape()[0], 4, 128])?
            .transpose(&[0, 2, 1, 3])?;
        Ok((k, v))
    }

    fn forward(&mut self, h: &Array, start: i32) -> Result<Array> {
        let h = self.attn_conv.residual(h, &self.input, |x| {
            let qkv = self.qkv.apply(x)?;
            let q = rotary(&qkv.slice(1, 0, H)?, &self.q_norm, 16, start)?;
            let (k, v) = Self::kv(&self.k_norm, &qkv.slice(1, H, H + 1024)?, start)?;
            let (k, v) = DraftKv::write(&mut self.cache, start, k, v, false, reserve_kv())?;
            let attn = Array::sdpa(&q, &k, &v, 128f32.sqrt().recip(), false)?
                .transpose(&[0, 2, 1, 3])?
                .reshape(&[x.shape()[0], H])?;
            self.out.apply(&attn)
        })?;
        self.mlp_conv.residual(&h, &self.post, |x| {
            let both = self.gate_up.apply(x)?;
            let hidden = both
                .slice(1, 0, 6144)?
                .swiglu(&both.slice(1, 6144, 12288)?)?;
            #[cfg(all(test, feature = "chat"))]
            {
                acceptance::probe("gate_up", &both)?;
                acceptance::probe("swiglu", &hidden)?;
            }
            self.down.apply(&hidden)
        })
    }
}

// GPU order is best-first, so every prefix is closed under ancestry.
// The verifier needs depth order; keep the inverse mapping for acceptance.
#[derive(Debug)]
struct RankedTree {
    nodes: Vec<(u32, usize)>,
    groups: Vec<u32>,
}

impl RankedTree {
    fn group(&self, root: usize, limit: usize) -> Result<(DraftTree, Vec<usize>)> {
        ensure!(
            root < self.nodes.len() && self.nodes.len() <= 16 && (1..=16).contains(&limit),
            "invalid LFM3 subtree"
        );
        let mut depth = [usize::MAX; 16];
        depth[root] = 0;
        let mut order = vec![root];
        if limit == 4
            && let Some(&packed) = self.groups.get(root)
        {
            ensure!((packed & 31) as usize == root + 1, "invalid GPU root");
            for j in 1..4 {
                let id = ((packed >> (5 * j)) & 31) as usize;
                if id == 0 {
                    break;
                }
                let r = id - 1;
                ensure!(
                    r > root && r < self.nodes.len() && depth[r] == usize::MAX,
                    "invalid GPU order"
                );
                let parent = depth[self.nodes[r].1];
                ensure!(parent != usize::MAX, "missing GPU ancestor");
                depth[r] = parent + 1;
                order.push(r);
            }
        } else {
            for r in root + 1..self.nodes.len() {
                if order.len() == limit {
                    break;
                }
                let p = self.nodes[r].1;
                if depth[p] != usize::MAX {
                    depth[r] = depth[p] + 1;
                    order.push(r);
                }
            }
            order.sort_by_key(|&r| depth[r]);
        }
        let mut local = [0; 16];
        for (i, &r) in order.iter().enumerate() {
            local[r] = i;
        }
        let tree = DraftTree {
            tokens: order.iter().map(|&r| self.nodes[r].0).collect(),
            parents: order
                .iter()
                .map(|&r| if r == root { 0 } else { local[self.nodes[r].1] })
                .collect(),
            depths: order.iter().map(|&r| depth[r]).collect(),
        };
        ensure!(tree.is_valid(), "invalid LFM3 subtree order");
        Ok((tree, order))
    }
}

fn fused_mass() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var("MLXL3_LFM3_FUSED_MASS").as_deref() == Ok("1"))
}

fn tree_penalty() -> Option<u32> {
    static PENALTY: std::sync::OnceLock<Option<u32>> = std::sync::OnceLock::new();
    *PENALTY.get_or_init(|| {
        if crate::linear::mixed_tree_cap() < 8
            || std::env::var("MLXL3_LFM3_VERIFY_MB").as_deref() != Ok("q5e4")
            || std::env::var("MLXL3_LFM3_TREE_RANK").as_deref() == Ok("cost")
        {
            return None;
        }
        match std::env::var("MLXL3_LFM3_TREE_BUDGET").as_deref() {
            Ok("light" | "elastic") => Some(3),
            Ok("balanced") => Some(6),
            Ok("strict") => Some(10),
            _ => None,
        }
    })
}

fn gpu_tree(
    anchor: u32,
    logits: &Array,
    ids: &Array,
    unary: &Array,
    edges: &Array,
    mass: Option<&Array>,
) -> Result<RankedTree> {
    let pairs = tree_buffer(logits, ids, unary, edges, mass)?.to_u32()?;
    parse_tree(anchor, &pairs, logits.shape()[0])
}

#[cfg(test)]
thread_local! {
    static COST_TREES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn tree_buffer(
    logits: &Array,
    ids: &Array,
    unary: &Array,
    edges: &Array,
    mass: Option<&Array>,
) -> Result<Array> {
    let cost = std::env::var("MLXL3_LFM3_TREE_RANK").as_deref() == Ok("cost")
        && !matches!(
            std::env::var("MLXL3_LFM3_VERIFY_MB").as_deref(),
            Ok("16" | "mpp16" | "t16" | "t16g" | "t8g")
        );
    let result = ranked_tree_buffer(logits, ids, unary, edges, cost, mass)?;
    #[cfg(test)]
    if cost {
        COST_TREES.set(COST_TREES.get() + 1);
    }
    Ok(result)
}

fn ranked_tree_buffer(
    logits: &Array,
    ids: &Array,
    unary: &Array,
    edges: &Array,
    cost: bool,
    mass: Option<&Array>,
) -> Result<Array> {
    let n = logits.shape()[0];
    ensure!(
        (1..=15).contains(&n)
            && (logits.shape() == [n, 49152] || (cfg!(test) && logits.shape() == [n, VOCAB]))
            && ids.shape() == [n, 16]
            && unary.shape() == [n, 16]
            && edges.shape() == [n, 16, 16]
            && ids.dtype() == Dtype::UInt32
            && unary.dtype() == Dtype::BFloat16
            && edges.dtype() == Dtype::Float32,
        "invalid LFM3 selector lattice"
    );
    // Both sums use the same BF16 rounding and maximum as the top-16 scan.
    let separate;
    let mass = if let Some(mass) = mass {
        ensure!(mass.shape() == [n] && mass.dtype() == Dtype::Float32);
        mass
    } else {
        let top = unary.astype(Dtype::Float32)?;
        let peak = top.slice(1, 0, 1)?;
        let partition = |x: &Array| x.sub(&peak)?.exp()?.sum(1, false)?.log();
        separate = partition(&top)?.sub(&partition(
            &logits.astype(Dtype::BFloat16)?.astype(Dtype::Float32)?,
        )?)?;
        &separate
    };
    let root3 = !cost
        && n == 3
        && std::env::var("MLXL3_LFM3_TREE_RANK").as_deref() == Ok("root3")
        && std::env::var("MLXL3_LFM3_VERIFY_MB").as_deref() == Ok("q5e4");
    let mode = u8::from(cost);
    let discount = u8::from(root3);
    let budget = u8::from(!cost && tree_penalty().is_some());
    Ok(crate::array::metal_kernel(
        &format!("mlxl3_lfm3_tree_{n}_rank{mode}_budget{budget}_root{discount}"),
        &["ids", "unary", "edges", "mass"],
        &["result"],
        &format!("#define NODES {n}u\n#define COST_RANK {mode}\n#define TREE_BUDGET {budget}\n#define ROOT_THREE {discount}\n"),
        include_str!("../shaders/lfm3_dflash_tree.metal"),
        &[ids, unary, edges, mass],
        &[vec![3 * n + 1]],
        &[Dtype::UInt32],
        [32, 1, 1],
        [32, 1, 1],
    )?
    .remove(0))
}

fn parse_tree(anchor: u32, pairs: &[u32], n: i32) -> Result<RankedTree> {
    ensure!(pairs.len() == 3 * n as usize + 1, "incomplete LFM3 draft");
    let (pairs, groups) = pairs.split_at(2 * n as usize);
    let mut nodes = vec![(anchor, 0)];
    for pair in pairs.as_chunks::<2>().0 {
        let node = (pair[0], pair[1] as usize);
        ensure!(
            node.0 < VOCAB as u32 && node.1 < nodes.len() && !nodes[1..].contains(&node),
            "invalid LFM3 tree node"
        );
        nodes.push(node);
    }
    let tree = RankedTree {
        nodes,
        groups: groups.to_vec(),
    };
    #[cfg(test)]
    for root in 0..tree.nodes.len() {
        let cpu = RankedTree {
            nodes: tree.nodes.clone(),
            groups: vec![],
        };
        ensure!(
            tree.group(root, 4)?.1 == cpu.group(root, 4)?.1,
            "GPU subtree order"
        );
    }
    Ok(tree)
}

struct Branches {
    tree: RankedTree,
    order: Vec<usize>,
}

// Each certified transition is only consumed after the caller has actually
// emitted its token. Cancellation and stop markers never advance the cache.
fn greedy_transitions(group: &DraftTree, pairs: &Array) -> Result<Vec<(u32, usize)>> {
    let rows = group.rows() as i32;
    ensure!(
        (2..=16).contains(&rows) && pairs.shape() == [2 * rows] && pairs.dtype() == Dtype::UInt32,
        "invalid tree certificates"
    );
    let tokens = Array::from_u32(&group.tokens, &[rows])?;
    let parents = Array::from_u32(
        &group.parents.iter().map(|&p| p as u32).collect::<Vec<_>>(),
        &[rows],
    )?;
    let values = crate::array::metal_kernel(
        &format!("mlxl3_lfm3_accept_{rows}"),
        &["pairs", "tokens", "parents"],
        &["out"],
        &format!("#define ROWS {rows}u\n"),
        r#"
            uint i=thread_position_in_grid.x;
            uint id=pairs[i*2+1]==1 ? pairs[i*2] : 0xffffffffu;
            uint next=0;
            for(uint j=i+1;j<ROWS;++j)
                if(parents[j]==i && tokens[j]==id) next=j;
            out[2*i]=id;
            out[2*i+1]=next;
        "#,
        &[pairs, &tokens, &parents],
        &[vec![rows, 2]],
        &[Dtype::UInt32],
        [rows, 1, 1],
        [rows, 1, 1],
    )?[0]
        .to_u32()?;
    ensure!(
        values.len() == 2 * group.rows(),
        "incomplete LFM3 transitions"
    );
    Ok(values
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| (p[0], p[1] as usize))
        .collect())
}

struct Preview {
    draws: Option<TreeDraws>,
    leaf: usize,
    token: u32,
    position: i32,
    width: usize,
    tree: RankedTree,
    result: (Array, Lfm3Verification),
    taps: Vec<Array>,
    draft_seconds: f64,
    graph_seconds: f64,
}

#[derive(Clone, Copy)]
struct GpuChoice {
    id: u32,
    next: usize,
    before: u64,
    after: u64,
}

struct TreeDraws {
    rows: Vec<GpuChoice>,
    paths: Vec<Vec<u32>>,
    sampler: Sampler,
    history: History,
}

impl TreeDraws {
    fn certified(&self) -> usize {
        self.rows.iter().filter(|c| c.id < VOCAB as u32).count()
    }
    fn get(&self, row: usize, sampler: &Sampler, history: &History, rng: u64) -> Option<GpuChoice> {
        let c = *self.rows.get(row)?;
        (c.id < VOCAB as u32
            && self.sampler == *sampler
            && c.before == rng
            && history.matches_tree_path(
                &self.history,
                &self.paths[row],
                sampler.presence_penalty != 0. || sampler.frequency_penalty != 0.,
            ))
        .then_some(c)
    }

    fn new(
        logits: &Array,
        group: &DraftTree,
        sampler: &Sampler,
        history: &History,
        rng: u64,
        screened: Option<Array>,
    ) -> Result<Option<Self>> {
        let Some(k) = sampler.certified_k(256) else {
            return Ok(None);
        };
        if !sampler.deterministic() && !(0.0001..=100.).contains(&sampler.temperature) {
            return Ok(None);
        }
        let n = group.rows() as i32;
        ensure!(
            group.is_valid() && (2..=16).contains(&n) && logits.shape() == [n, VOCAB],
            "invalid sample tree"
        );
        let paths = (0..group.rows())
            .map(|r| crate::lfm3::tree_path(&group.parents, r).context("missing sample path"))
            .collect::<Result<Vec<_>>>()?;
        let masks = paths
            .iter()
            .map(|p| crate::lfm3::path_mask(p).context("invalid sample mask"))
            .collect::<Result<Vec<_>>>()?;
        let rank = crate::topk_readback::tile_rank(
            k,
            sampler.penalty_span(history, &group.tokens[1..]),
            crate::topk_readback::tiles(VOCAB as usize).context("invalid vocabulary")?,
        );
        let recent = history
            .tree_penalties(sampler.presence_penalty != 0. || sampler.frequency_penalty != 0.);
        let parents = group.parents.iter().map(|&p| p as u32).collect::<Vec<_>>();
        let probs = match screened {
            Some(probs) => probs,
            None => logits.log_probs()?,
        };
        let words = queue::sample_buffer(
            &probs,
            rank,
            &queue::parameters(sampler, k, rng)?,
            &Array::from_u32(&group.tokens, &[n])?,
            &Array::from_u32(&parents, &[n])?,
            &Array::from_u32(&masks, &[n])?,
            &Array::from_u32(&recent, &[i32::try_from(recent.len())?])?,
        )?
        .to_u32()?;
        Ok(Some(Self::parse(
            logits, group, sampler, history, rng, &words,
        )?))
    }

    fn parse(
        logits: &Array,
        group: &DraftTree,
        sampler: &Sampler,
        history: &History,
        rng: u64,
        words: &[u32],
    ) -> Result<Self> {
        let paths = (0..group.rows())
            .map(|r| crate::lfm3::tree_path(&group.parents, r).context("missing sample path"))
            .collect::<Result<Vec<_>>>()?;
        ensure!(words.len() == 4 * group.rows());
        let paths = paths
            .iter()
            .map(|p| {
                p[1..]
                    .iter()
                    .map(|&r| group.tokens[r as usize])
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let mut rows: Vec<GpuChoice> = Vec::new();
        let check = std::env::var("MLXL3_LFM3_CERT_CHECK").as_deref() == Ok("1");
        let reference = if check {
            Some(crate::sampling::log_prob_rows(logits)?)
        } else {
            None
        };
        for (r, &[id, next, lo, hi]) in words.as_chunks::<4>().0.iter().enumerate() {
            let next = next as usize;
            let after = u64::from(lo) | (u64::from(hi) << 32);
            let before = if r == 0 {
                rng
            } else {
                rows[group.parents[r]].after
            };
            ensure!(
                (id == u32::MAX || id < VOCAB as u32)
                    && (next == 0
                        || (next > r
                            && next < group.rows()
                            && group.parents[next] == r
                            && group.tokens[next] == id)),
                "bad GPU transition"
            );
            let valid = id != u32::MAX && (r == 0 || rows[group.parents[r]].id != u32::MAX);
            if valid && let Some(full) = &reference {
                let mut state = before;
                let want = sampler
                    .distribution(full[r].clone(), history, &paths[r])?
                    .canonical()
                    .sample(&mut state);
                ensure!(
                    want == id && state == after,
                    "GPU draw mismatch {r}: {id}/{want}"
                );
            }
            rows.push(GpuChoice {
                id: if valid { id } else { u32::MAX },
                next,
                before,
                after,
            });
        }
        Ok(Self {
            rows,
            paths,
            sampler: *sampler,
            history: history.clone(),
        })
    }
}

struct Block {
    draws: Option<TreeDraws>,
    preview: Option<Preview>,
    greedy: Vec<(u32, usize)>,
    candidates: Vec<crate::topk_readback::TreeCandidates>,
    proposals: Vec<u32>,
    tree: Option<Branches>,
    logits: Array,
    pending: Lfm3Verification,
    taps: Vec<Array>,
    used: i32,
}
impl Block {
    // Predict only a fully certified exit. A fallback leaves the next
    // block to the ordinary path; no random draw escapes this function.
    fn exit(
        &self,
        sampler: &Sampler,
        history: &History,
        mut rng: u64,
    ) -> Result<Option<(usize, u32, usize)>> {
        let Some(branch) = &self.tree else {
            return Ok(None);
        };
        let mut history = history.clone();
        let mut row = 0;
        for count in 1..=branch.order.len() {
            let (id, next) = if let Some(&pair) = self.greedy.get(row) {
                pair
            } else if let Some(c) = self
                .draws
                .as_ref()
                .and_then(|d| d.get(row, sampler, &history, rng))
            {
                rng = c.after;
                (c.id, c.next)
            } else if let Some(c) = self.candidates.get(row) {
                let Some(law) = c.row.distribution(sampler, &history, &[])? else {
                    return Ok(None);
                };
                let id = law.sample(&mut rng);
                (
                    id,
                    c.transitions.iter().find(|p| p.0 == id).map_or(0, |p| p.1),
                )
            } else {
                return Ok(None);
            };
            if id >= VOCAB as u32 {
                return Ok(None);
            }
            if next == 0 {
                if branch.tree.nodes[1..].contains(&(id, branch.order[row])) {
                    return Ok(None);
                }
                return Ok(Some((row, id, count)));
            }
            ensure!(
                next > row && next < branch.order.len(),
                "invalid preview transition"
            );
            history.push(id);
            row = next;
        }
        anyhow::bail!("cyclic draft transitions")
    }

    fn row(&self) -> Result<Array> {
        self.logits
            .slice(0, self.used - 1, self.used)?
            .reshape(&[1, 1, VOCAB])
    }
}

#[derive(Default)]
struct Adaptive {
    budget: super::DraftBudget,
    short: bool,
    selected: usize,
    previous: usize,
    completed: usize,
    // Only the five target taps are retained across the short AR window.
    captures: Vec<Vec<Array>>,
}

pub(super) struct Draft {
    width: usize,
    costs: super::PairCosts,
    adaptive: Option<Adaptive>,
    path: std::path::PathBuf,
    fc: Linear,
    hidden_norm: Array,
    layers: Vec<Layer>,
    norm: Array,
    context_kv: Linear,
    pred: Array,
    succ: Array,
    head: Linear,
    shortlist: Option<Array>,
    block: Option<Block>,
    offset: i32,
    proposed: usize,
    accepted: usize,
    blocks: usize,
    profile: crate::runtime_stats::FlashDraftProfile,
}

fn validate(config: &serde_json::Value) -> Result<()> {
    let expected = serde_json::json!({
        "model_type":"lfm3_dflash2_draft","target_model":"LiquidAI/LFM3-1.7B",
        "hidden_size":H,"vocab_size":VOCAB,"head_dim":128,"num_attention_heads":16,
        "num_key_value_heads":4,"target_layer_ids":DRAFT_LAYERS,"num_hidden_layers":5,
        "intermediate_size":6144,"block_size":16,"selector_rank":256,"selector_top_k":16,
        "conv_kernel_size":2,"conv_group_size":16,"rope_is_neox_style":false,
        "rope_theta":1000000.0,"norm_eps":1e-5
    });
    for (key, value) in expected.as_object().unwrap() {
        ensure!(&config[key] == value, "unsupported LFM3 DFlash2 {key}");
    }
    Ok(())
}

impl Draft {
    fn load(path: &Path, target: &Lfm2) -> Result<Self> {
        let config = File::open(path.join("config.json"))?.take(65536);
        validate(&serde_json::from_reader(config)?)?;
        let mut w = Loader(read_header(&path.join("model.safetensors"))?);
        let head = target.draft_head()?;
        ensure!(head.shape() == [VOCAB, H], "unexpected LFM3 head");
        let shortlist = if std::env::var("MLXL3_LFM3_TREE").as_deref() == Ok("1") {
            use sha2::{Digest, Sha256};
            let mut data = Vec::new();
            File::open(path.join("vocab-49152.u32"))
                .context("prepare the LFM3 DFlash2 vocabulary first")?
                .take(49152 * 4 + 1)
                .read_to_end(&mut data)?;
            ensure!(
                data.len() == 49152 * 4
                    && format!("{:x}", Sha256::digest(&data))
                        == "996420732d7b1fb11b20ae2981349be27a2e02aca4631773a41884a2b6e4a6f2",
                "invalid LFM3 draft vocabulary"
            );
            let ids = data
                .as_chunks::<4>()
                .0
                .iter()
                .map(|&v| u32::from_le_bytes(v))
                .collect::<Vec<_>>();
            ensure!(
                ids.windows(2).all(|p| p[0] < p[1]) && ids[49151] < VOCAB as u32,
                "invalid draft IDs"
            );
            Some(Array::from_u32(&ids, &[49152])?)
        } else {
            None
        };
        #[cfg(all(test, feature = "chat"))]
        let shortlist = if acceptance::FULL.get() {
            Some(Array::from_u32(
                &(0..VOCAB as u32).collect::<Vec<_>>(),
                &[VOCAB],
            )?)
        } else {
            shortlist
        };
        let selected = match &shortlist {
            Some(ids) => head.take(ids, 0)?,
            None => head.try_clone()?,
        };
        let selector = w.weight("candidate_selector.hidden_projection.weight", &[256, H])?;
        let precision = std::env::var("MLXL3_LFM3_DRAFT_DENSE");
        let joined = Array::concatenate(&[&selected, &selector], 0)?;
        let head = if matches!(precision.as_deref(), Ok("head" | "both")) {
            Linear::dense(&joined)?
        } else {
            Linear::pack(&joined)?
        };
        drop(joined);
        let layers = (0..5).map(|i| w.layer(i)).collect::<Result<Vec<_>>>()?;
        // Q4 groups run along the input axis. Reuse the packed K,V rows,
        // including their original scales and biases.
        let join = |part: fn(&Linear) -> &Array| -> Result<Array> {
            let rows = layers
                .iter()
                .map(|l| part(&l.qkv).slice(0, H, H + 1024))
                .collect::<Result<Vec<_>>>()?;
            Array::concatenate(&rows.iter().collect::<Vec<_>>(), 0)
        };
        let context_kv = Linear(join(|l| &l.0)?, join(|l| &l.1)?, join(|l| &l.2)?);
        Array::eval_many(&[&context_kv.0, &context_kv.1, &context_kv.2])?;
        let draft = Self {
            width: 3,
            costs: Default::default(),
            adaptive: None,
            path: path.to_owned(),
            fc: if matches!(precision.as_deref(), Ok("fc" | "both")) {
                Linear::dense(&w.weight("fc.weight", &[H, 5 * H])?)?
            } else {
                w.linear("fc", H, 5 * H)?
            },
            hidden_norm: w.weight("hidden_norm.weight", &[H])?,
            layers,
            norm: w.weight("norm.weight", &[H])?,
            context_kv,
            pred: w.tensor("candidate_selector.predecessor_codebook", &[VOCAB, 256])?,
            succ: w.tensor("candidate_selector.successor_codebook", &[VOCAB, 256])?,
            head,
            shortlist,
            block: None,
            offset: 0,
            proposed: 0,
            accepted: 0,
            blocks: 0,
            profile: Default::default(),
        };
        ensure!(w.0.is_empty(), "unexpected LFM3 draft tensors");
        Ok(draft)
    }

    pub(super) fn reset(&mut self) {
        self.costs = Default::default();
        self.adaptive = None;
        self.block = None;
        self.offset = 0;
        self.proposed = 0;
        self.accepted = 0;
        self.blocks = 0;
        self.profile = Default::default();
        for layer in &mut self.layers {
            layer.cache = None;
        }
    }

    fn append(&mut self, taps: &[Array], count: i32, end: i32) -> Result<()> {
        ensure!(
            count > 0 && end == self.offset + count && taps.len() == 5,
            "invalid LFM3 DFlash2 capture"
        );
        let kept = taps
            .iter()
            .map(|a| a.slice(1, 0, count))
            .collect::<Result<Vec<_>>>()?;
        let captured =
            Array::concatenate(&kept.iter().collect::<Vec<_>>(), 2)?.reshape(&[count, 5 * H])?;
        let ctx = self.fc.apply(&captured)?.rms_norm(&self.hidden_norm, EPS)?;
        let kv = self.context_kv.apply(&ctx)?;
        for (i, layer) in self.layers.iter_mut().enumerate() {
            let begin = i as i32 * 1024;
            let (k, v) = Layer::kv(
                &layer.k_norm,
                &kv.slice(1, begin, begin + 1024)?,
                self.offset,
            )?;
            DraftKv::write(&mut layer.cache, self.offset, k, v, true, reserve_kv())?;
        }
        self.offset = end;
        Ok(())
    }

    pub(super) fn prefill(
        &mut self,
        target: &mut Lfm2,
        tokens: &[u32],
        hidden: Array,
    ) -> Result<Array> {
        ensure!(self.block.is_none(), "unfinished LFM3 DFlash2 block");
        if target.position() as usize + tokens.len() > LIMIT as usize {
            return target.forward_embedded(tokens, Some(hidden));
        }
        let mut taps = Vec::with_capacity(5);
        let logits = target.forward_captured(tokens, Some(hidden), Some(&mut taps))?;
        self.append(&taps, tokens.len() as i32, target.position())?;
        // Bound lazy graphs during long prefill. Short serial tails are evaluated together.
        if tokens.len() >= 24 {
            let cache = self
                .layers
                .iter()
                .filter_map(|l| l.cache.as_ref())
                .flat_map(|c| [&c.k, &c.v])
                .collect::<Vec<_>>();
            Array::eval_many(&cache)?;
        }
        Ok(logits)
    }

    fn propose(
        &mut self,
        target: &Lfm2,
        anchor: u32,
        width: usize,
    ) -> Result<(Vec<u32>, Option<RankedTree>)> {
        let mut input = [MASK; 16];
        input[0] = anchor;
        // Bidirectional attention: the mask suffix affects the early rows.
        // Only project positions reachable with the remaining node budget.
        let rows = if self.shortlist.is_some() {
            16.min((LIMIT - self.offset) as usize)
        } else {
            width + 1
        };
        let mut h = target
            .embed_tokens(&input[..rows])?
            .reshape(&[rows as i32, H])?;
        for layer in &mut self.layers {
            h = layer.forward(&h, self.offset)?;
        }
        let h = draft_norm(&h, &self.norm)?;
        let both = self.head.apply(&h.slice(0, 1, width as i32 + 1)?)?;
        let columns = if self.shortlist.is_some() {
            49152
        } else {
            VOCAB
        };
        #[cfg(all(test, feature = "chat"))]
        let columns = if acceptance::FULL.get() {
            VOCAB
        } else {
            columns
        };
        let logits = both.slice(1, 0, columns)?;
        let selector = DraftSelector {
            predecessor: &self.pred,
            successor: &self.succ,
            vocabulary: VOCAB,
            edge: 1.,
        };
        // The lattice skips the anchor row. Supply an unused placeholder.
        let hidden = Array::concatenate(
            &[
                &h.slice(0, 0, 1)?.slice(1, 0, 256)?,
                &both.slice(1, columns, columns + 256)?,
            ],
            0,
        )?;
        if let Some(ids) = &self.shortlist {
            let mapping = Some(ids);
            #[cfg(all(test, feature = "chat"))]
            let mapping = mapping.filter(|_| !acceptance::FULL.get());
            let l = selector.lattice(&logits, &hidden, anchor, mapping, None, fused_mass())?;
            #[cfg(all(test, feature = "chat"))]
            if acceptance::TRACE.get() {
                acceptance::check_top(&logits, ids, &l.ids)?;
            }
            let mut tree = gpu_tree(anchor, &logits, &l.ids, &l.unary, &l.edges, l.mass.as_ref())?;
            if let Some(penalty) = tree_penalty() {
                let rows =
                    super::budget_rows(&tree.groups, crate::linear::mixed_tree_cap(), penalty)
                        .context("invalid tree budget")?;
                #[cfg(all(test, feature = "chat"))]
                if acceptance::TRACE.get() {
                    acceptance::save_budget(&tree, rows);
                }
                // Ranked prefixes contain all their ancestors. A pruned edge
                // must start a new draft even if it matched the emitted token.
                tree.nodes.truncate(rows);
                tree.groups.truncate(rows);
            }
            return Ok((Vec::new(), Some(tree)));
        }
        let ids = selector.select_greedy(&logits, &hidden, anchor)?;
        ensure!(
            ids.len() == width && ids.iter().all(|&id| id < VOCAB as u32),
            "invalid LFM3 DFlash2 proposal"
        );
        Ok((ids, None))
    }

    fn commit(&mut self, target: &mut Lfm2) -> Result<()> {
        if let Some(mut b) = self.block.take() {
            let start = Instant::now();
            let count = if b.tree.is_some() {
                target.commit_branch(b.pending, (b.used - 1) as usize, &mut b.taps)?
            } else {
                target.commit_verified(b.pending, b.used)?;
                b.used
            };
            self.append(&b.taps, count, target.position())?;
            self.profile.commit_cache_seconds += start.elapsed().as_secs_f64();
        }
        Ok(())
    }

    fn flush_captures(&mut self, position: i32) -> Result<()> {
        let Some(a) = &mut self.adaptive else {
            return Ok(());
        };
        if a.captures.is_empty() {
            return Ok(());
        }
        let rows = std::mem::take(&mut a.captures);
        let n = rows.len();
        ensure!(
            n <= usize::from(super::DraftBudget::MAX_PAUSE)
                && rows.iter().all(|row| row.len() == DRAFT_LAYERS.len()),
            "invalid AR taps"
        );
        let taps = (0..DRAFT_LAYERS.len())
            .map(|i| Array::concatenate(&rows.iter().map(|row| &row[i]).collect::<Vec<_>>(), 1))
            .collect::<Result<Vec<_>>>()?;
        self.append(&taps, n as i32, position)
    }

    /// Only resize on a miss. A child outside the current four rows is
    /// still part of the same draft, and must keep its original subtree.
    fn wants_ar(&mut self, target: &mut Lfm2, token: u32) -> Result<bool> {
        let Some(a) = &mut self.adaptive else {
            return Ok(false);
        };
        if let Some(b) = &self.block
            && let Some(branch) = &b.tree
        {
            let parent = branch.order[b.used as usize - 1];
            if branch.tree.nodes[parent + 1..].contains(&(token, parent)) {
                return Ok(false);
            }
        }
        // A one-row subtree consumes the last match without a live block.
        if self.blocks != a.completed {
            let accepted = self.accepted - a.previous;
            if a.short {
                a.budget.observe_short(accepted);
            } else {
                a.budget.observe(accepted);
            }
            a.previous = self.accepted;
            a.completed = self.blocks;
        }
        a.selected = a.budget.select(self.width);
        if a.selected == 0 {
            self.commit(target)?;
            Ok(true)
        } else {
            self.flush_captures(target.position())?;
            Ok(false)
        }
    }

    fn prime(
        &mut self,
        target: &mut Lfm2,
        remaining: usize,
        sampler: &Sampler,
        history: &History,
        rng: u64,
    ) -> Result<()> {
        let Some(b) = &self.block else { return Ok(()) };
        if b.used != 1
            || b.preview.is_some()
            || remaining < 4
            || self.offset >= 1024
            || matches!(
                std::env::var("MLXL3_LFM3_VERIFY_MB").as_deref(),
                Ok("16" | "mpp16" | "t16" | "t16g" | "t8g")
            )
            || std::env::var("MLXL3_LFM3_AHEAD").as_deref() != Ok("1")
        {
            return Ok(());
        }
        let Some((leaf, token, count)) = b.exit(sampler, history, rng)? else {
            return Ok(());
        };
        let position = self.offset + count as i32;
        let room = (target.context_limit().min(LIMIT) - position).max(0) as usize;
        let width = draft_width(remaining.saturating_sub(count), room, self.width);
        if width == 0 {
            return Ok(());
        }
        let pending = b.pending.clone();
        let mut taps = b.taps.clone();
        let offset = self.offset;
        let saved = self
            .layers
            .iter()
            .map(|l| l.cache.clone())
            .collect::<Vec<_>>();
        let preview = target.preview_branch(pending, leaf, &mut taps, |target, n, selected| {
            ensure!(n == count as i32 && target.position() == position);
            let start = Instant::now();
            self.append(selected, n, position)?;
            let tree = self
                .propose(target, token, width)?
                .1
                .context("missing preview tree")?;
            let draft_seconds = start.elapsed().as_secs_f64();
            let build = Instant::now();
            let (group, _) = tree.group(0, (width + 1).min(4))?;
            let mut taps = Vec::new();
            let result = target.verify_tree(&group, &mut taps)?;
            // Greedy: launch through the hidden rows, keeping the full
            // vocabulary projection lazy when a certificate will suffice.
            if sampler.is_greedy() {
                result.1.async_hidden()?;
            } else {
                result.0.async_eval()?;
            }
            Ok(Preview {
                draws: None,
                leaf,
                token,
                position,
                width,
                tree,
                result,
                taps,
                draft_seconds,
                graph_seconds: build.elapsed().as_secs_f64(),
            })
        });
        self.offset = offset;
        for (layer, cache) in self.layers.iter_mut().zip(saved) {
            layer.cache = cache;
        }
        self.block.as_mut().context("missing live block")?.preview = Some(preview?);
        Ok(())
    }

    fn advance(
        &mut self,
        target: &mut Lfm2,
        token: u32,
        remaining: usize,
        draw: Option<(&Sampler, &History, bool)>,
        rng: Option<u64>,
    ) -> Result<Array> {
        ensure!(
            remaining > 0 && token < VOCAB as u32,
            "invalid LFM3 decode input"
        );
        // The normal sampler just selected `token` from the last returned target row.
        // Match it before exposing another row. Never draw past EOS or a stop string.
        let mut tail = None;
        let mut subtree = None;
        if let Some(b) = &mut self.block
            && let Some(branch) = &mut b.tree
        {
            let parent = branch.order[b.used as usize - 1];
            let row = b.used as usize - 1;
            let sample = b
                .draws
                .as_ref()
                .and_then(|d| d.rows.get(row))
                .map(|c| (c.id, c.next));
            if let Some(&(id, next)) = b.greedy.get(row).or(sample.as_ref()).or_else(|| {
                b.candidates
                    .get(row)?
                    .transitions
                    .iter()
                    .find(|p| p.0 == token)
            }) && id == token
                && next != 0
            {
                ensure!(
                    branch
                        .order
                        .get(next)
                        .is_some_and(|&r| branch.tree.nodes[r] == (id, parent)),
                    "invalid LFM3 acceptance"
                );
                b.used = next as i32 + 1;
                self.accepted += 1;
                return b.row();
            }
            if let Some(child) = (parent + 1..branch.tree.nodes.len())
                .find(|&r| branch.tree.nodes[r] == (token, parent))
            {
                self.accepted += 1;
                if let Some(i) = branch.order.iter().position(|&r| r == child) {
                    b.used = i as i32 + 1;
                    return b.row();
                }
                subtree = Some((
                    RankedTree {
                        nodes: std::mem::take(&mut branch.tree.nodes),
                        groups: std::mem::take(&mut branch.tree.groups),
                    },
                    child,
                ));
            }
        } else if let Some(b) = &mut self.block
            && b.proposals.get(b.used as usize - 1) == Some(&token)
        {
            self.accepted += 1;
            if b.used < b.logits.shape()[0] {
                b.used += 1;
                return b.row();
            }
            // This match is the first input in the next group. Keep the rest
            // of the original proposal chain only on a complete group match.
            tail = Some(b.proposals.split_off(b.used as usize));
        }
        let mut preview = self.block.as_mut().and_then(|b| {
            b.preview
                .take()
                .filter(|p| p.leaf + 1 == b.used as usize && token == p.token && subtree.is_none())
        });
        static ELASTIC: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let elastic = *ELASTIC.get_or_init(|| {
            tree_penalty().is_some()
                && std::env::var("MLXL3_LFM3_TREE_BUDGET").as_deref() == Ok("elastic")
        }) && self.adaptive.is_none()
            && self.shortlist.is_some()
            && subtree.is_none()
            && tail.is_none()
            && preview.is_none();
        let selected = self.adaptive.as_ref().map_or(self.width, |a| a.selected);
        let projected = if elastic {
            let (nodes, tip) = self
                .block
                .as_ref()
                .and_then(|b| {
                    let branch = b.tree.as_ref()?;
                    Some((
                        branch.tree.nodes.as_slice(),
                        *branch.order.get(b.used as usize - 1)?,
                    ))
                })
                .unwrap_or((&[], 0));
            super::projected_width(selected, crate::linear::mixed_tree_cap(), nodes, tip)
        } else {
            selected
        };
        self.commit(target)?;
        let room = (target.context_limit().min(LIMIT) - target.position()).max(0) as usize;
        let timed = crate::linear::wide_queue() == Some(true);
        let projected = if timed && subtree.is_none() && tail.is_none() {
            if let Some(p) = &preview {
                p.width
            } else {
                self.costs.finish(self.offset);
                let cap = projected.min(crate::linear::mixed_tree_cap() - 1);
                // A short final pair can still fit even if the preferred one cannot.
                let available = (remaining.saturating_sub(2) / 2).min(room.saturating_sub(17));
                self.costs.choose(cap.min(available.max(3)))
            }
        } else {
            projected
        };
        let width = draft_width(remaining, room, tail.as_ref().map_or(projected, Vec::len));
        let width = if elastic && width < projected {
            super::projected_width(width, 8, &[], 0)
        } else {
            width
        };
        preview = preview.filter(|p| p.position == target.position() && p.width == width);
        if width == 0 && subtree.is_none() {
            return self.prefill(target, &[token], target.embed_tokens(&[token])?);
        }
        ensure!(
            self.offset == target.position() && self.offset > 0,
            "stale LFM3 DFlash2 position"
        );
        let start = Instant::now();
        let mut ready = None;
        let mut draws = None;
        if preview.is_none()
            && subtree.is_none()
            && tail.is_none()
            && let (Some((s, h, _)), Some(state)) = (draw, rng)
            && let Some(b) = self.queue_pair(target, token, (remaining, projected), s, h, state)?
        {
            if timed {
                self.costs.pending = Some((
                    width,
                    self.offset,
                    start.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64,
                ));
            }
            self.blocks += 1;
            self.proposed += width;
            self.profile.drafted_rows += width;
            self.profile.verified_rows += b.logits.shape()[0] as usize;
            self.profile.lfm3_queued_pairs += 1;
            self.profile.lfm3_device_choices += b.draws.as_ref().map_or(0, TreeDraws::certified);
            self.profile.verification_seconds += start.elapsed().as_secs_f64();
            let row = b.row()?;
            self.block = Some(b);
            return Ok(row);
        }
        let (proposals, tree) = if let Some(p) = preview {
            self.blocks += 1;
            self.proposed += width;
            self.profile.drafted_rows += width;
            self.profile.draft_seconds += p.draft_seconds;
            self.profile.verification_seconds += p.graph_seconds;
            ready = Some((p.result, p.taps));
            draws = p.draws;
            self.profile.lfm3_queue_hits += usize::from(draws.is_some());
            (vec![], Some((p.tree, 0)))
        } else if let Some(next) = subtree {
            (Vec::new(), Some(next))
        } else if let Some(mut tail) = tail {
            tail.truncate(width);
            (tail, None)
        } else {
            let (proposals, tree) = self.propose(target, token, width)?;
            if self.adaptive.is_some() {
                self.profile.drafted_widths[width] += 1;
            }
            self.blocks += 1;
            self.proposed += width;
            self.profile.drafted_rows += width;
            (proposals, tree.map(|tree| (tree, 0)))
        };
        let verify = Instant::now();
        self.profile.draft_seconds += (verify - start).as_secs_f64();
        let mut taps = Vec::with_capacity(5);
        let mut branches = None;
        let mut greedy = Vec::new();
        let mut candidates = Vec::new();
        let (logits, pending) = if let Some((tree, root)) = tree {
            let limit = match std::env::var("MLXL3_LFM3_VERIFY_MB").as_deref() {
                Ok("q5e4") => super::mixed_tree_limit(
                    crate::linear::mixed_tree_cap(),
                    root,
                    width.min(tree.nodes.len() - 1),
                ),
                Ok("16" | "mpp16" | "t16" | "t16g")
                    if width == 15 && crate::array::supports_exl3_tensor_ops()? =>
                {
                    16
                }
                Ok("t8g")
                    if root == 0 && width >= 7 && crate::array::supports_exl3_tensor_ops()? =>
                {
                    8
                }
                _ => 4,
            };
            let (group, order) = tree.group(root, (width + 1).min(limit))?;
            if order.len() == 1 {
                let logits = self.prefill(target, &[token], target.embed_tokens(&[token])?)?;
                logits.eval()?;
                self.profile.verified_rows += 1;
                self.profile.verification_seconds += verify.elapsed().as_secs_f64();
                return Ok(logits);
            }
            branches = Some(Branches { tree, order });
            let result = if let Some((result, kept)) = ready {
                taps = kept;
                result
            } else {
                target.verify_tree(&group, &mut taps)?
            };
            if draws.is_none()
                && let Some((sampler, history, screen)) = draw
            {
                if screen && sampler.is_greedy() {
                    greedy = greedy_transitions(&group, &target.screen_tree(&result.1)?)?;
                    if std::env::var("MLXL3_LFM3_CERT_CHECK").as_deref() == Ok("1") {
                        let full = result.0.chat_greedy_ids()?;
                        ensure!(
                            full.len() == greedy.len()
                                && greedy
                                    .iter()
                                    .zip(full)
                                    .all(|(&(id, _), want)| id == u32::MAX || id == want),
                            "LFM3 certified tree mismatch"
                        );
                    }
                } else if !sampler.is_greedy() && crate::topk_readback::ar_enabled() {
                    if let Some(rng) = rng {
                        draws = TreeDraws::new(
                            &result.0,
                            &group,
                            sampler,
                            history,
                            rng,
                            target.screen_tree_sample(&result.1)?,
                        )?;
                    }
                    if draws.is_none() {
                        candidates = crate::topk_readback::tree_candidates(
                            &result.0, sampler, history, &group,
                        )?;
                    }
                }
            }
            result
        } else {
            let group = width.min(LFM3_VERIFY_MAX_ROWS as usize - 1);
            let ids = [&[token][..], &proposals[..group]].concat();
            target.verify_rows(&ids, target.embed_tokens(&ids)?, Some(&mut taps))?
        };
        if greedy.is_empty() && candidates.is_empty() && draws.is_none() {
            logits.eval()?;
        }
        self.profile.verification_seconds += verify.elapsed().as_secs_f64();
        self.profile.verified_rows += logits.shape()[0] as usize;
        self.profile.lfm3_device_choices += draws.as_ref().map_or(0, TreeDraws::certified);
        let b = Block {
            draws,
            preview: None,
            greedy,
            candidates,
            tree: branches,
            proposals,
            logits,
            pending,
            taps,
            used: 1,
        };
        let row = b.row()?;
        self.block = Some(b);
        Ok(row)
    }
}

impl Lfm3 {
    #[cfg(test)]
    pub(crate) fn cost_tree_count() -> usize {
        COST_TREES.get()
    }

    #[cfg(test)]
    pub(crate) fn check_tree_draws(
        logits: &Array,
        probs: &Array,
        tree: &DraftTree,
        reference: &[Vec<f32>],
        sampler: Sampler,
    ) -> Result<usize> {
        let history = History::from_tokens(&[8, 41, 12, 8, 17, 47, 42, 17]);
        let k = sampler.top_k;
        let mut fallback =
            crate::topk_readback::ReadbackRows::new(logits, &sampler, &history, &tree.tokens[1..])?;
        let seed = 0x0001_2345_6789;
        let draws = TreeDraws::new(
            logits,
            tree,
            &sampler,
            &history,
            seed,
            Some(probs.try_clone()?),
        )?
        .context("missing head draws")?;
        ensure!(draws.rows.len() == reference.len() && tree.rows() == reference.len());
        let mut states = vec![seed; tree.rows()];
        let mut checked = 0;
        for (r, row) in reference.iter().enumerate() {
            let mut rng = states[tree.parents[r]];
            let mut actual_history = history.clone();
            let path = crate::lfm3::tree_path(&tree.parents, r).context("invalid test path")?;
            for &idx in &path[1..] {
                actual_history.push(tree.tokens[idx as usize]);
            }
            let candidate = draws.get(r, &sampler, &actual_history, rng);
            let mut retry_rng = rng;
            let expected = sampler
                .distribution(row.clone(), &actual_history, &[])?
                .canonical()
                .sample(&mut rng);
            states[r] = rng;
            if let Some(c) = candidate {
                ensure!(
                    c.id == expected && c.after == rng,
                    "head draw mismatch k={k} row={r}"
                );
                checked += 1;
            } else {
                let retry = fallback
                    .distribution(r, &sampler, &actual_history, &[])?
                    .canonical()
                    .sample(&mut retry_rng);
                ensure!(
                    retry == expected && retry_rng == rng,
                    "head fallback k={k} row={r}"
                );
            }
        }
        Ok(checked)
    }

    #[cfg(test)]
    pub(crate) fn has_dflash2_preview(&self) -> bool {
        self.draft
            .as_ref()
            .and_then(|d| d.block.as_ref())
            .is_some_and(|b| b.preview.is_some())
    }
    #[cfg(test)]
    pub(crate) fn pending_dflash2_tree(&self) -> Option<DraftTree> {
        Some(
            self.draft
                .as_ref()?
                .block
                .as_ref()?
                .tree
                .as_ref()?
                .tree
                .group(0, 16)
                .unwrap()
                .0,
        )
    }
    #[cfg(test)]
    pub(crate) fn pending_dflash2_proposals(&self) -> &[u32] {
        &self
            .draft
            .as_ref()
            .unwrap()
            .block
            .as_ref()
            .unwrap()
            .proposals
    }

    pub fn configure_dflash2(&mut self, path: Option<&Path>, width: usize) -> Result<()> {
        if path.is_some() {
            ensure!(
                (1..=15).contains(&width),
                "LFM3 DFlash2 needs 1 to 15 proposals"
            );
        }
        self.reset();
        match path {
            None => self.draft = None,
            Some(path) => {
                if self.draft.as_ref().is_none_or(|d| d.path != path) {
                    self.draft = None;
                    self.enable_dflash2(path)?;
                }
                self.draft.as_mut().context("missing LFM3 DFlash2")?.width = width;
            }
        }
        Ok(())
    }

    pub fn enable_dflash2(&mut self, path: &Path) -> Result<()> {
        ensure!(
            !self.supports_images() && !self.supports_audio() && self.language.position() == 0,
            "LFM3 DFlash2 needs a fresh text target"
        );
        self.draft = Some(Box::new(Draft::load(path, &self.language)?));
        Ok(())
    }

    pub fn dflash2_active(&self) -> bool {
        self.draft.is_some()
    }

    /// Opt-in after prefill. The request width is a ceiling, never a minimum.
    pub fn begin_adaptive_dflash2(&mut self) -> Result<bool> {
        if !self.language.adaptive_draw_available()
            || !self.draft.as_ref().is_some_and(|d| {
                d.width >= 3
                    && d.shortlist.is_some()
                    && d.block.is_none()
                    && d.offset == self.language.position()
                    && d.offset > 0
                    && d.blocks == 0
            })
            || std::env::var("MLXL3_LFM3_VERIFY_MB").as_deref() != Ok("q5e4")
            || matches!(std::env::var("MLXL3_LFM3_AHEAD").as_deref(), Ok("1" | "2"))
            || !self.enable_certified_head()?
        {
            return Ok(false);
        }
        let draft = self.draft.as_mut().context("missing adaptive draft")?;
        draft.adaptive = Some(Adaptive {
            selected: 3,
            short: std::env::var("MLXL3_LFM3_ADAPTIVE").as_deref() == Ok("short"),
            ..Default::default()
        });
        Ok(true)
    }

    #[cfg(test)]
    pub(crate) fn df13_force_budget(&mut self, wide: bool, pause: u8) {
        let a = self.draft.as_mut().unwrap().adaptive.as_mut().unwrap();
        a.budget = super::DraftBudget {
            wide,
            pause,
            ..Default::default()
        };
    }

    pub fn adaptive_dflash2_draw(
        &mut self,
        token: u32,
        sampler: &Sampler,
        history: &History,
        check: bool,
        random: &mut u64,
    ) -> Result<Option<crate::lfm2::CertifiedStep>> {
        let result = (|| {
            let d = self.draft.as_mut().context("missing adaptive draft")?;
            if !d.wants_ar(&mut self.language, token)? {
                return Ok(None);
            }
            let mut taps = Vec::with_capacity(5);
            let step =
                self.draw_with_capture(token, sampler, history, check, random, Some(&mut taps))?;
            let d = self.draft.as_mut().context("missing adaptive draft")?;
            let a = d.adaptive.as_mut().context("missing adaptive budget")?;
            ensure!(
                taps.len() == 5 && a.captures.len() < usize::from(super::DraftBudget::MAX_PAUSE),
                "AR capture overflow"
            );
            a.captures.push(taps);
            d.profile.drafted_widths[0] += 1;
            Ok(Some(step))
        })();
        if result.is_err() {
            self.reset();
        }
        result
    }

    pub fn dflash2_profile(&self) -> Option<(bool, crate::runtime_stats::FlashDraftProfile)> {
        self.draft
            .as_ref()
            .map(|d| (d.shortlist.is_some(), d.profile))
    }

    pub fn decode_dflash2(&mut self, token: u32, remaining: usize) -> Result<Array> {
        self.decode_dflash2_with(token, remaining, None)
    }

    pub fn decode_dflash2_with(
        &mut self,
        token: u32,
        remaining: usize,
        draw: Option<(&Sampler, &History, bool)>,
    ) -> Result<Array> {
        let result = self
            .draft
            .as_mut()
            .context("missing LFM3 DFlash2 draft")?
            .advance(&mut self.language, token, remaining, draw, None);
        if result.is_err() {
            self.reset();
        }
        result
    }

    pub fn decode_dflash2_stream(
        &mut self,
        token: u32,
        remaining: usize,
        sampler: &Sampler,
        history: &History,
        screen: bool,
        rng: u64,
    ) -> Result<Array> {
        let result = self
            .draft
            .as_mut()
            .context("missing LFM3 DFlash2 draft")?
            .advance(
                &mut self.language,
                token,
                remaining,
                Some((sampler, history, screen)),
                Some(rng),
            );
        if result.is_err() {
            self.reset();
        }
        let row = result?;
        if let Some(draft) = &mut self.draft
            && let Err(e) = draft.prime(&mut self.language, remaining, sampler, history, rng)
        {
            self.reset();
            return Err(e);
        }
        Ok(row)
    }

    pub fn dflash2_pick(
        &self,
        sampler: &Sampler,
        history: &History,
        random: &mut u64,
    ) -> Result<Option<u32>> {
        let Some(block) = self.draft.as_ref().and_then(|d| d.block.as_ref()) else {
            return Ok(None);
        };
        let row = block.used as usize - 1;
        if sampler.is_greedy() && block.draws.is_none() {
            return Ok(block
                .greedy
                .get(row)
                .map(|p| p.0)
                .filter(|&id| id < VOCAB as u32));
        }
        if let Some(c) = block
            .draws
            .as_ref()
            .and_then(|d| d.get(row, sampler, history, *random))
        {
            *random = c.after;
            return Ok(Some(c.id));
        }
        if let Some(c) = block.candidates.get(row)
            && let Some(law) = c.row.cached_distribution(sampler, history)?
        {
            return Ok(Some(law.sample(random)));
        }
        Ok(None)
    }

    pub fn finish_dflash2(&mut self) -> Result<Option<(usize, usize, usize, f64)>> {
        let Some(d) = &mut self.draft else {
            return Ok(None);
        };
        if let Err(e) = d
            .commit(&mut self.language)
            .and_then(|_| d.flush_captures(self.language.position()))
        {
            self.reset();
            return Err(e);
        }
        Ok(Some((
            d.proposed,
            d.accepted,
            d.blocks,
            d.profile.draft_seconds + d.profile.verification_seconds,
        )))
    }
}

#[cfg(test)]
pub(crate) fn measure_draft_head(target: &Lfm2) -> Result<()> {
    let dir = std::env::var("MLXL3_LFM3_DFLASH2")?;
    let draft = Draft::load(Path::new(&dir), target)?;
    ensure!(draft.shortlist.is_some());
    let tokens = (1000..1015).collect::<Vec<u32>>();
    let x = target.embed_tokens(&tokens)?.reshape(&[15, H])?;
    x.eval()?;
    for rows in [3, 7, 12, 13, 14, 15] {
        let x = x.slice(0, 0, rows)?;
        let mut ms = vec![];
        for cycle in 0..12 {
            let start = Instant::now();
            let out = draft.head.apply(&x)?;
            out.eval()?;
            if cycle >= 2 {
                ms.push(start.elapsed().as_secs_f64() * 1000.);
            }
            ensure!(out.shape() == [rows, 49408]);
        }
        ms.sort_by(f64::total_cmp);
        eprintln!(
            "V8 draft head rows={rows} median_ms={:.3}",
            (ms[4] + ms[5]) * 0.5
        );
    }
    Ok(())
}

#[test]
#[ignore = "physical Apple GPU: tree sampling vs full CPU distributions"]
fn lfm3_dflash_device_draws() -> Result<()> {
    let group = DraftTree {
        tokens: vec![8, 11, 8, 11],
        parents: vec![0, 0, 0, 1],
        depths: vec![0, 1, 1, 2],
    };
    let history = History::from_tokens(&[
        8, 1, 3, 7, 9, 10, 5, 7, 9, 4, 91, 5, 12, 16, 5, 11, 8, 2, 4, 5, 6, 9, 13, 8,
    ]);
    let mut data = vec![-80f32; 4 * VOCAB as usize];
    for (r, row) in data
        .as_chunks_mut::<{ VOCAB as usize }>()
        .0
        .iter_mut()
        .enumerate()
    {
        for i in 0..400 {
            row[(i * 197 + 11) % VOCAB as usize] = -(i as f32) * (0.01 + r as f32 * 0.003);
        }
    }
    let logits = Array::from_f32(&data, &[4, VOCAB])?.astype(Dtype::Float16)?;
    let reference = crate::sampling::log_prob_rows(&logits)?;
    let mut used = 0;
    for s in [
        Sampler::new(0.7, 50, 1., 1.1, 0.)?,
        Sampler::new(1.1, 200, 0.87, 1.05, 0.3)?.with_filters(0.06, 0.12)?,
        Sampler::new(0., 1, 1., 1.2, 0.)?,
    ] {
        for seed in [411, 79, 123456789, 0x00de_adbe_ef42, u64::MAX] {
            let d =
                TreeDraws::new(&logits, &group, &s, &history, seed, None)?.context("no draws")?;
            let mut rngs = [seed; 4];
            for r in 0..4 {
                let mut h = history.clone();
                for &id in &d.paths[r] {
                    h.push(id);
                }
                let mut state = rngs[group.parents[r]];
                let actual = d.get(r, &s, &h, state);
                ensure!(d.get(r, &s, &h, state ^ 1).is_none());
                h.push(999);
                ensure!(d.get(r, &s, &h, state).is_none());
                let id = s
                    .distribution(reference[r].clone(), &history, &d.paths[r])?
                    .canonical()
                    .sample(&mut state);
                rngs[r] = state;
                if let Some(c) = actual {
                    ensure!(id == c.id && state == c.after);
                    used += 1;
                }
            }
        }
    }
    eprintln!("GPU draws {used}/60");
    ensure!(used >= 48);
    // At k=2 the boundary token may appear on either side of ID 64
    // in canonical order. Only the central draw is independent of it.
    for row in data.as_chunks_mut::<{ VOCAB as usize }>().0.iter_mut() {
        row.fill(-80.);
        row[64] = 0.;
        row[0] = -2.;
        row[128] = -2.;
        for i in 3..64 {
            row[i * 64] = -(i as f32);
        }
    }
    let ties = Array::from_f32(&data, &[4, VOCAB])?.astype(Dtype::Float16)?;
    let two = Sampler::new(1., 2, 1., 1., 0.)?;
    for (seed, expected) in [(0x0001_2345_6789, 64), (411, u32::MAX)] {
        let draws = TreeDraws::new(&ties, &group, &two, &history, seed, None)?
            .context("missing tie draw")?;
        ensure!(draws.rows[0].id == expected, "incorrect top-k tie handling");
    }
    let s = Sampler::new(1., 50, 1., 1., 0.)?;
    let flat = Array::zeros_dtype(&[4, VOCAB], Dtype::Float16)?;
    ensure!(
        TreeDraws::new(&flat, &group, &s, &history, 411, None)?
            .unwrap()
            .rows
            .iter()
            .all(|c| c.id == u32::MAX)
    );
    ensure!(
        TreeDraws::new(
            &logits,
            &group,
            &Sampler::new(1., 0, 1., 1., 0.)?,
            &history,
            411,
            None
        )?
        .is_none()
    );
    Ok(())
}

#[test]
#[ignore = "physical Apple GPU"]
fn lfm3_dflash_conv_parity() -> Result<()> {
    let data = |n: i32, d: i32| -> Result<Array> {
        let values = (0..n * d)
            .map(|i| ((i * 137 + 87) % 1009 - 504) as f32 / 317.)
            .collect::<Vec<_>>();
        Array::from_f32(&values, &[n, d])?.astype(Dtype::Float16)
    };
    let conv = Conv {
        base: data(4, H)?.reshape(&[2, 2, H])?,
        projection: Linear::pack(&data(512, H)?)?,
    };
    for n in 1..=16 {
        let x = data(n, H)?;
        let c = data(n, 512)?;
        for s in 0..=1 {
            let want = conv.reference(&x, &c, s)?.to_f16_bits()?;
            let got = conv.apply(&x, &c, s)?.to_f16_bits()?;
            ensure!(
                want.len() == (n * H) as usize && got == want,
                "draft conv {n}/{s}"
            );
        }
    }
    Ok(())
}

#[test]
#[ignore = "physical Apple GPU"]
fn lfm3_dflash_mass_changes_frontier() -> Result<()> {
    let mut scores = vec![-20.; 32];
    for row in scores.chunks_mut(16) {
        row[0] = 2.;
        row[1] = 0.;
    }
    let ids = Array::from_u32(&(0..32).collect::<Vec<_>>(), &[2, 16])?;
    let unary = Array::from_f32(&scores, &[2, 16])?.astype(Dtype::BFloat16)?;
    let edges = Array::zeros_dtype(&[2, 16, 16], Dtype::Float32)?;
    for (tail, expected) in [(-40., (16, 1)), (-21., (16, 1))] {
        let mut logits = vec![tail; 2 * 49152];
        logits[..16].copy_from_slice(&scores[..16]);
        logits[49152..49168].copy_from_slice(&scores[16..]);
        let tree = gpu_tree(
            42,
            &Array::from_f32(&logits, &[2, 49152])?,
            &ids,
            &unary,
            &edges,
            None,
        )?;
        assert_eq!(tree.nodes, [(42, 0), (0, 0), expected]);
    }
    // At depth two the best child has less mass than the root's runner-up
    // when the same 16 candidates are followed by 49,136 near misses.
    scores[18..].fill(-4.);
    let unary = Array::from_f32(&scores, &[2, 16])?.astype(Dtype::BFloat16)?;
    for (tail, expected) in [(-40., (16, 1)), (-5., (1, 0))] {
        let mut logits = vec![-40.; 2 * 49152];
        logits[..16].copy_from_slice(&scores[..16]);
        logits[49152..49168].copy_from_slice(&scores[16..]);
        logits[49168..].fill(tail);
        let tree = gpu_tree(
            42,
            &Array::from_f32(&logits, &[2, 49152])?,
            &ids,
            &unary,
            &edges,
            None,
        )?;
        assert_eq!(tree.nodes, [(42, 0), (0, 0), expected]);
    }
    Ok(())
}

#[test]
#[ignore = "physical Apple GPU: BF16 selector, ties, shard boundaries and mass"]
fn lfm3_v6_fused_selector() -> Result<()> {
    let table = Array::zeros_dtype(&[128000, 256], Dtype::BFloat16)?;
    let selector = DraftSelector {
        predecessor: &table,
        successor: &table,
        vocabulary: VOCAB,
        edge: 1.,
    };
    let ids = Array::from_u32(&(0..49152).map(|i| i * 2 + 1).collect::<Vec<_>>(), &[49152])?;
    for n in [1, 3, 15] {
        let mut raw = vec![0f32; n * 49152];
        for (r, row) in raw.as_chunks_mut::<49152>().0.iter_mut().enumerate() {
            for (i, x) in row.iter_mut().enumerate() {
                *x = match r % 4 {
                    0 => 4.,
                    1 if i % 6144 == 0 || i % 6144 == 6143 => 120.,
                    1 => -120.,
                    2 => ((i * 73 + r) % 127) as f32 * 0.125,
                    _ => ((i * 13) % 97) as f32 * 0.0625 - (i / 6144) as f32 * 8.,
                };
            }
        }
        let logits = Array::from_f32(&raw, &[n as i32, 49152])?;
        let hidden = Array::zeros_dtype(&[n as i32 + 1, 256], Dtype::Float16)?;
        let build = |fuse| selector.lattice(&logits, &hidden, 1, Some(&ids), None, fuse);
        let old = build(false)?;
        let new = build(true)?;
        let got = new.ids.to_u32()?;
        let masses = new.mass.as_ref().context("missing mass")?.to_f32()?;
        ensure!(
            old.mass.is_none()
                && got == old.ids.to_u32()?
                && got.len() == 16 * n
                && masses.len() == n
        );
        let order = |l: &crate::dflash::DraftLattice| {
            ranked_tree_buffer(&logits, &l.ids, &l.unary, &l.edges, false, l.mass.as_ref())?
                .to_u32()
        };
        ensure!(order(&new)? == order(&old)?);
        for (r, row) in raw.as_chunks::<49152>().0.iter().enumerate() {
            let mut idx: Vec<usize> = (0..49152).collect();
            idx.sort_by(|&a, &b| row[b].total_cmp(&row[a]).then(a.cmp(&b)));
            for (rank, &i) in idx[..16].iter().enumerate() {
                ensure!(got[r * 16 + rank] == (2 * i + 1) as u32);
            }
            let prob = |x: f32| (f64::from(x) - f64::from(row[idx[0]])).exp();
            let mass = (idx[..16].iter().map(|&i| prob(row[i])).sum::<f64>()
                / row.iter().map(|&x| prob(x)).sum::<f64>())
            .ln();
            ensure!(
                (f64::from(masses[r]) - mass).abs() <= 0.0001,
                "mass row {r}: {} vs {mass}",
                masses[r]
            );
        }
        eprintln!("V6 MASS {n} rows: IDs, tree, CPU f64 OK");
    }
    Ok(())
}

#[test]
#[ignore = "physical Apple GPU: DF22 root vs high-confidence descendant"]
fn df22_root_priority() -> Result<()> {
    let mut scores = vec![-32f32; 48];
    scores[0] = 0.;
    scores[1] = -0.2;
    scores[2] = -0.4;
    scores[16] = 0.;
    scores[32] = 0.;
    let logits = Array::zeros_dtype(&[3, 49152], Dtype::Float16)?;
    let ids = Array::from_u32(&(0..48).collect::<Vec<_>>(), &[3, 16])?;
    let unary = Array::from_f32(&scores, &[3, 16])?.astype(Dtype::BFloat16)?;
    let edges = Array::zeros_dtype(&[3, 16, 16], Dtype::Float32)?;
    let mass = Array::zeros_dtype(&[3], Dtype::Float32)?;
    let tree = gpu_tree(99, &logits, &ids, &unary, &edges, Some(&mass))?;
    // exp(-0.2) > 0.75 > exp(-0.4): exactly one sibling beats
    // the first child. Without the discount the best chain wins.
    let root = std::env::var("MLXL3_LFM3_TREE_RANK").as_deref() == Ok("root3");
    let expected = if root {
        [(99, 0), (0, 0), (1, 0), (16, 1)]
    } else {
        [(99, 0), (0, 0), (16, 1), (32, 2)]
    };
    assert_eq!(tree.nodes, expected);
    ensure!(tree.group(0, 4)?.0.is_valid());
    Ok(())
}

#[test]
#[ignore = "physical Apple GPU: cost-aware draft scheduling"]
fn lfm3_dflash_cost_rank() -> Result<()> {
    // At depth zero the first two tokens are close. Only the second
    // predicts a high-confidence successor. Two slots remain after it.
    let mut scores = vec![0f32; 3 * 16];
    scores[..16].fill(-20.);
    scores[0] = 0.1;
    scores[1] = 0.;
    let mut raw = vec![-40f32; 3 * 49152];
    for (row, values) in raw.chunks_mut(49152).zip(scores.chunks(16)) {
        row[..16].copy_from_slice(values);
    }
    let mut e = vec![0f32; 3 * 16 * 16];
    e[(16 + 1) * 16 + 3] = 12.;
    let logits = Array::from_f32(&raw, &[3, 49152])?;
    let ids = Array::from_u32(&(0..48).collect::<Vec<_>>(), &[3, 16])?;
    let unary = Array::from_f32(&scores, &[3, 16])?.astype(Dtype::BFloat16)?;
    let edges = Array::from_f32(&e, &[3, 16, 16])?;
    let build = |cost| {
        let out = ranked_tree_buffer(&logits, &ids, &unary, &edges, cost, None)?;
        parse_tree(99, &out.to_u32()?, 3)
    };
    assert_eq!(build(false)?.nodes[1], (0, 0));
    let ranked = build(true)?;
    assert_eq!(ranked.nodes[1], (1, 0));
    assert!(ranked.nodes.contains(&(19, 1)));
    assert_eq!(ranked.group(0, 4)?.0.rows(), 4);
    Ok(())
}

#[test]
fn lfm3_dflash_ranked_subtrees_keep_priority_and_parents() -> Result<()> {
    let ranked = RankedTree {
        nodes: vec![(11, 0), (12, 0), (13, 1), (14, 0), (15, 2), (16, 3)],
        groups: vec![],
    };
    let (a, order) = ranked.group(0, 4)?;
    assert_eq!(order, [0, 1, 3, 2]);
    assert_eq!(a.parents, [0, 0, 0, 1]);
    assert_eq!(a.tokens, [11, 12, 14, 13]);
    assert_eq!(ranked.group(1, 4)?.1, [1, 2, 4]);
    assert_eq!(ranked.group(3, 4)?.1, [3, 5]);
    assert_eq!(ranked.group(5, 4)?.1, [5]);
    assert!(ranked.group(6, 4).is_err() && ranked.group(0, 0).is_err());
    Ok(())
}

#[test]
fn lfm3_dflash_rejects_wrong_drafter() {
    assert!(validate(&serde_json::json!({"model_type":"lfm3"})).is_err());
    assert!(
        validate(&serde_json::json!({"model_type":"lfm3_dflash2_draft",
        "target_model":"LiquidAI/LFM3-VL-2B"}))
        .is_err()
    );
}
