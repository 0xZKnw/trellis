//! Oracle for the dense half-integer EXL3 QMV tile (MUSE-FRAC-QMV-01).
use super::*;

fn pseudo(seed: &mut u32) -> u16 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed >> 8) as u16
}

fn scaled_values(count: usize, seed: &mut u32, scale: f32) -> Vec<f32> {
    (0..count)
        .map(|i| {
            let v = f32::from(pseudo(seed) as i8) / 128.0;
            v * scale * if i % 17 == 0 { 2.0 } else { 1.0 }
        })
        .collect()
}

#[test]
#[ignore = "requires physical Apple GPU and the Muse-Glimmer checkpoint"]
fn muse_geometry_sweep() -> Result<()> {
    use std::time::Instant;
    let root = std::path::PathBuf::from(
        std::env::var("MLXL3_MUSE_BENCH_ROOT")
            .expect("set MLXL3_MUSE_BENCH_ROOT to the checkpoint directory"),
    );
    let checkpoint = crate::checkpoint::inspect(&root)?;
    let cases = [
        ("self_attn.q_proj", 1usize),
        ("self_attn.q_proj", 0),
        ("self_attn.o_proj", 1),
        ("self_attn.k_proj", 1),
        ("self_attn.k_proj", 4),
        ("mlp.gate_proj", 0),
        ("mlp.gate_proj", 25),
        ("mlp.down_proj", 50),
        ("mlp.down_proj", 0),
    ];
    for (name, layer) in cases {
        let prefix = format!("model.language_model.layers.{layer}.{name}");
        let linear = Exl3Linear::from_checkpoint(&checkpoint, &prefix)?;
        let rows = linear.rows;
        let cols = linear.cols;
        let input_tiles = rows / 16;
        let output_tiles = cols / 16;
        let x: Vec<f32> = (0..rows)
            .map(|i| ((i * 37 % 101) as f32 / 101.0 - 0.5) * 0.1)
            .collect();
        let x = Array::from_f32(&x, &[1, 1, rows])?.astype(Dtype::Float16)?;
        let bytes: f64 = linear
            .weight_arrays()
            .map(|a| a.retained_bytes().unwrap_or(0))
            .sum::<usize>() as f64;
        let default_splits = linear.splits(input_tiles, output_tiles);
        eprintln!(
            "## {prefix} rows={rows} cols={cols} k={} frac={} bytes={:.1}MB default_splits={default_splits}",
            linear.k,
            linear.fractional(),
            bytes / 1e6
        );
        let mut best: Option<(f64, i32, i32)> = None;
        let mut baseline = 0f64;
        for nt in [1i32, 2, 4, 8] {
            if output_tiles % nt != 0 {
                continue;
            }
            for splits in [1i32, 2, 4, 8, 16] {
                if splits as u32 > input_tiles as u32 / 16 {
                    continue;
                }
                let run_batch = || -> Result<f64> {
                    // warmup
                    let y = linear.forward(&x)?;
                    y.eval()?;
                    crate::array::synchronize()?;
                    let mut samples = Vec::new();
                    for _ in 0..3 {
                        let start = Instant::now();
                        let mut outputs = Vec::with_capacity(8);
                        for _ in 0..8 {
                            outputs.push(linear.forward(&x)?);
                        }
                        let refs: Vec<&Array> = outputs.iter().collect();
                        Array::eval_many(&refs)?;
                        crate::array::synchronize()?;
                        samples.push(start.elapsed().as_secs_f64() * 1e3 / 8.0);
                    }
                    samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
                    Ok(samples[1])
                };
                let ms = super::with_qmv_nt(Some(nt), || {
                    super::with_qmv_splits(Some(splits), run_batch)
                })?;
                if nt == 4 && splits == default_splits {
                    baseline = ms;
                }
                let bw = bytes / (ms * 1e6);
                if best.is_none_or(|(b, _, _)| ms < b) {
                    best = Some((ms, nt, splits));
                }
                if nt == 4 || (nt == 1 && splits == 1) || ms < baseline * 0.9 {
                    eprintln!("  nt={nt} splits={splits}: {ms:.3}ms {bw:.1}GB/s");
                }
            }
        }
        // Default policy under the same measurement protocol.
        let default_ms = {
            let run_batch = || -> Result<f64> {
                let y = linear.forward(&x)?;
                y.eval()?;
                crate::array::synchronize()?;
                let mut samples = Vec::new();
                for _ in 0..3 {
                    let start = Instant::now();
                    let mut outputs = Vec::with_capacity(8);
                    for _ in 0..8 {
                        outputs.push(linear.forward(&x)?);
                    }
                    let refs: Vec<&Array> = outputs.iter().collect();
                    Array::eval_many(&refs)?;
                    crate::array::synchronize()?;
                    samples.push(start.elapsed().as_secs_f64() * 1e3 / 8.0);
                }
                samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
                Ok(samples[1])
            };
            run_batch()?
        };
        if let Some((ms, nt, splits)) = best {
            eprintln!(
                "  DEFAULT {default_ms:.3}ms {:.1}GB/s | BEST nt={nt} splits={splits} {ms:.3}ms {:.1}GB/s (+{:.1}%)",
                bytes / (default_ms * 1e6),
                bytes / (ms * 1e6),
                (default_ms / ms - 1.0) * 100.0
            );
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires physical Apple GPU and the Muse-Glimmer checkpoint"]
fn muse_projection_microbench() -> Result<()> {
    use std::time::Instant;
    let root = std::path::PathBuf::from(
        std::env::var("MLXL3_MUSE_BENCH_ROOT")
            .expect("set MLXL3_MUSE_BENCH_ROOT to the checkpoint directory"),
    );
    let checkpoint = crate::checkpoint::inspect(&root)?;
    let cases = [
        ("self_attn.q_proj", 0usize), // K5
        ("self_attn.q_proj", 1),      // K2.5
        ("self_attn.q_proj", 2),      // K2.5
        ("self_attn.o_proj", 1),      // K2.5
        ("mlp.gate_proj", 0),         // K2.5
        ("mlp.gate_proj", 25),        // K3
        ("mlp.down_proj", 50),        // K3.5
        ("self_attn.k_proj", 1),      // K3.5
        ("self_attn.k_proj", 4),      // K4
        ("lm_head", 0),
    ];
    let mut checked = std::collections::BTreeSet::new();
    for (name, layer) in cases {
        let prefix = if name == "lm_head" {
            "lm_head".to_string()
        } else {
            format!("model.language_model.layers.{layer}.{name}")
        };
        if !checked.insert(prefix.clone()) {
            continue;
        }
        let linear = Exl3Linear::from_checkpoint(&checkpoint, &prefix)?;
        let rows = linear.rows;
        let cols = linear.cols;
        let x: Vec<f32> = (0..rows)
            .map(|i| ((i * 37 % 101) as f32 / 101.0 - 0.5) * 0.1)
            .collect();
        let x = Array::from_f32(&x, &[1, 1, rows])?.astype(Dtype::Float16)?;
        let mut out = None;
        for _ in 0..3 {
            out = Some(linear.forward(&x)?);
            out.as_ref().unwrap().eval()?;
            crate::array::synchronize()?;
        }
        let mut best = f64::INFINITY;
        let mut total = 0.0;
        let reps = 12;
        for _ in 0..reps {
            let start = Instant::now();
            let y = linear.forward(&x)?;
            y.eval()?;
            crate::array::synchronize()?;
            let ms = start.elapsed().as_secs_f64() * 1e3;
            total += ms;
            best = best.min(ms);
            out = Some(y);
        }
        let bytes = linear
            .weight_arrays()
            .map(|a| a.retained_bytes().unwrap_or(0))
            .sum::<usize>() as f64;
        let avg = total / reps as f64;
        eprintln!(
            "{prefix}: rows={rows} cols={cols} k={} frac={} bytes={:.1}MB avg={:.3}ms best={:.3}ms bw_avg={:.1}GB/s bw_best={:.1}GB/s out_finite={}",
            linear.k,
            linear.fractional(),
            bytes / 1e6,
            avg,
            best,
            bytes / (avg * 1e6),
            bytes / (best * 1e6),
            out.as_ref()
                .unwrap()
                .to_f32()?
                .iter()
                .all(|v| v.is_finite())
        );
    }
    Ok(())
}

#[test]
#[ignore = "requires physical Apple GPU"]
fn half_k_dense_qmv_tile_matches_packed_reference() -> Result<()> {
    let mut seed = 0x5eed_2026u32;
    for (ka, words) in [(1usize, 24usize), (2, 40), (3, 56)] {
        for (rows, cols) in [(128i32, 128i32), (256, 384), (384, 256)] {
            let tiles = usize::try_from(rows / 16 * (cols / 16))?;
            let trellis: Vec<u16> = (0..tiles * words).map(|_| pseudo(&mut seed)).collect();
            let trellis = Array::from_u16(&trellis, &[rows / 16, cols / 16, words as i32])?;
            let suh = Array::from_f32(&scaled_values(rows as usize, &mut seed, 1.0), &[rows])?
                .astype(Dtype::Float16)?;
            let svh = Array::from_f32(&scaled_values(cols as usize, &mut seed, 1.0), &[cols])?
                .astype(Dtype::Float16)?;
            let x = Array::from_f32(
                &scaled_values(rows as usize, &mut seed, 0.25),
                &[1, 1, rows],
            )?
            .astype(Dtype::Float16)?;
            let linear = Exl3Linear::new(trellis, suh, svh, None, ka, Codebook::Mul1)?;
            let actual = linear.forward(&x)?.to_f32()?;
            let table = packed::uniform(&linear.trellis, 1, linear.cb)?;
            let routes = Array::zeros_dtype(&[1], Dtype::UInt32)?;
            let expected = packed::mapped(
                &x.reshape(&[1, rows])?,
                &linear.trellis,
                &table,
                &routes,
                [&linear.suh, &linear.svh],
                cols,
                1,
            )?
            .astype(Dtype::Float16)?
            .reshape(&[1, 1, cols])?
            .to_f32()?;
            assert_eq!(actual.len(), expected.len());
            assert!(actual.iter().all(|v| v.is_finite()));
            assert!(expected.iter().all(|v| v.is_finite()));
            let mut diff = 0f64;
            let mut norm = 0f64;
            let mut max_abs = 0f64;
            for (a, e) in actual.iter().zip(&expected) {
                let d = f64::from(a - e);
                diff += d * d;
                norm += f64::from(*e) * f64::from(*e);
                max_abs = max_abs.max(f64::from((a - e).abs()));
            }
            let rel = (diff / norm.max(1e-30)).sqrt();
            eprintln!(
                "half_k ka={ka} rows={rows} cols={cols} rel_l2={rel:.3e} max_abs={max_abs:.3e}"
            );
            assert!(rel < 2.0e-3, "relative L2 {rel} exceeds 2e-3");
            // Fused glue prologue/epilogue must keep the same tolerance.
            let fused = super::with_qmv_fused_glue(true, || linear.forward(&x))?.to_f32()?;
            assert_eq!(fused.len(), expected.len());
            assert!(fused.iter().all(|v| v.is_finite()));
            let mut diff = 0f64;
            let mut norm = 0f64;
            for (a, e) in fused.iter().zip(&expected) {
                let d = f64::from(a - e);
                diff += d * d;
                norm += f64::from(*e) * f64::from(*e);
            }
            let fused_rel = (diff / norm.max(1e-30)).sqrt();
            assert!(
                fused_rel < 2.0e-3,
                "fused relative L2 {fused_rel} exceeds 2e-3"
            );
            for matrix_rows in [2usize, 3, 4, 8] {
                let xb = Array::from_f32(
                    &scaled_values(matrix_rows * rows as usize, &mut seed, 0.25),
                    &[matrix_rows as i32, rows],
                )?
                .astype(Dtype::Float16)?;
                let actual = linear.forward(&xb)?.to_f32()?;
                let expected = packed::mapped(
                    &xb,
                    &linear.trellis,
                    &table,
                    &Array::zeros_dtype(&[matrix_rows as i32], Dtype::UInt32)?,
                    [&linear.suh, &linear.svh],
                    cols,
                    1,
                )?
                .astype(Dtype::Float16)?
                .to_f32()?;
                assert_eq!(actual.len(), expected.len());
                assert!(actual.iter().all(|v| v.is_finite()));
                let mut diff = 0f64;
                let mut norm = 0f64;
                let mut max_abs = 0f64;
                for (a, e) in actual.iter().zip(&expected) {
                    let d = f64::from(a - e);
                    diff += d * d;
                    norm += f64::from(*e) * f64::from(*e);
                    max_abs = max_abs.max(f64::from((a - e).abs()));
                }
                let rel = (diff / norm.max(1e-30)).sqrt();
                eprintln!(
                    "half_k ka={ka} rows={rows} cols={cols} m={matrix_rows} rel_l2={rel:.3e} max_abs={max_abs:.3e}"
                );
                assert!(rel < 2.0e-3, "batch relative L2 {rel} exceeds 2e-3");
            }
            for matrix_rows in [24usize, 25, 31, 32, 33, 64, 128, 192, 256] {
                let m = matrix_rows as i32;
                let xb = Array::from_f32(
                    &scaled_values(matrix_rows * rows as usize, &mut seed, 0.25),
                    &[m, rows],
                )?
                .astype(Dtype::Float16)?;
                let actual = linear.forward(&xb)?.to_f32()?;
                let expected = packed::mapped(
                    &xb,
                    &linear.trellis,
                    &table,
                    &Array::zeros_dtype(&[m], Dtype::UInt32)?,
                    [&linear.suh, &linear.svh],
                    cols,
                    1,
                )?
                .astype(Dtype::Float16)?
                .to_f32()?;
                assert_eq!(actual.len(), expected.len());
                assert!(actual.iter().all(|v| v.is_finite()));
                let mut diff = 0f64;
                let mut norm = 0f64;
                let mut max_abs = 0f64;
                for (a, e) in actual.iter().zip(&expected) {
                    let d = f64::from(a - e);
                    diff += d * d;
                    norm += f64::from(*e) * f64::from(*e);
                    max_abs = max_abs.max(f64::from((a - e).abs()));
                }
                let rel = (diff / norm.max(1e-30)).sqrt();
                eprintln!(
                    "half_k_qmm ka={ka} rows={rows} cols={cols} m={matrix_rows} rel_l2={rel:.3e} max_abs={max_abs:.3e}"
                );
                assert!(rel < 2.0e-3, "QMM relative L2 {rel} exceeds 2e-3");
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires physical Apple GPU"]
fn small_qmm_static_matches_stock_bitwise() -> Result<()> {
    // `qmm_tensor` selects `_qmm_tensor_small_kernel.metal` only when
    // matrix_rows <= 16, no prefill tile is forced, dense_small_rows_group() == 0
    // and small_qmm_variant() == (32, 16, 16). Pin these prerequisites so an
    // environment override cannot silently compare the stock kernel with itself.
    // No `with_prefill_tile` case belongs here: setting a tile makes `small=false`
    // in `qmm_tensor`, so `fast_small` is false and the static small kernel is
    // bypassed (it would compare the stock kernel against itself).
    assert_eq!(
        super::small_qmm_variant(),
        (32, 16, 16),
        "static small QMM oracle requires the stock BN32/BM16/BK16 geometry"
    );
    assert_eq!(
        super::dense_small_rows_group(),
        0,
        "static small QMM oracle requires the single-row-group small path"
    );
    assert_eq!(
        super::PREFILL_TILE_TEST.with(std::cell::Cell::get),
        None,
        "static small QMM oracle requires no forced prefill tile"
    );

    let check = |linear: &Exl3Linear, x: &Array, deterministic: bool, tag: &str| -> Result<()> {
        // Assert the test hook is actually observed on each side, and only compute
        // each path once: stock vs static kernel, then finite/bitwise checks.
        let stock = super::with_small_qmm_fast(false, || {
            assert!(
                !super::small_qmm_fast_enabled(Codebook::Mul1, linear.rows, linear.cols),
                "stock QMM selector did not observe the hook: {tag}"
            );
            linear.forward_tensor_ops(x)
        })?;
        let fast = super::with_small_qmm_fast(true, || {
            assert!(
                super::small_qmm_fast_enabled(Codebook::Mul1, linear.rows, linear.cols),
                "static small QMM selector did not observe the hook: {tag}"
            );
            linear.forward_tensor_ops(x)
        })?;
        let mut expected_shape = x.shape().to_vec();
        *expected_shape
            .last_mut()
            .context("empty QMM test input shape")? = linear.cols;
        assert_eq!(
            stock.shape(),
            expected_shape.as_slice(),
            "stock QMM output shape: {tag}"
        );
        assert_eq!(
            fast.shape(),
            stock.shape(),
            "static QMM shape mismatch: {tag}"
        );
        assert_eq!(stock.dtype(), Dtype::Float16, "stock QMM dtype: {tag}");
        assert_eq!(fast.dtype(), Dtype::Float16, "static QMM dtype: {tag}");
        for (path, output) in [("stock", &stock), ("static", &fast)] {
            let values = output.to_f32()?;
            assert!(
                values.iter().all(|v| v.is_finite()),
                "{path} QMM returned non-finite output (static fail-closed NaN?): {tag}"
            );
        }
        let stock_bits = stock.to_bytes()?;
        let fast_bits = fast.to_bytes()?;
        assert_eq!(
            stock_bits, fast_bits,
            "small QMM static kernel must match stock bit for bit ({tag})"
        );
        if deterministic {
            let again = super::with_small_qmm_fast(true, || {
                assert!(
                    super::small_qmm_fast_enabled(Codebook::Mul1, linear.rows, linear.cols),
                    "static small QMM selector did not observe the hook: {tag}"
                );
                linear.forward_tensor_ops(x)
            })?;
            assert_eq!(
                again.shape(),
                fast.shape(),
                "repeat static QMM shape: {tag}"
            );
            assert_eq!(
                again.dtype(),
                Dtype::Float16,
                "repeat static QMM dtype: {tag}"
            );
            assert!(
                again.to_f32()?.iter().all(|v| v.is_finite()),
                "repeat static QMM returned non-finite output: {tag}"
            );
            assert_eq!(
                again.to_bytes()?,
                fast_bits,
                "two successive static small QMM calls must be identical ({tag})"
            );
        }
        Ok(())
    };

    let mut seed = 0x51a7_2026u32;
    let variants = [
        // Half-integer Mul1 tiles (K = KA + 0.5): words = 8 * (2 * KA + 1).
        (1usize, 24usize, true),
        (2, 40, true),
        (3, 56, true),
        // Full integer tiles (K = 1..6): words = 16 * K.
        (1, 16, false),
        (2, 32, false),
        (3, 48, false),
        (4, 64, false),
        (5, 80, false),
        (6, 96, false),
    ];
    let all_shapes = [(128i32, 128i32), (256, 384), (384, 256)];
    const FULL_M: [usize; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
    // Padded shapes keep the boundary and previously missing M values without
    // multiplying GPU launches over the full 1..=16 sweep done on 128x128.
    const PADDED_M: [usize; 4] = [1, 4, 9, 16];
    for (k, words, half) in variants {
        // Full integer K1..3 are only checked on one geometry to bound kernel
        // compiles; requested K5/K6 integer and all half-K cover all three shapes.
        let shapes: &[(i32, i32)] = if !half && k <= 3 {
            &all_shapes[..1]
        } else {
            &all_shapes
        };
        for &(rows, cols) in shapes {
            let square = rows == 128 && cols == 128;
            let tiles = usize::try_from(rows / 16 * (cols / 16))?;
            let trellis: Vec<u16> = (0..tiles * words).map(|_| pseudo(&mut seed)).collect();
            let trellis = Array::from_u16(&trellis, &[rows / 16, cols / 16, words as i32])?;
            let suh = Array::from_f32(&scaled_values(rows as usize, &mut seed, 1.0), &[rows])?
                .astype(Dtype::Float16)?;
            let svh = Array::from_f32(&scaled_values(cols as usize, &mut seed, 1.0), &[cols])?
                .astype(Dtype::Float16)?;
            let linear = Exl3Linear::new(trellis, suh, svh, None, k, Codebook::Mul1)?;
            assert_eq!(
                linear.fractional(),
                half,
                "fractional detection for K={k} with {words} words"
            );
            let m_values: &[usize] = if square { &FULL_M } else { &PADDED_M };
            for &matrix_rows in m_values {
                let x = Array::from_f32(
                    &scaled_values(matrix_rows * rows as usize, &mut seed, 0.25),
                    &[matrix_rows as i32, rows],
                )?
                .astype(Dtype::Float16)?;
                let tag = format!(
                    "K={k} words={words} half={half} rows={rows} cols={cols} M={matrix_rows} shape=[M,rows]"
                );
                check(&linear, &x, matches!(matrix_rows, 4 | 16), &tag)?;
                if square && matches!(matrix_rows, 1 | 4 | 9 | 16) {
                    let x3 = Array::from_f32(
                        &scaled_values(matrix_rows * rows as usize, &mut seed, 0.25),
                        &[1, matrix_rows as i32, rows],
                    )?
                    .astype(Dtype::Float16)?;
                    let tag3 = format!(
                        "K={k} words={words} half={half} rows={rows} cols={cols} M={matrix_rows} shape=[1,M,rows]"
                    );
                    check(&linear, &x3, false, &tag3)?;
                }
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires physical Apple GPU"]
fn small_qmm_fused_glue_matches_mlx_bitwise() -> Result<()> {
    let mut seed = 0x91f0_2026u32;
    for (k, words, _half) in [
        (1usize, 24usize, true),
        (2, 40, true),
        (3, 56, true),
        (4, 64, false),
    ] {
        for (rows, cols) in [(128i32, 128i32), (256, 384), (384, 256)] {
            let tiles = usize::try_from(rows / 16 * (cols / 16))?;
            let trellis: Vec<u16> = (0..tiles * words).map(|_| pseudo(&mut seed)).collect();
            let trellis = Array::from_u16(&trellis, &[rows / 16, cols / 16, words as i32])?;
            let suh = Array::from_f32(&scaled_values(rows as usize, &mut seed, 1.0), &[rows])?
                .astype(Dtype::Float16)?;
            let svh = Array::from_f32(&scaled_values(cols as usize, &mut seed, 1.0), &[cols])?
                .astype(Dtype::Float16)?;
            let linear = Exl3Linear::new(trellis, suh, svh, None, k, Codebook::Mul1)?;
            for matrix_rows in [1usize, 2, 3, 7, 8, 15, 16] {
                let x = Array::from_f32(
                    &scaled_values(matrix_rows * rows as usize, &mut seed, 0.25),
                    &[matrix_rows as i32, rows],
                )?
                .astype(Dtype::Float16)?;
                let mlx = super::with_small_qmm_fast(false, || {
                    super::with_dense_prefill_fused(false, || linear.forward_tensor_ops(&x))
                })?;
                let fused = super::with_small_qmm_fast(false, || {
                    super::with_dense_prefill_fused(true, || linear.forward_tensor_ops(&x))
                })?;
                assert_eq!(mlx.shape(), fused.shape());
                assert_eq!(mlx.dtype(), Dtype::Float16);
                assert!(mlx.to_f32()?.iter().all(|v| v.is_finite()));
                assert_eq!(
                    mlx.to_bytes()?,
                    fused.to_bytes()?,
                    "small-M fused glue must match MLX chain bit for bit (K={k}, rows={rows}, cols={cols}, M={matrix_rows})"
                );
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires physical Apple GPU and the Muse-Glimmer checkpoint"]
fn small_qmm_fused_real_projections_bitwise() -> Result<()> {
    let root = std::path::PathBuf::from(
        std::env::var("MLXL3_MUSE_BENCH_ROOT")
            .expect("set MLXL3_MUSE_BENCH_ROOT to the checkpoint directory"),
    );
    let checkpoint = crate::checkpoint::inspect(&root)?;
    let cases = [
        "model.language_model.layers.0.mlp.gate_proj",
        "model.language_model.layers.1.self_attn.q_proj",
        "model.language_model.layers.1.self_attn.k_proj",
        "model.language_model.layers.50.mlp.down_proj",
        "lm_head",
    ];
    let mut seed = 0xa11c_2026u32;
    for prefix in cases {
        let linear = Exl3Linear::from_checkpoint(&checkpoint, prefix)?;
        let (rows, cols) = (linear.rows, linear.cols);
        for dtype in [Dtype::Float16, Dtype::BFloat16, Dtype::Float32] {
            for matrix_rows in [1usize, 2, 7, 8, 15, 16] {
                let x = Array::from_f32(
                    &scaled_values(matrix_rows * rows as usize, &mut seed, 0.25),
                    &[matrix_rows as i32, rows],
                )?
                .astype(dtype)?;
                let run = |fused: bool| {
                    super::with_small_qmm_fast(false, || {
                        super::with_dense_prefill_fused(fused, || linear.forward_tensor_ops(&x))
                    })
                };
                let stock = run(false)?;
                let fused = run(true)?;
                assert_eq!(stock.shape(), [matrix_rows as i32, cols]);
                assert_eq!(stock.shape(), fused.shape());
                assert_eq!(stock.dtype(), dtype);
                assert_eq!(fused.dtype(), dtype);
                assert!(stock.to_f32()?.iter().all(|v| v.is_finite()));
                assert_eq!(
                    stock.to_bytes()?,
                    fused.to_bytes()?,
                    "fused real projection diverges bitwise: {prefix} {dtype:?} M={matrix_rows}"
                );
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires physical Apple GPU"]
fn small_qmm_splitk_matches_stock_within_tolerance() -> Result<()> {
    assert_eq!(super::small_qmm_variant(), (32, 16, 16));
    assert_eq!(super::dense_small_rows_group(), 0);
    assert_eq!(super::PREFILL_TILE_TEST.with(std::cell::Cell::get), None);
    let mut saw_difference = false;
    let mut seed = 0x51a7_2027u32;
    let variants = [
        (1usize, 24usize, true),
        (2, 40, true),
        (3, 56, true),
        (1, 16, false),
        (2, 32, false),
        (3, 48, false),
        (4, 64, false),
        (5, 80, false),
        (6, 96, false),
    ];
    for (k, words, _half) in variants {
        for (rows, cols) in [(128i32, 128i32), (256, 384), (384, 256)] {
            let tiles = usize::try_from(rows / 16 * (cols / 16))?;
            let trellis: Vec<u16> = (0..tiles * words).map(|_| pseudo(&mut seed)).collect();
            let trellis = Array::from_u16(&trellis, &[rows / 16, cols / 16, words as i32])?;
            let suh = Array::from_f32(&scaled_values(rows as usize, &mut seed, 1.0), &[rows])?
                .astype(Dtype::Float16)?;
            let svh = Array::from_f32(&scaled_values(cols as usize, &mut seed, 1.0), &[cols])?
                .astype(Dtype::Float16)?;
            let linear = Exl3Linear::new(trellis, suh, svh, None, k, Codebook::Mul1)?;
            for matrix_rows in [1usize, 7, 16] {
                let x = Array::from_f32(
                    &scaled_values(matrix_rows * rows as usize, &mut seed, 0.25),
                    &[matrix_rows as i32, rows],
                )?
                .astype(Dtype::Float16)?;
                let stock = super::with_small_qmm_fast(false, || {
                    super::with_small_qmm_splitk(0, || linear.forward_tensor_ops(&x))
                })?;
                let split = super::with_small_qmm_fast(true, || {
                    super::with_small_qmm_splitk(8, || {
                        assert_eq!(super::small_qmm_splitk(Codebook::Mul1, rows, cols), 8);
                        linear.forward_tensor_ops(&x)
                    })
                })?;
                assert_eq!(stock.shape(), split.shape());
                assert_eq!(stock.dtype(), Dtype::Float16);
                assert_eq!(split.dtype(), Dtype::Float16);
                let a = split.to_f32()?;
                let e = stock.to_f32()?;
                assert!(a.iter().all(|v| v.is_finite()) && e.iter().all(|v| v.is_finite()));
                let mut diff = 0f64;
                let mut norm = 0f64;
                let mut max_abs = 0f64;
                for (va, ve) in a.iter().zip(&e) {
                    let d = f64::from(va - ve);
                    diff += d * d;
                    norm += f64::from(*ve) * f64::from(*ve);
                    max_abs = max_abs.max(f64::from((va - ve).abs()));
                }
                let rel = (diff / norm.max(1e-30)).sqrt();
                eprintln!(
                    "splitk K={k} rows={rows} cols={cols} M={matrix_rows} rel_l2={rel:.3e} max_abs={max_abs:.3e}"
                );
                assert!(
                    rel < 1.0e-3,
                    "splitk relative L2 {rel} exceeds 1e-3 (K={k})"
                );
                assert!(
                    max_abs < 5.0e-2,
                    "splitk max abs {max_abs} exceeds 5e-2 (K={k})"
                );
                if rel > 0.0 {
                    saw_difference = true;
                }
            }
        }
    }
    assert!(
        saw_difference,
        "splitk tolerance oracle never observed a non-bit-identical output"
    );
    Ok(())
}

#[test]
#[ignore = "requires physical Apple GPU and the Muse-Glimmer checkpoint"]
fn muse_lane_order_matches_stock_bitwise() -> Result<()> {
    let root = std::path::PathBuf::from(
        std::env::var("MLXL3_MUSE_BENCH_ROOT")
            .expect("set MLXL3_MUSE_BENCH_ROOT to the checkpoint directory"),
    );
    let checkpoint = crate::checkpoint::inspect(&root)?;
    let cases = [
        "model.language_model.layers.1.self_attn.q_proj",
        "model.language_model.layers.0.self_attn.q_proj",
        "model.language_model.layers.0.self_attn.gate_proj",
        "model.language_model.layers.1.self_attn.k_proj",
        "model.language_model.layers.4.self_attn.k_proj",
        "model.language_model.layers.1.self_attn.o_proj",
        "model.language_model.layers.0.mlp.gate_proj",
        "model.language_model.layers.25.mlp.gate_proj",
        "model.language_model.layers.50.mlp.down_proj",
        "lm_head",
    ];
    for prefix in cases {
        let linear =
            super::with_lane_order_test(true, || Exl3Linear::from_checkpoint(&checkpoint, prefix))?;
        assert!(
            linear.lane_indices.is_some(),
            "Muse lane indices were not prepared for {prefix}"
        );
        for rows in [1usize, 2, 4] {
            let x = Array::from_f32(
                &scaled_values(rows * linear.rows as usize, &mut 0x1a7e_2026u32, 0.25),
                &[rows as i32, linear.rows],
            )?
            .astype(Dtype::Float16)?;
            super::with_lane_order_test(true, || {
                assert!(super::lane_order_selected(
                    linear.lane_indices.as_ref(),
                    rows as i32
                ));
            });
            let stock = super::with_lane_order_test(false, || linear.forward(&x))?;
            let lane = super::with_lane_order_test(true, || linear.forward(&x))?;
            assert_eq!(stock.shape(), lane.shape());
            assert_eq!(stock.dtype(), Dtype::Float16);
            let stock_bits = stock.to_bytes()?;
            let lane_bits = lane.to_bytes()?;
            assert!(
                lane.to_f32()?.iter().all(|v| v.is_finite()),
                "non-finite lane output for {prefix} M={rows}"
            );
            assert_eq!(
                stock_bits, lane_bits,
                "Muse lane order differs from stock for {prefix} M={rows}"
            );
        }
    }
    Ok(())
}

#[test]
fn muse_small_qmm_shapes_cover_target_and_drafter() {
    for shape in [
        (6656, 4096),
        (6656, 256),
        (4096, 6656),
        (6656, 19968),
        (19968, 6656),
        (6656, 202112),
        (6656, 1024),
        (33280, 6656),
    ] {
        assert!(super::muse_small_qmm_shape(shape.0, shape.1));
    }
    for shape in [(6656, 202048), (4096, 4096), (6656, 8192), (5120, 16384)] {
        assert!(!super::muse_small_qmm_shape(shape.0, shape.1));
    }
}

#[test]
fn small_qmm_splitk_setting_is_strict_and_defaults_to_muse_only() {
    assert_eq!(super::small_qmm_splitk_setting(None, true), 8);
    assert_eq!(super::small_qmm_splitk_setting(None, false), 0);
    for raw in ["0", "off", "scalar"] {
        assert_eq!(super::small_qmm_splitk_setting(Some(raw), true), 0);
    }
    for (raw, expected) in [("2", 2u32), ("4", 4), ("8", 8)] {
        assert_eq!(super::small_qmm_splitk_setting(Some(raw), false), expected);
    }
    for raw in ["1", "16", "false", " 0", "0 "] {
        assert_eq!(super::small_qmm_splitk_setting(Some(raw), true), 0);
    }
}
