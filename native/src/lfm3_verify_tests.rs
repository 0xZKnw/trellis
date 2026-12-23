//! LFM3-PLD-20261116: physical oracles for bit-exact multi-row verification.
use super::{FeedForward, Lfm2, Operator, Projection};
use crate::array::{Array, Dtype};
use anyhow::{Context, Result, ensure};

pub(super) fn model() -> Result<crate::lfm3::Lfm3> {
    let path = std::env::var("MLXL3_LFM3_MODEL").context("set MLXL3_LFM3_MODEL")?;
    let cp = crate::checkpoint::inspect(std::path::Path::new(&path))?;
    crate::lfm3::Lfm3::from_checkpoint(&cp)
}

/// Deterministic pseudo-normal F16 input, independent of the code under test.
pub(super) fn input(rows: i32, dim: i32, seed: u64) -> Result<Array> {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let values = (0..rows * dim)
        .map(|_| {
            let mut sum = 0.0f32;
            for _ in 0..4 {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                sum += (state >> 40) as f32 / (1u64 << 24) as f32 - 0.5;
            }
            sum * 1.7
        })
        .collect::<Vec<_>>();
    Array::from_f32(&values, &[1, rows, dim])?.astype(Dtype::Float16)
}

pub(super) fn bits(array: &Array) -> Result<Vec<u32>> {
    array.eval()?;
    let values = array.to_f32()?;
    ensure!(
        !values.is_empty() && values.iter().all(|v| v.is_finite()),
        "empty or non-finite oracle output"
    );
    Ok(values.into_iter().map(f32::to_bits).collect())
}

#[test]
#[ignore = "physical Apple M5, MLX vector attention oracle"]
fn lfm3_dflash_attention_long_paths() -> Result<()> {
    ensure!(crate::array::base_m5_attention());
    let rows = 16;
    let q = input(16 * rows, 128, 19)?.reshape(&[1, 16, rows, 128])?;
    let make = |seed| input(4 * 32768, 128, seed)?.reshape(&[1, 4, 32768, 128]);
    let (keys, vals) = (make(53)?, make(81)?);
    for (prev, window) in [
        (255, 256),
        (1020, 32768),
        (4092, 32768),
        (4095, 32768),
        (8192, 32768),
        (32752, 32768),
    ] {
        let k = keys.slice(2, 0, prev + rows)?;
        let v = vals.slice(2, 0, prev + rows)?;
        let mut masks = vec![1u32];
        for i in 1..16 {
            masks.push(masks[if prev == 32752 { i - 1 } else { (i - 1) / 2 }] | (1 << i));
        }
        let out = crate::lfm3_kernels::tree_attention(
            &q,
            &k,
            &v,
            &Array::from_u32(&masks, &[rows])?,
            window,
            0,
            None,
        )?;
        let mut mismatches = 0;
        for r in 0..rows {
            let mut ids = (0..prev).collect::<Vec<i32>>();
            ids.extend(
                (0..rows)
                    .filter(|i| masks[r as usize] & (1 << i) != 0)
                    .map(|i| prev + i),
            );
            let visible = &ids[ids.len().saturating_sub(window as usize)..];
            let indices = Array::from_i32(visible, &[visible.len() as i32])?;
            let want = Array::sdpa(
                &q.slice(2, r, r + 1)?,
                &k.take(&indices, 2)?,
                &v.take(&indices, 2)?,
                128f32.sqrt().recip(),
                false,
            )?;
            let (a, b) = (bits(&want)?, bits(&out.slice(2, r, r + 1)?)?);
            ensure!(a.len() == 2048 && b.len() == 2048);
            mismatches += a.iter().zip(b).filter(|(x, y)| **x != *y).count();
        }
        eprintln!("A64 prev={prev} window={window} changed={mismatches}/32768");
        ensure!(mismatches == 0);
    }
    Ok(())
}

