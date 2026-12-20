// SPDX-License-Identifier: GPL-3.0-or-later
// One immutable table per routed layer on the loaded model. The file is the
// same open handle used by checkpoint::read_shard, even after a path rename.
struct NanoShard {
    file: std::sync::Arc<fs::File>,
    bytes: u64,
    modified: std::time::SystemTime,
    records: NanoRecords,
}

enum NanoRecords {
    // Absolute byte offsets in the order of the native Expert structure,
    // followed by the W2 tile rate and a reserved word.
    Mcg(Box<[[u32; 8]]>),
    // SC files can exceed 4 GiB. Metal offsets are generated per staging slot.
    Sc {
        width: u32,
        offsets: Box<[u64]>,
    },
    Qad {
        words: Box<[u64]>,
        scales: Box<[u64]>,
    },
}

impl Weights {
    // SC also accepts checkpoints repacked across files for serial decode.
    // Decide before advancing any mixer. A later change to a pinned file
    // must still fail nano_shard's integrity check, never trigger a retry.
    fn supports_auto_prefill(&self) -> bool {
        self.checkpoint.model_type == "mistral_large5"
            || (self.checkpoint.model_type == "nemochonk"
                && moe_layers()
                    .all(|i| self.nano_shards[i].get().is_some() || self.nano_shard(i).is_ok()))
    }

    fn nano_shard(&self, layer: usize) -> Result<&NanoShard> {
        let slot = self.nano_shards.get(layer).context("invalid Nano layer")?;
        let shard = match slot.get() {
            Some(shard) => shard,
            None => {
                let table = if self.checkpoint.model_type == "nemochonk" {
                    NanoShard::inspect_sc(&self.checkpoint, layer)?
                } else {
                    NanoShard::inspect(&self.checkpoint.tensors, layer)?
                };
                slot.get_or_init(|| table)
            }
        };
        let now = shard.file.metadata()?;
        ensure!(
            now.len() == shard.bytes && now.modified()? == shard.modified,
            "Nano expert shard changed at layer {layer}"
        );
        Ok(shard)
    }
}

impl NanoShard {
    #[cfg(test)]
    fn mcg(&self) -> &[[u32; 8]] {
        let NanoRecords::Mcg(records) = &self.records else {
            panic!("expected MCG")
        };
        records
    }

    fn inspect_sc(cp: &Checkpoint, layer: usize) -> Result<Self> {
        let width = match cp.bits {
            Some(2.12) => 32,
            Some(2.60) => 40,
            _ => anyhow::bail!("unsupported Nano SC rate"),
        };
        let get = |id| {
            grouped::sc_span(cp, &format!("layers.{layer}.experts.{id}"), width)
                .context("expected contiguous SC expert record")
        };
        let (file, first) = match get(0) {
            Ok(first) => first,
            Err(_) if width == 32 => return Self::inspect_qad(cp, layer),
            Err(e) => return Err(e),
        };
        let metadata = file.metadata()?;
        let bytes = metadata.len();
        ensure!(metadata.is_file(), "invalid SC file");
        let mut offsets = Vec::with_capacity(EXPERTS);
        offsets.push(first);
        for id in 1..EXPERTS {
            let (handle, start) = get(id)?;
            ensure!(std::sync::Arc::ptr_eq(&file, &handle), "split SC layer");
            offsets.push(start);
        }
        let mut sorted = offsets.clone();
        sorted.sort_unstable();
        let mut end = 16;
        for start in sorted {
            ensure!(start >= end, "overlapping SC records");
            end = nano_sc_end(start, width, bytes).context("invalid SC record")?;
        }
        Ok(Self {
            file,
            bytes,
            modified: metadata.modified()?,
            records: NanoRecords::Sc {
                width: width as u32,
                offsets: offsets.into_boxed_slice(),
            },
        })
    }

