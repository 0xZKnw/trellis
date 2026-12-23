//! Cost and correctness of certifying one canonical draw instead of all top-k rows.
use super::*;
use crate::sampling::{seeded_state, xorshift};

fn covered(top: f32, other: f32, repeats: usize, u: f64) -> bool {
    if !top.is_finite() || !other.is_finite() || top.abs() > 256. || repeats > 20 {
        return false;
    }
    // At |top| <= 256 and V=128000 the maximum log probability is in
    // [-13,0] after rounding. Apply the worst loss for each repeated token.
    // Keep extra slack for F16 subtraction and F32 penalty / temperature.
    let penalty = 13. * (1.100_001_f64.powi(repeats as i32) - 1.);
    let gap = f64::from(top) - f64::from(other) - 0.125 - penalty;
    let mass = 49. * (-gap / 0.100_001).exp() + 1e-10;
    gap > 0. && u > mass && u < 1. - mass
}

#[test]
fn ar9_draw_guard() {
    assert!(covered(12., 10., 1, 0.5));
    assert!(!covered(12., 10., 2, 0.5));
    for u in [0., 1., f64::NAN, 1e-12, 1. - 1e-12] {
        assert!(!covered(12., 10., 0, u));
    }
    for other in [f32::NAN, f32::NEG_INFINITY, 12., 12.1, 11.9] {
        assert!(!covered(12., other, 0, 0.5));
    }
}

struct Row {
    x: Array,
    history: History,
    rng: u64,
    token: u32,
    next: u64,
}

#[test]
#[ignore = "physical M5: INT4 draw coverage and complete cascade cost"]
fn ar9_draw_probe() -> Result<()> {
    let mut m = model()?;
    let lm = &mut m.language;
    let w = lm
        .head
        .as_ref()
        .and_then(super::super::Projection::dense_weight)
        .context("dense head")?
        .try_clone()?;
    ensure!(w.shape() == [128000, 2048]);
    let int8 = CertifiedHead::build(&w)?;
    let int4 = Int4Head::build(&w)?;
    let sampler = samplers()[1];
    let mut rows = vec![];
    let mut hits = 0;
    let mut fallbacks = 0;
    let mut fallback_hits = 0;
    let draw = |r: &Row, check: Option<&[f32]>| -> Result<Option<(u32, u64)>> {
        let (id, top, other) = int4.draw_bounds(&w, &r.x)?;
        ensure!(id < 128000 && top.is_finite() && other.is_finite());
        if let Some(logits) = check {
            ensure!(logits.len() == 128000 && logits[id as usize] == top);
            ensure!(
                logits
                    .iter()
                    .enumerate()
                    .all(|(i, &l)| l.is_finite() && (i == id as usize || l <= other)),
                "invalid runner-up bound"
            );
        }
        let repeats = r
            .history
            .tree_penalties(false)
            .iter()
            .filter(|&&i| i == id)
            .count();
        let mut rng = r.rng;
        let u = xorshift(&mut rng) as f64 / u64::MAX as f64;
        Ok(covered(top, other, repeats, u).then_some((id, rng)))
    };
    let baseline = |lm: &Lfm2, r: &Row| -> Result<((u32, u64), bool)> {
        let candidates = int8.sample(&w, &r.x, 50)?;
        let values = certified_values(&candidates, 128000, &sampler, &r.history);
        let fallback = values.is_none();
        let values = match values {
            Some(v) => v,
            None => lm
                .head
                .as_ref()
                .context("head")?
                .forward(&r.x.reshape(&[1, 1, 2048])?)?
                .slice(1, 0, 1)?
                .log_probs()?
                .to_f32()?,
        };
        let mut rng = r.rng;
        let token = sampler
            .distribution(values, &r.history, &[])?
            .canonical()
            .sample(&mut rng);
        Ok(((token, rng), fallback))
    };
    for (name, prompt) in fixtures() {
        let states = collect(lm, &prompt, 48)?;
        for seed in [411, 0x5eed] {
            let mut history = History::default();
            let mut rng = seeded_state(seed);
            for (hidden, logits) in &states {
                let before = rng;
                let token = sampler
                    .distribution(logits.log_probs()?.to_f32()?, &history, &[])?
                    .canonical()
                    .sample(&mut rng);
                let r = Row {
                    x: hidden.reshape(&[1, 2048])?,
                    history: history.clone(),
                    rng: before,
                    token,
                    next: rng,
                };
                r.x.eval()?;
                let (normal, fallback) = baseline(lm, &r)?;
                ensure!(normal == (token, rng), "L1 mismatch {name}");
                fallbacks += usize::from(fallback);
                if let Some(result) = draw(&r, Some(&logits.to_f32()?))? {
                    ensure!(result == normal, "INT4 draw mismatch {name}");
                    hits += 1;
                    fallback_hits += usize::from(fallback);
                }
                history.push(token);
                rows.push(r);
            }
        }
    }
    ensure!(rows.len() == 288 && hits > 0 && hits < rows.len());
    eprintln!("AR9 draw hits={hits}/288 L1_fallbacks={fallbacks} avoided={fallback_hits}");
    let mut times = [vec![], vec![]];
    for round in 0..10 {
        for arm in [round % 2, 1 - round % 2] {
            let start = std::time::Instant::now();
            for r in &rows {
                let guess = if arm == 1 { draw(r, None)? } else { None };
                let result = match guess {
                    Some(pair) => pair,
                    None => baseline(lm, r)?.0,
                };
                ensure!(result == (r.token, r.next));
            }
            if round >= 2 {
                times[arm].push(start.elapsed().as_secs_f64() * 1000. / rows.len() as f64);
            }
        }
    }
    for (name, mut t) in ["L1", "cascade"].into_iter().zip(times) {
        t.sort_by(f64::total_cmp);
        eprintln!(
            "AR9 draw {name} median_ms={:.3} samples={t:.3?}",
            (t[3] + t[4]) * 0.5
        );
    }
    Ok(())
}
