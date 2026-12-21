//! Mixed-resolution prefill only. PLE and the first three GDN layers read all
//! retained tokens. Later layers (including every QSA) share a shorter physical clock.
//! This is the uniform RMS pool of the v3 adapter, without learned KV recovery.
use super::*;
use crate::qwen4_photon::{PhotonMode, TILE};
use std::sync::atomic::{AtomicBool, Ordering};

const SPLIT: usize = 3;

fn compact(x: &Array, flags: &[bool], hidden: i32) -> Result<Array> {
    let rows = x.shape()[0];
    ensure!(
        rows > 0
            && rows <= PREFILL_CHUNK as i32
            && hidden == 2048
            && x.dtype() == Dtype::Float32
            && x.shape() == [rows, STREAMS * hidden]
            && flags.len() == (rows as usize).div_ceil(TILE),
        "invalid post-L2 rows"
    );
    if !flags.contains(&true) {
        return x.try_clone();
    }
    let full = rows / 8;
    let blocks = x
        .slice(0, 0, full * 8)?
        .reshape(&[full, 8, STREAMS, hidden])?;
    let avg = blocks.sum(1, false)?.scalar_mul(0.125)?;
    let norm = |v: &Array| v.mul(v)?.sum(-1, true);
    let floor = Array::from_f32(&[1e-12], &[1])?;
    let energy = norm(&blocks)?
        .sum(1, false)?
        .scalar_mul(0.125)?
        .maximum(&floor)?;
    let gain = energy
        .div(&norm(&avg)?.maximum(&floor)?)?
        .sqrt()?
        .maximum(&Array::from_f32(&[1.], &[1])?)?
        .minimum(&Array::from_f32(&[2.2], &[1])?)?;
    let pooled = avg.mul(&gain)?.reshape(&[full, STREAMS * hidden])?;
    let mut ids = Vec::with_capacity(rows as usize);
    for (i, &fold) in flags.iter().enumerate() {
        let start = (i * TILE) as i32;
        let end = start + TILE as i32;
        if fold {
            ensure!(end <= rows, "incomplete folded tile");
            ids.extend(rows + start / 8..rows + end / 8);
        } else {
            ids.extend(start..end.min(rows));
        }
    }
    Array::concatenate(&[x, &pooled], 0)?.take(&Array::from_i32(&ids, &[ids.len() as i32])?, 0)
}

