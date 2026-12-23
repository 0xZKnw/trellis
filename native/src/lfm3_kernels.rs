//! Metal fusions for LFM3's shared text backbone (standalone and VL).
use crate::{
    array::{self, Array, Dtype},
    lfm3,
};
use anyhow::{Context, Result, ensure};

#[cfg(test)]
static CONV_DISPATCHES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
#[cfg(test)]
static GATE_DISPATCHES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub(crate) fn short_conv_step(
    bcx: &Array,
    state: &Array,
    weight: &Array,
) -> Result<(Array, Array)> {
    let shape = bcx.shape();
    ensure!(
        shape.len() == 3 && shape[0] == 1 && shape[1] == 1 && shape[2] % 3 == 0,
        "invalid LFM3 convolution input"
    );
    let dim = shape[2] / 3;
    let [input, state_values] =
        lfm3::short_conv_sizes(dim).context("LFM3 convolution size overflow")?;
    ensure!(
        shape[2] == input
            && state.shape() == [1, 6, dim]
            && weight.shape() == [dim, 7, 1]
            && [bcx, state, weight]
                .iter()
                .all(|x| x.dtype() == Dtype::Float16),
        "invalid LFM3 convolution layout or dtype"
    );
    #[cfg(test)]
    CONV_DISPATCHES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut outputs = array::metal_kernel(
        &format!("mlxl3_lfm3_conv_step7_{dim}_v2"),
        &["bcx", "state", "weight"],
        &["y", "next_state"],
        &format!("constant uint DIM = {dim}u; constant uint STATE_VALUES = {state_values}u;"),
        include_str!("../shaders/lfm3_short_conv.metal"),
        &[bcx, state, weight],
        &[vec![1, 1, dim], vec![1, 6, dim]],
        &[Dtype::Float16, Dtype::Float16],
        [dim, 1, 1],
        [dim.min(256), 1, 1],
    )?;
    let next_state = outputs.remove(1);
    Ok((outputs.remove(0), next_state))
}

pub(crate) fn attention_gate(attention: &Array, gate: &Array) -> Result<Array> {
    let shape = attention.shape();
    ensure!(
        shape.len() == 4 && shape[0] == 1,
        "invalid LFM3 attention rank or batch"
    );
    let (heads, time, dim) = (shape[1], shape[2], shape[3]);
    let [gate_values, elements] =
        lfm3::attention_gate_sizes(time, heads, dim).context("LFM3 attention size overflow")?;
    let hidden = heads
        .checked_mul(dim)
        .context("LFM3 attention width overflow")?;
    ensure!(
        gate.shape() == [1, time, heads]
            && attention.dtype() == Dtype::Float16
            && gate.dtype() == Dtype::Float16,
        "invalid LFM3 attention gate layout or dtype"
    );
    #[cfg(test)]
    GATE_DISPATCHES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    Ok(array::metal_kernel(
        &format!("mlxl3_lfm3_gate_{time}_{heads}_{dim}_v1"),
        &["attention", "gate"], &["y"],
        &format!("constant uint TIME = {time}u; constant uint HEADS = {heads}u; constant uint HEAD_DIM = {dim}u; constant uint GATE_VALUES = {gate_values}u;"),
        include_str!("../shaders/lfm3_attention_gate.metal"), &[attention, gate],
        &[vec![1, time, hidden]], &[Dtype::Float16], [elements, 1, 1], [elements.min(256), 1, 1],
    )?.remove(0))
}

pub(crate) fn tree_gate(x: &Array, weight: &Array, attention: &Array) -> Result<Array> {
    let rows = *x.shape().get(1).context("missing gate rows")?;
    ensure!(
        (1..=16).contains(&rows)
            && x.shape() == [1, rows, 2048]
            && weight.shape() == [16, 2048]
            && attention.shape() == [1, 16, rows, 128]
            && [x, weight, attention]
                .iter()
                .all(|v| v.dtype() == Dtype::Float16)
    );
    Ok(array::metal_kernel(
        "lfm3_verify_gate_m5_v1",
        &["x", "weight", "attention"],
        &["y"],
        "",
        include_str!("../shaders/lfm3_tree_gate.metal"),
        &[x, weight, attention],
        &[vec![1, rows, 2048]],
        &[Dtype::Float16],
        [1024, rows, 1],
        [256, 1, 1],
    )?
    .remove(0))
}

