//! MCG and MUL1 K2/K2.5 decode. Keep independent immutable weight arrays so a queued MLX
//! operation can outlive eviction without a slot overwrite or a GPU fence.
mod shared;
use super::pipeline::{self, Reuse};
use super::share;
use super::{EXPERTS, INNER, LATENT, TOP, decode_budget, experts::relu2, retain_experts};
use crate::{
    array::{self, Array, Dtype},
    checkpoint::Checkpoint,
    codec::Codebook,
    contracts, linear,
};
use anyhow::{Context, Result, ensure};
use std::{collections::HashMap, fs::File, sync::Arc, time::Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Reference,
    Deferred,
    Grouped(usize),
}

impl Mode {
    pub(super) fn configured() -> Result<Self> {
        let value = match std::env::var("MLXL3_NEMO_DECODE") {
            Ok(value) => value,
            Err(std::env::VarError::NotPresent) => {
                #[cfg(target_os = "macos")]
                let memory = crate::flash_support::physical_memory_bytes().ok();
                #[cfg(not(target_os = "macos"))]
                let memory = None;
                let slots =
                    super::default_expert_slots(array::is_m5_gpu().unwrap_or(false), memory);
                return Ok(slots.map_or(Self::Reference, Self::Grouped));
            }
            Err(e) => return Err(e.into()),
        };
        match value.as_str() {
            "reference" => Ok(Self::Reference),
            "deferred" => Ok(Self::Deferred),
            "budget" => Ok(Self::Grouped(decode_budget::SLOTS)),
            "10" | "32" | "64" => Ok(Self::Grouped(value.parse()?)),
            _ => {
                anyhow::bail!("MLXL3_NEMO_DECODE expects reference, deferred, 10, 32, 64 or budget")
            }
        }
    }
}

pub(super) fn supported(c: &Checkpoint, prefix: &str) -> bool {
    supported_width(c, prefix, expert_width(c))
}

fn expert_width(c: &Checkpoint) -> usize {
    if c.model_type == "nemochonk" && c.bits == Some(2.60) {
        40
    } else {
        32
    }
}

fn supported_width(c: &Checkpoint, prefix: &str, width: usize) -> bool {
    let get = |suffix: &str| c.tensors.get(&format!("{prefix}.{suffix}"));
    let (input, output) = if prefix.ends_with(".w1") {
        (LATENT, INNER)
    } else if prefix.ends_with(".w2") {
        (INNER, LATENT)
    } else {
        return false;
    };
    let sc = c.model_type == "nemochonk";
    get(if sc { "mul1" } else { "mcg" }).is_some()
        && get("trellis").is_some_and(|t| {
            matches!(t.dtype.as_str(), "I16" | "U16")
                && matches!(t.shape.as_slice(), [i,o,k] if *i==input/16 && *o==output/16
                && (*k==width || (!sc && *k==16 && input==INNER)))
        })
        && get("suh").is_some_and(|t| t.dtype == "F16" && t.shape == [input])
        && get("svh").is_some_and(|t| t.dtype == "F16" && t.shape == [output])
        && get("bias").is_none()
}

struct Matrix {
    cb: Codebook,
    words: Array,
    suh: Array,
    svh: Array,
    k: i32,
    fractional: bool,
}

impl Matrix {
    fn read(
        arrays: &mut impl Iterator<Item = Array>,
        input: i32,
        output: i32,
        cb: Codebook,
    ) -> Result<Self> {
        let t = arrays.next().context("missing expert weights")?;
        let suh = arrays.next().context("missing expert input scales")?;
        let svh = arrays.next().context("missing expert output scales")?;
        ensure!(
            matches!(t.dtype(), Dtype::Int16 | Dtype::UInt16)
                && matches!(t.shape(), [i,o,width] if *i==input/16 && *o==output/16
                    && (matches!(width, 16 | 32) || (cb == Codebook::Mul1 && *width == 40)))
                && suh.shape() == [input]
                && svh.shape() == [output]
                && suh.dtype() == Dtype::Float16
                && svh.dtype() == Dtype::Float16,
            "invalid expert shape or scale type"
        );
        Ok(Self {
            cb,
            k: t.shape()[2] / 16,
            fractional: t.shape()[2] == 40,
            words: t.reshape(&[-1])?.view(Dtype::UInt32)?,
            suh,
            svh,
        })
    }
}

type Pair = [Matrix; 2];

// Unlike the target's 28 banks, the single draft bank fits in the fixed
// weight budget. Keep it resident and dispatch only the ten selected pairs.
pub(super) struct DraftBank(Vec<Pair>);

impl DraftBank {
    pub(super) fn load(cp: &Checkpoint) -> Result<Self> {
        let mut pairs = Vec::with_capacity(EXPERTS);
        for ids in (0..EXPERTS as u32).collect::<Vec<_>>().chunks(TOP) {
            pairs.extend(load(cp, "mtp.layers.0.ffn", ids)?);
        }
        ensure!(pairs.len() == EXPERTS, "incomplete SC draft bank");
        Ok(Self(pairs))
    }

    pub(super) fn forward(&self, x: &Array, ids: &[u32; TOP]) -> Result<Array> {
        let rows = ids
            .iter()
            .map(|&id| self.0.get(id as usize).context("invalid SC draft expert"))
            .collect::<Result<Vec<_>>>()?;
        project_subset(x, &rows, true, true)
    }
}

struct Span {
    file: Arc<File>,
    offset: u64,
    bytes: usize,
}

// Check every tensor, including the last one. Checkpoint order and even
// shard boundaries are exporter choices, never part of the EXL3 contract.
fn span(c: &Checkpoint, prefix: &str, parts: &[(&str, usize)]) -> Option<Span> {
    let mut group: Option<Span> = None;
    for &(suffix, bytes) in parts {
        let t = c.tensors.get(&format!("{prefix}.{suffix}"))?;
        let file = t.handle.as_ref()?;
        let offset = t.payload_offset.checked_add(t.data_offsets[0])?;
        if t.data_offsets[1].checked_sub(t.data_offsets[0])? != bytes as u64 {
            return None;
        }
        match group.as_mut() {
            None => {
                group = Some(Span {
                    file: Arc::clone(file),
                    offset,
                    bytes,
                })
            }
            Some(g)
                if Arc::ptr_eq(&g.file, file)
                    && decode_budget::adjacent(g.offset, g.bytes as u64, offset) =>
            {
                g.bytes = g.bytes.checked_add(bytes)?;
            }
            _ => return None,
        }
    }
    group
}

struct Layout {
    // Both MCG and some MUL1 exports store scales separately.
    words: Span,
    scales: Option<Span>,
    k: i32,
    cb: Codebook,
}

// Check the original SC layout shared by block and single-token readers.
// Separately grouped scales and trellises are handled by each reader.
pub(super) fn sc_span(c: &Checkpoint, prefix: &str, width: usize) -> Option<(Arc<File>, u64)> {
    let words = match width {
        32 => 786432,
        40 => 983040,
        _ => return None,
    };
    for w in ["w1", "w2"] {
        if !supported_width(c, &format!("{prefix}.{w}"), width) {
            return None;
        }
    }
    let record = span(
        c,
        prefix,
        &[
            ("w1.suh", 1536),
            ("w1.svh", 8192),
            ("w1.mul1", 4),
            ("w1.trellis", words),
            ("w2.suh", 8192),
            ("w2.svh", 1536),
            ("w2.mul1", 4),
            ("w2.trellis", words),
        ],
    )?;
    Some((record.file, record.offset))
}

impl Layout {
    fn new(c: &Checkpoint, prefix: &str) -> Option<Self> {
        if c.model_type == "nemochonk" {
            let width = expert_width(c);
            if let Some((file, offset)) = sc_span(c, prefix, width) {
                return Some(Self {
                    words: Span {
                        file,
                        offset,
                        bytes: decode_budget::sc_word_bytes(width == 40)
                            + decode_budget::SC_SCALE_BYTES,
                    },
                    scales: None,
                    k: 2,
                    cb: Codebook::Mul1,
                });
            }
            if c.bits != Some(2.12) {
                return None;
            }
        }
        for w in ["w1", "w2"] {
            let key = format!("{prefix}.{w}");
            if !supported(c, &key) {
                return None;
            }
        }
        let k = c.tensors.get(&format!("{prefix}.w2.trellis"))?.shape[2] / 16;
        let layout = Self {
            words: span(
                c,
                prefix,
                &[("w1.trellis", 786432), ("w2.trellis", 393216 * k)],
            )?,
            scales: Some(span(
                c,
                prefix,
                &[
                    ("w1.suh", 1536),
                    ("w1.svh", 8192),
                    ("w2.suh", 8192),
                    ("w2.svh", 1536),
                ],
            )?),
            k: k as i32,
            cb: if c.model_type == "nemochonk" {
                Codebook::Mul1
            } else {
                Codebook::Mcg
            },
        };
        if layout.cb == Codebook::Mul1 {
            // The marker values were validated by Weights::load. They are
            // separate from both payloads in the QAD export.
            let scales = layout.scales.as_ref()?;
            if !Arc::ptr_eq(&layout.words.file, &scales.file)
                || !super::sc_io::separate_ranges(
                    layout.words.offset,
                    scales.offset,
                    layout.words.file.metadata().ok()?.len(),
                )
            {
                return None;
            }
        }
        Some(layout)
    }
}

#[derive(Default)]
pub(super) struct Reader {
    layers: HashMap<String, Vec<Layout>>,
    split: bool,
}

impl Reader {
    pub(super) fn new(c: &Checkpoint, mode: Mode) -> Result<Self> {
        let mut reader = Self::default();
        match std::env::var("MLXL3_NEMO_READER") {
            Ok(s) if s == "separate" => return Ok(reader),
            Ok(s) if s == "split" => reader.split = true,
            Ok(s) if s == "packed" => (),
            Err(std::env::VarError::NotPresent) => (),
            _ => anyhow::bail!("MLXL3_NEMO_READER expects packed, split or separate"),
        }
        if matches!(mode, Mode::Grouped(_)) {
            for i in super::moe_layers() {
                let p = format!("layers.{i}");
                let layer: Option<Vec<_>> = (0..EXPERTS)
                    .map(|id| Layout::new(c, &format!("{p}.experts.{id}")))
                    .collect();
                if let Some(layouts) = layer
                    && layouts
                        .iter()
                        .all(|l| l.scales.is_some() == layouts[0].scales.is_some())
                {
                    reader.layers.insert(p, layouts);
                }
            }
        }
        Ok(reader)
    }

    pub(super) fn packed_layers(&self) -> usize {
        self.layers.len()
    }

    #[cfg(test)]
    pub(super) fn records_per_pair(&self, p: &str) -> usize {
        self.layers
            .get(p)
            .map_or(6, |l| 1 + usize::from(l[0].scales.is_some()))
    }
}

fn packed(layer: &[Layout], ids: &[u32], split: bool) -> Result<(Vec<Pair>, usize)> {
    if ids.is_empty() {
        return Ok((Vec::new(), 0));
    }
    let read = PackedRead::start(layer, ids, split, None)?;
    let records = read.records;
    Ok((read.finish(layer, ids)?, records))
}