impl Qwen4Moe {
    /// Cold prefill only. Returns last logits and physical L2 and QSA row counts. The
    /// context limit and position() continue to count original tokens.
    pub fn prefill_photon(
        &mut self,
        tokens: &[u32],
        mode: PhotonMode,
        tail: &[u32],
        cancelled: &AtomicBool,
        mut progress: impl FnMut(usize, usize) -> Result<()>,
    ) -> Result<(Array, usize, usize)> {
        self.reset();
        let result = crate::lfm2::with_mixed_gemv(|| {
            ensure!(
                !tokens.is_empty()
                    && tokens.len() <= self.dims.context as usize
                    && tokens.iter().all(|&id| id < self.dims.vocab as u32),
                "invalid Qwen4 photon prompt"
            );
            ensure!(!cancelled.load(Ordering::Relaxed), "generation cancelled");
            use crate::qwen4_photon::Resolution::{Pool, Skip};
            let original = tokens.len();
            let route = mode.plan(tokens, tail);
            if !route.contains(&Pool) {
                return Ok((self.forward_tokens(tokens)?, original, original));
            }
            // Drop only whole tiles. Keep the final partial tile and the order
            // of the surviving ids, including those still destined for pooling.
            let mut retained = Vec::with_capacity(original);
            let mut plan = Vec::with_capacity(route.len());
            for (tile, action) in tokens.chunks(TILE).zip(route) {
                if action != Skip {
                    retained.extend_from_slice(tile);
                    plan.push(action == Pool);
                }
            }
            let tokens = retained.as_slice();
            ensure!(
                self.dims.hidden == 2048
                    && self.layers.len() == 40
                    && self.layers[..SPLIT]
                        .iter()
                        .all(|l| matches!(l.mixer, Mixer::Gdn(_)))
                    && self.layers[SPLIT..].iter().all(|l| l.ple.is_none()),
                "photon requires the Qwen4 35B text layout"
            );
            self.photon_active = true;
            let mut pending: Option<Array> = None;
            let mut physical = 0;
            let mut last = None;
            for (chunk, flags) in tokens
                .chunks(PREFILL_CHUNK)
                .zip(plan.chunks(PREFILL_CHUNK / TILE))
            {
                ensure!(!cancelled.load(Ordering::Relaxed), "generation cancelled");
                let mut x = self.embed(chunk)?;
                for layer in &mut self.layers[..SPLIT] {
                    x = layer.forward(&x, chunk)?;
                }
                self.offset += chunk.len() as i32;
                let rows = compact(&x, flags, self.dims.hidden)?;
                let rows = match pending.take() {
                    Some(tail) => Array::concatenate(&[&tail, &rows], 0)?,
                    None => rows,
                };
                let n = rows.shape()[0];
                for start in (0..n).step_by(PREFILL_CHUNK) {
                    let end = n.min(start + PREFILL_CHUNK as i32);
                    let mut y = rows.slice(0, start, end)?;
                    if end - start < PREFILL_CHUNK as i32 && (self.offset as usize) < tokens.len() {
                        y.eval()?;
                        pending = Some(y);
                        break;
                    }
                    for layer in &mut self.layers[SPLIT..] {
                        y = layer.forward_without_ple(&y)?;
                    }
                    y.eval()?;
                    physical += (end - start) as usize;
                    last = Some(y.slice(0, end - start - 1, end - start)?);
                }
                progress(self.offset as usize, tokens.len())?;
            }
            ensure!(
                self.offset as usize == tokens.len()
                    && pending.is_none()
                    && physical == tokens.len() - plan.iter().filter(|&&b| b).count() * 56,
                "incomplete photon pass"
            );
            let row = last.context("missing last Qwen4 row")?;
            let logits = self.logits(&row)?;
            self.last_hidden = Some(row);
            self.trim_allocator(tokens.len())?;
            self.offset = i32::try_from(original)?;
            Ok((logits, tokens.len(), physical))
        });
        if result.is_err() {
            self.reset();
        }
        result
    }
}

#[test]
#[ignore = "physical Apple GPU"]
fn photon_pool_matches_scalar_reference() -> Result<()> {
    const WIDTH: usize = 8192;
    let data = (0..129 * WIDTH)
        .map(|i| {
            let t = i / WIDTH;
            let d = i % WIDTH;
            match d / 2048 {
                0 => 0.,
                1 => 2.,
                2 => {
                    if t.is_multiple_of(2) {
                        1.0
                    } else {
                        -0.9
                    }
                }
                _ => ((t * 41 + d * 17) % 137) as f32 / 100. - 0.3,
            }
        })
        .collect::<Vec<_>>();
    let x = Array::from_f32(&data, &[129, 8192])?;
    assert!(compact(&x, &[true, false, true], 2048).is_err());
    let result = compact(&x, &[false, true, false], 2048)?;
    assert_eq!(result.shape(), [73, 8192]);
    let y = result.to_f32()?;
    assert_eq!(y.len(), 73 * WIDTH);
    assert_eq!(&y[..64 * WIDTH], &data[..64 * WIDTH]);
    assert_eq!(&y[72 * WIDTH..], &data[128 * WIDTH..]);
    for block in 0..8 {
        for stream in 0..4 {
            let mut norm = 0.;
            let mut avg = [0f64; 2048];
            for t in 0..8 {
                let start = (64 + block * 8 + t) * WIDTH + stream * 2048;
                for (i, v) in avg.iter_mut().enumerate() {
                    let f = f64::from(data[start + i]);
                    *v += f / 8.;
                    norm += f * f / 8.;
                }
            }
            let scale = (norm.max(1e-12) / avg.iter().map(|v| v * v).sum::<f64>().max(1e-12))
                .sqrt()
                .clamp(1., 2.2);
            for (i, v) in avg.iter().enumerate() {
                let actual = y[(64 + block) * WIDTH + stream * 2048 + i];
                assert!(
                    (f64::from(actual) - v * scale).abs() < 2e-5,
                    "{actual} vs {}",
                    v * scale
                );
            }
        }
    }
    Ok(())
}
