//! DF15: observe the production selector on the same prefixes as serial T1.
use super::*;
use crate::sampling::seeded_state;
use serde_json::{Value, json};
use std::cell::Cell;

#[test]
#[ignore = "DF20 physical MLX: reserve, overwrite tentative suffix and cross a page"]
fn df20_kv() -> Result<()> {
    let mut slot = None;
    let mut prefix = vec![];
    let mut previous = None;
    let mut reuse = 0;
    for (n, commit, value) in [
        (230, true, 1.),
        (16, false, 2.),
        (24, false, 3.),
        (5, true, 4.),
        (32, false, 5.),
        (9, true, 6.),
        (16, true, 7.),
    ] {
        let start = prefix.len() as i32;
        let input = |sign: f32| {
            Array::from_f32(&vec![sign * value; n * 512], &[1, 4, n as i32, 128])?
                .astype(Dtype::Float16)
        };
        let (k, v) = DraftKv::write(&mut slot, start, input(1.)?, input(-1.)?, commit, true)?;
        let mut expected = prefix.clone();
        expected.extend(vec![value; n]);
        for (tensor, sign) in [(k, 1.), (v, -1.)] {
            let data = tensor.to_f32()?;
            ensure!(data.len() == expected.len() * 512);
            for (i, row) in data.as_chunks::<128>().0.iter().enumerate() {
                ensure!(
                    row.iter()
                        .all(|&x| x == sign * expected[i % expected.len()])
                );
            }
        }
        if commit {
            prefix = expected;
        }
        let c = slot.as_ref().unwrap();
        ensure!(c.valid as usize == prefix.len());
        let keys = (c.k.backing()?, c.v.backing()?);
        reuse += usize::from(previous == Some(keys));
        previous = Some(keys);
    }
    eprintln!("DF20 KV backing reuse {reuse}/6");
    ensure!(slot.as_ref().unwrap().k.shape()[2] == 512);
    let a = Array::zeros_dtype(&[1, 4, 1, 128], Dtype::Float16)?;
    ensure!(DraftKv::write(&mut slot, 259, a.try_clone()?, a, true, true).is_err());
    Ok(())
}

thread_local! {
    pub(super) static DENSE: Cell<bool> = const { Cell::new(false) };
    pub(super) static FULL: Cell<bool> = const { Cell::new(false) };
    pub(super) static PRECISE: Cell<bool> = const { Cell::new(false) };
    pub(super) static PROBE: Cell<bool> = const { Cell::new(false) };
    pub(super) static TRACE: Cell<bool> = const { Cell::new(false) };
    pub(super) static TOP: Cell<Vec<u32>> = const { Cell::new(Vec::new()) };
    static ERRORS: Cell<Vec<Value>> = const { Cell::new(Vec::new()) };
    static BUDGET: Cell<Option<Value>> = const { Cell::new(None) };
}

pub(super) fn save_budget(tree: &RankedTree, rows: usize) {
    let mass = tree.groups.iter().map(|p| p >> 20).collect::<Vec<_>>();
    BUDGET.set(Some(json!({"original":tree.nodes,"mass":mass,"kept":rows})));
}

#[test]
#[ignore = "DF17: GPU path scores against analytic distributions on physical Metal"]
fn df17_masses() -> Result<()> {
    let penalty = tree_penalty().context("enable tree budget")?;
    for n in [1, 3, 6, 7, 14, 15] {
        let ids = Array::from_u32(&(0..(n * 16) as u32).collect::<Vec<_>>(), &[n, 16])?;
        let edges = Array::zeros_dtype(&[n, 16, 16], Dtype::Float32)?;
        let logits = Array::zeros_dtype(&[n, 49152], Dtype::Float16)?;
        for (peak, prob) in [(0., 1.0f64), (40., 1.), (40., 0.75)] {
            let mut scores = vec![0.; (n * 16) as usize];
            for row in scores.chunks_mut(16) {
                row[0] = peak;
            }
            let unary = Array::from_f32(&scores, &[n, 16])?.astype(Dtype::BFloat16)?;
            let mass = Array::from_f32(&vec![prob.ln() as f32; n as usize], &[n])?;
            let tree = gpu_tree(999, &logits, &ids, &unary, &edges, Some(&mass))?;
            ensure!(tree.groups.len() == n as usize + 1 && tree.groups[0] >> 20 == 4095);
            for i in 1..=n as usize {
                let expected = if peak == 0. {
                    1. / 16.
                } else {
                    prob.powi(i as i32)
                };
                ensure!(tree.nodes[i].1 == if peak == 0. { 0 } else { i - 1 });
                let got = tree.groups[i] >> 20;
                ensure!(
                    got.abs_diff((expected * 4095.).round() as u32) <= 1,
                    "mass {i} {got} {expected}"
                );
            }
            if n == 15 && prob == 1. {
                let kept = super::super::budget_rows(&tree.groups, 16, penalty);
                ensure!(kept == Some(if peak == 0. && penalty != 3 { 4 } else { 16 }));
            }
        }
    }
    Ok(())
}

