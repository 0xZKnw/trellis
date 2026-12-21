use super::*;
type Rows = [Array; 3];
fn write(
    w: &Weights,
    p: &str,
    [a, b, c]: [Residual; 3],
    y: &Rows,
    r: Option<&Rows>,
) -> Result<[Residual; 3]> {
    Ok([
        a.write(w, p, &y[0], r.map(|x| &x[0]))?,
        b.write(w, p, &y[1], r.map(|x| &x[1]))?,
        c.write(w, p, &y[2], r.map(|x| &x[2]))?,
    ])
}
fn three(mut f: impl FnMut(usize) -> Result<Array>) -> Result<Rows> {
    Ok([f(0)?, f(1)?, f(2)?])
}
fn join(x: &Rows) -> Result<Array> {
    Array::concatenate(&[&x[0], &x[1], &x[2]], 0)
}
fn row(x: &Array, i: usize) -> Result<Array> {
    x.slice(0, i as i32, i as i32 + 1)
}
fn proj(w: &Weights, key: &str, x: &Array) -> Result<Array> {
    w.triple
        .get(key)
        .with_context(|| format!("missing triple {key}"))?
        .forward(x)
}
fn ffn(w: &Weights, p: &str, x: &Rows) -> Result<Rows> {
    let mid = proj(w, &format!("{p}.w1"), &join(x)?)?;
    let out = proj(w, &format!("{p}.w2"), &relu2(&mid, false)?)?;
    three(|i| row(&out, i))
}
fn attention(
    m: &mut Mixer,
    w: &Weights,
    p: &str,
    x: &Rows,
    gdp: bool,
) -> Result<(Rows, [Mixer; 2])> {
    let all = join(x)?;
    let project = |key| proj(w, &format!("{p}.w{key}"), &all);
    let (q, k, v) = (project("q")?, project("k")?, project("v")?);
    let gate = gdp.then(|| project("o_gate")).transpose()?;
    let step = |m: &mut Mixer, i: usize| {
        let (q, k, v) = (row(&q, i)?, row(&k, i)?, row(&v, i)?);
        if let Some(g) = &gate {
            m.gdp_row(w, p, &x[i], [q, k, v, row(g, i)?], false)
        } else {
            m.mqa_row(
                q.reshape(&[16, 256])?,
                k.astype(Dtype::Float16)?,
                v.astype(Dtype::Float16)?,
            )
        }
    };
    let a = step(m, 0)?;
    let mut second = m.snapshot()?;
    let b = step(&mut second, 1)?;
    let mut third = second.snapshot()?;
    let c = step(&mut third, 2)?;
    let y = project_out(w, p, &[a, b, c])?;
    Ok((y, [second, third]))
}
fn project_out(w: &Weights, p: &str, y: &Rows) -> Result<Rows> {
    let out = proj(w, &format!("{p}.wo"), &join(y)?)?;
    three(|i| row(&out, i))
}

fn moe(
    w: &Weights,
    p: &str,
    cache: &mut Cache,
    shared: &Rows,
    x: Rows,
    scores: Rows,
) -> Result<(Rows, [grouped::Pending; 2])> {
    let z = proj(w, &format!("{p}.routed_expert_down_proj"), &join(&x)?)?;
    Array::async_eval_all(&[&shared[0], &shared[1], &shared[2], &z])?;
    let bias = w.router_bias.get(p).context("router bias")?;
    let routed = |i: usize| route(&scores[i].to_f32()?, bias);
    let (a, wa) = routed(0)?;
    let (b, wb) = routed(1)?;
    let (c, wc) = routed(2)?;
    cache.early_submissions += 1;
    let ([o0, o1, o2], pending) = cache.trio(w, p, &z, [a, b, c])?;
    let norm = w.tensor(&format!("{p}.routed_expert_norm.weight"))?;
    let mix = |weights: &[f32], outputs: &Array| {
        Array::from_f32(weights, &[1, TOP as i32])?
            .matmul(outputs)?
            .rms_norm(norm, 1e-5)
    };
    let h = join(&[mix(&wa, &o0)?, mix(&wb, &o1)?, mix(&wc, &o2)?])?;
    let y = proj(w, &format!("{p}.routed_expert_up_proj"), &h)?;
    Ok((three(|i| row(&y, i))?, pending))
}

#[derive(Default)]
pub(super) struct Depth {
    pub(super) last_double: bool,
    pub(super) third: Option<(window::Readout, usize)>,
    pub(super) counts: [usize; 3],
}

type Stage = (usize, [Mixer; 2], Option<[grouped::Pending; 2]>);
pub(super) struct Tails(Vec<Stage>);

impl Tails {
    pub(super) fn commit(self, mixers: &mut [Mixer], n: usize, limit: u64) -> Result<()> {
        ensure!(n <= 2, "invalid triple prefix");
        if n > 0 {
            for (i, [second, third], pending) in self.0 {
                let mut tail = if n == 2 { third } else { second };
                std::mem::swap(&mut tail.cache, &mut mixers[i].cache);
                if let Some(rows) = pending {
                    tail.cache.commit_prefix(rows, n, limit)?;
                }
                mixers[i] = tail;
            }
        }
        Ok(())
    }
}

