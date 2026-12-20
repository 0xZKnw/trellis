//! Long-context, single-sequence MQA. KV is addressed directly through a
//! fixed set of 16 Metal buffers. Only scores, never KV history, are joined.
use super::*;
use crate::nemochonk::{DSA_PAGES, DSA_STRIDE as STRIDE, TEXT_CONTEXT};

const TOP_K: i32 = 2048;
const UNPACK: &str = include_str!("../../../shaders/nemo_dsa_fp8.h");

#[cfg(test)]
thread_local! {
    static SCALAR_INDEX: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

impl Page {
    fn index_costs(
        &self,
        query: &Array,
        weights: &Array,
        offset: i32,
        width: i32,
        tiled: bool,
    ) -> Result<Array> {
        let n = query.shape()[0];
        let (name, source, tile) = if tiled {
            (
                "nemo_dsa_index_tile",
                include_str!("../../../shaders/nemo_dsa_index_tile.metal"),
                4,
            )
        } else {
            (
                "nemo_dsa_index",
                include_str!("../../../shaders/nemo_dsa_index.metal"),
                1,
            )
        };
        array::metal_kernel(
            name,
            &["query", "weights", "keys", "scales", "offset"],
            &["costs"],
            UNPACK,
            source,
            &[
                query,
                weights,
                &self.keys.slice(0, 0, width)?,
                &self.scales,
                &Array::from_i32(&[offset], &[1])?,
            ],
            &[vec![n, width]],
            &[Dtype::Float32],
            [((width + tile - 1) / tile) * 32, (n + tile - 1) / tile, 1],
            [32, 1, 1],
        )?
        .pop()
        .context("missing DSA scores")
    }
}

impl DsaCache {
    #[cfg(test)]
    pub(in crate::nemochonk) fn with_scalar_index<T>(run: impl FnOnce() -> T) -> T {
        let previous = SCALAR_INDEX.replace(true);
        let result = run();
        SCALAR_INDEX.set(previous);
        result
    }

    pub(in crate::nemochonk) fn long() -> Self {
        Self {
            context: TEXT_CONTEXT as u32,
            used: 0,
            stride: STRIDE,
            pages: Vec::with_capacity(DSA_PAGES),
        }
    }

    pub(in crate::nemochonk) fn snapshot(&self) -> Result<Self> {
        Ok(Self {
            context: self.context,
            used: self.used,
            stride: self.stride,
            pages: self
                .pages
                .iter()
                .map(|p| p.map(Array::try_clone))
                .collect::<Result<_>>()?,
        })
    }

    pub(in crate::nemochonk) fn submit_tail(&self) -> Result<()> {
        let p = self.pages.last().context("missing DSA tail")?;
        Array::async_eval_all(&[&p.kv, &p.keys, &p.scales])
    }

    // Same four independently scaled E4M3FN groups as K/V. The fifth
    // group is padding and never participates in the index score.
    fn index_query(q: &Array) -> Result<Array> {
        let n = q.shape()[0];
        let packed = Array::concatenate(&[q, &Array::zeros(&[n, 128])?], 1)?;
        Page::encode(&packed.astype(Dtype::Float16)?, n)?.decode()
    }

    fn select(&self, query: &Array, weights: &Array, first: u32) -> Result<Array> {
        let n = query.shape()[0];
        let tiled = n >= 4;
        #[cfg(test)]
        let tiled = tiled && !SCALAR_INDEX.get();
        let mut scores = Vec::with_capacity(self.pages.len());
        let end = (first + n as u32).max(TOP_K as u32);
        for (i, page) in self.pages.iter().enumerate() {
            let base = i as u32 * STRIDE;
            if base >= end {
                break;
            }
            let width = (end - base).min(STRIDE) as i32;
            scores.push(page.index_costs(
                query,
                weights,
                first as i32 - base as i32,
                width,
                tiled,
            )?);
        }
        let costs = Array::concatenate(&scores.iter().collect::<Vec<_>>(), 1)?;
        costs.argsort()?.slice(1, 0, TOP_K)
    }

    fn attend(&self, q: &Array, selected: &Array, first: u32) -> Result<Array> {
        let n = selected.shape()[0];
        ensure!(
            selected.shape() == [n, TOP_K]
                && selected.dtype() == Dtype::UInt32
                && q.shape() == [n * 16, 256]
                && q.dtype() == Dtype::Float32,
            "invalid sparse attention inputs"
        );
        let offset = Array::from_u32(&[first], &[1])?;
        let mut inputs = vec![q, selected, &offset];
        for i in 0..DSA_PAGES {
            // Unused bindings cannot be addressed by any valid position.
            inputs.push(&self.pages.get(i).unwrap_or(&self.pages[0]).kv);
        }
        let parts = array::metal_kernel(
            "nemo_dsa_attention",
            &[
                "q", "selected", "first", "kv0", "kv1", "kv2", "kv3", "kv4", "kv5", "kv6", "kv7",
                "kv8", "kv9", "kv10", "kv11", "kv12", "kv13", "kv14", "kv15",
            ],
            &["parts"],
            UNPACK,
            include_str!("../../../shaders/nemo_dsa_attention.metal"),
            &inputs,
            &[vec![n * 16, 32, 258]],
            &[Dtype::Float32],
            [1024, n * 16, 1],
            [32, 1, 1],
        )?
        .pop()
        .context("missing DSA partial sums")?;
        array::metal_kernel(
            "nemo_dsa_reduce",
            &["parts"],
            &["result"],
            "",
            include_str!("../../../shaders/nemo_dsa_reduce.metal"),
            &[&parts],
            &[vec![n, 4096]],
            &[Dtype::Float32],
            [n * 16 * 32, 1, 1],
            [32, 1, 1],
        )?
        .pop()
        .context("missing DSA result")
    }

    pub(in crate::nemochonk) fn sparse(
        &self,
        q: &Array,
        index: &Array,
        weights: &Array,
    ) -> Result<Array> {
        let [n, 512] = *index.shape() else {
            anyhow::bail!("invalid DSA query")
        };
        ensure!(
            self.stride == STRIDE
                && self.context == TEXT_CONTEXT as u32
                && self.pages.len() == self.used.div_ceil(STRIDE) as usize
                && self.used > TOP_K as u32
                && (1..=128).contains(&n)
                && weights.shape() == [n, 4]
                && index.dtype() == Dtype::Float32
                && weights.dtype() == Dtype::Float32
                && q.shape() == [16 * n, 256],
            "invalid DSA window"
        );
        let query = Self::index_query(index)?;
        let mut out = Vec::new();
        // Limit the largest score array to 40 MiB. For a block that crosses
        // top-k, include enough columns to pad early rows with masked entries.
        for start in (0..n).step_by(32) {
            let stop = n.min(start + 32);
            let first = self.used - (n - start) as u32;
            let chosen = self.select(
                &query.slice(0, start, stop)?,
                &weights.slice(0, start, stop)?,
                first,
            )?;
            let y = self.attend(&q.slice(0, 16 * start, 16 * stop)?, &chosen, first)?;
            if n > 32 {
                y.eval()?;
            }
            out.push(y);
        }
        if out.len() == 1 {
            Ok(out.remove(0))
        } else {
            Array::concatenate(&out.iter().collect::<Vec<_>>(), 0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use half::f16;

    #[test]
    #[ignore = "requires physical Apple GPU"]
    fn tiled_index_matches_scalar_with_partial_tiles_and_page_crossings() -> Result<()> {
        let mut seed = 20261220u32;
        let mut samples = |n: usize| {
            (0..n)
                .map(|_| {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    (seed as i32) as f32 * (1.0 / 1073741824.)
                })
                .collect::<Vec<_>>()
        };
        let mut cache = DsaCache::long();
        for _ in 0..5 {
            let rows = Array::from_f32(&samples(4096 * 640), &[4096, 640])?;
            cache.append(&rows.astype(Dtype::Float16)?)?;
            cache.pages[0].eval()?;
        }
        let page = &cache.pages[0];
        for (n, width, offset) in [
            (4, 1, -3),
            (5, 2, -3),
            (7, 3, -4),
            (8, 4, 1),
            (31, 20479, 20448),
            (32, 20480, 20479),
        ] {
            let q = Array::from_f32(&samples(n as usize * 512), &[n, 512])?;
            let query = DsaCache::index_query(&q)?;
            let weights = Array::from_f32(&samples(n as usize * 4), &[n, 4])?;
            let run = |tiled| -> Result<_> {
                let costs = page.index_costs(&query, &weights, offset, width, tiled)?;
                assert_eq!(costs.shape(), [n, width]);
                let values = costs.to_f32()?;
                assert_eq!(values.len(), (n * width) as usize);
                Ok(values)
            };
            let reference = run(false)?;
            let actual = run(true)?;
            for (i, (&a, &b)) in reference.iter().zip(&actual).enumerate() {
                let row = i as i32 / width;
                let col = i as i32 % width;
                if col > offset + row {
                    assert_eq!(b, f32::INFINITY);
                } else {
                    assert!(a.is_finite() && b.is_finite());
                }
                assert_eq!(a.to_bits(), b.to_bits(), "{n}×{width} ({row},{col})");
            }
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires physical Apple GPU"]
    fn sparse_causal_oracle_at_128k() -> Result<()> {
        causal_oracle(131072)
    }

    #[test]
    #[ignore = "requires physical Apple GPU"]
    fn sparse_causal_oracle_at_300k_and_last_page() -> Result<()> {
        causal_oracle(300000)?;
        causal_oracle(327680)
    }

    fn causal_oracle(end: u32) -> Result<()> {
        // Exactly 2048 winners across all filled pages. The last winner must
        // displace token zero only on the last row of the query block.
        let step = end / 2048;
        let mut cache = DsaCache::long();
        for start in (0..end as usize).step_by(4096) {
            let count = 4096.min(end as usize - start);
            let mut rows = vec![0u16; count * 640];
            for (i, line) in rows.as_chunks_mut::<640>().0.iter_mut().enumerate() {
                let id = (start + i) as u32;
                let distance = end - 1 - id;
                let rank = if distance.is_multiple_of(step) && distance / step < 2048 {
                    2.
                } else if id == 0 {
                    1.
                } else {
                    -1.
                };
                line[512] = f16::from_f32(rank).to_bits();
                line[513] = f16::from_f32(if rank < 0. { 3. } else { 0. }).to_bits();
                line[514] = f16::from_f32(1.).to_bits();
                line[515] = f16::from_f32(-8.).to_bits();
                line[0] = f16::from_f32((id / 20480) as f32).to_bits();
                line[255] = f16::from_f32(0.5).to_bits();
                let val = if id == end - 1 {
                    256.
                } else if id == 0 {
                    -16.
                } else {
                    (id / 64 % 8) as f32
                };
                line[256..384].fill(f16::from_f32(val).to_bits());
                line[384..512].fill(f16::from_f32(-val * 0.25).to_bits());
            }
            cache.append(&Array::from_f16_bits(&rows, &[count as i32, 640])?)?;
            cache.pages.last().unwrap().eval()?;
        }
        assert_eq!(cache.positions(), end);
        assert_eq!(cache.pages.len(), end.div_ceil(20480) as usize);
        let query = |n: usize| -> Result<_> {
            let mut query = vec![0.; n * 512];
            for x in query.as_chunks_mut::<512>().0 {
                x[0] = 1.;
                x[129] = 1.;
                x[258] = 1.;
                x[387] = 1.;
            }
            let mut q = vec![0.; n * 4096];
            for (i, h) in q.as_chunks_mut::<256>().0.iter_mut().enumerate() {
                h[0] = (i % 16) as f32;
                h[255] = 2.;
            }
            Ok((
                Array::from_f32(&q, &[n as i32 * 16, 256])?,
                Array::from_f32(&query, &[n as i32, 512])?,
                Array::from_f32(&[1., -2., 1., -1.].repeat(n), &[n as i32, 4])?,
            ))
        };
        for n in [1, 33] {
            let (q, index, weights) = query(n)?;
            let chosen = cache.select(&DsaCache::index_query(&index)?, &weights, end - n as u32)?;
            let ids = chosen.to_u32()?;
            assert_eq!(ids.len(), n * 2048);
            let actual = cache.sparse(&q, &index, &weights)?.to_f32()?;
            assert_eq!(actual.len(), n * 4096);
            for row in 0..n {
                let mut expected: Vec<u32> = (0..2048).rev().map(|k| end - 1 - k * step).collect();
                if row + 1 < n {
                    expected.pop();
                    expected.insert(0, 0);
                }
                let mut got = ids[row * 2048..][..2048].to_vec();
                got.sort_unstable();
                assert!(
                    got == expected,
                    "incorrect causal top-k at row {row}: {:?}",
                    &got[..6]
                );
                for head in 0..16 {
                    let mut sum = 0.;
                    let mut den = 0.;
                    for &id in &expected {
                        let value = match id {
                            id if id == end - 1 => 256.,
                            0 => -16.,
                            _ => (id / 64 % 8) as f64,
                        };
                        let weight = (((id / 20480) as f64 * head as f64 + 1.) / 16.).exp();
                        sum += value * weight;
                        den += weight;
                    }
                    for (j, &v) in actual[row * 4096 + head * 256..][..256].iter().enumerate() {
                        let y = sum / den * if j < 128 { 1. } else { -0.25 };
                        assert!(
                            v.is_finite() && (v as f64 - y).abs() < 2e-5,
                            "row {row} head {head} lane {j}: {v} vs {y}"
                        );
                    }
                }
            }
        }
        if end == 327680 {
            assert!(
                cache
                    .append(&Array::zeros_dtype(&[1, 640], Dtype::Float16)?)
                    .is_err()
            );
            assert_eq!(cache.positions(), end);
        }
        Ok(())
    }
}