    // WynnD groups tensors by dtype, then expert. The file order of experts
    // need not be numeric. Validate each run in logical projection order.
    fn inspect_qad(cp: &Checkpoint, layer: usize) -> Result<Self> {
        use std::sync::Arc;
        let first = cp
            .tensors
            .get(&format!("layers.{layer}.experts.0.w1.trellis"))
            .context("missing QAD shard")?;
        let file = first.handle.as_ref().context("missing QAD file")?;
        let metadata = file.metadata()?;
        let bytes = metadata.len();
        ensure!(
            metadata.is_file() && first.payload_offset >= 16,
            "invalid QAD file"
        );
        let mut words = Vec::with_capacity(EXPERTS);
        let mut scales = Vec::with_capacity(EXPERTS);
        let mut spans = Vec::with_capacity(3 * EXPERTS);
        for id in 0..EXPERTS {
            let prefix = format!("layers.{layer}.experts.{id}");
            for w in ["w1", "w2"] {
                ensure!(
                    grouped::supported(cp, &format!("{prefix}.{w}")),
                    "invalid QAD shape at {prefix}.{w}"
                );
            }
            // Weights::load has already checked the actual MUL1 values.
            let range = |suffix: &str| -> Result<[u64; 2]> {
                let t = cp
                    .tensors
                    .get(&format!("{prefix}.{suffix}"))
                    .context("missing QAD tensor")?;
                ensure!(
                    t.handle.as_ref().is_some_and(|f| Arc::ptr_eq(file, f))
                        && t.payload_offset == first.payload_offset
                        && (!suffix.ends_with("mul1") || (t.dtype == "I32" && t.shape.is_empty())),
                    "invalid QAD tensor {prefix}.{suffix}"
                );
                crate::contracts::absolute_data_range(t.payload_offset, t.data_offsets)
                    .context("QAD offset overflow")
            };
            let tags = range("w1.mul1")?[0];
            let s = range("w1.suh")?[0];
            let w = range("w1.trellis")?[0];
            let runs = nano_qad_ranges([tags, s, w], bytes).context("invalid QAD ranges")?;
            for (name, start, len) in [
                ("w1.mul1", tags, 4),
                ("w2.mul1", tags + 4, 4),
                ("w1.suh", s, 1536),
                ("w1.svh", s + 1536, 8192),
                ("w2.suh", s + 9728, 8192),
                ("w2.svh", s + 17920, 1536),
                ("w1.trellis", w, 786432),
                ("w2.trellis", w + 786432, 786432),
            ] {
                ensure!(
                    range(name)? == [start, start + len],
                    "noncontiguous QAD tensor {prefix}.{name}"
                );
            }
            spans.extend(runs);
            words.push(w);
            scales.push(s);
        }
        spans.sort_unstable();
        ensure!(
            spans.windows(2).all(|p| p[0].1 <= p[1].0),
            "overlapping QAD experts"
        );
        Ok(Self {
            file: Arc::clone(file),
            bytes,
            modified: metadata.modified()?,
            records: NanoRecords::Qad {
                words: words.into(),
                scales: scales.into(),
            },
        })
    }

