//! Depth-one verification. Share fixed weights across the confirmed input and
//! the proposed input. Keep the two causal trajectories separate at each layer.
use super::*;

type Rows = [Array; 2];
pub(super) type Readout = (Vec<f32>, bool, Array);

fn join([a, b]: &Rows) -> Result<Array> {
    Array::concatenate(&[a, b], 0)
}

fn split(x: &Array) -> Result<Rows> {
    Ok([x.slice(0, 0, 1)?, x.slice(0, 1, 2)?])
}

fn two(mut f: impl FnMut(usize) -> Result<Array>) -> Result<Rows> {
    Ok([f(0)?, f(1)?])
}

fn write_pair(
    w: &Weights,
    p: &str,
    [a, b]: [Residual; 2],
    update: &Rows,
    routed: Option<&Rows>,
) -> Result<[Residual; 2]> {
    Ok([
        a.write(w, p, &update[0], routed.map(|x| &x[0]))?,
        b.write(w, p, &update[1], routed.map(|x| &x[1]))?,
    ])
}

impl Weights {
    fn pair(&self, key: &str, x: &Array) -> Result<Array> {
        self.window
            .get(key)
            .with_context(|| format!("missing paired projection {key}"))?
            .forward(x)
    }

    fn pair_ffn(&self, p: &str, x: &Rows) -> Result<Rows> {
        let h = self.pair(&format!("{p}.w1"), &join(x)?)?;
        split(&self.pair(&format!("{p}.w2"), &relu2(&h, false)?)?)
    }
}

impl Mixer {
    fn pair_attention(
        &mut self,
        w: &Weights,
        p: &str,
        x: &Rows,
        gdp: bool,
    ) -> Result<(Rows, Self)> {
        let both = join(x)?;
        let project = |key| split(&w.pair(&format!("{p}.w{key}"), &both)?);
        let [q0, q1] = project("q")?;
        let [k0, k1] = project("k")?;
        let [v0, v1] = project("v")?;
        let (y, tail) = if gdp {
            let [g0, g1] = project("o_gate")?;
            let a = self.gdp_row(w, p, &x[0], [q0, k0, v0, g0], false)?;
            let mut next = self.snapshot()?;
            let b = next.gdp_row(w, p, &x[1], [q1, k1, v1, g1], false)?;
            ([a, b], next)
        } else {
            let row = |m: &mut Self, q: Array, k: Array, v: Array| {
                m.mqa_row(
                    q.reshape(&[16, 256])?,
                    k.astype(Dtype::Float16)?,
                    v.astype(Dtype::Float16)?,
                )
            };
            let a = row(self, q0, k0, v0)?;
            let mut next = self.snapshot()?;
            let b = row(&mut next, q1, k1, v1)?;
            ([a, b], next)
        };
        Ok((split(&w.pair(&format!("{p}.wo"), &join(&y)?)?)?, tail))
    }
}

fn moe(
    w: &Weights,
    p: &str,
    cache: &mut Cache,
    shared: &Rows,
    shortcut: Rows,
    scores: Rows,
) -> Result<(Rows, grouped::Pending)> {
    let latent = w.pair(&format!("{p}.routed_expert_down_proj"), &join(&shortcut)?)?;
    Array::async_eval_all(&[&shared[0], &shared[1], &latent])?;
    let bias = w.router_bias.get(p).context("missing router bias")?;
    let (a, wa) = route(&scores[0].to_f32()?, bias)?;
    let (b, wb) = route(&scores[1].to_f32()?, bias)?;
    cache.early_submissions += 1;
    let ([first, second], pending) = cache.window(w, p, &latent, a, b)?;
    let norm = w.tensor(&format!("{p}.routed_expert_norm.weight"))?;
    let mix = |weights: &[f32], outputs: &Array| {
        Array::from_f32(weights, &[1, TOP as i32])?
            .matmul(outputs)?
            .rms_norm(norm, 1e-5)
    };
    let mixed = join(&[mix(&wa, &first)?, mix(&wb, &second)?])?;
    let routed = split(&w.pair(&format!("{p}.routed_expert_up_proj"), &mixed)?)?;
    Ok((routed, pending))
}

pub(super) struct Window {
    pub(super) first: Readout,
    pub(super) bonus: Option<Readout>,
    pub(super) winner: usize,
    pub(super) bonus_id: Option<usize>,
    pub(super) reduced: bool,
}

// Use integer ordering to preserve signed zero ties and subnormals under
// Metal fast math. No invalid value can be hidden behind a block winner.
fn block_winners(output: &Array) -> Result<[Option<usize>; 2]> {
    winners::<2>(output)
}