// On K2, each pair fits a single contiguous allocation. The halfword
// packet reader only requires 2-byte alignment, including for W1 at +9732.
fn sc_pairs(layer: &[Layout], ids: &[u32]) -> Result<(Vec<Pair>, usize)> {
    if ids.is_empty() {
        return Ok((Vec::new(), 0));
    }
    if layer.first().is_some_and(|l| l.scales.is_some()) {
        return packed(layer, ids, false);
    }
    let read = sc_read(layer, ids, false)?;
    Ok((read.finish(layer, ids)?, ids.len()))
}

fn sc_read(layer: &[Layout], ids: &[u32], prefetch: bool) -> Result<PackedRead> {
    use super::sc_io::BYTES;
    ensure!((1..=TOP).contains(&ids.len()), "invalid SC cohort");
    let mut buffers = Vec::with_capacity(ids.len());
    let mut sources = Vec::with_capacity(ids.len());
    let mut destinations = Vec::with_capacity(ids.len());
    for (slot, &id) in ids.iter().enumerate() {
        let layout = layer.get(id as usize).context("invalid packed expert")?;
        let span = &layout.words;
        ensure!(
            super::sc_io::contiguous(layout.scales.is_some(), layout.k, span.bytes),
            "invalid SC K2 record"
        );
        sources.push((span.file.as_ref(), span.offset));
        destinations.push([(slot, 0, BYTES)]);
        // SAFETY: the read covers all BYTES, including both
        // markers. No view is made until all reads have succeeded and joined.
        buffers.push(unsafe { Array::uninitialized(&[(BYTES / 4) as i32], Dtype::UInt32)? });
    }
    let ranges = destinations
        .iter()
        .map(|d| d.as_slice())
        .collect::<Vec<_>>();
    let batch = if prefetch {
        // SAFETY: disjoint full records, private until finish. PackedRead
        // drops its join guard before the buffers on every exit.
        Some(unsafe { Array::begin_read_records(&sources, &mut buffers, &ranges, 4)? })
    } else {
        Array::read_records(&sources, &mut buffers, &ranges, 4)?;
        None
    };
    Ok(PackedRead {
        batch,
        buffers,
        records: ids.len(),
        contiguous_sc: true,
    })
}

fn sc_views(buffers: Vec<Array>) -> Result<Vec<Pair>> {
    use super::sc_io::BYTES;
    let mut loaded = Vec::with_capacity(buffers.len());
    for words in buffers {
        let scales = words.view(Dtype::Float16)?;
        let matrix = |base: i32, width| -> Result<Matrix> {
            let s = base / 2;
            let w = (base + 9732) / 4;
            Ok(Matrix {
                cb: Codebook::Mul1,
                fractional: false,
                words: words.slice(0, w, w + 196608)?,
                suh: scales.slice(0, s, s + width)?,
                svh: scales.slice(0, s + width, s + 4864)?,
                k: 2,
            })
        };
        loaded.push([matrix(0, 768)?, matrix((BYTES / 2) as i32, 4096)?]);
    }
    Ok(loaded)
}

// Kept outside the cache. No scores, states or cache updates escape the
// step before a successful finish. Dropping this joins on all error paths.
pub(super) struct ScPending {
    upload: array::ScUpload,
    batch: Pending,
    start: Option<Instant>,
    records: usize,
}

// Keep the join guard before the private destinations, including on early
// return, cancellation and unwinding. No view exists while writers run.
struct PackedRead {
    batch: Option<array::ReadBatch>,
    buffers: Vec<Array>,
    records: usize,
    contiguous_sc: bool,
}

impl PackedRead {
    fn start(
        layer: &[Layout],
        ids: &[u32],
        split: bool,
        async_workers: Option<usize>,
    ) -> Result<Self> {
        ensure!((1..=TOP).contains(&ids.len()), "invalid read cohort");
        let mut buffers = Vec::with_capacity(ids.len() * 2);
        let count = ids.len() * if split && ids.len() <= 2 { 3 } else { 2 };
        let mut sources = Vec::with_capacity(count);
        let mut ranges = Vec::with_capacity(count);
        let mut interleaved = Vec::new();
        for (slot, &id) in ids.iter().enumerate() {
            let layout = layer.get(id as usize).context("invalid packed expert")?;
            let Some(scales) = &layout.scales else {
                use decode_budget::{SC_SCALE_BYTES, sc_record, sc_word_bytes};
                let fractional = layout.words.bytes == sc_word_bytes(true) + SC_SCALE_BYTES;
                let bytes = sc_word_bytes(fractional);
                ensure!(
                    layout.words.bytes == bytes + SC_SCALE_BYTES,
                    "invalid SC pair"
                );
                sources.push((layout.words.file.as_ref(), layout.words.offset));
                interleaved.push(sc_record(slot, fractional).context("invalid SC slot")?);
                // SAFETY: sc_record fills both private arrays, including the
                // two marker words. No views are made before the batch joins.
                unsafe {
                    buffers.push(Array::uninitialized(&[(bytes / 4) as i32], Dtype::UInt32)?);
                    buffers.push(Array::uninitialized(
                        &[(SC_SCALE_BYTES / 2) as i32],
                        Dtype::Float16,
                    )?);
                }
                continue;
            };
            for (s, dtype) in [(&layout.words, Dtype::UInt32), (scales, Dtype::Float16)] {
                if split && let Some(mid) = decode_budget::split_at(ids.len(), s.bytes) {
                    let second = s
                        .offset
                        .checked_add(mid as u64)
                        .context("expert offset overflow")?;
                    sources.extend([(s.file.as_ref(), s.offset), (s.file.as_ref(), second)]);
                    ranges.extend([
                        [(buffers.len(), 0, mid)],
                        [(buffers.len(), mid, s.bytes - mid)],
                    ]);
                } else {
                    sources.push((s.file.as_ref(), s.offset));
                    ranges.push([(buffers.len(), 0, s.bytes)]);
                }
                let n = i32::try_from(s.bytes / dtype.item_size())?;
                // SAFETY: fresh, private arrays. Only finish exposes views after
                // successful complete reads. On error drop all.
                buffers.push(unsafe { Array::uninitialized(&[n], dtype)? });
            }
        }
        let views: Vec<_> = if interleaved.is_empty() {
            ranges.iter().map(|r| r.as_slice()).collect()
        } else {
            ensure!(ranges.is_empty(), "mixed expert layouts");
            interleaved.iter().map(|r| r.as_slice()).collect()
        };
        let batch = if let Some(workers) = async_workers {
            // SAFETY: no aliases or prior users. Each range covers a disjoint
            // part of a new buffer. ReadBatch owns the files and joins on drop.
            Some(unsafe { Array::begin_read_records(&sources, &mut buffers, &views, workers)? })
        } else {
            Array::read_records(&sources, &mut buffers, &views, 4)?;
            None
        };
        Ok(Self {
            batch,
            buffers,
            records: sources.len(),
            contiguous_sc: false,
        })
    }

    fn finish(mut self, layer: &[Layout], ids: &[u32]) -> Result<Vec<Pair>> {
        if let Some(mut batch) = self.batch.take() {
            batch.finish()?;
        }
        let buffers = self.buffers;
        if self.contiguous_sc {
            ensure!(buffers.len() == ids.len(), "incomplete SC reads");
            return sc_views(buffers);
        }
        Self::views(&buffers, layer, ids)
    }