    fn inspect(tensors: &BTreeMap<String, TensorInfo>, layer: usize) -> Result<Self> {
        use crate::contracts::{absolute_data_range, tensor_bytes, valid_data_range};
        use std::{os::unix::fs::FileExt, sync::Arc};

        let first = tensors
            .get(&format!("layers.{layer}.experts.0.w1.trellis"))
            .context("missing Nano expert shard")?;
        let file = first
            .handle
            .as_ref()
            .context("missing inspected Nano file")?;
        let metadata = file.metadata()?;
        let bytes = u32::try_from(metadata.len()).context("Nano shard exceeds 32-bit offsets")?;
        let base = first.payload_offset;
        ensure!(
            metadata.is_file()
                && (16..=8 + (8 << 20)).contains(&base)
                && base.is_multiple_of(8)
                && base <= metadata.len(),
            "invalid Nano expert header size"
        );
        let mut header = [0; 8];
        file.read_exact_at(&mut header, 0)?;
        ensure!(
            u64::from_le_bytes(header) == base - 8,
            "changed Nano header size"
        );

        let same_file = |t: &TensorInfo| t.handle.as_ref().is_some_and(|f| Arc::ptr_eq(file, f));
        // Every tensor pins the file. The 4096 distinct expected keys checked
        // below account for that many strong refs. Only scan the full index if
        // extra references could hide additional (even zero-length) tensors.
        if Arc::strong_count(file) > EXPERTS * 8 {
            ensure!(
                tensors.values().filter(|t| same_file(t)).count() == EXPERTS * 8,
                "expected an expert-only Nano shard"
            );
        }

        let mut spans = Vec::with_capacity(EXPERTS * 8);
        let mut markers = Vec::with_capacity(EXPERTS * 2);
        let mut experts = Vec::with_capacity(EXPERTS);
        for id in 0..EXPERTS {
            let prefix = format!("layers.{layer}.experts.{id}");
            let get = |suffix: &str| {
                tensors
                    .get(&format!("{prefix}.{suffix}"))
                    .with_context(|| format!("missing {prefix}.{suffix}"))
            };
            let mut offset = |suffix: &str, dtype: &str, shape: &[usize]| -> Result<u32> {
                let t = get(suffix)?;
                ensure!(
                    same_file(t)
                        && t.payload_offset == base
                        && t.dtype == dtype
                        && t.shape == shape,
                    "invalid Nano tensor {prefix}.{suffix}"
                );
                let len = tensor_bytes(shape, checkpoint::dtype_size(dtype)?)
                    .context("Nano tensor size overflow")?;
                let [start, end] =
                    absolute_data_range(base, t.data_offsets).context("Nano offset overflow")?;
                ensure!(
                    valid_data_range(start, end, metadata.len(), len)
                        && start.is_multiple_of(if dtype == "I32" { 4 } else { 8 }),
                    "invalid Nano span {prefix}.{suffix}"
                );
                spans.push((start, end));
                Ok(u32::try_from(start)?)
            };
            let k = match get("w2.trellis")?.shape.as_slice() {
                [256, 48, 16] => 1,
                [256, 48, 32] => 2,
                _ => anyhow::bail!("invalid Nano W2 layout at {prefix}"),
            };
            markers.push(offset("w1.mcg", "I32", &[])?);
            markers.push(offset("w2.mcg", "I32", &[])?);
            experts.push([
                offset("w1.trellis", "I16", &[48, 256, 32])?,
                offset("w2.trellis", "I16", &[256, 48, 16 * k])?,
                offset("w1.suh", "F16", &[768])?,
                offset("w1.svh", "F16", &[4096])?,
                offset("w2.suh", "F16", &[4096])?,
                offset("w2.svh", "F16", &[768])?,
                k as u32,
                0,
            ]);
        }
        // Parallel readers write to the original offsets in a shared buffer.
        // Recheck the partition even if the caller supplied a modified index.
        spans.sort_unstable();
        let mut cursor = base;
        for (start, end) in spans {
            ensure!(start == cursor, "gap or overlap in Nano expert shard");
            cursor = end;
        }
        ensure!(
            cursor == metadata.len(),
            "trailing data in Nano expert shard"
        );

        // Check every multiplier, including modules omitted by a sidecar.
        // The usual export stores them together, requiring just one read.
        markers.sort_unstable();
        let mut words = [0u8; EXPERTS * 8];
        for run in markers.chunk_by(|a, b| b - a == 4) {
            let values = &mut words[..run.len() * 4];
            file.read_exact_at(values, u64::from(run[0]))?;
            ensure!(
                values
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|v| u32::from_le_bytes(*v) == 0xcbac1fed),
                "invalid Nano MCG multiplier"
            );
        }
        Ok(Self {
            file: Arc::clone(file),
            bytes: u64::from(bytes),
            modified: metadata.modified()?,
            records: NanoRecords::Mcg(experts.into_boxed_slice()),
        })
    }
}

#[cfg(test)]
mod nano_shard_tests {
    use super::*;
    use std::{io::Write, os::unix::fs::FileExt};

    #[test]
    fn sc_auto_prefill_requires_every_routed_layer() -> Result<()> {
        let (cp, _file) = sparse_nano_checkpoint("BF16")?;
        let mut w = nano_host_weights(cp)?;
        assert!(w.supports_auto_prefill());
        w.checkpoint.model_type = "nemochonk".into();
        for bits in [2.12, 2.60] {
            w.checkpoint.bits = Some(bits);
            assert!(!w.supports_auto_prefill());
        }
        assert!(w.nano_shards.iter().all(|slot| slot.get().is_none()));
        Ok(())
    }