pub(super) fn winners<const N: usize>(output: &Array) -> Result<[Option<usize>; N]> {
    ensure!(
        matches!(N, 2 | 3) && output.shape() == [N as i32, 262144] && output.dtype() == Float32,
        "invalid reduction input"
    );
    let bits = output.view(Dtype::UInt32)?;
    let result = array::metal_kernel(
        "nemo_verify_blocks",
        &["bits"],
        &["out"],
        "",
        r#"
        uint block = thread_position_in_grid.x / 32u;
        uint lane = thread_index_in_simdgroup;
        uint maxkey = 0u, best = 0u;
        for (uint j = lane; j < 512u; j += 32u) {
            uint x = bits[block*512u+j];
            uint mag = x & 0x7fffffffu;
            uint key = mag >= 0x7f800000u ? 0xffffffffu :
                (x >> 31u ? 0x80000000u-mag : 0x80000000u+mag);
            if (key > maxkey) { maxkey = key; best = j; }
        }
        uint win = simd_max(maxkey);
        uint idx = simd_min(win == maxkey ? best : 512u);
        if (lane == 0u) {
            out[2u*block] = win;
            out[2u*block+1u] = (block%512u)*512u+idx;
        }
        "#,
        &[&bits],
        &[vec![N as i32, 1024]],
        &[Dtype::UInt32],
        [N as i32 * 16384, 1, 1],
        [256, 1, 1],
    )?
    .remove(0)
    .to_u32()?;
    ensure!(result.len() == N * 1024, "incomplete block reduction");
    Ok(std::array::from_fn(|i| {
        hybrid::reduced(&result[i * 1024..(i + 1) * 1024])
    }))
}

#[test]
#[ignore = "physical Apple GPU"]
fn reduction_edges() -> Result<()> {
    let mut x = vec![-f32::MAX; 524288];
    for (i, j, a, b) in [
        (0, 262143, -0.0, 0.0),
        (31, 32, 1., 1.),
        (511, 512, 3., 3.),
        (1024, 262143, 0., f32::from_bits(1)),
        (0, 262143, -f32::from_bits(1), -0.),
        (512, 513, f32::INFINITY, 1.),
        (262143, 0, f32::NAN, 1.),
        (31, 32, 1., f32::NEG_INFINITY),
    ] {
        x.fill(-f32::MAX);
        x[i] = a;
        x[j] = b;
        x[524287 - i] = a;
        x[524287 - j] = b;
        let expected = [greedy(&x[..262144]).ok(), greedy(&x[262144..]).ok()];
        assert_eq!(
            block_winners(&Array::from_f32(&x, &[2, 262144])?)?,
            expected
        );
    }
    x.fill(0.);
    x[262144] = f32::NAN;
    assert_eq!(
        block_winners(&Array::from_f32(&x, &[2, 262144])?)?,
        [Some(0), None]
    );
    assert!(block_winners(&Array::from_f32(&x, &[1, 524288])?).is_err());
    x.resize(3 * 262144, -1.);
    x[2 * 262144 + 511] = 1.;
    x[3 * 262144 - 1] = 1.;
    assert_eq!(
        winners::<3>(&Array::from_f32(&x, &[3, 262144])?)?,
        [Some(0), None, Some(511)]
    );
    x[3 * 262144 - 1] = f32::NEG_INFINITY;
    assert_eq!(
        winners::<3>(&Array::from_f32(&x, &[3, 262144])?)?,
        [Some(0), None, None]
    );
    Ok(())
}

struct Pair {
    streams: Rows,
    staged: Tails,
}

pub(super) struct Tails(Vec<(usize, Mixer, Option<grouped::Pending>)>);

impl Tails {
    pub(super) fn commit(self, mixers: &mut [Mixer], limit: u64) -> Result<()> {
        for (i, mut tail, pending) in self.0 {
            std::mem::swap(&mut tail.cache, &mut mixers[i].cache);
            if let Some(pending) = pending {
                tail.cache.commit(pending, limit)?;
            }
            mixers[i] = tail;
        }
        Ok(())
    }
}

fn body(w: &Weights, mixers: &mut [Mixer], tokens: [usize; 2]) -> Result<Pair> {
    let mut rows = two(|i| w.embedding(tokens[i])?.broadcast_to(&[3, 3072]))?.map(Residual::new);
    let mut staged = Vec::new();
    for (i, symbol) in PATTERN.bytes().take(PATTERN.len() - 1).enumerate() {
        if symbol == b'E' {
            continue;
        }
        let p = format!("layers.{i}");
        let ffn = format!("{p}.ffn");
        if symbol == b'-' {
            let x = two(|r| rows[r].input(w, &ffn))?;
            let y = w.pair_ffn(&format!("{ffn}.ffn"), &x)?;
            rows = write_pair(w, &ffn, rows, &y, None)?;
            continue;
        }
        let shortcut = if PATTERN.as_bytes()[i + 1] == b'E' {
            let x = two(|r| match rows[r].shortcut.take() {
                Some(x) => Ok(x),
                None => w.read(
                    &rows[r].streams,
                    &format!("{p}.shortcut_moe_reader.read_logit"),
                    &format!("{p}.shortcut_moe_pre_norm.weight"),
                ),
            })?;
            let scores = two(|r| w.dense(&format!("{p}.gate.weight"), &x[r])?.sigmoid())?;
            Array::async_eval_all(&[&scores[0], &scores[1]])?;
            Some((x, scores))
        } else {
            None
        };
        let attn = format!("{p}.attention");
        let input = two(|r| rows[r].input(w, &attn))?;
        let (y, tail) = mixers[i].pair_attention(w, &attn, &input, symbol == b'M')?;
        rows = write_pair(w, &attn, rows, &y, None)?;
        let pending = if let Some((x, scores)) = shortcut {
            let input = two(|r| rows[r].input(w, &ffn))?;
            let shared = w.pair_ffn(&format!("{p}.shared_experts"), &input)?;
            let (routed, pending) = moe(w, &p, &mut mixers[i].cache, &shared, x, scores)?;
            rows = write_pair(w, &ffn, rows, &shared, Some(&routed))?;
            Some(pending)
        } else {
            None
        };
        staged.push((i, tail, pending));
    }
    Ok(Pair {
        streams: rows.map(|row| row.streams),
        staged: Tails(staged),
    })
}