pub(super) fn prepare(
    w: &Weights,
    mixers: &mut [Mixer],
    tokens: [usize; 3],
) -> Result<(window::Scores<3>, Tails)> {
    let mut rows = three(|i| w.embedding(tokens[i])?.broadcast_to(&[3, 3072]))?.map(Residual::new);
    let mut staged = Vec::new();
    for (i, symbol) in PATTERN.bytes().take(PATTERN.len() - 1).enumerate() {
        if symbol == b'E' {
            continue;
        }
        let p = format!("layers.{i}");
        let key = format!("{p}.ffn");
        if symbol == b'-' {
            let y = ffn(
                w,
                &format!("{key}.ffn"),
                &three(|r| rows[r].input(w, &key))?,
            )?;
            rows = write(w, &key, rows, &y, None)?;
            continue;
        }
        let shortcut = if PATTERN.as_bytes()[i + 1] == b'E' {
            let x = three(|r| {
                if let Some(x) = rows[r].shortcut.take() {
                    return Ok(x);
                }
                w.read(
                    &rows[r].streams,
                    &format!("{p}.shortcut_moe_reader.read_logit"),
                    &format!("{p}.shortcut_moe_pre_norm.weight"),
                )
            })?;
            let scores = three(|r| w.dense(&format!("{p}.gate.weight"), &x[r])?.sigmoid())?;
            Array::async_eval_all(&[&scores[0], &scores[1], &scores[2]])?;
            Some((x, scores))
        } else {
            None
        };
        let attn = format!("{p}.attention");
        let (y, tails) = attention(
            &mut mixers[i],
            w,
            &attn,
            &three(|r| rows[r].input(w, &attn))?,
            symbol == b'M',
        )?;
        rows = write(w, &attn, rows, &y, None)?;
        let pending = if let Some((x, scores)) = shortcut {
            let shared = ffn(
                w,
                &format!("{p}.shared_experts"),
                &three(|r| rows[r].input(w, &key))?,
            )?;
            let (out, pending) = moe(w, &p, &mut mixers[i].cache, &shared, x, scores)?;
            rows = write(w, &key, rows, &shared, Some(&out))?;
            Some(pending)
        } else {
            None
        };
        staged.push((i, tails, pending));
    }
    let streams = rows.map(|r| r.streams);
    let input = three(|r| {
        w.read(
            &streams[r],
            "layers.71.ffn_connection.reader.read_logit",
            "layers.71.ffn_norm.weight",
        )
    })?;
    let y = ffn(w, "layers.71.ffn.ffn", &input)?;
    let hidden = three(|r| {
        let updated = w.write(&streams[r], "layers.71.ffn", &y[r])?;
        w.read(&updated, "wide_residual_readout.read_logit", "norm.weight")
    })?;
    let output = proj(w, "output", &join(&hidden)?)?;
    Ok((
        window::Scores {
            streams,
            hidden,
            output,
        },
        Tails(staged),
    ))
}

impl Depth {
    pub(super) fn run(
        &mut self,
        w: &Weights,
        mixers: &mut [Mixer],
        pair: [usize; 2],
        extra: Option<usize>,
        remaining: usize,
    ) -> Result<window::Window> {
        self.last_double = extra.is_some();
        let Some(last) = extra else {
            return window::run(w, mixers, pair[0], pair[1], remaining);
        };
        ensure!(
            remaining >= 3 && self.third.is_none() && pair[1] != 2 && last != 2,
            "invalid chain"
        );
        let tokens = [pair[0], pair[1], last];
        let _scope = w.kernel_scope();
        let (
            window::Scores {
                streams,
                hidden,
                output,
            },
            staged,
        ) = prepare(w, mixers, tokens)?;
        let ids = window::winners::<3>(&output)?;
        let resolve = |i: usize| -> Result<(window::Readout, usize)> {
            if let Some(id) = ids[i] {
                #[cfg(test)]
                let values = {
                    let scores = row(&output, i)?.to_f32()?;
                    assert_eq!(greedy(&scores)?, id);
                    scores
                };
                #[cfg(not(test))]
                let values = Vec::new();
                Ok(((values, false, hidden[i].try_clone()?), id))
            } else {
                let value = logits(w, &streams[i])?;
                let id = greedy(&value.0)?;
                Ok((value, id))
            }
        };
        let (first, winner) = resolve(0)?;
        let (bonus, bonus_id) = if keep_second(remaining, pair[1], winner) {
            let (r, id) = resolve(1)?;
            (Some(r), Some(id))
        } else {
            (None, None)
        };
        let n = verified_prefix(remaining, [pair[1], last], [winner, bonus_id.unwrap_or(2)]);
        self.counts[n] += 1;
        if n == 2 {
            self.third = Some(resolve(2)?);
        }
        staged.commit(mixers, n, w.layer_limit)?;
        Ok(window::Window {
            first,
            bonus,
            winner,
            bonus_id,
            reduced: true,
        })
    }
}