    #[test]
    fn sc_layers_check_both_rates_large_offsets_and_corruption() -> Result<()> {
        for (bits, width, size) in [(2.12, 32, 786432), (2.60, 40, 983040)] {
            let (mut cp, file) = sparse_nano_checkpoint("BF16")?;
            cp.bits = Some(bits);
            cp.model_type = "nemochonk".into();
            let original = cp.tensors[NANO_EMBEDDINGS].clone();
            let mut end = (1_u64 << 32) + 1;
            let first = end + original.payload_offset;
            for id in (0..EXPERTS).rev() {
                for (j, i, o) in [(1, LATENT, INNER), (2, INNER, LATENT)] {
                    for (suffix, dtype, shape, bytes) in [
                        ("suh", "F16", vec![i], 2 * i as u64),
                        ("svh", "F16", vec![o], 2 * o as u64),
                        ("mul1", "I32", vec![], 4),
                        ("trellis", "I16", vec![i / 16, o / 16, width], size),
                    ] {
                        let name = format!("layers.5.experts.{id}.w{j}.{suffix}");
                        let mut t = original.clone();
                        t.dtype = dtype.into();
                        t.shape = shape;
                        t.data_offsets = [end, end + bytes];
                        end += bytes;
                        cp.tensors.insert(name, t);
                    }
                }
            }
            let len = original.payload_offset + end;
            file.as_file().set_len(len)?;
            let shard = NanoShard::inspect_sc(&cp, 5)?;
            let NanoRecords::Sc {
                width: rate,
                offsets,
            } = shard.records
            else {
                panic!("expected SC");
            };
            assert_eq!(rate as usize, width);
            assert_eq!(offsets.len(), EXPERTS);
            assert_eq!(offsets[511], first);
            assert_eq!(offsets[0], len - 2 * (size + 9732));
            file.as_file().set_len(len - 1)?;
            assert!(NanoShard::inspect_sc(&cp, 5).is_err());
            file.as_file().set_len(len)?;
            let last = cp
                .tensors
                .get_mut("layers.5.experts.511.w2.trellis")
                .unwrap();
            last.data_offsets[0] += 1;
            assert!(NanoShard::inspect_sc(&cp, 5).is_err());
        }
        Ok(())
    }

    #[test]
    fn qad_split_experts_preserve_ids_and_reject_corrupt_runs() -> Result<()> {
        let (mut cp, file) = sparse_nano_checkpoint("BF16")?;
        cp.bits = Some(2.12);
        cp.model_type = "nemochonk".into();
        let seed = cp.tensors[NANO_EMBEDDINGS].clone();
        let start = (1u64 << 32) + 7;
        let mut cursor = start;
        for kind in ["mul1", "vectors", "trellis"] {
            for id in (0..512).rev() {
                for (j, i, o) in [(1, 768, 4096), (2, 4096, 768)] {
                    for (group, suffix, dtype, shape, bytes) in [
                        ("vectors", "suh", "F16", vec![i], 2 * i as u64),
                        ("vectors", "svh", "F16", vec![o], 2 * o as u64),
                        ("mul1", "mul1", "I32", vec![], 4),
                        (
                            "trellis",
                            "trellis",
                            "I16",
                            vec![i / 16, o / 16, 32],
                            786432,
                        ),
                    ] {
                        if kind != group {
                            continue;
                        }
                        let mut t = seed.clone();
                        t.dtype = dtype.into();
                        t.shape = shape;
                        t.data_offsets = [cursor, cursor + bytes];
                        cursor += bytes;
                        cp.tensors
                            .insert(format!("layers.5.experts.{id}.w{j}.{suffix}"), t);
                    }
                }
            }
        }
        let len = cursor + seed.payload_offset;
        file.as_file().set_len(len)?;
        let NanoRecords::Qad { words, scales } = NanoShard::inspect_sc(&cp, 5)?.records else {
            panic!("expected separate QAD runs")
        };
        assert_eq!((words.len(), scales.len()), (512, 512));
        for id in 0..512 {
            assert_eq!(words[id], len - (id as u64 + 1) * 1572864);
            assert_eq!(
                scales[id],
                seed.payload_offset + start + 4096 + (511 - id as u64) * 19456
            );
        }
        file.as_file().set_len(len - 1)?;
        assert!(NanoShard::inspect_sc(&cp, 5).is_err());
        file.as_file().set_len(len)?;
        let key = "layers.5.experts.1.w2.trellis";
        let good = cp.tensors[key].clone();
        let mut bad = good.clone();
        bad.dtype = "F16".into();
        cp.tensors.insert(key.into(), bad);
        assert!(NanoShard::inspect_sc(&cp, 5).is_err());
        let mut bad = good.clone();
        bad.handle = Some(std::sync::Arc::new(file.reopen()?));
        cp.tensors.insert(key.into(), bad);
        assert!(NanoShard::inspect_sc(&cp, 5).is_err());
        let mut bad = good.clone();
        bad.data_offsets = bad.data_offsets.map(|x| x + 1);
        cp.tensors.insert(key.into(), bad);
        assert!(NanoShard::inspect_sc(&cp, 5).is_err());
        cp.tensors.insert(key.into(), good);
        for j in [1, 2] {
            let alias = cp.tensors[&format!("layers.5.experts.0.w{j}.trellis")].clone();
            cp.tensors
                .insert(format!("layers.5.experts.1.w{j}.trellis"), alias);
        }
        assert!(NanoShard::inspect_sc(&cp, 5).is_err());
        Ok(())
    }