pub(super) fn probe(label: &str, values: &Array) -> Result<()> {
    if !PROBE.get() {
        return Ok(());
    }
    let x = values.to_f32()?;
    let bad = x.iter().filter(|v| !v.is_finite()).count();
    let first = x.iter().position(|v| !v.is_finite());
    let peak = x
        .iter()
        .filter(|v| v.is_finite())
        .fold(0.0f32, |m, v| m.max(v.abs()));
    eprintln!(
        "DF15F {label} {:?} bad={bad} first={first:?} max={peak}",
        values.shape()
    );
    Ok(())
}

pub(super) fn check_top(logits: &Array, vocab: &Array, candidates: &Array) -> Result<()> {
    let top = candidates.to_u32()?;
    let ids = vocab.to_u32()?;
    let scores = logits.astype(Dtype::BFloat16)?.to_f32()?;
    ensure!(ids.len() == if FULL.get() { 128000 } else { 49152 });
    ensure!(top.len().is_multiple_of(16) && scores.len() == ids.len() * (top.len() / 16));
    let mut errors = Vec::new();
    let mut order = (0..ids.len()).collect::<Vec<_>>();
    for (depth, (row, got)) in scores
        .chunks_exact(ids.len())
        .zip(top.as_chunks::<16>().0)
        .enumerate()
    {
        ensure!(
            row.iter().all(|s| s.is_finite()),
            "nonfinite logits at {depth}"
        );
        let compare = |a: &usize, b: &usize| row[*b].partial_cmp(&row[*a]).unwrap().then(a.cmp(b));
        order.select_nth_unstable_by(16, compare);
        order[..16].sort_unstable_by(compare);
        let want = order[..16].iter().map(|i| ids[*i]).collect::<Vec<_>>();
        if want != got {
            let score = |t: &u32| ids.binary_search(t).ok().map(|i| row[i]);
            errors.push(json!({"depth":depth,"got":got,"want":want,
                "values":got.iter().map(score).collect::<Vec<_>>(),
                "expected":want.iter().map(score).collect::<Vec<_>>() }));
        }
    }
    ERRORS.set(errors);
    TOP.set(top);
    Ok(())
}

type State = (String, Vec<i32>, Vec<u8>);

#[test]
#[ignore = "DF15: Metal output convolution vs exact integer CPU products"]
fn df15_residual_oracle() -> Result<()> {
    let half =
        |values: &[f32], shape: &[i32]| Array::from_f32(values, shape)?.astype(Dtype::Float16);
    let base = (0..8192).map(|i| (i % 5) as f32 - 2.).collect::<Vec<_>>();
    let conv = Conv {
        base: half(&base, &[2, 2, H])?,
        projection: Linear::pack(&Array::zeros_dtype(&[512, H], Dtype::Float16)?)?,
    };
    for n in 1..=16 {
        let y = (0..n * 2048)
            .map(|i| ((i % 13) as f32 - 6.) * 1024.)
            .collect::<Vec<_>>();
        let c = (0..n * 512)
            .map(|i| ((i % 17) as f32 - 8.) * 2.)
            .collect::<Vec<_>>();
        let h = vec![32768f32; y.len()];
        let dims = [n, H];
        let residual = if n == 1 {
            half(&h, &dims)?
        } else {
            Array::from_f32(&h, &dims)?
        };
        let coeff = half(&c, &[n, 512])?;
        let out = conv.add_f32(&residual, &half(&y, &dims)?, &coeff)?;
        ensure!(out.dtype() == Dtype::Float32 && out.shape() == dims);
        let got = out.to_f32()?;
        ensure!(got.len() == y.len() && got.iter().any(|v| v.abs() > 65504.));
        for (i, v) in got.iter().enumerate() {
            let mut expected = h[i];
            for k in 0..=usize::from(i >= 2048) {
                let w = base[(2 + k) * 2048 + i % 2048]
                    + c[(i / 2048 * 4 + 2 + k) * 128 + i % 2048 / 16];
                expected += y[i - k * 2048] * w;
            }
            ensure!(*v == expected, "row count {n}, index {i}");
        }
        ensure!(conv.add_f32(&residual, &residual, &residual).is_err());
    }
    Ok(())
}

fn states(m: &Lfm3) -> Result<Vec<State>> {
    let mut result = Vec::new();
    for (name, array) in m.state_arrays() {
        let data = array.to_bytes()?;
        ensure!(!data.is_empty() && array.to_f32()?.iter().all(|v| v.is_finite()));
        result.push((name, array.shape().to_vec(), data));
    }
    ensure!(result.len() == 35);
    Ok(result)
}