    // Metadata-only views: callers either joined the readers or installed
    // the SC event on the default Metal queue before constructing the graph.
    fn views(buffers: &[Array], layer: &[Layout], ids: &[u32]) -> Result<Vec<Pair>> {
        let (pairs, tail) = buffers.as_chunks::<2>();
        ensure!(
            tail.is_empty() && pairs.len() == ids.len(),
            "incomplete packed reads"
        );
        let loaded = ids
            .iter()
            .zip(pairs)
            .map(|(&id, [words, scales])| {
                let layout = layer.get(id as usize).context("invalid packed expert")?;
                let cb = layout.cb;
                let fractional = cb == Codebook::Mul1 && words.shape()[0] == 2 * 245760;
                let split = if fractional { 245760 } else { 196608 };
                Ok([
                    Matrix {
                        cb,
                        fractional,
                        words: words.slice(0, 0, split)?,
                        suh: scales.slice(0, 0, 768)?,
                        svh: scales.slice(0, 768, 4864)?,
                        k: 2,
                    },
                    Matrix {
                        cb,
                        fractional,
                        words: words.slice(0, split, words.shape()[0])?,
                        suh: scales.slice(0, 4864, 8960)?,
                        svh: scales.slice(0, 8960, 9728)?,
                        k: layout.k,
                    },
                ])
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(loaded)
    }
}

pub(super) struct Prediction {
    ids: Vec<u32>,
    read: PackedRead,
}

impl Prediction {
    // Demand owns admission. Unused guesses never enter the cache. Failed
    // speculative I/O is retried by the checked demand path, for actual IDs only.
    fn fetch(
        self,
        layer: &[Layout],
        missing: &[u32],
        split: bool,
    ) -> Result<(Vec<Pair>, usize, usize)> {
        let cold: Vec<_> = missing
            .iter()
            .copied()
            .filter(|id| !self.ids.contains(id))
            .collect();
        let (loaded, mut records) = packed(layer, &cold, split)?;
        let mut ready: Vec<_> = cold.into_iter().zip(loaded).collect();
        let mut used = 0;
        if missing.iter().any(|id| self.ids.contains(id)) {
            match self.read.finish(layer, &self.ids) {
                Ok(pairs) => {
                    used = missing.len() - ready.len();
                    ready.extend(self.ids.into_iter().zip(pairs));
                }
                Err(_) => {
                    let retry: Vec<_> = missing
                        .iter()
                        .copied()
                        .filter(|id| self.ids.contains(id))
                        .collect();
                    let (pairs, n) = packed(layer, &retry, split)?;
                    records += n;
                    ready.extend(retry.into_iter().zip(pairs));
                }
            }
        }
        let result = missing
            .iter()
            .map(|id| {
                let i = ready
                    .iter()
                    .position(|(key, _)| key == id)
                    .context("missing demand read")?;
                Ok(ready.swap_remove(i).1)
            })
            .collect::<Result<Vec<_>>>()?;
        Ok((result, records, used))
    }
}

fn load(c: &Checkpoint, p: &str, ids: &[u32]) -> Result<Vec<Pair>> {
    let mut names = Vec::with_capacity(ids.len() * 6);
    for id in ids {
        for w in 1..=2 {
            let prefix = format!("{p}.experts.{id}.w{w}");
            ensure!(supported(c, &prefix), "unsupported expert {prefix}");
            for suffix in ["trellis", "suh", "svh"] {
                names.push(format!("{prefix}.{suffix}"));
            }
        }
    }
    let mut arrays = linear::checkpoint_arrays(c, &names, 4)?.into_iter();
    let cb = if c.model_type == "nemochonk" {
        Codebook::Mul1
    } else {
        Codebook::Mcg
    };
    ids.iter()
        .map(|_| {
            Ok([
                Matrix::read(&mut arrays, LATENT as i32, INNER as i32, cb)?,
                Matrix::read(&mut arrays, INNER as i32, LATENT as i32, cb)?,
            ])
        })
        .collect()
}

// Load before mutating the cache. A failed batched pread cannot publish a
// partial pair, or evict a hit needed later in the same top-10.
fn reserve<T>(
    entries: &mut Vec<(u32, T)>,
    ids: &[u32; TOP],
    capacity: usize,
    fetch: impl FnOnce(&[u32]) -> Result<Vec<T>>,
) -> Result<()> {
    let mut missing = Vec::with_capacity(TOP);
    for (i, &id) in ids.iter().enumerate() {
        ensure!(
            id < EXPERTS as u32 && !ids[..i].contains(&id),
            "invalid expert cohort"
        );
        if !entries.iter().any(|e| e.0 == id) {
            missing.push(id);
        }
    }
    let keep = retain_experts(capacity, entries.len(), TOP - missing.len())
        .context("invalid expert cache capacity")?;
    let loaded = fetch(&missing)?;
    ensure!(loaded.len() == missing.len(), "incomplete expert cohort");
    let mut loaded = loaded.into_iter();
    let mut active = Vec::with_capacity(TOP);
    for &id in ids {
        let pair = match entries.iter().position(|e| e.0 == id) {
            Some(i) => entries.remove(i),
            None => (id, loaded.next().context("missing expert pair")?),
        };
        active.push(pair);
    }
    entries.truncate(keep);
    entries.splice(..0, active);
    Ok(())
}

#[derive(Default)]
pub(super) struct Cache {
    entries: Vec<(u32, Pair)>,
    pub(super) window_slots: Option<usize>,
    pub(super) hybrid: Option<Box<super::hybrid::History>>,
    pub(super) recovered: usize,
    pub(super) c_reads: usize,
    pub(super) c_prefetch: usize,
    pub(super) c_calls: usize,
    pub(super) share: bool,
    pub(super) shared_banks: usize,
    pub(super) shared_jobs: usize,
    pub(super) c_saved_a: usize,
    pub(super) c_saved_b: usize,
    reuse: Option<Box<Reuse>>,
    prediction: Option<Prediction>,
    pub(super) prefetched: usize,
    pub(super) useful: usize,
    pub(super) joint_batches: usize,
    pub(super) overlaps: usize,
    pub(super) early_submissions: usize,
    pub(super) hits: usize,
    pub(super) seeded: usize,
    pub(super) charged: u64,
    pub(super) profile: Profile,
}

// A speculative row borrows hits and owns only its misses until verification.
// The confirmed cache is unchanged between stage and commit.
pub(super) struct Pending {
    ids: [u32; TOP],
    missing: Vec<u32>,
    loaded: Vec<Pair>,
}

struct Third<'a> {
    ids: &'a [u32; TOP],
    pred: Option<Prediction>,
    held: Vec<(u32, Pair)>,
}

#[derive(Default, Clone, Copy, serde::Serialize)]
pub(super) struct Profile {
    pub(super) router_ns: u64,
    pub(super) read_ns: u64,
    pub(super) cache_ns: u64,
    pub(super) records: usize,
    pub(super) misses: usize,
}

impl Cache {
    // Transfer handles, never copy the payload. Walk backward by row so a
    // repeatedly selected expert occupies just one slot, at its latest use.
    pub(super) fn seed_suffix(
        &mut self,
        rows: &[[u32; TOP]],
        mut loaded: HashMap<u32, (linear::Exl3Linear, linear::Exl3Linear)>,
        slots: usize,
    ) -> Result<()> {
        ensure!(
            self.entries.is_empty() && slots <= 32,
            "invalid suffix cache"
        );
        for &id in rows.iter().rev().flatten() {
            if self.entries.len() == slots {
                break;
            }
            if let Some((up, down)) = loaded.remove(&id) {
                let mut arrays = up
                    .into_nano_weights()?
                    .into_iter()
                    .chain(down.into_nano_weights()?);
                let pair = [
                    Matrix::read(&mut arrays, LATENT as i32, INNER as i32, Codebook::Mcg)?,
                    Matrix::read(&mut arrays, INNER as i32, LATENT as i32, Codebook::Mcg)?,
                ];
                self.charged += Self::charge(&pair);
                self.entries.push((id, pair));
            }
        }
        self.seeded = self.entries.len();
        Ok(())
    }

    pub(super) fn read_second(
        &mut self,
        reader: &Reader,
        p: &str,
        first: &[u32; TOP],
        second: &[u32; TOP],
    ) -> Option<Prediction> {
        let layer = reader.layers.get(p)?;
        let ids: Vec<_> = second
            .iter()
            .copied()
            .filter(|&id| {
                pipeline::second_read(first, id, self.entries.iter().any(|entry| entry.0 == id))
            })
            .collect();
        if ids.is_empty() {
            return None;
        }
        // The bundled K2 window can use the same packet views as its
        // confirmed row. Demand still handles misses caused by eviction.
        let layout = layer.get(ids[0] as usize)?;
        let read =
            if super::sc_io::contiguous(layout.scales.is_some(), layout.k, layout.words.bytes) {
                sc_read(layer, &ids, true).ok()?
            } else {
                let workers = if layout.cb == Codebook::Mul1 && layout.scales.is_some() {
                    4
                } else {
                    2
                };
                PackedRead::start(layer, &ids, reader.split, Some(workers)).ok()?
            };
        self.prefetched += ids.len();
        Some(Prediction { ids, read })
    }

    fn stage(
        &mut self,
        w: &super::generate::Weights,
        p: &str,
        ids: [u32; TOP],
        prediction: Option<Prediction>,
        held: Vec<(u32, Pair)>,
    ) -> Result<Pending> {
        let layer = w
            .reader
            .layers
            .get(p)
            .context("missing packed window layer")?;
        let hit = |id: &u32| self.entries.iter().find(|e| e.0 == *id).map(|e| &e.1);
        let missing: Vec<_> = ids.iter().copied().filter(|id| hit(id).is_none()).collect();
        let fresh;
        let demand = if held.is_empty() {
            &missing
        } else {
            fresh = missing
                .iter()
                .copied()
                .filter(|&key| !held.iter().any(|e| e.0 == key))
                .collect::<Vec<_>>();
            &fresh
        };
        let loaded = if let Some(prediction) = prediction {
            let (pairs, _, used) = prediction.fetch(layer, demand, w.reader.split)?;
            self.useful += used;
            pairs
        } else {
            packed(layer, demand, w.reader.split)?.0
        };
        let n = held.len();
        let loaded = super::hybrid::restore(&missing, held, loaded)
            .context("incomplete speculative expert batch")?;
        self.recovered += n;
        Ok(Pending {
            ids,
            missing,
            loaded,
        })
    }

    pub(super) fn window(
        &mut self,
        w: &super::generate::Weights,
        p: &str,
        latent: &Array,
        a: [u32; TOP],
        b: [u32; TOP],
    ) -> Result<([Array; 2], Pending)> {
        self.window_with(w, p, latent, [a, b], None, None)
    }

    fn window_with(
        &mut self,
        w: &super::generate::Weights,
        p: &str,
        latent: &Array,
        [a, b]: [[u32; TOP]; 2],
        mut extra: Option<&mut Third<'_>>,
        plan: Option<&share::Plan>,
    ) -> Result<([Array; 2], Pending)> {
        let prediction = if w.parallel_reads {
            self.read_second(&w.reader, p, &a, &b)
        } else {
            None
        };
        let mut held = Vec::new();
        let single;
        let first_latent = if plan.is_some() || w.joint_experts {
            latent
        } else {
            single = latent.slice(0, 0, 1)?;
            &single
        };
        let first = if w.joint_experts {
            self.prepare(w, p, &a, 32, None, None)?;
            None
        } else if w.parallel_reads
            && w.sc_decode().is_some()
            && let Some((first, upload)) =
                self.enqueue_sc_block(w, p, first_latent, &a, plan.map(|s| &s.blocks[0]))?
        {
            // Schedule behind the upload fence; only a completed first
            // route may affect which entries the speculative route finds.
            Array::async_eval_all(&[&first])?;
            if let Some(c) = extra.take() {
                c.pred = self.prefetch_third(&w.reader, p, &a, &b, c.ids);
                let capture = Some(((&b, &mut held), Some((c.ids, &mut c.held))));
                self.complete_with(upload, w.layer_limit, capture)?;
            } else {
                let capture = self.hybrid.is_some().then_some(((&b, &mut held), None));
                self.complete_with(upload, w.layer_limit, capture)?;
            }
            Some(first)
        } else {
            let first = if let Some(s) = plan {
                self.prepare(w, p, &a, 32, None, None)?;
                let ready = self.entries[..TOP].iter().map(|e| &e.1).collect::<Vec<_>>();
                shared::project(latent, &ready, &s.blocks[0])?
            } else {
                self.forward(w, p, first_latent, &a, 32)?
            };
            Array::async_eval_all(&[&first])?;
            Some(first)
        };
        // Resolve hits *after* admitting a: this also accounts for evictions.
        if let Some(c) = extra {
            c.pred = self.prefetch_third(&w.reader, p, &a, &b, c.ids);
        }
        let pending = self.stage(w, p, b, prediction, held)?;
        let mut cold = pending.loaded.iter();
        let rows = b
            .iter()
            .map(|id| {
                self.entries
                    .iter()
                    .find(|e| e.0 == *id)
                    .map(|e| &e.1)
                    .or_else(|| cold.next())
            })
            .collect::<Option<Vec<_>>>()
            .context("missing speculative expert")?;
        let outputs = if let Some(s) = plan {
            let first = first.context("missing shared A")?;
            let b = &s.blocks[1];
            // A fully shared B has no new work. The alias is skipped by restore.
            let second = if b.length > 0 {
                shared::project(latent, &rows, b)?
            } else {
                first.try_clone()?
            };
            [first, second]
        } else if let Some(first) = first {
            [
                first,
                project_subset(
                    &latent.slice(0, 1, 2)?,
                    &rows,
                    w.expert_rotations,
                    w.sc_decode().is_some(),
                )?,
            ]
        } else {
            let pairs = std::array::from_fn::<_, { 2 * TOP }, _>(|i| {
                if i < TOP {
                    &self.entries[i].1
                } else {
                    rows[i - TOP]
                }
            });
            let out = project_joint(latent, &pairs)?;
            self.joint_batches += 1;
            [
                out.slice(0, 0, TOP as i32)?,
                out.slice(0, TOP as i32, (2 * TOP) as i32)?,
            ]
        };
        Ok((outputs, pending))
    }

    fn prefetch_third(
        &mut self,
        reader: &Reader,
        p: &str,
        a: &[u32; TOP],
        b: &[u32; TOP],
        c: &[u32; TOP],
    ) -> Option<Prediction> {
        // Every B expert will be resident after B. Mask it with a known A hit.
        let wanted = c.map(|id| if b.contains(&id) { a[0] } else { id });
        let pred = self.read_second(reader, p, a, &wanted)?;
        self.c_prefetch += pred.ids.len();
        Some(pred)
    }