pub(super) fn prefill(w: &Weights, mixers: &mut [Mixer], tokens: [usize; 2]) -> Result<Rows> {
    let _scope = w.kernel_scope();
    let pair = body(w, mixers, tokens)?;
    pair.staged.commit(mixers, w.layer_limit)?;
    Ok(pair.streams)
}

pub(super) struct Scores<const N: usize> {
    pub(super) streams: [Array; N],
    pub(super) hidden: [Array; N],
    pub(super) output: Array,
}

pub(super) fn prepare(
    w: &Weights,
    mixers: &mut [Mixer],
    tokens: [usize; 2],
) -> Result<(Scores<2>, Tails)> {
    let Pair { streams, staged } = body(w, mixers, tokens)?;
    let hidden = if w.sc_decode().is_some() {
        // Keep both original streams for the isolated scalar FP32 retry.
        let x = two(|r| {
            w.read(
                &streams[r],
                "layers.71.ffn_connection.reader.read_logit",
                "layers.71.ffn_norm.weight",
            )
        })?;
        let y = w.pair_ffn("layers.71.ffn.ffn", &x)?;
        two(|r| {
            let updated = w.write(&streams[r], "layers.71.ffn", &y[r])?;
            w.read(&updated, "wide_residual_readout.read_logit", "norm.weight")
        })?
    } else {
        two(|r| readout(w, &streams[r], false))?
    };
    let output = w.pair("output", &join(&hidden)?)?;
    ensure!(output.shape() == [2, 262144], "invalid paired logits");
    Ok((
        Scores {
            streams,
            hidden,
            output,
        },
        staged,
    ))
}

pub(super) fn run(
    w: &Weights,
    mixers: &mut [Mixer],
    token: usize,
    proposal: usize,
    remaining: usize,
) -> Result<Window> {
    let _scope = w.kernel_scope();
    ensure!(remaining >= 2 && proposal != 2, "invalid MTP window");
    let (
        Scores {
            streams,
            hidden,
            output,
        },
        pair,
    ) = prepare(w, mixers, [token, proposal])?;
    let reduced = w.hybrid;
    if reduced {
        ensure!(proposal < 262144, "proposal outside vocabulary");
        let ids = block_winners(&output)?;
        let resolve = |r: usize| -> Result<(Readout, usize)> {
            if let Some(id) = ids[r] {
                // The physical oracle still checks the entire unmodified vector.
                #[cfg(test)]
                let values = {
                    let row = output.slice(0, r as i32, r as i32 + 1)?.to_f32()?;
                    assert_eq!(greedy(&row)?, id);
                    row
                };
                #[cfg(not(test))]
                let values = Vec::new();
                Ok(((values, false, hidden[r].try_clone()?), id))
            } else {
                let row = logits(w, &streams[r])?;
                let id = greedy(&row.0)?;
                Ok((row, id))
            }
        };
        let (first, winner) = resolve(0)?;
        let (bonus, bonus_id) = if keep_second(remaining, proposal, winner) {
            let (second, id) = resolve(1)?;
            pair.commit(mixers, w.layer_limit)?;
            (Some(second), Some(id))
        } else {
            (None, None)
        };
        return Ok(Window {
            first,
            bonus,
            winner,
            bonus_id,
            reduced,
        });
    }
    let mut values = output.to_f32()?;
    ensure!(values.len() == 524288, "incomplete paired logits");
    let second = values.split_off(262144);
    // A nonfinite row gets the same isolated FP32 retry as scalar decode.
    // Never consume or retry logits for a rejected speculative row.
    let resolve = |r: usize, row: Vec<f32>| -> Result<Readout> {
        if row.iter().all(|v| v.is_finite()) {
            Ok((row, false, hidden[r].try_clone()?))
        } else {
            logits(w, &streams[r])
        }
    };
    let first = resolve(0, values)?;
    let winner = verify_draft(&first.0, proposal).context("invalid MTP verification")?;
    let bonus = if keep_second(remaining, proposal, winner) {
        let bonus = resolve(1, second)?;
        pair.commit(mixers, w.layer_limit)?;
        Some(bonus)
    } else {
        None
    };
    Ok(Window {
        first,
        bonus,
        winner,
        bonus_id: None,
        reduced,
    })
}