fn pick(row: &Array, sampler: &Sampler, h: &History, rng: &mut u64) -> Result<u32> {
    let values = row.log_probs()?.to_f32()?;
    ensure!(values.len() == VOCAB as usize && values.iter().all(|v| v.is_finite()));
    Ok(sampler
        .distribution(values, h, &[])?
        .canonical()
        .sample(rng))
}

fn observe(m: &mut Lfm3, anchor: u32, width: usize) -> Result<Value> {
    let d = m.draft.as_mut().context("draft")?;
    ensure!(d.offset == m.language.position());
    TRACE.set(true);
    let result = d.propose(&m.language, anchor, width);
    TRACE.set(false);
    let tree = result?.1.context("tree")?;
    let top = TOP.take();
    ensure!(top.len() == width * 16 && tree.nodes.len() == width + 1);
    Ok(json!({"nodes":tree.nodes, "top":top,"errors":ERRORS.take()}))
}

#[test]
#[ignore = "DF15 M5: per-position teacher-forced tree recall; no speed claims"]
fn df15_acceptance() -> Result<()> {
    let path = std::env::var("MLXL3_LFM3_MODEL")?;
    let dir = std::env::var("MLXL3_LFM3_DFLASH2")?;
    let tokenizer = crate::tokenizer::ChatTokenizer::load(Path::new(&path))?;
    let mut m = Lfm3::from_checkpoint(&crate::checkpoint::inspect(Path::new(&path))?)?;
    let cases: Vec<Value> = serde_json::from_reader(File::open(std::env::var("DF15_CASES")?)?)?;
    let budget = std::env::var("DF17_MATRIX").as_deref() == Ok("1");
    ensure!(cases.len() == 6 || (budget && cases.len() == 3));
    let sampler = Sampler::new(0.1, 50, 1., 1.1, 0.)?;
    let matrix = std::env::var("DF15_MATRIX").as_deref() == Ok("1");
    let wide = std::env::var("DF16_MATRIX").as_deref() == Ok("1");
    let diagnose = std::env::var("DF15_PROBE").as_deref() == Ok("1");
    for case in cases {
        let task = case["task"].as_str().context("task")?;
        if diagnose && task != "mixed" {
            continue;
        }
        let n = case["n"].as_u64().context("budget")? as usize;
        ensure!(matches!(n, 128 | 256));
        let rendered = tokenizer.render_values_with_thinking(
            &json!([{"role":"user","content":case["prompt"]}]),
            None,
            case["think"] == true,
        )?;
        let prompt = tokenizer.encode(&rendered)?;
        ensure!(
            (24..=256).contains(&prompt.len()),
            "prompt length {}",
            prompt.len()
        );
        if let Some(size) = case["size"].as_u64() {
            ensure!(
                size as usize == prompt.len(),
                "{task} prompt {}",
                prompt.len()
            );
        }
        m.configure_dflash2(None, 1)?;
        let mut row = m.forward(&prompt)?;
        let mut history = History::default();
        let mut rng = seeded_state(411);
        let mut ids = vec![];
        let mut draws = vec![];
        for i in 0..n {
            let id = pick(&row, &sampler, &history, &mut rng)?;
            if tokenizer.eos_ids().contains(&id) {
                break;
            }
            ids.push(id);
            draws.push(rng);
            history.push(id);
            if i + 1 < n {
                row = m.forward(&[id])?;
            }
        }
        ensure!(ids.len() >= 16);
        let hash = ids
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .fold(0xcbf29ce484222325u64, |a, b| {
                (a ^ u64::from(b)).wrapping_mul(0x100000001b3)
            });
        eprintln!("DF15 T1 {task} n={} hash={hash:016x}", ids.len());
        if let Some(want) = case["hash"].as_str() {
            ensure!(
                ids.len() == n && format!("{hash:016x}") == want,
                "{task} bridge hash {want}"
            );
        }
        if diagnose {
            ensure!(ids.len() == 256 && hash == 0x976a60f6483a0845);
            m.configure_dflash2(Some(Path::new(&dir)), 3)?;
            m.forward(&prompt)?.eval()?;
            for id in &ids[..236] {
                m.forward(&[*id])?.eval()?;
            }
            for precise in [false, true] {
                PRECISE.set(precise);
                PROBE.set(true);
                let result = observe(&mut m, ids[236], 15);
                PROBE.set(false);
                PRECISE.set(false);
                eprintln!("DF15F precise={precise} error={:?}", result.as_ref().err());
                if precise {
                    ensure!(result?["errors"] == json!([]));
                } else {
                    ensure!(result.is_err_and(|e| e.to_string() == "nonfinite logits at 7"));
                }
            }
            return Ok(());
        }
        let reference = states(&m)?;
        let variants: &[(bool, usize)] = if budget {
            &[(false, 7), (false, 15)]
        } else if wide {
            &[(false, 3), (false, 7), (false, 15)]
        } else if matrix {
            &[(false, 3), (false, 15), (true, 3), (true, 15)]
        } else {
            &[(false, 3)]
        };
        for &(full, width) in variants {
            FULL.set(full);
            m.configure_dflash2(None, 1)?;
            let mut live = Vec::new();
            let mut actual = Vec::new();
            let mut groups = 0usize;
            m.configure_dflash2(Some(Path::new(&dir)), width)?;
            if wide {
                let d = m.draft.as_ref().context("draft")?;
                let dense = std::env::var("MLXL3_LFM3_DRAFT_DENSE")?;
                ensure!(
                    wide_residual() && d.layers.iter().all(|l| l.qkv.0.dtype() == Dtype::UInt32)
                );
                ensure!(
                    (d.fc.0.dtype() == Dtype::Float16) == matches!(dense.as_str(), "fc" | "both")
                );
                ensure!(
                    (d.head.0.dtype() == Dtype::Float16)
                        == matches!(dense.as_str(), "head" | "both")
                );
            }
            let mut row = m.forward(&prompt)?;
            let mut history = History::default();
            let mut rng = seeded_state(411);
            for (i, &id) in ids.iter().enumerate() {
                let next = match m.dflash2_pick(&sampler, &history, &mut rng)? {
                    Some(v) => v,
                    None => pick(&row, &sampler, &history, &mut rng)?,
                };
                ensure!(next == id && rng == draws[i], "{task} draw {i}");
                history.push(id);
                if i + 1 < n {
                    let draft = m.draft.as_ref().context("draft")?;
                    let before = draft.blocks;
                    let rows = draft.profile.verified_rows;
                    TRACE.set(true);
                    let step =
                        m.decode_dflash2_stream(id, n - i - 1, &sampler, &history, false, rng);
                    TRACE.set(false);
                    row = step?;
                    let d = m.draft.as_ref().context("draft")?;
                    groups += usize::from(d.profile.verified_rows > rows);
                    if d.blocks > before {
                        let branch = d
                            .block
                            .as_ref()
                            .and_then(|b| b.tree.as_ref())
                            .context("live branch")?;
                        live.push((i, branch.tree.nodes.clone()));
                        let top = TOP.take();
                        let mut record = json!({"i":i,"nodes":branch.tree.nodes,"top":top,"errors":ERRORS.take()});
                        if let Some(meta) = BUDGET.take() {
                            let count = meta["original"].as_array().context("tree")?.len();
                            ensure!(
                                budget
                                    && meta["kept"] == branch.tree.nodes.len()
                                    && (2..=width.min(n - i - 2) + 1).contains(&count)
                                    && top.len() == 16 * (count - 1)
                            );
                            record["budget"] = meta;
                        } else {
                            ensure!(top.len() == 16 * (branch.tree.nodes.len() - 1));
                        }
                        actual.push(record);
                    }
                }
            }
            let (proposed, accepted, blocks, _) = m.finish_dflash2()?.context("stats")?;
            ensure!(
                reference == states(&m)? && blocks == live.len(),
                "{task} state"
            );
            if !wide_residual()
                && !full
                && width == 3
                && let Some(expected) = case["blocks"].as_u64()
            {
                ensure!(
                    expected as usize == blocks && case["accepted"] == accepted,
                    "{task} accounting"
                );
            }
            let verified = m.draft.as_ref().context("draft")?.profile.verified_rows;
            eprintln!(
                "DF15JSON {}",
                json!({"task":task,"ids":ids,"live":live,"actual":actual,"accepted":accepted,"blocks":blocks,"proposed":proposed,"n":n,
                "full":full,"width":width,"verified":verified,"groups":groups})
            );
            FULL.set(false);
        }
        if matrix || wide || budget {
            continue;
        }
        for dense in [false, true] {
            m.configure_dflash2(None, 1)?;
            DENSE.set(dense);
            let loaded = m.configure_dflash2(Some(Path::new(&dir)), 3);
            DENSE.set(false);
            loaded?;
            ensure!((m.draft.as_ref().context("draft")?.head.0.dtype() == Dtype::Float16) == dense);
            m.forward(&prompt)?.eval()?;
            for (i, &id) in ids.iter().enumerate().take(ids.len() - 1) {
                let w = draft_width(n - i - 1, 4096, 15);
                if w > 0 {
                    let small = observe(&mut m, id, w.min(3))?;
                    let wide = if w > 3 {
                        observe(&mut m, id, w)?
                    } else {
                        small.clone()
                    };
                    eprintln!(
                        "DF15JSON {}",
                        json!({"task":task,"dense":dense,"i":i,"small":small,"wide":wide})
                    );
                }
                m.forward(&[id])?.eval()?;
            }
        }
    }
    Ok(())
}