    pub(super) fn trio(
        &mut self,
        w: &super::generate::Weights,
        p: &str,
        z: &Array,
        [a, b, c]: [[u32; TOP]; 3],
    ) -> Result<([Array; 3], [Pending; 2])> {
        ensure!(
            self.hybrid.is_some() && w.parallel_reads && z.shape() == [3, LATENT as i32],
            "invalid triple"
        );
        let mut third = Third {
            ids: &c,
            pred: None,
            held: Vec::new(),
        };
        let plan = if self.share {
            ensure!(
                !w.joint_experts && w.expert_rotations && w.sc_decode().is_some(),
                "shared mode"
            );
            let plan = share::plan([a, b, c]).context("invalid shared routes")?;
            Some(plan)
        } else {
            None
        };
        let pair;
        let latent = if plan.is_some() {
            z
        } else {
            pair = z.slice(0, 0, 2)?;
            &pair
        };
        let ([x, y], second) =
            self.window_with(w, p, latent, [a, b], Some(&mut third), plan.as_ref())?;
        if plan.as_ref().is_none_or(|s| s.blocks[1].length != 0) {
            Array::async_eval_all(&[&y])?;
        }
        let Third { pred, held, .. } = third;
        let history = self.hybrid.as_deref().context("missing hybrid")?;
        ensure!(history.decoding, "third row during prefill");
        let hits = {
            // Before B is committed all ten of its inputs are available,
            // either in A's live cache or in B's privately staged misses.
            c.map(|id| {
                self.entries
                    .iter()
                    .find(|e| e.0 == id)
                    .map(|e| &e.1)
                    .or_else(|| {
                        second
                            .missing
                            .iter()
                            .position(|&k| k == id)
                            .and_then(|i| second.loaded.get(i))
                    })
            })
        };
        let missing: Vec<_> = c
            .into_iter()
            .zip(hits)
            .filter_map(|(id, hit)| hit.is_none().then_some(id))
            .collect();
        let fresh;
        let demand = if held.is_empty() {
            &missing
        } else {
            fresh = missing
                .iter()
                .copied()
                .filter(|id| !held.iter().any(|e| e.0 == *id))
                .collect();
            &fresh
        };
        let layer = w.reader.layers.get(p).context("missing third layer")?;
        let loaded = if let Some(pred) = pred {
            let (pairs, _, used) = pred.fetch(layer, demand, w.reader.split)?;
            self.useful += used;
            pairs
        } else {
            packed(layer, demand, w.reader.split)?.0
        };
        self.c_saved_a += held.len();
        let loaded = super::hybrid::restore(&missing, held, loaded).context("incomplete third")?;
        self.c_reads += demand.len();
        self.c_calls += 1;
        let mut cold = loaded.iter();
        let choices = hits
            .into_iter()
            .map(|hit| hit.or_else(|| cold.next()))
            .collect::<Option<Vec<_>>>()
            .context("missing third expert")?;
        ensure!(cold.len() == 0, "stale third batch");
        let outputs = if let Some(plan) = plan {
            let block = &plan.blocks[2];
            let out = if block.length == 0 {
                x.try_clone()?
            } else {
                shared::project(z, &choices, block)?
            };
            let restored = shared::restore(&plan, [&x, &y, &out])?;
            for block in plan.blocks {
                self.shared_banks += block.banks;
                self.shared_jobs += block.jobs;
            }
            restored
        } else {
            [
                x,
                y,
                project_subset(&z.slice(0, 2, 3)?, &choices, w.expert_rotations, true)?,
            ]
        };
        Ok((
            outputs,
            [
                second,
                Pending {
                    ids: c,
                    missing,
                    loaded,
                },
            ],
        ))
    }

    pub(super) fn commit(&mut self, pending: Pending, limit: u64) -> Result<()> {
        self.commit_with(pending, limit, None)
    }

    pub(super) fn commit_prefix(
        &mut self,
        [b, mut c]: [Pending; 2],
        count: usize,
        limit: u64,
    ) -> Result<()> {
        ensure!(matches!(count, 1 | 2), "invalid accepted prefix");
        if count == 1 {
            return self.commit(b, limit);
        }
        let mut evicted = Vec::new();
        let capture = Some(((&c.ids, &mut evicted), None));
        self.commit_with(b, limit, capture)?;
        if !evicted.is_empty() {
            self.c_saved_b += evicted.len();
            let now: Vec<_> = c
                .ids
                .iter()
                .copied()
                .filter(|id| !self.entries.iter().any(|e| e.0 == *id))
                .collect();
            c.loaded = super::hybrid::reconcile(&now, &c.missing, evicted, c.loaded)
                .context("stale third admission")?;
            c.missing = now;
        }
        self.commit(c, limit)
    }

    fn commit_with(
        &mut self,
        pending: Pending,
        limit: u64,
        capture: super::hybrid::Capture<'_, Pair>,
    ) -> Result<()> {
        let capacity = self.reserve_capacity();
        reserve(&mut self.entries, &pending.ids, capacity, |ids| {
            ensure!(ids == pending.missing, "stale speculative cache");
            Ok(pending.loaded)
        })?;
        self.hits += TOP - pending.missing.len();
        self.early_submissions += 1;
        self.retain(true, limit, capture)
    }

    pub(super) fn predict(&mut self, reader: &Reader, p: &str, ids: &[u32; TOP]) -> Result<()> {
        let Some(layer) = reader.layers.get(p) else {
            return Ok(());
        };
        ensure!(self.prediction.is_none(), "duplicate layer prediction");
        let ids: Vec<_> = ids
            .iter()
            .copied()
            .filter(|id| !self.entries.iter().any(|e| e.0 == *id))
            .take(pipeline::AHEAD)
            .collect();
        if !ids.is_empty()
            && let Ok(read) = PackedRead::start(layer, &ids, false, Some(2))
        {
            self.prefetched += ids.len();
            self.profile.records += read.records;
            self.prediction = Some(Prediction { ids, read });
        }
        Ok(())
    }

    pub(super) fn slots(&self, fixed: usize) -> usize {
        self.window_slots
            .unwrap_or_else(|| self.reuse.as_ref().map_or(fixed, |r| r.slots))
    }
    fn reserve_capacity(&self) -> usize {
        // Hold the previous tail until the frequency filter chooses its victims.
        self.window_slots.unwrap_or(pipeline::MAX_SLOTS) + TOP * usize::from(self.hybrid.is_some())
    }

    pub(super) fn resize_hybrid(&mut self, cap: usize) -> Result<()> {
        ensure!((40..=96).contains(&cap), "hybrid budget");
        let h = self.hybrid.as_mut().context("missing prompt history")?;
        ensure!(!h.decoding, "repeated prompt boundary");
        h.start();
        self.window_slots = Some(cap);
        self.entries.truncate(cap);
        self.charged = self.entries.iter().map(|(_, p)| Self::charge(p)).sum();
        Ok(())
    }
    pub(super) fn len(&self) -> usize {
        self.entries.len()
    }

    fn charge(pair: &Pair) -> u64 {
        if pair[1].fractional {
            decode_budget::FRACTIONAL
        } else if pair[1].k == 1 {
            decode_budget::SMALL
        } else {
            decode_budget::LARGE
        }
    }

    fn prepare(
        &mut self,
        w: &super::generate::Weights,
        p: &str,
        ids: &[u32; TOP],
        capacity: usize,
        start: Option<Instant>,
        demand: Option<(Vec<u32>, PackedRead)>,
    ) -> Result<()> {
        let limit = w.layer_limit;
        ensure!(
            limit >= TOP as u64 * decode_budget::LARGE,
            "expert cache cannot hold top-10"
        );
        let plan = w.pipeline;
        let capacity = if plan.adaptive() {
            self.reserve_capacity()
        } else {
            capacity
        };
        let prediction = self.prediction.take();
        let mut read_ns = 0;
        reserve(&mut self.entries, ids, capacity, |missing| {
            let read = w.profile.then(Instant::now);
            let layer = w.reader.layers.get(p);
            let (loaded, records) = match layer {
                Some(layouts) => {
                    if let Some((ids, read)) = demand {
                        ensure!(ids == missing, "stale concurrent demand");
                        let records = read.records;
                        (read.finish(layouts, missing)?, records)
                    } else if let Some(prediction) = prediction {
                        let (pairs, n, used) =
                            prediction.fetch(layouts, missing, w.reader.split)?;
                        self.useful += used;
                        (pairs, n)
                    } else if w.checkpoint.bits == Some(2.12) && w.sc_decode().is_some() {
                        sc_pairs(layouts, missing)?
                    } else {
                        packed(layouts, missing, w.reader.split)?
                    }
                }
                None => (load(&w.checkpoint, p, missing)?, 6 * missing.len()),
            };
            if let Some(t) = read {
                read_ns = t.elapsed().as_nanos() as u64;
                self.profile.read_ns += read_ns;
                self.profile.records += records;
                self.profile.misses += missing.len();
            }
            self.hits += TOP - missing.len();
            Ok(loaded)
        })?;
        self.retain(plan.adaptive(), limit, None)?;
        if let Some(t) = start {
            self.profile.cache_ns += (t.elapsed().as_nanos() as u64).saturating_sub(read_ns);
        }
        Ok(())
    }

    pub(super) fn enqueue_sc(
        &mut self,
        w: &super::generate::Weights,
        p: &str,
        latent: &Array,
        ids: &[u32; TOP],
    ) -> Result<Option<(Array, ScPending)>> {
        self.enqueue_sc_block(w, p, latent, ids, None)
    }