pub(crate) fn tree_rope(q: &Array, k: &Array, cos: &Array, sin: &Array) -> Result<(Array, Array)> {
    let rows = *q.shape().get(1).context("missing rotary rows")?;
    ensure!(
        (1..=16).contains(&rows)
            && q.shape() == [1, rows, 16, 128]
            && k.shape() == [1, rows, 4, 128]
            && q.dtype() == Dtype::Float16
            && k.dtype() == Dtype::Float16
            && [cos, sin]
                .iter()
                .all(|a| a.shape() == [1, 1, rows, 64] && a.dtype() == Dtype::Float32)
    );
    let mut out = array::metal_kernel(
        "lfm3_verify_rope_m5_v1",
        &["q", "k", "cosines", "sines"],
        &["queries", "keys"],
        "",
        include_str!("../shaders/lfm3_tree_rope.metal"),
        &[q, k, cos, sin],
        &[vec![1, 16, rows, 128], vec![1, 4, rows, 128]],
        &[Dtype::Float16; 2],
        [64, 20, rows],
        [64, 1, 1],
    )?;
    Ok((out.remove(0), out.remove(0)))
}

#[cfg(test)]
pub(crate) static PREFETCH_CALLS: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

pub(crate) fn tree_attention(
    q: &Array,
    keys: &Array,
    values: &Array,
    paths: &Array,
    window: i32,
    prior: i32,
    weights: Option<&Array>,
) -> Result<Array> {
    let rows = *q.shape().get(2).context("missing query length")?;
    let total = *keys.shape().get(2).context("missing key length")?;
    ensure!(
        (1..=16).contains(&rows)
            && (rows..=32768).contains(&total)
            && window > 0
            && q.shape() == [1, 16, rows, 128]
            && keys.shape() == [1, 4, total, 128]
            && values.shape() == keys.shape()
            && paths.shape() == [rows]
            && paths.dtype() == Dtype::UInt32
            && [q, keys, values]
                .iter()
                .all(|a| a.dtype() == Dtype::Float16),
        "invalid tree attention"
    );
    ensure!((0..=16).contains(&prior) && total >= prior + rows);
    if let Some(words) = weights {
        ensure!(words.dtype() == Dtype::UInt32 && words.shape().len() == 1);
        let extra = lfm3::prefetch_groups(rows, words.shape()[0]);
        if extra > 0 {
            #[cfg(test)]
            PREFETCH_CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return Ok(array::metal_kernel(
                &format!("lfm3_tree_attention_pf_w{window}_p{prior}_g{extra}"),
                &["q", "keys", "vals", "paths", "weights"],
                &["out", "sink"],
                &format!(
                    "#define WINDOW {window}u\n#define PRIOR {prior}u\n#define PF_GROUPS {extra}u\n"
                ),
                include_str!("../shaders/lfm3_tree_attention.metal"),
                &[q, keys, values, paths, words],
                &[q.shape().to_vec(), vec![rows * extra * 32]],
                &[Dtype::Float16, Dtype::UInt32],
                [(16 + extra) * 1024, rows, 1],
                [1024, 1, 1],
            )?
            .remove(0));
        }
    }
    Ok(array::metal_kernel(
        &format!("lfm3_tree_attention_v4_w{window}_p{prior}"),
        &["q", "keys", "vals", "paths"],
        &["out"],
        &format!("#define WINDOW {window}u\n#define PRIOR {prior}u\n"),
        include_str!("../shaders/lfm3_tree_attention.metal"),
        &[q, keys, values, paths],
        &[q.shape().to_vec()],
        &[Dtype::Float16],
        [16 * 1024, rows, 1],
        [1024, 1, 1],
    )?
    .remove(0))
}

#[cfg(test)]
#[path = "lfm3_kernels_tests.rs"]
mod tests;