#[test]
#[ignore = "physical Apple M5, MPP outer-product arithmetic"]
fn lfm3_outer_product_rounding() -> Result<()> {
    let a = input(16, 60, 8)?.reshape(&[16, 60])?;
    let b = input(32, 60, 19)?.reshape(&[32, 60])?;
    let lhs = a.to_f32()?;
    let rhs = b.to_f32()?;
    let want = (0..512)
        .map(|p| {
            (0..60)
                .fold(0f32, |acc, i| {
                    lhs[p / 32 * 60 + i].mul_add(rhs[p % 32 * 60 + i], acc)
                })
                .to_bits()
        })
        .collect::<Vec<_>>();
    for k in [16, 32] {
        let out=crate::array::metal_kernel(&format!("lfm3_p16_probe_{k}"),&["a","b"],&["out"],
            &format!("#include <metal_tensor>\n#include <MetalPerformancePrimitives/MetalPerformancePrimitives.h>\nusing namespace mpp;\nusing namespace mpp::tensor_ops;\n#define BK {k}\n"),
            r#"
                constexpr auto desc=matmul2d_descriptor(16,32,BK,false,false,false,matmul2d_descriptor::mode::multiply_accumulate);
                using Op=matmul2d<desc,execution_simdgroup>;
                Op op;
                auto l=op.get_left_input_cooperative_tensor<half,half,float>();
                auto r=op.get_right_input_cooperative_tensor<half,half,float>();
                auto c=op.get_destination_cooperative_tensor<Op::cooperative_tensor_left_input_t<half,half,float>,Op::cooperative_tensor_right_input_t<half,half,float>,float>();
                for(ushort i=0;i<c.get_capacity();++i) if(c.is_valid_element(i)) c[i]=0;
                for(uint j=0;j<60;++j){
                    for(ushort i=0;i<l.get_capacity();++i) if(l.is_valid_element(i)){
                        auto ij=l.get_multidimensional_index(i);
                        l[i]=ij[0]==0?a[ij[1]*60+j]:half(0);
                    }
                    for(ushort i=0;i<r.get_capacity();++i) if(r.is_valid_element(i)){
                        auto ij=r.get_multidimensional_index(i);
                        r[i]=ij[1]==0?b[ij[0]*60+j]:half(0);
                    }
                    op.run(l,r,c);
                }
                for(ushort i=0;i<c.get_capacity();++i) if(c.is_valid_element(i)){
                    auto ij=c.get_multidimensional_index(i);
                    out[ij[1]*32+ij[0]]=c[i];
                }
            "#,&[&a,&b],&[vec![16,32]],&[Dtype::Float32],[32,1,1],[32,1,1])?.remove(0);
        let got = bits(&out)?;
        ensure!(got.len() == 512);
        eprintln!(
            "P16 k={k} changed={}/512",
            got.iter().zip(&want).filter(|(a, b)| a != b).count()
        );
        ensure!(got == want);
    }
    Ok(())
}

#[test]
#[ignore = "physical Apple M5, EXL3 P16"]
fn lfm3_outer_projection() -> Result<()> {
    ensure!(std::env::var("MLXL3_LFM3_VERIFY_MB").as_deref() == Ok("mpp16"));
    let m = model()?;
    let FeedForward::Dense { inputs, w2 } = &m.language.layers[0].feed_forward else {
        anyhow::bail!("missing FFN")
    };
    let mut total = 0;
    for seed in [19, 27] {
        for dim in [2048, 7680] {
            let x = input(16, dim, seed)?;
            let run = || {
                if dim == 2048 {
                    inputs.forward(&x)
                } else {
                    Ok(vec![w2.forward(&x)?])
                }
            };
            let reference = run()?;
            let test = crate::linear::with_lfm3_verify(run)?;
            for (got, want) in test.iter().zip(&reference) {
                let a = bits(got)?;
                let b = bits(want)?;
                ensure!(a.len() == b.len() && a.len() >= 32768);
                let changed = a.iter().zip(&b).filter(|(x, y)| x != y).count();
                eprintln!("P16 dim={dim} changed={changed}/{}", a.len());
                total += changed;
            }
        }
    }
    ensure!(total == 0);
    Ok(())
}

/// Returns (mismatching values, total values, max abs difference).
fn compare(
    label: &str,
    rows: i32,
    dim: i32,
    forward: impl Fn(&Array) -> Result<Array>,
) -> Result<usize> {
    let x = input(rows, dim, u64::from(rows as u32) * 7919 + dim as u64)?;
    let batch = forward(&x)?;
    let per_row = (0..rows)
        .map(|row| forward(&x.slice(1, row, row + 1)?))
        .collect::<Result<Vec<_>>>()?;
    let per_row = Array::concatenate(&per_row.iter().collect::<Vec<_>>(), 1)?;
    ensure!(batch.shape() == per_row.shape(), "{label}: shape mismatch");
    let (a, b) = (bits(&batch)?, bits(&per_row)?);
    ensure!(a.len() == b.len(), "{label}: value count mismatch");
    let mismatches = a.iter().zip(&b).filter(|(x, y)| x != y).count();
    let max = a
        .iter()
        .zip(&b)
        .map(|(x, y)| (f32::from_bits(*x) - f32::from_bits(*y)).abs())
        .fold(0.0f32, f32::max);
    eprintln!(
        "PLD_ORACLE {label} rows={rows} values={} mismatches={mismatches} max_abs={max}",
        a.len()
    );
    Ok(mismatches)
}

fn projection(label: &str, p: &Projection, rows: i32, total: &mut usize) -> Result<()> {
    *total += compare(label, rows, p.logical_input, |x| p.forward(x))?;
    Ok(())
}

#[test]
#[ignore = "physical Apple GPU and MLXL3_LFM3_MODEL; LFM3-PLD component oracle"]
fn batch_projections_match_single_row_bits() -> Result<()> {
    let model = model()?;
    let lm: &Lfm2 = &model.language;
    let mut total = 0;
    for rows in 2..=4 {
        // Two layers of each kind are enough to classify every projection shape.
        let mut seen = [0usize; 2];
        for (index, layer) in lm.layers.iter().enumerate() {
            let kind = usize::from(matches!(layer.operator, Operator::Attention(_)));
            if seen[kind] >= 2 {
                continue;
            }
            seen[kind] += 1;
            match &layer.operator {
                Operator::Conv(conv) => {
                    projection(&format!("L{index}.conv.in"), &conv.input, rows, &mut total)?;
                    projection(
                        &format!("L{index}.conv.out"),
                        &conv.output,
                        rows,
                        &mut total,
                    )?;
                }
                Operator::Attention(attention) => {
                    for part in 0..3 {
                        total += compare(&format!("L{index}.qkv{part}"), rows, 2048, |x| {
                            Ok(attention.qkv.forward(x)?.remove(part))
                        })?;
                    }
                    projection(
                        &format!("L{index}.attn.out"),
                        &attention.output,
                        rows,
                        &mut total,
                    )?;
                    if let Some(gate) = &attention.gate {
                        projection(&format!("L{index}.attn.gate"), gate, rows, &mut total)?;
                    }
                }
            }
            if let FeedForward::Dense { inputs, w2 } = &layer.feed_forward {
                for part in 0..2 {
                    total += compare(&format!("L{index}.ffn.in{part}"), rows, 2048, |x| {
                        Ok(inputs.forward(x)?.remove(part))
                    })?;
                }
                projection(&format!("L{index}.ffn.w2"), w2, rows, &mut total)?;
            }
        }
        if let Some(head) = &lm.head {
            projection("head.matmul", head, rows, &mut total)?;
        }
    }
    eprintln!("PLD_ORACLE total_mismatches={total}");
    Ok(())
}

/// Candidate multi-row head kernels against the production T1 head (`matmul`).
#[test]
#[ignore = "physical Apple GPU and MLXL3_LFM3_MODEL; LFM3-PLD head oracle"]
fn shared_head_rows_match_single_row_matmul_bits() -> Result<()> {
    let model = model()?;
    let head = model.language.head.as_ref().context("LFM3 dense head")?;
    let mut total = 0;
    for rows in 1..=super::LFM3_VERIFY_MAX_ROWS {
        let x = input(rows, head.logical_input, 104_729 + rows as u64)?;
        let single = (0..rows)
            .map(|row| head.forward(&x.slice(1, row, row + 1)?))
            .collect::<Result<Vec<_>>>()?;
        let single = bits(&Array::concatenate(&single.iter().collect::<Vec<_>>(), 1)?)?;
        let matrix = x.reshape(&[rows, head.logical_input])?;
        let mut candidates = vec![("shared", head.forward_dense_rows_shared(&matrix)?)];
        if rows >= 2 {
            candidates.push(("exact_rows", head.forward_dense_rows_exact(&matrix)?));
        }
        for (label, candidate) in candidates {
            let candidate = bits(&candidate)?;
            ensure!(candidate.len() == single.len(), "{label}: value count");
            let mismatches = candidate
                .iter()
                .zip(&single)
                .filter(|(a, b)| a != b)
                .count();
            eprintln!(
                "PLD_ORACLE head.{label} rows={rows} values={} mismatches={mismatches}",
                single.len()
            );
            total += mismatches;
        }
    }
    eprintln!("PLD_ORACLE total_mismatches={total}");
    Ok(())
}

type Snapshot = (i32, Vec<(Option<Array>, Option<Array>)>);

fn snapshot(lm: &Lfm2) -> Result<Snapshot> {
    let layers = lm
        .layers
        .iter()
        .map(|layer| {
            Ok(match &layer.operator {
                Operator::Attention(a) => (
                    a.keys.as_ref().map(Array::try_clone).transpose()?,
                    a.values.as_ref().map(Array::try_clone).transpose()?,
                ),
                Operator::Conv(c) => (c.state.as_ref().map(Array::try_clone).transpose()?, None),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok((lm.offset, layers))
}

fn restore(lm: &mut Lfm2, snapshot: &Snapshot) -> Result<()> {
    lm.offset = snapshot.0;
    for (layer, (first, second)) in lm.layers.iter_mut().zip(&snapshot.1) {
        let copy = |a: &Option<Array>| a.as_ref().map(Array::try_clone).transpose();
        match &mut layer.operator {
            Operator::Attention(a) => {
                a.keys = copy(first)?;
                a.values = copy(second)?;
            }
            Operator::Conv(c) => c.state = copy(first)?,
        }
    }
    Ok(())
}

/// Name, shape and raw bits of one state array.
pub(super) type StateBits = (String, Vec<i32>, Vec<u32>);

pub(super) fn state_bits(lm: &Lfm2) -> Result<Vec<StateBits>> {
    lm.state_arrays()
        .into_iter()
        .map(|(name, array)| Ok((name, array.shape().to_vec(), bits(array)?)))
        .collect()
}

pub(super) fn tokens(count: usize, seed: u32) -> Vec<u32> {
    let mut state = seed | 1;
    (0..count)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            // Common text IDs keep activations in their usual range.
            1000 + state % 60_000
        })
        .collect()
}

fn prefill(model: &mut crate::lfm3::Lfm3, prompt: &[u32]) -> Result<()> {
    model.reset();
    for chunk in prompt.chunks(256) {
        if chunk.len() == 1 || chunk.len() >= 24 {
            model.forward(chunk)?;
        } else {
            for token in chunk {
                model.forward(&[*token])?;
            }
        }
    }
    for (_, state) in model.state_arrays() {
        state.eval()?;
    }
    Ok(())
}

#[test]
#[ignore = "physical Apple GPU, MLXL3_LFM3_MODEL and MLXL3_LFM3_DFLASH2"]
fn lfm3_dflash_logits_and_cache_match_serial() -> Result<()> {
    let path = std::env::var("MLXL3_LFM3_DFLASH2")?;
    let mut m = model()?;
    let mut cases = vec![];
    for (n, budget) in [
        (24, 1),
        (24, 2),
        (253, 3),
        (254, 17),
        (300, 8),
        (256, 9),
        (24, 10),
        (252, 11),
        (255, 16),
        (300, 13),
    ]
    .into_iter()
    .chain((8..=15).map(|w| (251, w + 2)))
    {
        let prompt = tokens(n, 87);
        prefill(&mut m, &prompt)?;
        let mut rows = vec![];
        let mut id = 1001;
        for i in 0..budget {
            let logits = m.forward(&[id])?;
            let expected = bits(&logits)?;
            ensure!(expected.len() == 128000);
            rows.push((id, expected));
            id = if i == 4 { 751 } else { greedy_id(&logits)? };
        }
        cases.push((prompt, rows, state_bits(&m.language)?));
    }
    m.reset();
    let path = Some(std::path::Path::new(&path));
    let tree_mode = std::env::var("MLXL3_LFM3_TREE").as_deref() == Ok("1");
    let sampler = crate::sampling::Sampler::new(0., 1, 1., 1., 0.)?;
    let history = crate::sampling::History::default();
    let mut certified = 0;
    if tree_mode {
        ensure!(m.enable_certified_head()?);
    }
    for w in [0, 16, usize::MAX] {
        ensure!(m.configure_dflash2(path, w).is_err());
    }
    for (case, (prompt, rows, expected)) in cases.into_iter().enumerate() {
        let width = case.saturating_sub(2).max(1);
        m.configure_dflash2(path, width)?;
        prefill(&mut m, &prompt)?;
        for (i, (id, want)) in rows.iter().enumerate() {
            let actual =
                m.decode_dflash2_stream(*id, rows.len() - i, &sampler, &history, tree_mode, 411)?;
            if let Some(pick) = m.dflash2_pick(&sampler, &history, &mut 411)? {
                ensure!(
                    actual.chat_greedy_ids()? == [pick],
                    "incorrect screened argmax"
                );
                certified += 1;
            }
            ensure!(
                actual.shape() == [1, 1, 128000] && bits(&actual)? == *want,
                "width {width}, prefix {}, logits at {i}",
                prompt.len()
            );
        }
        let (p, a, b, _) = m.finish_dflash2()?.unwrap();
        let (tree, profile) = m.dflash2_profile().unwrap();
        ensure!(profile.drafted_rows == p && profile.verification_seconds.is_finite());
        if tree {
            ensure!((a + b..=p + b).contains(&profile.verified_rows));
        }
        ensure!(a <= p && p <= width * b && (b > 0) == (rows.len() > 1));
        ensure!(p >= width.min(rows.len() - 1));
        let states = state_bits(&m.language)?;
        ensure!(
            !states.is_empty() && states == expected,
            "KV/conv state mismatch"
        );
        eprintln!(
            "prefix={} rows={} states={} accepted={a}/{p}",
            prompt.len(),
            rows.len(),
            states.len()
        );
    }
    if tree_mode {
        ensure!(certified > 0, "screen never certified a row");
        eprintln!("LFM3_TREE_CERT checked={certified}");
    }
    // Force matches independently of draft quality. End the turn at every
    // possible prefix, including the first token of each verification group.
    let prompt = tokens(251, 91);
    let mut prefixes = Vec::new();
    let mut branched = false;
    for stop_row in 0..=15 {
        prefill(&mut m, &prompt)?;
        let first = m.decode_dflash2(1001, 16)?;
        let chain = if let Some(tree) = m.pending_dflash2_tree() {
            ensure!(tree.rows() == 16 && tree.is_valid());
            let path = crate::lfm3::tree_path(&tree.parents, stop_row).unwrap();
            branched |= path.len() != stop_row + 1;
            path[1..]
                .iter()
                .map(|&r| tree.tokens[r as usize])
                .collect::<Vec<_>>()
        } else {
            let full = m.pending_dflash2_proposals();
            ensure!(full.len() == 15);
            full[..stop_row].to_vec()
        };
        let accepted = chain.len();
        let mut rows = vec![(1001, bits(&first)?)];
        for (i, &id) in chain.iter().take(accepted).enumerate() {
            rows.push((id, bits(&m.decode_dflash2(id, 15 - i)?)?));
        }
        let (p, a, b, _) = m.finish_dflash2()?.unwrap();
        ensure!((p, a, b) == (15, accepted, 1));
        prefixes.push((rows, state_bits(&m.language)?));
    }
    if std::env::var("MLXL3_LFM3_TREE").as_deref() == Ok("1") {
        ensure!(branched, "no sibling branch tested");
    }
    ensure!(m.decode_dflash2(128000, 2).is_err());
    ensure!(m.language.position() == 0);
    m.configure_dflash2(None, 0)?;
    ensure!(!m.dflash2_active());
    for (rows, expected) in prefixes {
        prefill(&mut m, &prompt)?;
        for (id, want) in rows {
            ensure!(want.len() == 128000 && bits(&m.forward(&[id])?)? == want);
        }
        ensure!(!expected.is_empty() && state_bits(&m.language)? == expected);
    }
    Ok(())
}

#[test]
#[ignore = "physical Apple GPU, MLXL3_LFM3_MODEL; every branch and deep chain"]
fn lfm3_dflash_tree_rows_are_serial_paths() -> Result<()> {
    let mut m = model()?;
    let mut screened = 0;
    let mut sparse_rows = 0;
    let mut projected = 0;
    let mut completed = 0;
    let mut draws = [[0; 4]; 2];
    let mut overflow = [0; 2];
    let mpp = crate::array::supports_exl3_tensor_ops()?;
    if mpp {
        ensure!(m.enable_certified_head()?);
    }
    for (n, parents) in [
        (
            251,
            (0usize..16)
                .map(|r| r.saturating_sub(1))
                .collect::<Vec<_>>(),
        ),
        (255, (0usize..16).map(|r| r.saturating_sub(1) / 2).collect()),
        (300, vec![0; 16]),
    ] {
        let prompt = tokens(n, 199);
        let mut depths = vec![0usize];
        for &p in &parents[1..] {
            depths.push(depths[p] + 1);
        }
        let tree = crate::speculative::DraftTree {
            tokens: tokens(16, 87),
            parents,
            depths,
        };
        prefill(&mut m, &prompt)?;
        let base = snapshot(&m.language)?;
        let mut taps = vec![];
        let counter = &crate::linear::LFM3_P16_CALLS;
        let before = counter.load(std::sync::atomic::Ordering::Relaxed);
        let (logits, pending) = m.language.verify_tree(&tree, &mut taps)?;
        if std::env::var("MLXL3_LFM3_VERIFY_MB").as_deref() == Ok("mpp16") {
            let calls = counter.load(std::sync::atomic::Ordering::Relaxed) - before;
            eprintln!("P16 calls={calls}");
            ensure!(calls > 0);
        }
        ensure!(taps.len() == 5 && logits.shape() == [16, 128000]);
        let got = bits(&logits)?;
        if let Some(probs) = m.language.screen_tree_sample(&pending)? {
            let values = probs.to_f32()?;
            let full = crate::sampling::log_prob_rows(&logits)?;
            ensure!(values.len() == 16 * 128000 && full.len() == 16);
            let [partial, sparse, filled] = crate::lfm3_cert_head::TREE_STAGES
                .with(|cell| cell.take())
                .context("missing head stages")?;
            let partial = partial.to_f32()?;
            let sparse = sparse.to_f32()?;
            let filled = filled.to_f32()?;
            ensure!([partial.len(), sparse.len(), filled.len()] == [got.len(); 3]);
            for (j, k) in [80, 256].into_iter().enumerate() {
                for (i, (p, min)) in [(0.9, 0.02), (1., 0.), (1., 0.02), (0.9, 0.)]
                    .into_iter()
                    .enumerate()
                {
                    let sampler = crate::sampling::Sampler::new(0.85, k, p, 1.1, 0.)?
                        .with_filters(min, 0.)?;
                    if i == 0 {
                        let history =
                            crate::sampling::History::from_tokens(&[8, 41, 12, 8, 17, 47, 42, 17]);
                        let rank = crate::topk_readback::tile_rank(
                            k,
                            sampler.penalty_span(&history, &tree.tokens[1..]),
                            2000,
                        );
                        let words = crate::topk_readback::top_rows(&probs, rank)?.to_u32()?;
                        ensure!(words.len() == 4100 * tree.rows());
                        overflow[j] += words
                            .as_chunks::<4100>()
                            .0
                            .iter()
                            .filter(|r| r[0] > 512)
                            .count();
                    }
                    draws[j][i] += crate::lfm3::Lfm3::check_tree_draws(
                        &logits, &probs, &tree, &full, sampler,
                    )?;
                }
            }
            for (r, (row, want)) in values.as_chunks::<128000>().0.iter().zip(full).enumerate() {
                let base = r * 128000;
                let valid = sparse[base].is_finite();
                sparse_rows += usize::from(valid);
                ensure!(want.len() == 128000 && want.iter().chain(row).all(|x| x.is_finite()));
                for i in base..base + 128000 {
                    if valid {
                        ensure!(sparse[i].to_bits() == values[i].to_bits());
                    } else {
                        ensure!(
                            sparse[i] == f32::NEG_INFINITY && filled[i].to_bits() == got[i],
                            "completion mismatch {i}"
                        );
                    }
                    if partial[i].is_finite() {
                        ensure!(partial[i].to_bits() == got[i], "candidate mismatch {i}");
                        projected += 1;
                    } else {
                        ensure!(partial[i] == f32::NEG_INFINITY);
                        completed += usize::from(!valid);
                    }
                }
                let mut ids = (0..128000).collect::<Vec<_>>();
                ids.select_nth_unstable_by(255, |&a, &b| want[b].total_cmp(&want[a]));
                let cutoff = want[ids[255]];
                ensure!(
                    row.iter()
                        .zip(&want)
                        .all(|(&x, &y)| x.to_bits() == y.to_bits() || (x < cutoff && y < cutoff)),
                    "head top-256 mismatch"
                );
                screened += 1;
            }
        }
        if mpp {
            let pairs = m.language.screen_tree(&pending)?.to_u32()?;
            let full = logits.chat_greedy_ids()?;
            ensure!(pairs.len() == 32 && full.len() == 16);
            let mut count = 0;
            for (p, id) in pairs.as_chunks::<2>().0.iter().zip(full) {
                ensure!(p[1] <= 1);
                if p[1] == 1 {
                    ensure!(p[0] == id);
                    count += 1;
                }
            }
            ensure!(count > 0);
            eprintln!("MPP16 certified={count}/16");
        }
        for leaf in 0..16 {
            restore(&mut m.language, &base)?;
            let mut rows = vec![leaf];
            while *rows.last().unwrap() != 0 {
                rows.push(tree.parents[*rows.last().unwrap()]);
            }
            rows.reverse();
            for &r in &rows {
                let expected = bits(&m.forward(&[tree.tokens[r]])?)?;
                ensure!(
                    expected == got[r * 128000..(r + 1) * 128000],
                    "tree logits n={n} row={r}"
                );
            }
            let states = state_bits(&m.language)?;
            let next = bits(&m.forward(&[914])?)?;
            restore(&mut m.language, &base)?;
            let mut captured = vec![];
            let (_, pending) = m.language.verify_tree(&tree, &mut captured)?;
            let count = m.language.commit_branch(pending, leaf, &mut captured)?;
            ensure!(count as usize == rows.len() && state_bits(&m.language)? == states);
            ensure!(bits(&m.forward(&[914])?)? == next);
        }
        eprintln!(
            "tree prefix={n} rows=16 depth={} commits=16",
            tree.depths[15]
        );
    }
    if std::env::var("MLXL3_LFM3_TREE_HEAD").as_deref() == Ok("1") {
        eprintln!(
            "HEAD7b top256 rows={screened}/48 sparse={sparse_rows} projected={projected} completed={completed} draws={draws:?} overflow={overflow:?}"
        );
        ensure!(screened == 48);
        ensure!(sparse_rows > 0 && sparse_rows < 48 && projected > 0 && completed > 0);
        ensure!(draws.iter().all(|d| d.iter().any(|&n| n > 0)));
    }
    Ok(())
}

#[test]
#[ignore = "physical M5, MLXL3_LFM3_TREE_HEAD=shared4, LFM3 target"]
fn lfm3_dflash_shared_head() -> Result<()> {
    use crate::lfm3_cert_head::{TREE_STAGES, shared_tree_head};
    use crate::sampling::Sampler;
    ensure!(shared_tree_head(4) && !shared_tree_head(5));
    let mut m = model()?;
    ensure!(m.enable_certified_head()?);
    let mut total = 0;
    let mut total_sparse = 0;
    let mut greedy = 0;
    let mut draws = 0;
    for (n, prefix) in [(2, 251), (3, 255), (4, 300), (4, 511)] {
        prefill(&mut m, &tokens(prefix, 199))?;
        let tree = AuditCase::Branches.tree(n);
        let mut taps = Vec::new();
        let (logits, pending) = m.language.verify_tree(&tree, &mut taps)?;
        let full = crate::sampling::log_prob_rows(&logits)?;
        let expected = bits(&logits)?;
        let ids = logits.chat_greedy_ids()?;
        let choices = m.language.screen_tree(&pending)?.to_u32()?;
        ensure!(ids.len() == n && choices.len() == 2 * n);
        for (&id, &[got, valid]) in ids.iter().zip(choices.as_chunks::<2>().0) {
            ensure!(valid <= 1 && (valid == 0 || got == id));
            greedy += valid;
        }
        let _ = TREE_STAGES.with(|cell| cell.take());
        let probs = m
            .language
            .screen_tree_sample(&pending)?
            .context("missing V5 head")?;
        let selected = probs.to_f32()?;
        let [first, sparse, complete] = TREE_STAGES
            .with(|cell| cell.take())
            .context("shared projection did not run")?;
        let first = first.to_f32()?;
        let sparse = sparse.to_f32()?;
        let complete = complete.to_f32()?;
        let count = n * 128000;
        ensure!(full.len() == n && expected.len() == count);
        ensure!([first.len(), sparse.len(), complete.len(), selected.len()] == [count; 4]);
        // Count distinct vocabulary columns requested by each pass.
        // A column shared by several rows costs one weight load per pass.
        let mut candidate = vec![false; 128000];
        let mut retry = vec![false; 128000];
        let mut sparse_rows = 0;
        for (r, want) in full.iter().enumerate() {
            let base = r * 128000;
            let valid = sparse[base].is_finite();
            sparse_rows += usize::from(valid);
            let mut sorted = want.clone();
            let cutoff = *sorted.select_nth_unstable_by(255, |a, b| b.total_cmp(a)).1;
            for (j, &reference) in want.iter().enumerate() {
                let i = base + j;
                if first[i].is_finite() {
                    candidate[j] = true;
                    ensure!(first[i].to_bits() == expected[i], "V5 candidate {n}/{i}");
                } else {
                    ensure!(first[i] == f32::NEG_INFINITY);
                    retry[j] |= !valid;
                }
                if valid {
                    ensure!(selected[i].to_bits() == sparse[i].to_bits());
                } else {
                    ensure!(sparse[i] == f32::NEG_INFINITY);
                    ensure!(
                        complete[i].to_bits() == expected[i],
                        "V5 completion {n}/{i}"
                    );
                }
                ensure!(
                    selected[i].is_finite()
                        && (selected[i].to_bits() == reference.to_bits()
                            || (valid && selected[i] < cutoff && reference < cutoff)),
                    "V5 probability {n}/{i}"
                );
            }
        }
        for k in [50, 80, 256] {
            for (p, min) in [(1., 0.), (0.9, 0.02)] {
                let s = Sampler::new(0.85, k, p, 1.1, 0.25)?.with_filters(min, 0.1)?;
                draws += crate::lfm3::Lfm3::check_tree_draws(&logits, &probs, &tree, &full, s)?;
            }
        }
        if crate::lfm3_cert_head::union_head() {
            for (j, &used) in candidate.iter().enumerate() {
                ensure!(!(used && retry[j]), "DF22 duplicate column {j}");
                ensure!((0..n).all(|r| first[r * 128000 + j].is_finite() == used));
            }
            eprintln!("DF22 disjoint columns rows={n}");
        }
        let first_cols = candidate.into_iter().filter(|v| *v).count();
        let retry_cols = retry.into_iter().filter(|v| *v).count();
        eprintln!(
            "V5_HEAD rows={n} sparse={sparse_rows} candidate_cols={first_cols} retry_cols={retry_cols}"
        );
        total += n;
        total_sparse += sparse_rows;
    }
    eprintln!("V5_HEAD checked={total} greedy={greedy} draws={draws} sparse={total_sparse}");
    ensure!(total == 13 && greedy > 0 && draws > 0);
    Ok(())
}

/// Logits rows, verification commits, states and the following T1 step all
/// match sequential T1 bit for bit, including across the SWA window edge.
#[test]
#[ignore = "physical Apple GPU and MLXL3_LFM3_MODEL; LFM3-PLD end-to-end oracle"]
fn verify_rows_and_commits_match_sequential_t1_bits() -> Result<()> {
    let mut model = model()?;
    let mut cases = 0;
    for (prefix, rows) in [
        (24usize, 2usize),
        (24, 4),
        (253, 4),
        (254, 3),
        (300, 4),
        (300, 2),
    ] {
        let prompt = tokens(prefix, 17 + prefix as u32);
        let run = tokens(rows + 1, 911 + prefix as u32 + rows as u32);
        prefill(&mut model, &prompt)?;
        let base = snapshot(&model.language)?;
        // Sequential reference: logits and states after each of rows + 1 steps.
        let mut reference = Vec::new();
        for &token in &run {
            let logits = bits(&model.forward(&[token])?)?;
            ensure!(logits.len() == 128_000, "unexpected T1 logit count");
            reference.push((logits, state_bits(&model.language)?));
        }
        restore(&mut model.language, &base)?;
        let (logits, _) = model.verify_rows(&run[..rows])?;
        ensure!(
            logits.shape() == [rows as i32, 128_000],
            "verification shape"
        );
        let logits = bits(&logits)?;
        for row in 0..rows {
            let actual = &logits[row * 128_000..(row + 1) * 128_000];
            let mismatches = actual
                .iter()
                .zip(&reference[row].0)
                .filter(|(a, b)| a != b)
                .count();
            eprintln!(
                "PLD_E2E prefix={prefix} rows={rows} row={row} logit_mismatches={mismatches}"
            );
            ensure!(mismatches == 0, "verification logits differ from T1");
        }
        ensure!(
            state_bits(&model.language)? == state_bits_from(&base, &mut model)?,
            "verification mutated the cache"
        );
        for accepted in 1..=rows {
            restore(&mut model.language, &base)?;
            let (_, verification) = model.verify_rows(&run[..rows])?;
            model.commit_verified(verification, accepted as i32)?;
            ensure!(model.language.position() as usize == prefix + accepted);
            let states = state_bits(&model.language)?;
            let expected = &reference[accepted - 1].1;
            ensure!(states.len() == expected.len(), "state count differs");
            for (actual, wanted) in states.iter().zip(expected) {
                ensure!(
                    actual.0 == wanted.0 && actual.1 == wanted.1 && actual.2 == wanted.2,
                    "state {} differs after committing {accepted}/{rows}",
                    actual.0
                );
            }
            let next = bits(&model.forward(&[run[accepted]])?)?;
            ensure!(
                next == reference[accepted].0,
                "T1 step after committing {accepted}/{rows} differs"
            );
            eprintln!(
                "PLD_E2E prefix={prefix} rows={rows} commit={accepted} states={} next_step=exact",
                states.len()
            );
            cases += 1;
        }
    }
    // Invalid commits are refused and reset the model.
    let prompt = tokens(40, 5);
    prefill(&mut model, &prompt)?;
    let (_, verification) = model.verify_rows(&tokens(3, 6))?;
    ensure!(model.commit_verified(verification, 4).is_err());
    ensure!(model.language.position() == 0 && model.state_arrays().is_empty());
    prefill(&mut model, &prompt)?;
    let (_, stale) = model.verify_rows(&tokens(2, 7))?;
    model.forward(&[1234])?;
    ensure!(model.commit_verified(stale, 1).is_err());
    ensure!(model.verify_rows(&tokens(1, 8)).is_err());
    ensure!(model.verify_rows(&tokens(5, 9)).is_err());
    eprintln!("PLD_E2E commits={cases} invalid=refused");
    ensure!(cases == 19, "unexpected case count {cases}");
    Ok(())
}

fn state_bits_from(snapshot: &Snapshot, model: &mut crate::lfm3::Lfm3) -> Result<Vec<StateBits>> {
    let current = snapshot_states(model)?;
    restore(&mut model.language, snapshot)?;
    let base = state_bits(&model.language)?;
    restore(&mut model.language, &current)?;
    Ok(base)
}

fn snapshot_states(model: &crate::lfm3::Lfm3) -> Result<Snapshot> {
    snapshot(&model.language)
}

/// Indicative GPU cost of one verification against one T1 step (not a
/// generation benchmark): same cache, alternating order, greedy IDs read back.
#[test]
#[ignore = "physical Apple GPU and MLXL3_LFM3_MODEL; LFM3-PLD microbenchmark"]
fn verify_rows_cost_microbenchmark() -> Result<()> {
    let mut model = model()?;
    let prefix = std::env::var("MLXL3_PLD_PREFIX")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(300usize);
    prefill(&mut model, &tokens(prefix, 3))?;
    let base = snapshot(&model.language)?;
    let run = tokens(4, 4);
    let mut samples: Vec<Vec<f64>> = vec![Vec::new(); 4];
    for iteration in 0..50 {
        for slot in 0..4 {
            let rows = (slot + iteration) % 4 + 1;
            restore(&mut model.language, &base)?;
            let started = std::time::Instant::now();
            let ids = if rows == 1 {
                model.forward(&run[..1])?.chat_greedy_ids()?
            } else {
                let (logits, verification) = model.verify_rows(&run[..rows])?;
                let ids = (0..rows as i32)
                    .map(|row| {
                        logits
                            .slice(0, row, row + 1)?
                            .reshape(&[1, 1, 128_000])?
                            .log_probs()?
                            .argmax()?
                            .reshape(&[1])
                    })
                    .collect::<Result<Vec<_>>>()?;
                let ids = Array::concatenate(&ids.iter().collect::<Vec<_>>(), 0)?.to_u32()?;
                model.commit_verified(verification, rows as i32)?;
                ids
            };
            for (_, state) in model.state_arrays() {
                state.eval()?;
            }
            let elapsed = started.elapsed().as_secs_f64() * 1e3;
            ensure!(ids.len() == rows, "missing greedy IDs");
            if iteration >= 10 {
                samples[rows - 1].push(elapsed);
            }
        }
    }
    for (index, values) in samples.iter_mut().enumerate() {
        values.sort_by(f64::total_cmp);
        let median = values[values.len() / 2];
        eprintln!(
            "PLD_BENCH prefix={prefix} rows={} n={} median_ms={median:.3} p10={:.3} p90={:.3}",
            index + 1,
            values.len(),
            values[values.len() / 10],
            values[values.len() * 9 / 10]
        );
    }
    Ok(())
}

fn greedy_id(logits: &Array) -> Result<u32> {
    logits
        .chat_greedy_ids()?
        .first()
        .copied()
        .context("no greedy ID")
}

/// The bridge loop: stop before an end ID, never forward the last budget ID.
fn decode(
    model: &mut crate::lfm3::Lfm3,
    prompt: &[u32],
    budget: usize,
    eos: &[u32],
    lookup: bool,
) -> Result<(Vec<u32>, usize)> {
    model.reset();
    let mut logits = None;
    for chunk in prompt.chunks(256) {
        logits = Some(model.forward(chunk)?);
    }
    let mut next = greedy_id(&logits.context("empty prompt")?)?;
    let mut session = crate::lfm3::PromptLookup::new(prompt);
    let mut generated = Vec::new();
    loop {
        if eos.contains(&next) {
            break;
        }
        generated.push(next);
        if generated.len() == budget {
            break;
        }
        next = if lookup {
            session.advance(model, next, budget - generated.len(), eos, |_| true)?
        } else {
            greedy_id(&model.forward(&[next])?)?
        };
    }
    Ok((generated, session.blocks))
}

/// Emitted IDs and the final cache equal plain T1 greedy decoding for every
/// budget (blocks clipped by the budget) and for an end ID inside a block.
#[test]
#[ignore = "physical Apple GPU and MLXL3_LFM3_MODEL; LFM3-PLD session oracle"]
fn prompt_lookup_session_matches_t1_greedy_ids_and_cache() -> Result<()> {
    let mut model = model()?;
    // A repeated random span: induction makes the target copy it.
    let span = tokens(48, 77);
    let prompt = [&tokens(30, 78)[..], &span, &tokens(5, 79), &span[..20]].concat();
    let (reference, _) = decode(&mut model, &prompt, 48, &[], false)?;
    let reference_states = state_bits(&model.language)?;
    let mut blocks = 0;
    let mut checked = 0;
    for budget in (1..=24).chain([31, 32, 33, 34, 47, 48]) {
        let (plain, _) = decode(&mut model, &prompt, budget, &[], false)?;
        let plain_states = state_bits(&model.language)?;
        let plain_position = model.language.position();
        let (lookup, used) = decode(&mut model, &prompt, budget, &[], true)?;
        ensure!(
            plain == reference[..budget],
            "T1 replay is not deterministic"
        );
        ensure!(lookup == plain, "budget {budget}: lookup IDs differ");
        ensure!(
            model.language.position() == plain_position
                && state_bits(&model.language)? == plain_states,
            "budget {budget}: lookup cache differs"
        );
        if budget == 48 {
            ensure!(
                plain_states == reference_states,
                "final reference cache differs"
            );
        }
        blocks += used;
        checked += 1;
    }
    ensure!(blocks > 0, "the fixture never produced a lookup block");
    // End IDs taken from inside the copied region.
    let mut stops = 0;
    for index in [6usize, 9, 13, 20, 27] {
        let eos = [reference[index]];
        let (plain, _) = decode(&mut model, &prompt, 48, &eos, false)?;
        let plain_states = state_bits(&model.language)?;
        let (lookup, used) = decode(&mut model, &prompt, 48, &eos, true)?;
        ensure!(lookup == plain, "end ID {index}: lookup IDs differ");
        ensure!(
            state_bits(&model.language)? == plain_states,
            "end ID {index}: lookup cache differs"
        );
        eprintln!(
            "PLD_SESSION eos_index={index} emitted={} blocks={used}",
            plain.len()
        );
        stops += 1;
    }
    eprintln!(
        "PLD_SESSION budgets={checked} blocks={blocks} eos_cases={stops} reference={reference:?}"
    );
    Ok(())
}

/// `decode` through the L4+L3 session (whole-context two-ID lookup, steps
/// without a proposal on the certified head).
fn decode_v2(
    model: &mut crate::lfm3::Lfm3,
    prompt: &[u32],
    budget: usize,
    eos: &[u32],
) -> Result<(Vec<u32>, usize, [usize; 2])> {
    ensure!(model.enable_certified_head()?, "LFM3 head not supported");
    model.reset();
    let mut logits = None;
    for chunk in prompt.chunks(256) {
        logits = Some(model.forward(chunk)?);
    }
    let mut next = greedy_id(&logits.context("empty prompt")?)?;
    let mut session = crate::lfm3::PromptLookup::new_v2(prompt);
    session.use_certified_head();
    let mut generated = Vec::new();
    loop {
        if eos.contains(&next) {
            break;
        }
        generated.push(next);
        if generated.len() == budget {
            break;
        }
        next = session.advance(model, next, budget - generated.len(), eos, |_| false)?;
    }
    Ok((generated, session.blocks, session.certified))
}

/// L4+L3 session oracle: IDs and final caches equal plain T1 greedy
/// decoding for every budget, end IDs inside blocks, on an induction prompt
/// and a small-alphabet prompt (frequent wrong two-ID proposals).
#[test]
#[ignore = "physical Apple GPU and MLXL3_LFM3_MODEL; L4+L3 lookup v2 session oracle"]
fn lookup_v2_session_matches_t1_greedy_ids_and_cache() -> Result<()> {
    let mut model = model()?;
    let span = tokens(48, 77);
    let induction = [&tokens(30, 78)[..], &span, &tokens(5, 79), &span[..20]].concat();
    // Common text IDs from a small alphabet: frequent, often wrong two-ID
    // proposals. (IDs 0..63, control tokens, diverge in the v1 path too:
    // pre-existing PLD limit recorded in opti.md.)
    let repeated: Vec<u32> = tokens(40, 5).iter().map(|t| 1000 + t % 64).collect();
    let mut totals = [0usize; 3];
    for (name, prompt) in [("induction", induction), ("small_alphabet", repeated)] {
        let (reference, _) = decode(&mut model, &prompt, 48, &[], false)?;
        for budget in (1..=12).chain([23, 24, 25, 47, 48]) {
            let (plain, _) = decode(&mut model, &prompt, budget, &[], false)?;
            let plain_states = state_bits(&model.language)?;
            let plain_position = model.language.position();
            let (lookup, blocks, certified) = decode_v2(&mut model, &prompt, budget, &[])?;
            ensure!(
                plain == reference[..budget],
                "T1 replay is not deterministic"
            );
            ensure!(lookup == plain, "{name} budget {budget}: v2 IDs differ");
            let v2_position = model.language.position();
            let v2_states = state_bits(&model.language)?;
            ensure!(
                v2_position == plain_position && v2_states == plain_states,
                "{name} budget {budget}: v2 cache differs"
            );
            totals[0] += blocks;
            totals[1] += certified[0];
            totals[2] += certified[1];
        }
        for index in [6usize, 13, 27] {
            let eos = [reference[index]];
            let (plain, _) = decode(&mut model, &prompt, 48, &eos, false)?;
            let plain_states = state_bits(&model.language)?;
            let (lookup, _, _) = decode_v2(&mut model, &prompt, 48, &eos)?;
            ensure!(lookup == plain, "{name} end ID {index}: v2 IDs differ");
            ensure!(
                state_bits(&model.language)? == plain_states,
                "{name} end ID {index}: v2 cache differs"
            );
        }
        eprintln!("PLD_V2 {name} ok");
    }
    eprintln!(
        "PLD_V2 blocks={} certified_steps={} certified_fallbacks={}",
        totals[0], totals[1], totals[2]
    );
    ensure!(
        totals[0] > 0 && totals[1] > 0,
        "v2 blocks or certified steps never ran"
    );
    Ok(())
}

#[test]
#[ignore = "physical Apple GPU and LFM3 target/draft"]
fn lfm3_dflash_stream_interruptions() -> Result<()> {
    stream_interruptions(crate::sampling::Sampler::new(0.85, 50, 1., 1.1, 0.)?, &[])
}

#[test]
#[ignore = "physical Apple GPU and LFM3 target/draft"]
fn lfm3_dflash_stream_penalties() -> Result<()> {
    let history = [847, 11, 847, 99, 12, 12, 7, 7, 7, 11, 42].repeat(3);
    stream_interruptions(
        crate::sampling::Sampler::new(0.85, 50, 1., 1.1, 0.25)?.with_filters(0., 0.1)?,
        &history,
    )
}

fn stream_interruptions(sampler: crate::sampling::Sampler, prefix: &[u32]) -> Result<()> {
    use crate::sampling::History;
    let cost_before = crate::lfm3::Lfm3::cost_tree_count();
    let _ = crate::lfm3_cert_head::TREE_STAGES.with(|cell| cell.take());
    let e4 = &crate::linear::LFM3_E4_CALLS;
    let initial = e4.load(std::sync::atomic::Ordering::Relaxed);
    let mut m = model()?;
    if std::env::var("MLXL3_LFM3_TREE_HEAD").as_deref() == Ok("1")
        || crate::lfm3_cert_head::shared_tree_head(4)
    {
        ensure!(m.enable_certified_head()?);
    }
    let path = std::env::var("MLXL3_LFM3_DFLASH2")?;
    let prompt = tokens(251, 187);
    let mut previews = 0;
    let mut sampled = 0;
    let mut consumed = 0;
    let wide = crate::linear::wide_queue();
    let mut cases = vec![(3, 1), (3, 5), (15, 17)];
    if wide.is_some() {
        cases.extend([(7, 19), (15, 41)]);
    }
    let total = cases.iter().map(|(_, stop)| stop).sum::<usize>();
    for (width, stop) in cases {
        m.configure_dflash2(None, 1)?;
        prefill(&mut m, &prompt)?;
        let mut reference = Vec::new();
        let mut rng = 411;
        let mut id = 847;
        let mut history = History::from_tokens(prefix);
        for _ in 0..stop {
            history.push(id);
            let logits = m.forward(&[id])?;
            let next = sampler
                .distribution(logits.log_probs()?.to_f32()?, &history, &[])?
                .canonical()
                .sample(&mut rng);
            reference.push((id, bits(&logits)?, next, rng));
            id = next;
        }
        let states = state_bits(&m.language)?;
        m.configure_dflash2(Some(std::path::Path::new(&path)), width)?;
        prefill(&mut m, &prompt)?;
        let mut rng = 411;
        let mut history = History::from_tokens(prefix);
        let mut observed = [false; 17];
        for (i, (id, want, next, expected_rng)) in reference.into_iter().enumerate() {
            history.push(id);
            let before = m.dflash2_profile().context("profile")?.1;
            let got = m.decode_dflash2_stream(id, 64 - i, &sampler, &history, false, rng)?;
            let after = m.dflash2_profile().context("profile")?.1;
            if after.lfm3_queued_pairs > before.lfm3_queued_pairs {
                let n = after.verified_rows - before.verified_rows;
                ensure!((2..=width + 1).contains(&n));
                observed[n] = true;
            }
            previews += usize::from(m.has_dflash2_preview());
            ensure!(bits(&got)? == want, "stream logits {width}/{i}");
            let drawn = match m.dflash2_pick(&sampler, &history, &mut rng)? {
                Some(id) => {
                    sampled += 1;
                    id
                }
                None => sampler
                    .distribution(got.log_probs()?.to_f32()?, &history, &[])?
                    .canonical()
                    .sample(&mut rng),
            };
            ensure!(
                drawn == next && rng == expected_rng,
                "stream RNG {width}/{i}"
            );
        }
        let (_, stats) = m.dflash2_profile().context("missing profile")?;
        eprintln!(
            "PAIR width={width} pairs={} hits={} choices={}",
            stats.lfm3_queued_pairs, stats.lfm3_queue_hits, stats.lfm3_device_choices
        );
        consumed += stats.lfm3_queue_hits;
        if let Some(auto) = wide {
            eprintln!("DF20 width={width} stop={stop} rows={observed:?}");
            ensure!(stats.lfm3_queued_pairs > 0);
            if !auto {
                ensure!(observed[(width + 1).min(crate::linear::mixed_tree_cap())]);
            }
            if auto && stop == 41 {
                ensure!(observed[4] && observed[8] && observed[16]);
            }
        }
        m.finish_dflash2()?;
        ensure!(
            m.language.position() == 251 + stop as i32
                && states.len() == 35
                && states == state_bits(&m.language)?
        );
    }
    eprintln!("STREAM previews={previews} sampled={sampled}/{total}");
    let cost_trees = crate::lfm3::Lfm3::cost_tree_count() - cost_before;
    let shared = crate::lfm3_cert_head::shared_tree_head(4)
        && crate::lfm3_cert_head::TREE_STAGES
            .with(|cell| cell.take())
            .is_some();
    eprintln!("V5_STREAM cost_trees={cost_trees} shared={shared}");
    if std::env::var("MLXL3_LFM3_VERIFY_MB").as_deref() == Ok("e4") {
        let calls = e4.load(std::sync::atomic::Ordering::Relaxed) - initial;
        eprintln!("E4 calls={calls}");
        ensure!(calls >= 96 && calls.is_multiple_of(96));
    }
    if std::env::var("MLXL3_LFM3_VERIFY_MB").as_deref() == Ok("q5e4") {
        let calls = e4.load(std::sync::atomic::Ordering::Relaxed) - initial;
        eprintln!("Q5 E4 calls={calls}");
        ensure!(calls > 0);
    }
    if std::env::var("MLXL3_LFM3_AHEAD").as_deref() == Ok("2") {
        ensure!(consumed > 0);
    }
    if std::env::var("MLXL3_LFM3_TREE").as_deref() == Ok("1") && crate::topk_readback::ar_enabled()
    {
        ensure!(sampled > 0);
    }
    if std::env::var("MLXL3_LFM3_AHEAD").as_deref() == Ok("1")
        && std::env::var("MLXL3_LFM3_TREE").as_deref() == Ok("1")
        && !matches!(
            std::env::var("MLXL3_LFM3_VERIFY_MB").as_deref(),
            Ok("16" | "mpp16")
        )
        && crate::topk_readback::ar_enabled()
    {
        ensure!(previews > 0);
    }
    Ok(())
}

#[test]
#[ignore = "physical M5: compare T16 stream choices with the CPU sampler on its own logits"]
fn lfm3_v6_tensor_stream() -> Result<()> {
    use crate::sampling::{History, Sampler};
    use std::sync::atomic::Ordering::Relaxed;
    let rows = match std::env::var("MLXL3_LFM3_VERIFY_MB").as_deref() {
        Ok("t16" | "t16g") => 16,
        Ok("t8g") => 8,
        _ => anyhow::bail!("expected tensor verifier"),
    };
    let path = std::env::var("MLXL3_LFM3_DFLASH2")?;
    let mut m = model()?;
    m.configure_dflash2(Some(std::path::Path::new(&path)), 15)?;
    let sampler = Sampler::new(0.85, 80, 0.9, 1.1, 0.25)?.with_filters(0.02, 0.1)?;
    let mut used = 0;
    let mut run = |stop| -> Result<_> {
        let start = crate::linear::LFM3_T16_CALLS.load(Relaxed);
        prefill(&mut m, &tokens(251, 187))?;
        let mut history = History::default();
        let mut rng = 411;
        let mut token = 847;
        let mut emitted = Vec::new();
        for i in 0..stop {
            history.push(token);
            let logits = m.decode_dflash2_stream(token, 64 - i, &sampler, &history, false, rng)?;
            ensure!(logits.shape() == [1, 1, 128000]);
            let mut reference = rng;
            let dist = sampler
                .distribution(logits.log_probs()?.to_f32()?, &history, &[])?
                .canonical();
            let want = dist.sample(&mut reference);
            token = if let Some(id) = m.dflash2_pick(&sampler, &history, &mut rng)? {
                used += 1;
                id
            } else {
                dist.sample(&mut rng)
            };
            ensure!(token == want && rng == reference, "T16 sampling at {i}");
            emitted.push((token, rng));
        }
        let (_, profile) = m.dflash2_profile().context("missing T16 stats")?;
        let (n, _, blocks, _) = m.finish_dflash2()?.context("missing T16 commit")?;
        let calls = crate::linear::LFM3_T16_CALLS.load(Relaxed) - start;
        ensure!(
            blocks > 0
                && calls == 96 * blocks
                && n == 15 * blocks
                && (rows * blocks..=16 * blocks).contains(&profile.verified_rows)
        );
        let states = state_bits(&m.language)?;
        ensure!(states.len() == 35 && m.language.position() == 251 + stop as i32);
        eprintln!("V6 stream stop={stop} blocks={blocks} tensor={calls}");
        Ok((emitted, states))
    };
    let short = run(5)?;
    let long = run(23)?;
    ensure!(short.0 == long.0[..5] && short == run(5)?);
    eprintln!("V6 stream device choices={used}/33");
    ensure!(used > 0);
    Ok(())
}

#[test]
#[ignore = "physical M5: compare each AR optimization with unchanged T1"]
fn lfm3_ar8_exact() -> Result<()> {
    ar_oracle("all", ["0", "gate", "rope", "mask", "all"])
}

#[test]
#[ignore = "physical M5: compare progressive submission and AR8 against T1"]
fn lfm3_ar9_exact() -> Result<()> {
    ar_oracle("all4", ["0", "pipe4", "pipe8", "all4", "all8"])
}

#[test]
#[ignore = "physical M5: NT2 in the AR-only graph scope"]
fn lfm3_ar10_exact() -> Result<()> {
    ar_oracle("fast8", ["0", "pipe8", "nt8", "fast8", "all4"])
}

#[test]
#[ignore = "physical M5: mixed-rate 5 bpw AR11 compared to 5 bpw T1"]
fn lfm3_ar11_exact() -> Result<()> {
    ar_oracle("draw5", ["0", "pipe5", "q5all", "fast5", "draw5"])
}

fn ar_oracle(active: &str, modes: [&str; 5]) -> Result<()> {
    use super::ArOptions;
    let mut m = model()?;
    ensure!(
        m.language.ar == ArOptions::parse(active) && m.language.ar != ArOptions::default(),
        "AR disabled or ineligible"
    );
    for bad in ["", "0", "1", "ALL", "unknown"] {
        ensure!(ArOptions::parse(bad) == ArOptions::default());
    }
    for n in [0, 254, 255, 256, 300, 4095] {
        m.language.ar = ArOptions::default();
        prefill(&mut m, &tokens(n, 19))?;
        let start = snapshot(&m.language)?;
        let mut reference = None;
        for mode in modes {
            restore(&mut m.language, &start)?;
            m.language.ar = ArOptions::parse(mode);
            let mut logits = vec![];
            for id in [1098, 7429] {
                let row = if matches!(active, "fast8" | "draw5") {
                    let (output, hits) = crate::linear::ar9_tiles(0, || m.forward(&[id]));
                    let expected = if matches!(mode, "fast8" | "nt8") {
                        [61, 35]
                    } else {
                        [0, 0]
                    };
                    ensure!(hits == expected, "{mode}: unexpected NT2 dispatch {hits:?}");
                    bits(&output?)?
                } else {
                    bits(&m.forward(&[id])?)?
                };
                ensure!(row.len() == 128000);
                logits.push(row);
            }
            let states = state_bits(&m.language)?;
            ensure!(states.len() == 35 && m.language.position() == n as i32 + 2);
            let record = (logits, states);
            if let Some(r) = &reference {
                ensure!(r == &record, "AR mismatch prefix={n} mode={mode}");
            } else {
                reference = Some(record);
            }
        }
        eprintln!("V8 AR prefix={n} exact 2 x 128000 logits + 35 states");
    }
    m.language.ar = ArOptions::default();
    prefill(&mut m, &tokens(300, 23))?;
    let base = snapshot(&m.language)?;
    let mut times: [Vec<f64>; 5] = Default::default();
    for cycle in 0..15 {
        for j in 0..5 {
            let i = (cycle + j) % 5;
            restore(&mut m.language, &base)?;
            m.language.ar = ArOptions::parse(modes[i]);
            let start = std::time::Instant::now();
            m.forward(&[1098])?.eval()?;
            if cycle >= 5 {
                times[i].push(start.elapsed().as_secs_f64() * 1000.);
            }
        }
    }
    let ms = times.map(|mut v| {
        v.sort_by(f64::total_cmp);
        (v[4] + v[5]) * 0.5
    });
    eprintln!("V8 AR full head 300 median_ms {modes:?}={ms:.3?}");
    if active == "all4" {
        let x = input(1, 2048, 23)?;
        x.eval()?;
        let mut timings = vec![vec![]; 8];
        let mut reference = None;
        for cycle in 0..20 {
            for j in 0..8 {
                let i = (cycle + j) % 8;
                restore(&mut m.language, &base)?;
                m.language.ar = ArOptions::parse(modes[i.min(4)]);
                let start = std::time::Instant::now();
                let out = if i < 5 {
                    vec![
                        m.language
                            .forward_with(&[1098], None, None, false, |_, h, _| h.try_clone())?,
                    ]
                } else {
                    [
                        AuditCase::Ffn,
                        AuditCase::OperatorProjections,
                        AuditCase::Head,
                    ][i - 5]
                        .component(&m.language, &x)?
                };
                Array::eval_many(&out.iter().collect::<Vec<_>>())?;
                let elapsed = start.elapsed().as_secs_f64() * 1000.;
                if cycle == 0 {
                    let outputs = out.iter().map(bits).collect::<Result<Vec<_>>>()?;
                    if i == 0 {
                        reference = Some(outputs);
                    } else if i < 5 {
                        ensure!(reference.as_ref() == Some(&outputs));
                    }
                } else if cycle >= 4 {
                    timings[i].push(elapsed);
                }
            }
        }
        for (name, mut t) in modes
            .into_iter()
            .chain(["ffn", "operators", "head"])
            .zip(timings)
        {
            t.sort_by(f64::total_cmp);
            eprintln!(
                "AR9 component={name} median_ms={:.3} n=16",
                (t[7] + t[8]) * 0.5
            );
        }
    }
    Ok(())
}

#[test]
#[ignore = "physical M5: AR9 NT and fused QMV on a progressive single row"]
fn ar9_nt_probe() -> Result<()> {
    let mut m = model()?;
    ensure!(m.language.ar == super::ArOptions::parse("all4"));
    m.language.ar = super::ArOptions::parse("pipe8");
    for n in [255, 300] {
        prefill(&mut m, &tokens(n, 91))?;
        let base = snapshot(&m.language)?;
        let mut reference = None;
        for mode in 0..8 {
            restore(&mut m.language, &base)?;
            let (logits, hits) = crate::linear::ar9_tiles(mode, || m.forward(&[1098]));
            let row = bits(&logits?)?;
            let states = state_bits(&m.language)?;
            ensure!(row.len() == 128000 && states.len() == 35);
            ensure!((hits[0] > 0) == (mode & 1 != 0) && (hits[1] > 0) == (mode & 2 != 0));
            let result = (row, states);
            if let Some(r) = &reference {
                ensure!(r == &result, "NT mismatch n={n} mode={mode}");
            } else {
                reference = Some(result);
            }
            eprintln!("AR9 NT n={n} mode={mode} hits={hits:?} exact");
        }
    }
    let base = snapshot(&m.language)?;
    let mut times = vec![vec![]; 8];
    for cycle in 0..28 {
        for j in 0..8 {
            let mode = (cycle + j) % 8;
            restore(&mut m.language, &base)?;
            let start = std::time::Instant::now();
            let (result, _) = crate::linear::ar9_tiles(mode, || {
                m.language
                    .forward_with(&[1098], None, None, false, |_, h, _| h.eval())
            });
            result?;
            if cycle >= 4 {
                times[mode].push(start.elapsed().as_secs_f64() * 1000.);
            }
        }
    }
    for (mode, mut t) in times.into_iter().enumerate() {
        t.sort_by(f64::total_cmp);
        eprintln!(
            "AR9 NT mode={mode} median_ms={:.3} samples={t:.3?}",
            (t[11] + t[12]) * 0.5
        );
    }
    Ok(())
}

#[test]
#[ignore = "physical M5: compare fused gates and rotary pairs against serial MLX"]
fn lfm3_v8_attention() -> Result<()> {
    let m = model()?;
    for rows in [2, 3, 4, 7, 8, 15, 16] {
        let x = input(rows, 2048, 400 + rows as u64)?;
        let attn = input(16 * rows, 128, 123)?.reshape(&[1, 16, rows, 128])?;
        let q = input(rows, 2048, 22)?.reshape(&[1, rows, 16, 128])?;
        let k = input(rows, 512, 29)?.reshape(&[1, rows, 4, 128])?;
        let tree = AuditCase::Branches.tree(rows as usize);
        let rotations = crate::lfm3::TreeRotations::default();
        let mut tested = 0;
        for layer in &m.language.layers {
            let Operator::Attention(a) = &layer.operator else {
                continue;
            };
            let proj = a.gate.as_ref().context("gate")?;
            let weight = proj.dense_weight().context("dense gate")?;
            let gates = (0..rows)
                .map(|i| proj.forward(&x.slice(1, i, i + 1)?))
                .collect::<Result<Vec<_>>>()?;
            let gate = Array::concatenate(&gates.iter().collect::<Vec<_>>(), 1)?;
            let expected = crate::lfm3_kernels::attention_gate(&attn, &gate)?;
            ensure!(
                bits(&expected)? == bits(&crate::lfm3_kernels::tree_gate(&x, weight, &attn)?)?,
                "gate rows={rows} layer={tested}"
            );
            let rope = a.lfm3_rope.as_ref().context("rope")?;
            let (qr, kr) = rotations.apply(rope, &q, &k, 32752, &tree.depths)?;
            for (raw, actual) in [(&q, qr), (&k, kr)] {
                let want =
                    rope.apply_depths(&raw.transpose(&[0, 2, 1, 3])?, 32752, &tree.depths)?;
                ensure!(
                    bits(&want)? == bits(&actual)?,
                    "rotation rows={rows} layer={tested}"
                );
            }
            tested += 1;
        }
        ensure!(tested == 11);
        eprintln!("V8 gate and RoPE exact: rows={rows} layers={tested}");
    }
    Ok(())
}

#[test]
#[ignore = "physical M5: adaptive stream across AR pause, resume and interrupted windows"]
fn df13_resume() -> Result<()> {
    use crate::sampling::{History, Sampler};
    let mut m = model()?;
    let dir = std::env::var("MLXL3_LFM3_DFLASH2")?;
    let sampler = Sampler::new(0.85, 50, 1., 1.1, 0.)?;
    let prompt = tokens(251, 187);
    let short = std::env::var("MLXL3_LFM3_ADAPTIVE").as_deref() == Ok("short");
    for (stop, wide, pause) in [
        (9, false, 24),
        (48, false, 24),
        (106, false, 96),
        (38, !short, 0),
        (55, false, 0),
    ] {
        m.configure_dflash2(None, 1)?;
        prefill(&mut m, &prompt)?;
        let mut history = History::default();
        let mut rng = 411;
        let mut id = 847;
        let mut reference = vec![];
        for _ in 0..stop {
            history.push(id);
            let row = m.forward(&[id])?;
            let next = sampler
                .distribution(row.log_probs()?.to_f32()?, &history, &[])?
                .canonical()
                .sample(&mut rng);
            reference.push((id, bits(&row)?, next, rng));
            id = next;
        }
        let states = state_bits(&m.language)?;
        let following = bits(&m.forward(&[914])?)?;
        m.configure_dflash2(Some(std::path::Path::new(&dir)), 15)?;
        prefill(&mut m, &prompt)?;
        ensure!(m.begin_adaptive_dflash2()?);
        if wide || pause > 0 {
            m.df13_force_budget(wide, pause);
        }
        let mut history = History::default();
        let mut rng = 411;
        for (i, (token, want, next, state)) in reference.into_iter().enumerate() {
            history.push(token);
            let got = if let Some(draw) =
                m.adaptive_dflash2_draw(token, &sampler, &history, true, &mut rng)?
            {
                ensure!(!draw.mismatch);
                draw.id
            } else {
                let row =
                    m.decode_dflash2_stream(token, 128 - i, &sampler, &history, false, rng)?;
                ensure!(bits(&row)? == want, "adaptive logits {i}");
                match m.dflash2_pick(&sampler, &history, &mut rng)? {
                    Some(id) => id,
                    None => sampler
                        .distribution(row.log_probs()?.to_f32()?, &history, &[])?
                        .canonical()
                        .sample(&mut rng),
                }
            };
            ensure!(got == next && rng == state, "adaptive draw {i}");
        }
        let (proposed, accepted, blocks, _) = m.finish_dflash2()?.context("draft")?;
        let widths = m.dflash2_profile().context("profile")?.1.drafted_widths;
        ensure!(
            widths[1..].iter().sum::<usize>() == blocks
                && widths.iter().enumerate().map(|(i, n)| i * n).sum::<usize>() == proposed
        );
        ensure!(accepted + blocks + widths[0] == stop);
        if wide {
            ensure!(widths[7] > 0);
        }
        if short {
            ensure!(widths[4..].iter().all(|&count| count == 0));
        }
        if pause > 0 {
            ensure!(widths[0] >= stop.min(usize::from(pause)));
        }
        if stop == 48 || stop == 106 {
            ensure!(widths[3] > 0);
        }
        ensure!(states.len() == 35 && states == state_bits(&m.language)?);
        ensure!(following == bits(&m.forward(&[914])?)?);
        eprintln!("DF13 exact stop={stop} widths={widths:?}");
    }
    Ok(())
}

#[test]
#[ignore = "M5 Q5: isolate four-row K7, FFN pairs and progressive submission"]
fn df14_rotation() -> Result<()> {
    use super::DF14_SUBMITS;
    use crate::linear::{DF14_MODES, DF14_PAIRS, DF14_SEVEN};
    use std::sync::atomic::Ordering::Relaxed;
    let mut m = model()?;
    prefill(&mut m, &tokens(300, 13))?;
    let base = snapshot(&m.language)?;
    let tree = AuditCase::Branches.tree(4);
    let mut reference = None;
    let mut times: [Vec<f64>; 6] = Default::default();
    // bit 0 pairs, 1 K7, 2 submission. Rotate the starting point.
    let modes = [0, 1, 2, 4, 6, 7];
    for pass in 0..12 {
        for j in 0..6 {
            let i = (j + pass) % 6;
            let mask = modes[i];
            let flags = [mask & 1 != 0, mask & 2 != 0, mask & 4 != 0];
            let mut taps = vec![];
            let pairs = DF14_PAIRS.load(Relaxed);
            let seven = DF14_SEVEN.get();
            let submit = DF14_SUBMITS.get();
            DF14_MODES.set(Some(flags));
            let start = std::time::Instant::now();
            let run = m.language.verify_tree(&tree, &mut taps);
            DF14_MODES.set(None);
            let (logits, pending) = run?;
            logits.eval()?;
            let ms = start.elapsed().as_secs_f64() * 1000.;
            ensure!(DF14_PAIRS.load(Relaxed) - pairs == 24 * usize::from(flags[0]));
            ensure!(
                DF14_SEVEN.get() - seven == 6 * usize::from(flags[1]),
                "K7 count {}",
                DF14_SEVEN.get() - seven
            );
            ensure!(DF14_SUBMITS.get() - submit == 6 * usize::from(flags[2]));
            ensure!(ms.is_finite() && ms > 0. && logits.shape() == [4, 128000] && taps.len() == 5);
            if pass == 0 {
                let values = bits(&logits)?;
                let tips = taps.iter().map(bits).collect::<Result<Vec<_>>>()?;
                m.language.commit_branch(pending, 3, &mut taps)?;
                let states = state_bits(&m.language)?;
                ensure!(states.len() == 35);
                let output = (values, tips, states, bits(&m.forward(&[914])?)?);
                if let Some(expected) = &reference {
                    ensure!(*expected == output, "mask {mask}");
                } else {
                    reference = Some(output);
                }
                restore(&mut m.language, &base)?;
            } else if pass >= 2 {
                times[i].push(ms);
            }
        }
    }
    for (mask, mut v) in modes.into_iter().zip(times) {
        let raw = v.clone();
        v.sort_by(f64::total_cmp);
        eprintln!(
            "DF14 mask={mask} exact median={:.5} raw={raw:.5?}",
            (v[4] + v[5]) * 0.5
        );
    }
    Ok(())
}

#[test]
#[ignore = "M5 Q5: compare grouped projections to separate E4 and check real dispatch"]
fn df14_pairs() -> Result<()> {
    use crate::linear::{DF14_OFF, DF14_PAIRS};
    use std::sync::atomic::Ordering::Relaxed;
    let mut m = model()?;
    prefill(&mut m, &tokens(300, 13))?;
    let x = input(4, 2048, 12345)?;
    x.eval()?;
    let mut count = DF14_PAIRS.load(Relaxed);
    for n in [2, 3] {
        AuditCase::Ffn.run(&m.language, &x.slice(1, 0, n)?)?;
        ensure!(count == DF14_PAIRS.load(Relaxed));
    }
    for case in [AuditCase::Ffn, AuditCase::Branches] {
        let mut times = [vec![], vec![]];
        let mut reference = Vec::new();
        for pass in 0..12 {
            for arm in if pass % 2 == 0 { [0, 1] } else { [1, 0] } {
                DF14_OFF.set(arm == 0);
                let run = case.run(&m.language, &x);
                DF14_OFF.set(false);
                let (outputs, _, ms) = run?;
                let calls = DF14_PAIRS.load(Relaxed);
                ensure!(
                    calls - count == 24 * arm,
                    "{case:?}: {} pairs",
                    calls - count
                );
                count = calls;
                if pass == 0 {
                    let values = outputs.iter().map(bits).collect::<Result<Vec<_>>>()?;
                    ensure!(
                        values.len()
                            == if matches!(case, AuditCase::Ffn) {
                                24
                            } else {
                                1
                            }
                    );
                    if arm == 0 {
                        reference = values;
                    } else {
                        ensure!(values == reference, "{case:?} grouped outputs differ");
                    }
                } else if pass >= 2 {
                    times[arm].push(ms);
                }
            }
        }
        let med = times.clone().map(|mut v| {
            v.sort_by(f64::total_cmp);
            (v[4] + v[5]) * 0.5
        });
        eprintln!("DF14 {case:?} 24 pairs exact median={med:.4?} samples={times:.4?}");
    }
    Ok(())
}

#[test]
#[ignore = "M5: Q5 8/16 rows vs serial T1 at the local window boundary"]
fn df16_paths() -> Result<()> {
    use crate::linear::{DF14_SEVEN, DF16_COLUMNS, DF25_PACKS, DF26_PROJECTIONS};
    let mut m = model()?;
    ensure!(m.language.ar == super::ArOptions::parse("draw5"));
    for rows in [8, 16] {
        for (n, case) in [(251, AuditCase::Chain), (255, AuditCase::Branches)] {
            prefill(&mut m, &tokens(n, 199))?;
            let base = snapshot(&m.language)?;
            let tree = case.tree(rows);
            for leaf in 0..rows {
                let mut path = vec![leaf];
                while let Some(&i) = path.last().filter(|&&i| i != 0) {
                    path.push(tree.parents[i]);
                }
                path.reverse();
                restore(&mut m.language, &base)?;
                let mut taps = vec![];
                let before = (
                    DF16_COLUMNS.get(),
                    DF14_SEVEN.get(),
                    super::DF14_SUBMITS.get(),
                );
                let p16 = &crate::linear::LFM3_P16_CALLS;
                let prior = p16.load(std::sync::atomic::Ordering::Relaxed);
                let packs = DF25_PACKS.load(std::sync::atomic::Ordering::Relaxed);
                DF26_PROJECTIONS.set((0, 0));
                let (logits, pending) = m.language.verify_tree(&tree, &mut taps)?;
                let outer = p16.load(std::sync::atomic::Ordering::Relaxed) - prior;
                let projections = DF26_PROJECTIONS.get();
                if outer == 0 && std::env::var("MLXL3_LFM3_VERIFY_PROJ").as_deref() == Ok("packed")
                {
                    ensure!(projections == (61, 1), "projection counts {projections:?}");
                    eprintln!("DF26 simple=61 grouped=1 rows={rows} prefix={n} leaf={leaf}");
                } else {
                    ensure!(projections == (0, 0), "unexpected packed projections");
                }
                let used = DF25_PACKS.load(std::sync::atomic::Ordering::Relaxed) - packs;
                if outer == 0 && std::env::var("MLXL3_LFM3_VERIFY_FFN").as_deref() == Ok("packed") {
                    ensure!(used == 72, "packed FFN count {used}");
                    eprintln!("DF25 packed={used} rows={rows} prefix={n} leaf={leaf}");
                } else {
                    ensure!(used == 0, "unexpected packed projections");
                }
                let calls = (
                    DF16_COLUMNS.get() - before.0,
                    DF14_SEVEN.get() - before.1,
                    super::DF14_SUBMITS.get() - before.2,
                );
                let expected = if std::env::var("MLXL3_LFM3_VERIFY_OUTER").as_deref() == Ok("1") {
                    134
                } else {
                    0
                };
                ensure!(
                    outer == expected && calls == (134 - expected, 6, 6),
                    "rows={rows} dispatch {calls:?} outer={outer}"
                );
                ensure!(logits.shape() == [rows as i32, 128000] && taps.len() == 5);
                let values = bits(&logits)?;
                let hidden = taps.iter().map(bits).collect::<Result<Vec<_>>>()?;
                ensure!(hidden.iter().all(|v| v.len() == rows * 2048));
                let kept = m.language.commit_branch(pending, leaf, &mut taps)?;
                let states = state_bits(&m.language)?;
                ensure!(kept as usize == path.len() && states.len() == 35);
                let next = bits(&m.forward(&[914])?)?;
                restore(&mut m.language, &base)?;
                for i in path {
                    let mut serial = vec![];
                    let row =
                        m.language
                            .forward_captured(&[tree.tokens[i]], None, Some(&mut serial))?;
                    ensure!(
                        serial.len() == 5 && bits(&row)? == values[i * 128000..(i + 1) * 128000],
                        "DF16 logits {n}/{rows}/{i}"
                    );
                    for (a, b) in serial.iter().zip(&hidden) {
                        ensure!(
                            bits(a)? == b[i * 2048..(i + 1) * 2048],
                            "DF16 tap {n}/{rows}/{i}"
                        );
                    }
                }
                ensure!(
                    states == state_bits(&m.language)? && next == bits(&m.forward(&[914])?)?,
                    "DF16 commit {n}/{rows}/{leaf}"
                );
            }
            eprintln!("DF16 exact rows={rows} prefix={n} paths={rows}");
        }
    }
    Ok(())
}

#[test]
#[ignore = "physical M5: mixed Q5 four-row verifier against serial T1"]
fn df12_four_paths() -> Result<()> {
    use std::sync::atomic::Ordering;
    let e4 = &crate::linear::LFM3_E4_CALLS;
    let mixed = std::env::var("MLXL3_LFM3_VERIFY_MB").as_deref() == Ok("q5e4");
    let mut m = model()?;
    ensure!(m.language.ar == super::ArOptions::parse("draw5"));
    for n in [251, 255, 300] {
        prefill(&mut m, &tokens(n, 199))?;
        let base = snapshot(&m.language)?;
        let tree = AuditCase::Branches.tree(4);
        for leaf in 0..4 {
            restore(&mut m.language, &base)?;
            let mut path = vec![leaf];
            while let Some(&item) = path.last().filter(|&&i| i != 0) {
                path.push(tree.parents[item]);
            }
            path.reverse();
            let mut reference = vec![];
            for &i in &path {
                reference.push(bits(&m.forward(&[tree.tokens[i]])?)?);
            }
            let states = state_bits(&m.language)?;
            let next = bits(&m.forward(&[914])?)?;
            restore(&mut m.language, &base)?;
            let mut taps = vec![];
            let before = e4.load(Ordering::Relaxed);
            let banks = crate::linear::DF22_BANKS.get();
            let (logits, pending) = m.language.verify_tree(&tree, &mut taps)?;
            let calls = e4.load(Ordering::Relaxed) - before;
            let banks = crate::linear::DF22_BANKS.get() - banks;
            if mixed && std::env::var("MLXL3_LFM3_VERIFY_FFN").as_deref() == Ok("bank4") {
                ensure!(banks > 0 && banks <= 72, "bank dispatch {banks}");
                eprintln!("DF22 FFN banks={banks} prefix={n} leaf={leaf}");
            } else {
                ensure!(banks == 0);
            }
            ensure!((calls > 0) == mixed && taps.len() == 5 && logits.shape() == [4, 128000]);
            let values = bits(&logits)?;
            for (&i, row) in path.iter().zip(reference) {
                ensure!(
                    row == values[i * 128000..(i + 1) * 128000],
                    "Q5 logits {n}/{i}"
                );
            }
            let kept = m.language.commit_branch(pending, leaf, &mut taps)?;
            ensure!(
                kept as usize == path.len()
                    && states.len() == 35
                    && states == state_bits(&m.language)?
            );
            ensure!(next == bits(&m.forward(&[914])?)?);
            if leaf == 3 {
                eprintln!("DF12 prefix={n} exact 4 paths calls={calls}");
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "physical M5: paired attention timings and exact branch commits"]
fn lfm3_v8_tree() -> Result<()> {
    let mut m = model()?;
    prefill(&mut m, &tokens(300, 13))?;
    let base = snapshot(&m.language)?;
    let n = match std::env::var("MLXL3_LFM3_VERIFY_MB").as_deref() {
        Ok("t16g") => 16,
        Ok("e4" | "q5e4") => 4,
        _ => anyhow::bail!("expected E4 or grouped verifier"),
    };
    let tree = AuditCase::Branches.tree(n);
    let mut times = [vec![], vec![], vec![], vec![]];
    let mut baseline = None;
    for cycle in 0..10 {
        for i in 0..4 {
            let mode = (i + cycle) % 4;
            let mut taps = vec![];
            let start = std::time::Instant::now();
            let mut plan = super::TreePlan::new(&tree)?;
            plan.batch_gate = mode & 1 != 0;
            plan.rotations = (mode & 2 != 0).then(Default::default);
            let (logits, pending) = crate::linear::with_lfm3_verify(|| {
                m.language.verify_batch(
                    &tree.tokens,
                    m.language.embed_tokens(&tree.tokens)?,
                    Some(&mut taps),
                    Some(plan),
                )
            })?;
            logits.eval()?;
            let ms = start.elapsed().as_secs_f64() * 1000.;
            if cycle >= 2 {
                times[mode].push(ms);
            }
            if cycle == 0 {
                let values = bits(&logits)?;
                let captured = taps.iter().map(bits).collect::<Result<Vec<_>>>()?;
                let kept = m.language.commit_branch(pending, n - 1, &mut taps)?;
                let states = state_bits(&m.language)?;
                let next = bits(&m.forward(&[914])?)?;
                ensure!(
                    states.len() == 35
                        && captured.len() == 5
                        && kept as usize == tree.depths[n - 1] + 1
                );
                let record = (values, captured, states, next);
                if let Some(old) = &baseline {
                    ensure!(&record == old, "tree mismatch mode {mode}");
                } else {
                    baseline = Some(record);
                }
                restore(&mut m.language, &base)?;
            }
        }
    }
    let medians = times.map(|mut v| {
        v.sort_by(f64::total_cmp);
        (v[3] + v[4]) * 0.5
    });
    eprintln!(
        "V8 tree n={n} exact logits, taps, 35 states, next; median_ms [base,gate,rope,both]={medians:.3?}"
    );
    Ok(())
}

#[test]
#[ignore = "physical M5: target head and draft projection microbenchmark"]
fn lfm3_v8_heads() -> Result<()> {
    let m = model()?;
    let head = m.language.head.as_ref().context("missing head")?;
    let wt = head.dense_weight().context("weight")?.transpose(&[1, 0])?;
    for rows in [4, 16] {
        let x = input(rows, 2048, 13)?.reshape(&[rows, 2048])?;
        x.eval()?;
        let mut times = [vec![], vec![]];
        let mut reference = vec![];
        for cycle in 0..10 {
            for mode in if cycle % 2 == 0 { [0, 1] } else { [1, 0] } {
                let start = std::time::Instant::now();
                let y = if mode == 0 {
                    head.forward_dense_rows_shared(&x)?
                } else {
                    x.matmul(&wt)?
                };
                y.eval()?;
                if cycle >= 2 {
                    times[mode].push(start.elapsed().as_secs_f64() * 1000.);
                }
                if cycle == 0 {
                    if mode == 0 {
                        reference = bits(&y)?;
                    } else {
                        let changed = bits(&y)?
                            .iter()
                            .zip(&reference)
                            .filter(|(a, b)| a != b)
                            .count();
                        eprintln!(
                            "V8 dense rows={rows} MLX changed={changed}/{}",
                            reference.len()
                        );
                    }
                }
            }
        }
        let medians = times.map(|mut v| {
            v.sort_by(f64::total_cmp);
            (v[3] + v[4]) * 0.5
        });
        eprintln!("V8 dense rows={rows} median_ms [shared,mlx]={medians:.3?}");
    }
    crate::lfm3::measure_draft_head(&m.language)
}

#[test]
#[ignore = "physical M5: grouped verifier stage timing vs original TensorOps"]
fn lfm3_v7_stages() -> Result<()> {
    let mut m = model()?;
    prefill(&mut m, &tokens(300, 13))?;
    let n = match std::env::var("MLXL3_LFM3_VERIFY_MB").as_deref() {
        Ok("t16g") => 16,
        Ok("t8g") => 8,
        _ => anyhow::bail!("expected grouped verifier"),
    };
    let x = input(16, 2048, 12345)?;
    let short = x.slice(1, 0, n)?;
    x.eval()?;
    for case in [
        AuditCase::Ffn,
        AuditCase::OperatorProjections,
        AuditCase::Branches,
    ] {
        let mut reference = vec![];
        let mut times = [vec![], vec![]];
        for pass in 0..10 {
            for arm in if pass % 2 == 0 { [0, 1] } else { [1, 0] } {
                let (outputs, _, total) = if arm == 0 {
                    let (result, count) =
                        crate::linear::probe_lfm3_t16(|| case.run(&m.language, &x));
                    ensure!(count > 0);
                    result?
                } else {
                    case.run(&m.language, &short)?
                };
                if pass == 0 {
                    for (j, y) in outputs.iter().enumerate() {
                        if arm == 0 {
                            let axis = if y.shape().len() == 2 { 0 } else { 1 };
                            reference.push(bits(&y.slice(axis, 0, n)?)?);
                        } else {
                            ensure!(bits(y)? == reference[j], "{case:?} component {j}");
                        }
                    }
                    ensure!(reference.len() == outputs.len());
                }
                if pass >= 2 {
                    times[arm].push(total);
                }
            }
        }
        let [old, new] = times.map(|mut v| {
            v.sort_by(f64::total_cmp);
            (v[3] + v[4]) * 0.5
        });
        eprintln!("V7 {case:?} n={n} exact median_ms old={old:.3} grouped={new:.3}");
    }
    Ok(())
}

#[test]
#[ignore = "physical M5: V7 grouped TensorOps against the original 16-row QMM"]
fn lfm3_v7_grouped_tensor() -> Result<()> {
    use std::sync::atomic::Ordering::Relaxed;
    let n = match std::env::var("MLXL3_LFM3_VERIFY_MB").as_deref() {
        Ok("t16g") => 16,
        Ok("t8g") => 8,
        _ => anyhow::bail!("expected grouped tensor verifier"),
    };
    let mut m = model()?;
    prefill(&mut m, &tokens(300, 13))?;
    let base = snapshot(&m.language)?;
    let calls = &crate::linear::LFM3_T16_CALLS;
    for case in [AuditCase::Chain, AuditCase::Branches] {
        let tree = case.tree(n);
        let mut expected_taps = vec![];
        let (baseline, count) = crate::linear::probe_lfm3_t16(|| {
            m.language.verify_tree(&case.tree(16), &mut expected_taps)
        });
        let (expected, pending) = baseline?;
        ensure!(count == 96 && expected_taps.len() == 5);
        let expected = bits(&expected.slice(0, 0, n as i32)?)?;
        let before = calls.load(Relaxed);
        let mut taps = vec![];
        let (actual, new) = m.language.verify_tree(&tree, &mut taps)?;
        ensure!(calls.load(Relaxed) - before == 96 && taps.len() == 5);
        let got = bits(&actual)?;
        ensure!(
            got == expected,
            "V7 {case:?} mismatch: {} logits",
            got.iter().zip(&expected).filter(|(a, b)| a != b).count()
        );
        for (a, b) in taps.iter().zip(&expected_taps) {
            ensure!(
                bits(a)? == bits(&b.slice(1, 0, n as i32)?)?,
                "capture {:?} vs {:?}",
                a.shape(),
                b.shape()
            );
        }
        for leaf in [0, n / 2, n - 1] {
            let mut committed = |pending, mut taps: Vec<Array>| -> Result<_> {
                restore(&mut m.language, &base)?;
                let kept = m.language.commit_branch(pending, leaf, &mut taps)?;
                ensure!(kept as usize == tree.depths[leaf] + 1);
                let state = state_bits(&m.language)?;
                ensure!(state.len() == 35);
                Ok((state, bits(&m.forward(&[914])?)?))
            };
            ensure!(
                committed(pending.clone(), expected_taps.clone())?
                    == committed(new.clone(), taps.clone())?
            );
        }
        restore(&mut m.language, &base)?;
        eprintln!(
            "V7 {case:?} n={n} logits={} captures=5 commits=3 states=35 exact vs T16",
            got.len()
        );
    }
    Ok(())
}

#[test]
#[ignore = "physical M5: V6 opt-in T16, compare two trees and cache commits to T1"]
fn lfm3_v6_tensor_tree() -> Result<()> {
    use std::sync::atomic::Ordering::Relaxed;
    ensure!(matches!(
        std::env::var("MLXL3_LFM3_VERIFY_MB").as_deref(),
        Ok("t16" | "t16g")
    ));
    let mut m = model()?;
    let counter = &crate::linear::LFM3_T16_CALLS;
    let pf = &crate::lfm3_kernels::PREFETCH_CALLS;
    for case in [AuditCase::Chain, AuditCase::Branches] {
        prefill(&mut m, &tokens(300, 13))?;
        let base = snapshot(&m.language)?;
        let tree = case.tree(16);
        let mut taps = vec![];
        let start = counter.load(Relaxed);
        let before = pf.load(Relaxed);
        let (logits, pending) = m.language.verify_tree(&tree, &mut taps)?;
        let got = bits(&logits)?;
        let calls = counter.load(Relaxed) - start;
        let stripes = pf.load(Relaxed) - before;
        ensure!(calls == 96 && got.len() == 16 * 128000 && taps.len() == 5);
        let enabled = std::env::var("MLXL3_LFM3_PREFETCH").as_deref() == Ok("1");
        ensure!(
            stripes == if enabled { 11 } else { 0 },
            "prefetch {stripes}"
        );
        let mut max = 0f32;
        let mut sq = 0f64;
        let mut agree = 0;
        let greedy = logits.chat_greedy_ids()?;
        ensure!(greedy.len() == 16);
        for (leaf, &id) in greedy.iter().enumerate() {
            restore(&mut m.language, &base)?;
            let path = crate::lfm3::tree_path(&tree.parents, leaf).context("path")?;
            for &i in &path[..path.len() - 1] {
                m.forward(&[tree.tokens[usize::try_from(i)?]])?;
            }
            let row = m.forward(&[tree.tokens[leaf]])?;
            agree += usize::from(id == greedy_id(&row)?);
            let expected = bits(&row)?;
            ensure!(expected.len() == 128000);
            for (&a, &b) in expected.iter().zip(&got[leaf * 128000..]) {
                let delta = (f32::from_bits(a) - f32::from_bits(b)).abs();
                max = max.max(delta);
                sq += f64::from(delta).powi(2);
            }
        }
        let reference = state_bits(&m.language)?;
        let next = bits(&m.forward(&[914])?)?;
        restore(&mut m.language, &base)?;
        let kept = m.language.commit_branch(pending, 15, &mut taps)?;
        ensure!(kept as usize == tree.depths[15] + 1 && m.language.position() == 300 + kept);
        let states = state_bits(&m.language)?;
        ensure!(states.len() == 35 && reference.len() == 35);
        let mut changed = 0;
        let mut cache_max = 0f32;
        for ((name, dims, a), (other, shape, b)) in reference.iter().zip(&states) {
            ensure!(name == other && dims == shape && a.len() == b.len());
            changed += usize::from(a != b);
            for (&x, &y) in a.iter().zip(b) {
                cache_max = cache_max.max((f32::from_bits(x) - f32::from_bits(y)).abs());
            }
        }
        let following = bits(&m.forward(&[914])?)?;
        ensure!(following.len() == 128000 && next.len() == 128000);
        let after = following
            .iter()
            .zip(next)
            .map(|(&a, b)| (f32::from_bits(a) - f32::from_bits(b)).abs())
            .fold(0f32, f32::max);
        let rms = (sq / got.len() as f64).sqrt();
        eprintln!(
            "V6 {case:?} tensor={calls} prefetch={stripes} greedy={agree}/16 max={max} rms={rms} states={changed}/35 cache_max={cache_max} next={after}"
        );
        ensure!(max <= 0.125 && rms <= 0.025 && agree >= 15 && after <= 0.125);
    }
    Ok(())
}

#[test]
#[ignore = "physical M5, diagnostic only: quantify T16 differences before activation"]
fn lfm3_tensor16_diagnostic() -> Result<()> {
    fn diff(label: &str, want: &[u32], got: &[u32]) -> usize {
        assert_eq!(want.len(), got.len());
        assert!(!want.is_empty());
        let count = want.iter().zip(got).filter(|(a, b)| a != b).count();
        let max = want
            .iter()
            .zip(got)
            .map(|(&a, &b)| (f32::from_bits(a) - f32::from_bits(b)).abs())
            .fold(0., f32::max);
        eprintln!("T16 {label} mismatches={count}/{} max={max}", want.len());
        count
    }
    let mut m = model()?;
    let x = input(16, 2048, 91)?;
    for case in [AuditCase::Ffn, AuditCase::OperatorProjections] {
        let want = crate::linear::with_lfm3_verify(|| case.component(&m.language, &x))?;
        let (got, calls) = crate::linear::probe_lfm3_t16(|| case.component(&m.language, &x));
        let flat = |a: Vec<Array>| -> Result<Vec<u32>> {
            let mut all = Vec::new();
            for row in a {
                all.extend(bits(&row)?);
            }
            Ok(all)
        };
        ensure!(calls > 0);
        diff(
            &format!("{case:?} calls={calls}"),
            &flat(want)?,
            &flat(got?)?,
        );
    }
    let tree = AuditCase::Chain.tree(16);
    prefill(&mut m, &tokens(300, 13))?;
    let base = snapshot(&m.language)?;
    let mut want = Vec::new();
    for id in &tree.tokens {
        want.extend(bits(&m.forward(&[*id])?)?);
    }
    let states = state_bits(&m.language)?;
    ensure!(states.len() == 35 && want.len() == 16 * 128000);
    for probe in [false, true] {
        restore(&mut m.language, &base)?;
        let mut taps = vec![];
        let mut run = || m.language.verify_tree(&tree, &mut taps);
        let (result, calls) = if probe {
            crate::linear::probe_lfm3_t16(run)
        } else {
            (run(), 0)
        };
        let (logits, pending) = result?;
        let delta = diff("logits", &want, &bits(&logits)?);
        m.language.commit_branch(pending, 15, &mut taps)?;
        let got = state_bits(&m.language)?;
        ensure!(got.len() == states.len());
        let changed = got.iter().zip(&states).filter(|(a, b)| a != b).count();
        eprintln!("T16 enabled={probe} projections={calls} states_changed={changed}/35");
        if probe {
            ensure!(calls >= 96);
        } else {
            ensure!(delta == 0 && changed == 0);
        }
    }
    Ok(())
}

/// DF2-AUDIT: isolate the production projections, keeping all layers' weights
/// in the workload. Inputs for the component measurements are synthetic;
/// the two verification cases use real activations and the same token IDs.
#[derive(Clone, Copy, Debug)]
enum AuditCase {
    Ffn,
    OperatorProjections,
    Head,
    Chain,
    Branches,
}

impl AuditCase {
    fn component(self, lm: &Lfm2, x: &Array) -> Result<Vec<Array>> {
        let mut out = Vec::new();
        match self {
            Self::Ffn => {
                for layer in &lm.layers {
                    out.push(layer.feed_forward.forward(x)?);
                }
            }
            Self::OperatorProjections => {
                for layer in &lm.layers {
                    match &layer.operator {
                        Operator::Attention(a) => {
                            out.extend(a.qkv.forward(x)?);
                            out.push(a.output.forward(x)?);
                        }
                        Operator::Conv(c) => {
                            out.push(c.input.forward(x)?);
                            out.push(c.output.forward(x)?);
                        }
                    }
                }
            }
            Self::Head => {
                let head = lm.head.as_ref().context("missing head")?;
                let rows = x.shape()[1];
                out.push(if rows == 1 {
                    head.forward(x)?
                } else {
                    head.forward_dense_rows_shared(&x.reshape(&[rows, 2048])?)?
                        .reshape(&[1, rows, 128000])?
                });
            }
            _ => anyhow::bail!("not a component"),
        }
        ensure!(!out.is_empty());
        Ok(out)
    }

    fn tree(self, rows: usize) -> crate::speculative::DraftTree {
        let mut parents = vec![0];
        let mut depths = vec![0];
        for i in 1..rows {
            let parent = if matches!(self, Self::Chain) {
                i - 1
            } else {
                (i - 1) / 2
            };
            parents.push(parent);
            depths.push(depths[parent] + 1);
        }
        crate::speculative::DraftTree {
            tokens: tokens(rows, 87),
            parents,
            depths,
        }
    }

    fn run(self, lm: &Lfm2, x: &Array) -> Result<(Vec<Array>, f64, f64)> {
        let rows = x.shape()[1] as usize;
        let tree = self.tree(rows);
        let mut taps = Vec::new();
        let start = std::time::Instant::now();
        // Keep all pending cache rows alive through eval, just as Draft::advance does.
        let _pending;
        let out = match self {
            Self::Chain | Self::Branches => {
                let logits;
                (logits, _pending) = lm.verify_tree(&tree, &mut taps)?;
                ensure!(taps.len() == 5 && logits.shape() == [rows as i32, 128000]);
                vec![logits]
            }
            _ => crate::linear::with_lfm3_verify(|| self.component(lm, x))?,
        };
        let graph = start.elapsed().as_secs_f64() * 1000.;
        Array::eval_many(&out.iter().collect::<Vec<_>>())?;
        let total = start.elapsed().as_secs_f64() * 1000.;
        ensure!(total.is_finite() && total > 0. && total >= graph);
        Ok((out, graph, total))
    }
}

#[test]
#[ignore = "physical Apple GPU, MLXL3_LFM3_MODEL; isolated DF2 verification cost"]
fn lfm3_verifier_cost_by_stage() -> Result<()> {
    use AuditCase::*;
    const WIDTHS: [usize; 4] = [4, 8, 9, 16];
    const CASES: [AuditCase; 5] = [Ffn, OperatorProjections, Head, Chain, Branches];
    let mut m = model()?;
    prefill(&mut m, &tokens(300, 199))?;
    let base = snapshot(&m.language)?;
    let x = input(16, 2048, 12345)?;
    x.eval()?;
    let inputs = WIDTHS
        .map(|n| x.slice(1, 0, n as i32))
        .into_iter()
        .collect::<Result<Vec<_>>>()?;
    for case in CASES {
        let mut expected = Vec::new();
        let tree = case.tree(16);
        let mut snapshots = Vec::new();
        for i in 0..16 {
            let vals = match case {
                Chain | Branches => {
                    restore(
                        &mut m.language,
                        if i == 0 {
                            &base
                        } else {
                            &snapshots[tree.parents[i]]
                        },
                    )?;
                    let logits = m.forward(&[tree.tokens[i]])?;
                    snapshots.push(snapshot(&m.language)?);
                    vec![logits]
                }
                _ => case.component(&m.language, &x.slice(1, i as i32, i as i32 + 1)?)?,
            };
            Array::eval_many(&vals.iter().collect::<Vec<_>>())?;
            expected.push(vals);
        }
        restore(&mut m.language, &base)?;
        for (n, input) in WIDTHS.into_iter().zip(&inputs) {
            let (out, _, _) = case.run(&m.language, input)?;
            ensure!(expected.iter().all(|v| v.len() == out.len()));
            let mut values = 0;
            for (j, a) in out.iter().enumerate() {
                let reference = Array::concatenate(
                    &expected[..n].iter().map(|v| &v[j]).collect::<Vec<_>>(),
                    1,
                )?;
                let want = bits(&reference)?;
                ensure!(a.shape().iter().product::<i32>() as usize == want.len());
                ensure!(
                    bits(a)? == want,
                    "{case:?} n={n} output={j} differs from serial"
                );
                values += want.len();
            }
            eprintln!("AUDIT_ORACLE {case:?} {n} values={values} exact");
        }
    }
    let cases = WIDTHS
        .iter()
        .enumerate()
        .flat_map(|(i, _)| CASES.map(|c| (i, c)))
        .collect::<Vec<_>>();
    for round in 0..10 {
        for j in 0..cases.len() {
            let k = if round % 2 == 0 {
                j
            } else {
                cases.len() - 1 - j
            };
            let (i, case) = cases[(k + 3 * (round / 2)) % cases.len()];
            let (_, graph, ms) = case.run(&m.language, &inputs[i])?;
            if round >= 2 {
                eprintln!("AUDIT_MS {case:?} {} {round} {graph:.4} {ms:.4}", WIDTHS[i]);
            }
        }
    }
    Ok(())
}