    fn enqueue_sc_block(
        &mut self,
        w: &super::generate::Weights,
        p: &str,
        latent: &Array,
        ids: &[u32; TOP],
        block: Option<&share::Block>,
    ) -> Result<Option<(Array, ScPending)>> {
        use super::sc_io::{BYTES, SCALES, WORDS, cohort};
        if w.sc_decode().is_none()
            || w.checkpoint.bits != Some(2.12)
            || w.pipeline != pipeline::Pipeline::Scheduled
            || !w.expert_rotations
        {
            return Ok(None);
        }
        let Some(layer) = w.reader.layers.get(p) else {
            return Ok(None);
        };
        ensure!(
            w.layer_limit >= decode_budget::LARGE * TOP as u64,
            "expert cache too small"
        );
        let hits = ids.map(|id| self.entries.iter().find(|e| e.0 == id).map(|e| &e.1));
        let plan =
            cohort(ids, std::array::from_fn(|i| hits[i].is_some())).context("invalid SC route")?;
        if plan.count == 0 {
            return Ok(None);
        }
        let start = w.profile.then(Instant::now);
        let missing = plan.cold[..plan.count].to_vec();
        let separate = layer.first().is_some_and(|l| l.scales.is_some());
        let records = plan.count * if separate { 2 } else { 1 };
        let mut sources = Vec::with_capacity(records);
        let mut buffers = Vec::with_capacity(records);
        for &id in &missing {
            let layout = layer.get(id as usize).context("invalid SC expert")?;
            let span = &layout.words;
            ensure!(
                layout.cb == Codebook::Mul1 && layout.k == 2 && layout.scales.is_some() == separate,
                "invalid SC record"
            );
            let bytes = if separate { WORDS } else { BYTES };
            ensure!(span.bytes == bytes, "invalid SC words");
            sources.push((Arc::clone(&span.file), span.offset));
            // SAFETY: fresh full allocation, read completely or cleared before
            // consumption. No pointer is reused at a later step.
            buffers.push(unsafe { Array::uninitialized(&[(bytes / 4) as i32], Dtype::UInt32)? });
            if let Some(scales) = &layout.scales {
                ensure!(scales.bytes == SCALES, "invalid SC scales");
                sources.push((Arc::clone(&scales.file), scales.offset));
                // SAFETY: the same private batch owns and fills this buffer.
                buffers
                    .push(unsafe { Array::uninitialized(&[(SCALES / 2) as i32], Dtype::Float16)? });
            }
        }
        // SAFETY: only metadata views and lazy GPU operations below. Insert a
        // wait on the same default stream before constructing the graph.
        // The owner joins before publishing.
        let upload = unsafe { array::ScUpload::begin(sources, &mut buffers, 0)? };
        let loaded = if separate {
            PackedRead::views(&buffers, layer, &missing)?
        } else {
            sc_views(buffers)?
        };
        let active = hits
            .iter()
            .zip(plan.origin)
            .map(|(hit, slot)| {
                hit.or_else(|| loaded.get(slot))
                    .context("missing SC expert")
            })
            .collect::<Result<Vec<_>>>()?;
        let output = if let Some(block) = block {
            shared::project(latent, &active, block)?
        } else {
            project_subset(latent, &active, true, true)?
        };
        let batch = Pending {
            ids: *ids,
            missing,
            loaded,
        };
        Ok(Some((
            output,
            ScPending {
                upload,
                batch,
                start,
                records,
            },
        )))
    }

    pub(super) fn complete_sc(&mut self, item: ScPending, limit: u64) -> Result<()> {
        self.complete_with(item, limit, None)
    }
    fn complete_with(
        &mut self,
        item: ScPending,
        limit: u64,
        capture: super::hybrid::Capture<'_, Pair>,
    ) -> Result<()> {
        item.upload.finish()?;
        let batch = item.batch;
        if let Some(begin) = item.start {
            // This interval includes overlapping graph construction.
            self.profile.read_ns += begin.elapsed().as_nanos() as u64;
            self.profile.misses += batch.missing.len();
            self.profile.records += item.records;
        }
        let capacity = self.reserve_capacity();
        reserve(&mut self.entries, &batch.ids, capacity, |missing| {
            ensure!(missing == batch.missing, "SC resident set changed");
            Ok(batch.loaded)
        })?;
        self.hits += TOP - batch.missing.len();
        self.retain(true, limit, capture)
    }

    pub(super) fn forward(
        &mut self,
        w: &super::generate::Weights,
        p: &str,
        latent: &Array,
        ids: &[u32; TOP],
        capacity: usize,
    ) -> Result<Array> {
        let start = w.profile.then(Instant::now);
        // Start only confirmed misses. Keep the private buffers guarded until
        // reserve joins the read, even when launching the resident GPU work fails.
        let mut demand = None;
        if matches!(
            w.pipeline,
            pipeline::Pipeline::Concurrent | pipeline::Pipeline::Warm
        ) && let Some(layer) = w.reader.layers.get(p)
        {
            let cold: Vec<_> = ids
                .iter()
                .copied()
                .filter(|id| !self.entries.iter().any(|e| e.0 == *id))
                .collect();
            if pipeline::can_overlap(TOP - cold.len(), cold.len()) {
                let read = PackedRead::start(layer, &cold, w.reader.split, Some(4))?;
                demand = Some((cold, read));
            }
        }
        let hot = if w.pipeline.overlap() {
            self.launch_hot(latent, ids, w.expert_rotations)?
        } else {
            None
        };
        self.prepare(w, p, ids, capacity, start, demand)?;
        let active = &self.entries[..TOP];
        if let Some((ranks, resident)) = hot {
            let mut rows = ranks;
            let n = rows.len();
            for i in 0..TOP {
                if !rows[..n].contains(&i) {
                    rows.push(i);
                }
            }
            let cold: Vec<_> = rows[n..].iter().map(|&i| &active[i].1).collect();
            let fetched = project_subset(latent, &cold, w.expert_rotations, false)?;
            let mut restore = [0u32; TOP];
            for (row, &i) in rows.iter().enumerate() {
                restore[i] = row as u32;
            }
            self.overlaps += 1;
            return Array::concatenate(&[&resident, &fetched], 0)?
                .take(&Array::from_u32(&restore, &[TOP as i32])?, 0);
        }
        project_subset(
            latent,
            &std::array::from_fn::<_, TOP, _>(|i| &active[i].1),
            w.expert_rotations,
            w.sc_decode().is_some(),
        )
    }

    fn retain(
        &mut self,
        adaptive: bool,
        limit: u64,
        capture: super::hybrid::Capture<'_, Pair>,
    ) -> Result<()> {
        // reserve() already puts the newest cohort first in router order.
        if let Some(h) = &mut self.hybrid {
            ensure!(adaptive, "unexpected pipeline");
            h.update(
                &mut self.entries,
                self.window_slots.context("missing capacity")?,
                capture,
            );
        } else if adaptive {
            self.reuse
                .get_or_insert_with(Default::default)
                .update(&mut self.entries);
        }
        self.charged = self
            .entries
            .iter()
            .map(|(_, pair)| Self::charge(pair))
            .sum();
        ensure!(
            self.hybrid.is_none() || self.charged <= limit,
            "hybrid exceeded budget"
        );
        while self.charged > limit {
            let (_, evicted) = self.entries.pop().context("empty expert cache")?;
            self.charged -= Self::charge(&evicted);
        }
        Ok(())
    }