    // Sparse file. Materialize only the header and MCG words. Put scales in
    // reverse order and alternate K1/K2, independently of native table order.
    fn fixture(path: &Path) -> Result<Weights> {
        let mut header = serde_json::Map::new();
        let mut end = 0u64;
        let mut add = |id: usize, suffix: &str, dtype: &str, shape: &[usize], bytes: u64| {
            let start = end;
            end += bytes;
            header.insert(
                format!("layers.5.experts.{id}.{suffix}"),
                json!({"dtype":dtype,"shape":shape,"data_offsets":[start,end]}),
            );
        };
        for id in 0..EXPERTS {
            add(id, "w1.mcg", "I32", &[], 4);
            add(id, "w2.mcg", "I32", &[], 4);
        }
        for id in 0..EXPERTS {
            let k = 1 + id % 2;
            add(id, "w2.svh", "F16", &[768], 1536);
            add(id, "w2.suh", "F16", &[4096], 8192);
            add(id, "w1.svh", "F16", &[4096], 8192);
            add(id, "w1.suh", "F16", &[768], 1536);
            add(id, "w1.trellis", "I16", &[48, 256, 32], 786432);
            add(
                id,
                "w2.trellis",
                "I16",
                &[256, 48, 16 * k],
                393216 * k as u64,
            );
        }
        let mut json = serde_json::to_vec(&header)?;
        json.resize(json.len().next_multiple_of(8), b' ');
        let mut file = fs::File::create(path)?;
        file.write_all(&(json.len() as u64).to_le_bytes())?;
        file.write_all(&json)?;
        file.write_all(&0xcbac1fedu32.to_le_bytes().repeat(2 * EXPERTS))?;
        let size_bytes = 8 + json.len() as u64 + end;
        file.set_len(size_bytes)?;
        let (mut checkpoint, _) = sparse_nano_checkpoint("BF16")?;
        checkpoint.tensors.extend(checkpoint::read_header(path)?);
        nano_host_weights(checkpoint)
    }

    #[test]
    fn mixed_layout_pins_the_inspected_file_and_detects_changes() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("model.safetensors");
        let w = fixture(&path)?;
        let base = w.checkpoint.tensors["layers.5.experts.0.w1.mcg"].payload_offset as u32;
        let shard = w.nano_shard(5)?;
        let s = base + 4096;
        assert_eq!(shard.mcg().len(), 512);
        assert_eq!(
            shard.mcg()[0],
            [
                s + 19456,
                s + 805888,
                s + 17920,
                s + 9728,
                s + 1536,
                s,
                1,
                0
            ]
        );
        assert_eq!(shard.mcg()[511][6], 2);
        assert_eq!(u64::from(shard.mcg()[511][1]) + 786432, shard.bytes);
        let old = dir.path().join("old");
        fs::rename(&path, &old)?;
        fs::write(&path, b"replacement")?;
        assert!(std::ptr::eq(w.nano_shard(5)?, shard));
        fs::OpenOptions::new().write(true).open(old)?.set_len(16)?;
        assert!(w.nano_shard(5).is_err());
        Ok(())
    }

    #[test]
    fn rejects_invalid_spans_and_markers_without_caching_failures() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("model.safetensors");
        let mut w = fixture(&path)?;
        let name = "layers.5.experts.0.w1.suh";
        let valid = w.checkpoint.tensors[name].clone();
        let other = w.checkpoint.tensors["layers.5.experts.0.w2.svh"].data_offsets;
        for offsets in [other, [u64::MAX; 2], [4, 1540]] {
            w.checkpoint.tensors.get_mut(name).unwrap().data_offsets = offsets;
            assert!(w.nano_shard(5).is_err());
        }
        w.checkpoint.tensors.insert(name.into(), valid);
        let offset = w.checkpoint.tensors["layers.5.experts.511.w2.mcg"]
            .source()?
            .1;
        let file = fs::OpenOptions::new().write(true).open(path)?;
        file.write_all_at(&[0; 4], offset)?;
        assert!(w.nano_shard(5).is_err());
        file.write_all_at(&0xcbac1fedu32.to_le_bytes(), offset)?;
        assert!(w.nano_shard(5).is_ok());
        assert!(w.nano_shard(PATTERN.len()).is_err());
        Ok(())
    }
}