    fn launch_hot(
        &self,
        latent: &Array,
        ids: &[u32; TOP],
        rotations: bool,
    ) -> Result<Option<(Vec<usize>, Array)>> {
        let mut ranks = Vec::with_capacity(TOP);
        let mut hot = Vec::with_capacity(TOP);
        for (i, &id) in ids.iter().enumerate() {
            if let Some((_, pair)) = self.entries.iter().find(|e| e.0 == id) {
                ranks.push(i);
                hot.push(pair);
            }
        }
        if !pipeline::can_overlap(hot.len(), TOP - hot.len()) {
            return Ok(None);
        }
        let output = project_subset(latent, &hot, rotations, false)?;
        Array::async_eval_all(&[&output])?;
        Ok(Some((ranks, output)))
    }
}

// Both rows stay in router order. Only the two reductions after W2 mix slots.
fn project_joint(latent: &Array, rows: &[&Pair; 2 * TOP]) -> Result<Array> {
    ensure!(latent.shape() == [2, LATENT as i32], "invalid joint latent");
    let h = batch(latent, &rows.map(|p| &p[0]), true)?;
    batch(&h, &rows.map(|p| &p[1]), true)
}

// No reduction across experts: apply the same projections to each subset
// and undo the K grouping before restoring the complete router order.
fn project_subset(latent: &Array, rows: &[&Pair], rotations: bool, tune_sc: bool) -> Result<Array> {
    let len = rows.len();
    ensure!((1..=TOP).contains(&len), "invalid expert subset");
    // SC has a uniform down projection. Preserve router order directly.
    if rows[0][0].cb == Codebook::Mul1 {
        let up = std::array::from_fn::<_, TOP, _>(|i| &rows[i.min(len - 1)][0]);
        let down = std::array::from_fn::<_, TOP, _>(|i| &rows[i.min(len - 1)][1]);
        let h = batch_plan(latent, &up[..len], rotations, tune_sc)?;
        let h = if rotations { h } else { relu2(&h, true)? };
        return batch_plan(&h, &down[..len], rotations, tune_sc);
    }
    let mut indices = [0; TOP];
    let order = &mut indices[..len];
    for (i, slot) in order.iter_mut().enumerate() {
        *slot = i;
    }
    order.sort_unstable_by_key(|&i| rows[i][1].k);
    let split = order.partition_point(|&i| rows[i][1].k == 1);
    let mut restore = [0u32; TOP];
    for (row, &i) in order.iter().enumerate() {
        restore[i] = row as u32;
    }
    let w1 = indices.map(|i| &rows[i][0]);
    let w2 = indices.map(|i| &rows[i][1]);
    let h = batch(latent, &w1[..len], rotations)?;
    let h = if rotations { h } else { relu2(&h, true)? };
    let n = len as i32;
    let y = if split == 0 || split == len {
        batch(&h, &w2[..len], rotations)?
    } else {
        let a = batch(&h.slice(0, 0, split as i32)?, &w2[..split], rotations)?;
        let b = batch(&h.slice(0, split as i32, n)?, &w2[split..len], rotations)?;
        Array::concatenate(&[&a, &b], 0)?
    };
    y.take(&Array::from_u32(&restore[..len], &[n])?, 0)
}

// Each SIMD group transforms one H128 block. Bind the scales without
// gathering them. W1 output includes the routed activation, W2 does not.
fn rotate(x: &Array, scales: &[&Array], width: i32, input: bool) -> Result<Array> {
    let grid = super::rotation_grid(scales.len(), width).context("invalid rotation grid")?;
    let n = grid[1];
    let bindings = if scales.len() == 2 * TOP {
        2 * TOP
    } else {
        TOP
    };
    let two_latents = bindings == 2 * TOP && input && width == LATENT as i32;
    let rows = if two_latents { 2 } else { n };
    ensure!(
        x.dtype() == Dtype::Float32
            && (x.shape() == [rows, width]
                || (bindings == TOP && input && x.shape() == [1, width]))
            && scales
                .iter()
                .all(|s| s.shape() == [width] && s.dtype() == Dtype::Float16),
        "invalid expert rotation"
    );
    let activate = !input && width == INNER as i32;
    let mut key = [0; 16];
    key[..2].copy_from_slice(&[width.into(), i64::from(input)]);
    key[2] = bindings as i64;
    let kernel = array::prepared_kernel("nemo_expert_rotate", key, || {
        let mut header = linear::LANE_HADAMARD_HEADER.to_owned();
        if two_latents {
            header.push_str(&format!("\n#define NEMO_TWO_LATENTS {TOP}u\n"));
        }
        if activate {
            // Same radix order with a float scratch buffer for the W1 fallback.
            header.push_str(&linear::LANE_HADAMARD_HEADER.replace("half", "float"));
        }
        header.push_str(&format!("#define WIDTH {width}u\n#define INPUT_ROTATION {}\n#define ACTIVATE {}\n#define SCALE_BITS {}u\n",u8::from(input),u8::from(activate),(1./128f32.sqrt()).to_bits()));
        let mut names = vec!["x".to_owned()];
        let mut source = String::from(
            "const device half* scales = scale0;\nswitch(threadgroup_position_in_grid.y) {\n",
        );
        for i in 0..bindings {
            names.push(format!("scale{i}"));
            source.push_str(&format!("case {i}u: scales = scale{i}; break;\n"));
        }
        source.push_str("}\n");
        source.push_str(include_str!("../../shaders/nemo_expert_rotation.metal"));
        array::PreparedKernel::new(
            &format!("nemo_rotate_{width}_{}_{bindings}", u8::from(input)),
            &names.iter().map(String::as_str).collect::<Vec<_>>(),
            &["y"],
            &header,
            &source,
        )
    })?;
    let mut inputs = [x; 2 * TOP + 1];
    inputs[1..].fill(scales[0]);
    inputs[1..=scales.len()].copy_from_slice(scales);
    let dtype = if input {
        Dtype::Float16
    } else {
        Dtype::Float32
    };
    Ok(kernel
        .run(
            &inputs[..=bindings],
            &[&[n, width]],
            &[dtype],
            grid,
            [8, 1, 1],
        )?
        .remove(0))
}

/// One independent scalar QMV per grid row. Only the weight pointer varies.
/// The grid never launches a padded row; unused Metal bindings alias row 0.
fn batch(x: &Array, matrices: &[&Matrix], rotations: bool) -> Result<Array> {
    batch_plan(x, matrices, rotations, false)
}

fn batch_plan(x: &Array, matrices: &[&Matrix], rotations: bool, tune_sc: bool) -> Result<Array> {
    let joint = matrices.len() == 2 * TOP && rotations;
    ensure!(
        joint || (1..=TOP).contains(&matrices.len()),
        "invalid expert batch"
    );
    let bindings = if joint { 2 * TOP } else { TOP };
    let n = matrices.len() as i32;
    let first = matrices[0];
    let (input, output, k) = (first.suh.shape()[0], first.svh.shape()[0], first.k);
    let fractional = first.fractional;
    let mixed = joint && input == INNER as i32;
    let rows = if joint && !mixed { 2 } else { n };
    ensure!(
        (x.shape() == [rows, input] || (!joint && x.shape() == [1, input]))
            && matrices.iter().all(|m| m.cb == first.cb
                && (mixed || m.k == k)
                && m.suh.shape() == [input]
                && m.svh.shape() == [output]
                && m.fractional == fractional
                && if fractional {
                    !joint
                        && m.cb == Codebook::Mul1
                        && m.k == 2
                        && matches!((input, output), (768, 4096) | (4096, 768))
                        && m.words.shape() == [245760]
                } else {
                    super::expert_words(input, output, m.k)
                        .is_some_and(|len| m.words.shape() == [len])
                }
                && m.words.dtype() == Dtype::UInt32),
        "invalid grouped expert projection"
    );
    let join = |arrays: &[&Array], width| Array::concatenate(arrays, 0)?.reshape(&[n, width]);
    let suh = matrices.iter().map(|m| &m.suh).collect::<Vec<_>>();
    let svh = matrices.iter().map(|m| &m.svh).collect::<Vec<_>>();
    let joined = if rotations {
        None
    } else {
        Some(join(&svh, output)?)
    };
    let xhat = if rotations {
        rotate(x, &suh, input, true)?
    } else {
        let suh = join(&suh, input)?;
        x.astype(Dtype::Float16)?
            .mul(&suh)?
            .reshape(&[n, input / 128, 128])?
            .hadamard_transform(Some(1. / 128f32.sqrt()))?
            .reshape(&[-1])?
    };
    let sg = if array::is_m5_gpu()? { 8 } else { 4 };
    let splits = if fractional {
        1 // Match the single SIMD reduction of packed::raw.
    } else {
        contracts::exl3_projection_splits(input as u32, output as u32).context("invalid split")?
            as i32
    };
    let mut key = [0i64; 16];
    let k = if mixed { 0 } else { k };
    key[..5].copy_from_slice(&[input, output, k, sg, splits].map(i64::from));
    key[5] = i64::from(rotations);
    key[6] = bindings as i64;
    let cb = first.cb as u32;
    key[7] = cb.into();
    key[8] = fractional.into();
    let columns = fractional && rotations && tune_sc && sg == 8;
    key[9] = columns.into();
    let packets = tune_sc
        && rotations
        && sg == 8
        && !fractional
        && first.cb == Codebook::Mul1
        && k == 2
        && n == TOP as i32
        && matches!((input, output, splits), (768, 4096, 1) | (4096, 768, 8));
    key[10] = packets.into();
    let kernel = array::prepared_kernel("nemo_expert_qmv", key, || {
        let lane = u8::from(rotations);
        let bits = if mixed {
            "slot_bits".to_owned()
        } else {
            k.to_string()
        };
        let mut header = linear::codebook_header(first.cb)
            + &format!(
                "\n#define MLXL3_QMV_LANE_ORDER {lane}\n#define MLXL3_QMV_NT 4u\n#define MLXL3_QMV_MB 1u\n#define MLXL3_MATRIX_ROWS {bindings}u\n#define MLXL3_QMV_SG {sg}u\n#define MLXL3_K_BITS uint({bits})\n#define MLXL3_FUSE_OUTPUT 0\n#define K {bits}\n#define CB {}\n#define PACKED_U32 (8 * K)\n#define INPUT_DIMS {input}\n#define TILES_K {}\n#define TILES_N {}\n#define N_SPLITS {splits}\n#define OUTPUT_DIMS {output}\n",
                cb,
                input / 16,
                output / 16
            );
        let mut names = vec!["xhat".to_owned(), "svh".to_owned()];
        let mut source = String::from(
            "const device uint* trellis = bank0;\nswitch(threadgroup_position_in_grid.y) {\n",
        );
        for i in 0..bindings {
            names.push(format!("bank{i}"));
            source.push_str(&format!("case {i}u: trellis = bank{i}; break;\n"));
        }
        source.push_str("}\n");
        if mixed {
            names.push("rates".to_owned());
            source.push_str("const int slot_bits = int(rates[threadgroup_position_in_grid.y]);\n");
        }
        if packets {
            header.push_str(include_str!("../../shaders/nemo_sc_index.h"));
            source.push_str(include_str!("../../shaders/nemo_expert_k2.metal"));
        } else if columns {
            header.push_str(include_str!("../../shaders/nemo_sc_index.h"));
            source.push_str(include_str!("../../shaders/nemo_expert_column.metal"));
        } else if fractional {
            let inverse = crate::codec::permutation_inverse()
                .map(|v| v.to_string())
                .join(",");
            header.push_str(&format!("constant ushort exl3_inv[256]={{{inverse}}};\n"));
            source.push_str(include_str!("../../shaders/nemo_expert_fractional.metal"));
        } else {
            source.push_str(include_str!("../../shaders/_qmv_tile_kernel.metal"));
        }
        array::PreparedKernel::new(
            &format!(
                "nemo_expert_{cb}_{input}_{output}_{k}_{sg}_{splits}_{lane}_{bindings}_{}_{}_{}",
                u8::from(fractional),
                u8::from(columns),
                u8::from(packets)
            ),
            &names.iter().map(String::as_str).collect::<Vec<_>>(),
            &["yhat"],
            &header,
            &source,
        )
    })?;
    // The product has MLXL3_FUSE_OUTPUT=0; svh is only a placeholder here.
    let mut inputs = vec![&xhat, joined.as_ref().unwrap_or(&first.svh)];
    inputs.extend((0..bindings).map(|i| &matrices.get(i).copied().unwrap_or(first).words));
    let rates;
    if mixed {
        let bits = std::array::from_fn::<_, { 2 * TOP }, _>(|i| matrices[i].k as u32);
        rates = Array::from_u32(&bits, &[n])?;
        inputs.push(&rates);
    }
    let (grid, group) = if fractional {
        let width = if columns { 8 } else { 1 };
        ([output / width * 32, n, 1], [32, 1, 1])
    } else {
        ([output / 64 * sg * 32, n, splits], [sg * 32, 1, 1])
    };
    let partials = kernel
        .run(
            &inputs,
            &[&[n, splits, output]],
            &[Dtype::Float32],
            grid,
            group,
        )?
        .remove(0);
    let sum = if splits == 1 {
        partials.reshape(&[n, output])?
    } else {
        partials.sum(1, false)?
    };
    if rotations {
        return rotate(&sum, &svh, output, false);
    }
    let svh = joined.context("missing joined output scales")?;
    if input == LATENT as i32 {
        return linear::nemo_w1_output(&sum, &svh);
    }
    sum.astype(Dtype::Float16)?
        .reshape(&[n, output / 128, 128])?
        .hadamard_transform(Some(1. / 128f32.sqrt()))?
        .reshape(&[n, output])?
        .mul(&svh)?
        .astype(Dtype::Float32)
}

#[cfg(test)]
pub(super) fn check_sc_upload(
    w: &mut super::generate::Weights,
    p: &str,
    latent: &Array,
    ids: [u32; TOP],
    expected: &Array,
) -> Result<()> {
    let mut cache = Cache::default();
    let bad = tempfile::tempdir()?;
    let write_only = File::create(bad.path().join("denied"))?;
    let target = ids[9] as usize;
    let layout = &mut w.reader.layers.get_mut(p).unwrap()[target].words;
    write_only.set_len(1_592_328)?;
    let old = (Arc::clone(&layout.file), layout.offset);
    layout.file = Arc::new(write_only);
    layout.offset = 0;
    let (failed, pending) = cache.enqueue_sc(w, p, latent, &ids)?.unwrap();
    failed.async_eval()?;
    let failure = cache.complete_sc(pending, w.layer_limit).unwrap_err();
    assert!(failure.to_string().contains("preadv failed"), "{failure}");
    assert_eq!((cache.entries.len(), cache.hits, cache.charged), (0, 0, 0));
    drop(failed);
    array::synchronize()?;
    let layout = &mut w.reader.layers.get_mut(p).unwrap()[target].words;
    (layout.file, layout.offset) = old;
    if w.shared_k2 {
        shared::check(w, p, latent, ids)?;
    }
    let (actual, pending) = cache.enqueue_sc(w, p, latent, &ids)?.unwrap();
    actual.async_eval()?;
    assert!(cache.entries.is_empty());
    cache.complete_sc(pending, w.layer_limit)?;
    super::generate::identical(expected, &actual, &[10, 768])?;
    assert!(cache.enqueue_sc(w, p, latent, &ids)?.is_none());
    let mut mixed = ids;
    mixed[1] = 499;
    mixed[6] = 378;
    mixed.swap(3, 8);
    let (new, pending) = cache.enqueue_sc(w, p, latent, &mixed)?.unwrap();
    new.async_eval()?;
    let first = cache.entries.iter().map(|e| e.0).collect::<Vec<_>>();
    assert_eq!(first, ids);
    cache.complete_sc(pending, w.layer_limit)?;
    assert_eq!(cache.hits, 8);
    for (i, &id) in mixed.iter().enumerate() {
        assert_eq!(cache.entries[i].0, id);
        for (j, m) in cache.entries[i].1.iter().enumerate() {
            for (name, a) in [("suh", &m.suh), ("svh", &m.svh), ("trellis", &m.words)] {
                let key = format!("{p}.experts.{id}.w{}.{name}", j + 1);
                let bytes = w.checkpoint.tensors[&key].read_bytes()?;
                assert!(!bytes.is_empty() && bytes == a.to_bytes()?, "{key}");
            }
        }
    }
    super::generate::identical(&w.individual(p, latent, mixed)?, &new, &[10, 768])?;
    assert!(cache.enqueue_sc(w, p, latent, &[0; TOP]).is_err());
    assert!(cache.enqueue_sc(w, p, latent, &[u32::MAX; TOP]).is_err());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "physical M5 required"]
    fn sc_upload_waits_and_drains() -> Result<()> {
        use std::io::Write;
        const N: usize = 1_592_328 / 4;
        let bytes = (0..N as u32)
            .flat_map(|x| (x + 5).to_le_bytes())
            .collect::<Vec<_>>();
        let mut file = tempfile::tempfile()?;
        file.write_all(&[255, 255])?;
        file.write_all(&bytes)?;
        let file = Arc::new(file);
        let expected = Array::from_bytes(&bytes, &[N as i32], Dtype::UInt32)?;
        let oracle = expected.add(&expected)?.to_bytes()?;
        // Warm the actual GPU operation before injecting the delay.
        for abandon in [false, true] {
            let mut arrays = [Array::from_u32(&vec![0xdeadbeef; N], &[N as i32])?];
            // SAFETY: private allocated input, only submitted to the fenced
            // default stream; host reads take place solely after the join.
            let job = unsafe {
                array::ScUpload::begin(vec![(Arc::clone(&file), 2)], &mut arrays, 150_000)?
            };
            let first = arrays[0].add(&arrays[0])?;
            first.async_eval()?;
            let second = arrays[0].add(&arrays[0])?;
            second.async_eval()?;
            assert!(!first.is_available()? && !second.is_available()?);
            if abandon {
                drop(job);
            } else {
                job.finish()?;
            }
            assert_eq!(arrays[0].to_bytes()?, bytes);
            assert_eq!(first.to_bytes()?, oracle);
            assert_eq!(second.to_bytes()?, oracle);
        }
        let mut a = [Array::from_u32(&[3], &[1])?];
        for at in [0, u64::MAX] {
            assert!(
                unsafe { array::ScUpload::begin(vec![(Arc::clone(&file), at)], &mut a, 0) }
                    .is_err()
            );
        }
        array::synchronize()
    }

    #[test]
    #[ignore = "physical Apple GPU, MLX 0.32.2"]
    fn rotations_match_mlx_including_overflow() -> Result<()> {
        for width in [768, 4096] {
            for n in [1, 3, 10] {
                let mut values = (0..width * n)
                    .map(|i| (i as f32 * 0.17).sin() * 3.)
                    .collect::<Vec<_>>();
                let mut factors = (0..width * n)
                    .map(|i| (i % 37 + 1) as f32 / 64.)
                    .collect::<Vec<_>>();
                if width == 4096 {
                    // Sum 128000 overflows the half butterfly. Force both
                    // zero and nonzero scales on the affected coefficients.
                    values[..256].fill(1000.);
                    factors[0] = 0.;
                    factors[128] = 0.125;
                }
                let raw = Array::from_f32(&values, &[n, width])?;
                let all = Array::from_f32(&factors, &[n, width])?.astype(Dtype::Float16)?;
                let rows = (0..n)
                    .map(|i| all.slice(0, i, i + 1)?.reshape(&[width]))
                    .collect::<Result<Vec<_>>>()?;
                let scales = rows.iter().collect::<Vec<_>>();
                let h128 = |x: Array| {
                    x.reshape(&[n, width / 128, 128])?
                        .hadamard_transform(Some(1. / 128f32.sqrt()))?
                        .reshape(&[n, width])
                };
                let indices = Array::from_u32(
                    &(0..width as u32)
                        .map(contracts::exl3_lane_source_index)
                        .collect::<Vec<_>>(),
                    &[width],
                )?;
                for x in [&raw, &raw.slice(0, 0, 1)?] {
                    let expected = h128(x.astype(Dtype::Float16)?.mul(&all)?)?.take(&indices, 1)?;
                    assert_eq!(
                        expected.to_bytes()?,
                        rotate(x, &scales, width, true)?.to_bytes()?
                    );
                }
                let expected = if width == 4096 {
                    let h = linear::nemo_w1_output(&raw, &all)?;
                    let v = h.to_f32()?;
                    assert_eq!(v[0], 0.);
                    assert!(v[128] > 1400. && v[128] < 1420.);
                    relu2(&h, true)?
                } else {
                    h128(raw.astype(Dtype::Float16)?)?
                        .mul(&all)?
                        .astype(Dtype::Float32)?
                };
                let actual = rotate(&raw, &scales, width, false)?;
                super::super::generate::identical(&expected, &actual, &[n, width])?;
                assert!(rotate(&raw, &[], width, true).is_err());
                assert!(rotate(&raw, &[&raw], width, false).is_err());
            }
        }
        Ok(())
    }

    #[test]
    fn separate_sc_layout_checks_both_ranges_and_the_codebook() -> Result<()> {
        use std::io::Write;
        let mut file = tempfile::NamedTempFile::new()?;
        let mut header = serde_json::Map::new();
        let p = "layers.5.experts.1";
        let mut end = 0u64;
        for (name, dtype, shape, bytes) in [
            ("w1.mul1", "I32", vec![], 4),
            ("w2.mul1", "I32", vec![], 4),
            ("w1.suh", "F16", vec![768], 1536),
            ("w1.svh", "F16", vec![4096], 8192),
            ("w2.suh", "F16", vec![4096], 8192),
            ("w2.svh", "F16", vec![768], 1536),
            ("w1.trellis", "I16", vec![48, 256, 32], 786432),
            ("w2.trellis", "I16", vec![256, 48, 32], 786432),
        ] {
            let start = end;
            end += bytes;
            header.insert(
                format!("{p}.{name}"),
                serde_json::json!({"dtype":dtype,"shape":shape,"data_offsets":[start,end]}),
            );
        }
        let header = serde_json::to_vec(&header)?;
        file.write_all(&(header.len() as u64).to_le_bytes())?;
        file.write_all(&header)?;
        let base = 8 + header.len() as u64;
        file.as_file().set_len(base + end)?;
        let mut cp = Checkpoint {
            path: file.path().to_owned(),
            model_type: "nemochonk".into(),
            bits: Some(2.12),
            size_bytes: base + end,
            modules: Vec::new(),
            tensors: crate::checkpoint::read_header(file.path())?,
        };
        assert!(sc_span(&cp, p, 32).is_none());
        let layout = Layout::new(&cp, p).unwrap();
        assert_eq!((layout.cb, layout.k), (Codebook::Mul1, 2));
        let scales = layout.scales.unwrap();
        assert_eq!((scales.offset, scales.bytes), (base + 8, 19456));
        assert_eq!(
            (layout.words.offset, layout.words.bytes),
            (base + 19464, 1572864)
        );
        file.as_file().set_len(base + end - 1)?;
        assert!(Layout::new(&cp, p).is_none());
        file.as_file().set_len(base + end)?;
        let key = format!("{p}.w2.svh");
        let good = cp.tensors[&key].clone();
        cp.tensors.get_mut(&key).unwrap().payload_offset += 1;
        assert!(Layout::new(&cp, p).is_none());
        cp.tensors.insert(key, good);
        assert!(Layout::new(&cp, p).is_some());
        let other = Arc::new(file.reopen()?);
        for i in [1, 2] {
            cp.tensors
                .get_mut(&format!("{p}.w{i}.trellis"))
                .unwrap()
                .handle = Some(Arc::clone(&other));
        }
        assert!(Layout::new(&cp, p).is_none());
        Ok(())
    }

    #[test]
    #[ignore = "physical Apple GPU and SC 2.12 (including QAD) or 2.60"]
    fn sc_packed_pair_matches_shard_and_checks_boundaries() -> Result<()> {
        let path = std::env::var("NEMO_TEST_SNAPSHOT")?;
        let mut c = crate::checkpoint::inspect(std::path::Path::new(&path))?;
        super::super::sc::adapt(&mut c)?;
        let p = "layers.5.experts.511";
        let layer = [Layout::new(&c, p).unwrap()];
        let separate = layer[0].scales.is_some();
        let (pairs, n) = packed(&layer, &[0], false)?;
        assert_eq!((n, pairs.len()), (1 + usize::from(separate), 1));
        let fractional = c.bits == Some(2.60);
        assert_eq!(
            Cache::charge(&pairs[0]),
            if fractional { 2031616 } else { 1638400 }
        );
        for (i, m) in pairs[0].iter().enumerate() {
            assert_eq!(m.cb, Codebook::Mul1);
            assert_eq!(m.fractional, fractional);
            for (name, array) in [("suh", &m.suh), ("svh", &m.svh), ("trellis", &m.words)] {
                let key = format!("{p}.w{}.{name}", i + 1);
                let bytes = c.tensors[&key].read_bytes()?;
                assert!(!bytes.is_empty() && array.to_bytes()? == bytes);
            }
        }
        let key = format!("{p}.w2.trellis");
        if separate {
            assert!(!fractional);
            let scale = format!("{p}.w1.svh");
            c.tensors.get_mut(&scale).unwrap().payload_offset += 1;
            assert!(Layout::new(&c, p).is_none());
            c.tensors.get_mut(&scale).unwrap().payload_offset -= 1;
            assert!(Layout::new(&c, p).is_some());
        }
        let width = c.tensors[&key].shape[2];
        c.tensors.get_mut(&key).unwrap().shape[2] = if fractional { 32 } else { 40 };
        assert!(!supported(&c, &format!("{p}.w2")));
        assert!(Layout::new(&c, p).is_none());
        c.tensors.get_mut(&key).unwrap().shape[2] = width;
        c.tensors.get_mut(&key).unwrap().payload_offset += 1;
        assert!(Layout::new(&c, p).is_none());
        Ok(())
    }

    #[test]
    #[ignore = "physical Apple M5, turboderp SC 2.12"]
    fn sc_contiguous_pairs_match_the_shard() -> Result<()> {
        let path = std::env::var("NEMO_TEST_SNAPSHOT")?;
        let mut c = crate::checkpoint::inspect(std::path::Path::new(&path))?;
        super::super::sc::adapt(&mut c)?;
        assert_eq!(c.bits, Some(2.12));
        let keys =
            [511, 0, 78, 333, 2, 1, 45, 122, 399, 501].map(|id| format!("layers.5.experts.{id}"));
        let mut layer = keys
            .iter()
            .map(|p| Layout::new(&c, p).unwrap())
            .collect::<Vec<_>>();
        let ids = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];
        assert_eq!(sc_pairs(&layer, &[])?.1, 0);
        assert!(sc_read(&layer, &[], true).is_err());
        for (count, prefetch) in (1..=TOP).flat_map(|n| [(n, false), (n, true)]) {
            let read = sc_read(&layer, &ids[..count], prefetch)?;
            assert_eq!(read.records, count);
            assert_eq!(read.batch.is_some(), prefetch);
            let pairs = read.finish(&layer, &ids[..count])?;
            assert_eq!(pairs.len(), count);
            let mut unique = std::collections::HashSet::new();
            for (p, pair) in keys.iter().zip(pairs) {
                let storage = pair[0].words.backing()?;
                assert!(storage.0 != 0 && storage.1 >= 1_592_328 && unique.insert(storage.0));
                for (i, m) in pair.iter().enumerate() {
                    assert_eq!((m.cb, m.fractional, m.k), (Codebook::Mul1, false, 2));
                    for (name, a) in [("suh", &m.suh), ("svh", &m.svh), ("trellis", &m.words)] {
                        let key = format!("{p}.w{}.{name}", i + 1);
                        assert_eq!(
                            a.dtype(),
                            if name == "trellis" {
                                Dtype::UInt32
                            } else {
                                Dtype::Float16
                            }
                        );
                        assert_eq!(a.backing()?, storage);
                        let expected = c.tensors[&key].read_bytes()?;
                        assert!(!expected.is_empty() && a.to_bytes()? == expected, "{key}");
                    }
                }
            }
        }
        assert!(sc_pairs(&layer, &[10]).is_err());
        assert!(sc_read(&layer, &[10], true).is_err());
        assert!(
            sc_read(&layer, &ids, true)?
                .finish(&layer, &ids[..9])
                .is_err()
        );
        assert!(sc_pairs(&layer, &[1; 11]).is_err());
        layer[1].words.bytes -= 1;
        assert!(sc_pairs(&layer, &[0, 1]).is_err());
        layer[1].words.bytes += 1;
        layer[1].words.offset = layer[1].words.file.metadata()?.len() - 1_592_327;
        assert!(sc_pairs(&layer, &[0, 1]).is_err());
        assert!(
            sc_read(&layer, &[0, 1], true)
                .and_then(|r| r.finish(&layer, &[0, 1]))
                .is_err()
        );
        layer[1].words.offset = u64::MAX;
        assert!(sc_pairs(&layer, &[0, 1]).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "requires a physical Apple GPU"]
    fn packed_reads_match_original_bytes_and_reject_truncation() -> Result<()> {
        use std::io::Write;
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("expert.safetensors");
        let mut header = serde_json::Map::new();
        let mut data = Vec::new();
        let prefix = "layers.5.experts.0";
        for (i, (name, dtype, shape, size)) in [
            ("w1.suh", "F16", vec![768], 1536),
            ("w1.svh", "F16", vec![4096], 8192),
            ("w2.suh", "F16", vec![4096], 8192),
            ("w2.svh", "F16", vec![768], 1536),
            ("w1.trellis", "I16", vec![48, 256, 32], 786432),
            ("w2.trellis", "I16", vec![256, 48, 16], 393216),
            ("w1.mcg", "I32", vec![], 4),
            ("w2.mcg", "I32", vec![], 4),
        ]
        .into_iter()
        .enumerate()
        {
            let start = data.len();
            data.extend((0..size).map(|j| ((j + 31 * i) % 113) as u8));
            header.insert(
                format!("{prefix}.{name}"),
                serde_json::json!({"dtype":dtype,"shape":shape,"data_offsets":[start,data.len()]}),
            );
        }
        let header = serde_json::to_vec(&header)?;
        let mut file = File::create(&path)?;
        file.write_all(&(header.len() as u64).to_le_bytes())?;
        file.write_all(&header)?;
        file.write_all(&data)?;
        let mut checkpoint = Checkpoint {
            path: dir.path().to_owned(),
            model_type: String::new(),
            bits: None,
            size_bytes: 0,
            modules: Vec::new(),
            tensors: crate::checkpoint::read_header(&path)?,
        };
        let layouts = [Layout::new(&checkpoint, prefix).unwrap()];
        let guess = |source: &[Layout]| -> Result<Prediction> {
            Ok(Prediction {
                ids: vec![0],
                read: PackedRead::start(source, &[0], false, Some(2))?,
            })
        };
        let (unused, records, hits) = guess(&layouts)?.fetch(&layouts, &[], false)?;
        assert!(unused.is_empty() && (records, hits) == (0, 0));
        let (ready, records, hits) = guess(&layouts)?.fetch(&layouts, &[0], false)?;
        assert_eq!((ready.len(), records, hits), (1, 0, 1));
        assert!(ready[0][0].words.to_bytes()? == data[19456..805888]);
        // A bad range fails before submission. A write-only descriptor has
        // valid metadata but its asynchronous pread fails after submission.
        let mut bad = [Layout::new(&checkpoint, prefix).unwrap()];
        bad[0].words.offset = file.metadata()?.len();
        assert!(guess(&bad).is_err());
        bad[0].words.offset = layouts[0].words.offset;
        bad[0].words.file = Arc::new(file.try_clone()?);
        let (retry, records, hits) = guess(&bad)?.fetch(&layouts, &[0], false)?;
        assert_eq!((retry.len(), records, hits), (1, 2, 0));
        assert!(retry[0][1].words.to_bytes()? == data[805888..1199104]);
        assert!(guess(&bad)?.fetch(&bad, &[0], false).is_err());
        let demand = PackedRead::start(&bad, &[0, 0], false, Some(4))?;
        assert!(demand.finish(&bad, &[0, 0]).is_err());
        let (pairs, records) = packed(&layouts, &[0], false)?;
        assert_eq!(records, 2);
        assert_eq!(pairs.len(), 1);
        assert!(packed(&layouts, &[1], true).is_err());
        for (n, expected) in [(0, 0), (1, 3), (2, 6), (3, 6)] {
            let (copies, records) = packed(&layouts, &vec![0; n], true)?;
            assert_eq!((copies.len(), records), (n, expected));
            for [a, b] in copies {
                assert!(a.words.to_bytes()? == data[19456..805888]);
                assert!(b.words.to_bytes()? == data[805888..1199104]);
                assert!(b.svh.to_bytes()? == data[17920..19456]);
            }
        }
        let [a, b] = &pairs[0];
        assert_eq!((a.k, b.k), (2, 1));
        for (array, range) in [
            (&a.suh, 0..1536),
            (&a.svh, 1536..9728),
            (&b.suh, 9728..17920),
            (&b.svh, 17920..19456),
            (&a.words, 19456..805888),
            (&b.words, 805888..1199104),
        ] {
            assert!(array.to_bytes()? == data[range]);
        }
        // A different handle disqualifies coalescing even at an adjacent offset.
        let key = format!("{prefix}.w2.trellis");
        checkpoint.tensors.get_mut(&key).unwrap().payload_offset += 1;
        assert!(Layout::new(&checkpoint, prefix).is_none());
        checkpoint.tensors.get_mut(&key).unwrap().payload_offset -= 1;
        checkpoint.tensors.get_mut(&key).unwrap().handle = Some(Arc::new(File::open(&path)?));
        assert!(Layout::new(&checkpoint, prefix).is_none());
        let fallback = load(&checkpoint, "layers.5", &[0])?;
        assert!(fallback[0][1].words.to_bytes()? == data[805888..1199104]);
        file.set_len(file.metadata()?.len() - 9)?;
        assert!(packed(&layouts, &[0], false).is_err());
        assert!(packed(&layouts, &[0], true).is_err());
        assert!(load(&checkpoint, "layers.5", &[0]).is_err());
        use std::io::{Seek, SeekFrom};
        file.seek(SeekFrom::End(0))?;
        file.write_all(&data[data.len() - 9..])?;
        let (recovered, _) = packed(&layouts, &[0], true)?;
        assert!(recovered[0][1].words.to_bytes()? == data[805888..1199104]);
        Ok(())
    }

    #[test]
    #[ignore = "physical Apple GPU"]
    fn w1_rotation_preserves_finite_results_and_recovers_overflow() -> Result<()> {
        let raw = Array::from_f32(&[800.; 4096], &[1, 4096])?;
        let mut scales = [1.; 4096];
        scales[0] = 0.;
        let scale = Array::from_f32(&scales, &[1, 4096])?.astype(Dtype::Float16)?;
        let old = raw
            .astype(Dtype::Float16)?
            .reshape(&[1, 32, 128])?
            .hadamard_transform(Some(1. / 128f32.sqrt()))?
            .reshape(&[1, 4096])?
            .mul(&scale)?
            .to_f32()?;
        assert!(old.iter().any(|v| !v.is_finite()));
        let result = linear::nemo_w1_output(&raw, &scale)?.to_f32()?;
        assert_eq!(result.len(), 4096);
        for (i, &v) in result.iter().enumerate() {
            let expected = if i != 0 && i % 128 == 0 {
                half::f16::from_f32(800. * 128f32.sqrt()).to_f32()
            } else {
                0.
            };
            assert_eq!(v, expected);
            if old[i].is_finite() {
                assert_eq!(v.to_bits(), old[i].to_bits());
            }
        }
        assert!(linear::nemo_w1_output(&scale, &raw).is_err());
        Ok(())
    }

    #[test]
    fn expert_cache_preserves_cohorts_and_survives_failed_reads() -> Result<()> {
        let mut entries = Vec::new();
        let mut previous = Vec::new();
        for capacity in [TOP, 11, 32, 64, 122, decode_budget::SLOTS] {
            entries.clear();
            previous.clear();
            for step in 0..200 {
                let ids = std::array::from_fn(|i| (step * 7 + i as u32 * 3) % 401);
                let expected: Vec<_> = ids
                    .iter()
                    .copied()
                    .filter(|id| !previous.contains(id))
                    .collect();
                reserve(&mut entries, &ids, capacity, |missing| {
                    assert_eq!(missing, expected);
                    Ok(missing.iter().map(|id| id * 13).collect())
                })?;
                previous = ids
                    .into_iter()
                    .chain(previous.into_iter().filter(|id| !ids.contains(id)))
                    .take(capacity)
                    .collect();
                assert_eq!(
                    entries,
                    previous.iter().map(|&id| (id, id * 13)).collect::<Vec<_>>()
                );
            }
        }
        let old = entries.clone();
        let new = std::array::from_fn(|i| 511 - i as u32);
        let cap = decode_budget::SLOTS;
        assert_eq!(entries.len(), cap);
        assert!(reserve(&mut entries, &new, cap, |_| anyhow::bail!("short read")).is_err());
        assert!(reserve(&mut entries, &new, cap, |_| Ok(vec![1])).is_err());
        assert!(reserve(&mut entries, &new, 162, |_| unreachable!()).is_err());
        for ids in [[0; TOP], [512; TOP]] {
            assert!(reserve(&mut entries, &ids, cap, |_| unreachable!()).is_err());
        }
        assert_eq!(entries, old);
        Ok(())
    }
}
