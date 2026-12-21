//! Defer individual target selections until the corresponding output position.
use super::*;
use causal::Cursor;
use window::{Readout, Scores};

enum Tails {
    Pair(window::Tails),
    Triple(triple::Tails),
}

pub(super) struct Batch {
    cursor: Cursor,
    output: Array,
    rows: Vec<(Array, Array)>,
    tails: Option<Tails>,
}

impl Batch {
    pub(super) fn prepare(
        w: &Weights,
        mixers: &mut [Mixer],
        token: usize,
        draft: usize,
        extra: Option<usize>,
        remaining: usize,
    ) -> Result<Self> {
        let cursor = Cursor::new(remaining, draft, extra).context("invalid coupled window")?;
        let _scope = w.kernel_scope();
        if let Some(last) = extra {
            let (scores, tails) = triple::prepare(w, mixers, [token, draft, last])?;
            Self::new(cursor, scores, Tails::Triple(tails))
        } else {
            let (scores, tails) = window::prepare(w, mixers, [token, draft])?;
            Self::new(cursor, scores, Tails::Pair(tails))
        }
    }

    fn new<const N: usize>(cursor: Cursor, scores: Scores<N>, tails: Tails) -> Result<Self> {
        ensure!(
            scores.output.shape() == [N as i32, 262144] && scores.output.dtype() == Float32,
            "invalid coupled target scores"
        );
        Ok(Self {
            cursor,
            output: scores.output,
            rows: scores.streams.into_iter().zip(scores.hidden).collect(),
            tails: Some(tails),
        })
    }

    // A speculative row can be nonfinite. Retry only for the current position.
    pub(super) fn read(&self, w: &Weights) -> Result<Readout> {
        let i = self.cursor.index().context("coupled window is closed")?;
        let (streams, hidden) = self.rows.get(i).context("missing target row")?;
        let row = self.output.slice(0, i as i32, i as i32 + 1)?.to_f32()?;
        ensure!(row.len() == 262144, "incomplete target row");
        if row.iter().all(|v| v.is_finite()) {
            Ok((row, false, hidden.try_clone()?))
        } else {
            logits(w, streams)
        }
    }

    pub(super) fn selected(
        &mut self,
        token: usize,
        mixers: &mut [Mixer],
        limit: u64,
        counts: &mut [usize; 3],
    ) -> Result<Option<bool>> {
        let decision = self
            .cursor
            .selected(token)
            .context("invalid coupled choice")?;
        if let Some(n) = decision.commit {
            match self.tails.take().context("repeated coupled commit")? {
                Tails::Pair(tails) => {
                    ensure!(n <= 1, "invalid paired prefix");
                    if n == 1 {
                        tails.commit(mixers, limit)?;
                    }
                }
                Tails::Triple(tails) => {
                    tails.commit(mixers, n, limit)?;
                    counts[n] += 1;
                }
            }
        }
        Ok(decision.compared)
    }

    pub(super) fn done(&self) -> bool {
        self.cursor.index().is_none()
    }
}

#[cfg(test)]
pub(super) mod trace {
    use super::*;
    use crate::sampling::{History, Sampler, seeded_state};
    use sha2::{Digest, Sha256};
    use std::{
        cell::RefCell,
        sync::atomic::{AtomicBool, Ordering},
    };

    type Observation = Option<[u8; 32]>;
    thread_local! {
        static TRACE: RefCell<Option<Vec<Observation>>> = const { RefCell::new(None) };
    }

    pub(in crate::nemochonk::generate) fn observe(
        mixers: &[Mixer],
        length: usize,
        queued: bool,
    ) -> Result<()> {
        TRACE.with_borrow_mut(|slot| {
            let Some(list) = slot else { return Ok(()) };
            if queued {
                // The live mixer may already be B or still be A at this point.
                list.push(None);
                return Ok(());
            }
            assert_eq!(mixers.len(), PATTERN.len());
            let mut hash = Sha256::new();
            let mut fields = 0;
            let mut record = |a: &Array, shape: &[i32], dtype: Dtype| -> Result<()> {
                assert_eq!(a.shape(), shape);
                assert_eq!(a.dtype(), dtype);
                let values = a.to_f32()?;
                assert_eq!(values.len(), shape.iter().product::<i32>() as usize);
                assert!(values.iter().all(|v| v.is_finite()));
                for chunk in values.as_chunks::<1024>().0 {
                    let bytes = chunk.map(f32::to_ne_bytes);
                    hash.update(bytes.as_flattened());
                }
                for v in values.as_chunks::<1024>().1 {
                    hash.update(v.to_ne_bytes());
                }
                fields += 1;
                Ok(())
            };
            for (m, sym) in mixers.iter().zip(PATTERN.bytes()) {
                match sym {
                    b'M' => {
                        record(m.state.as_ref().unwrap(), &[24, 128, 64], Float32)?;
                        for (a, width) in m.history.iter().zip([3072, 9216, 4608]) {
                            record(a.as_ref().unwrap(), &[3, width], Float32)?;
                        }
                    }
                    b'*' => {
                        let (k, v) = m.kv.as_ref().unwrap();
                        for x in [k, v] {
                            record(x, &[length as i32, 256], Dtype::Float16)?;
                        }
                    }
                    _ => {}
                }
            }
            assert_eq!(fields, 32 * 4 + 8 * 2);
            list.push(Some(hash.finalize().into()));
            Ok(())
        })
    }

    #[derive(Default)]
    struct PathTrace {
        decisions: Vec<(usize, u64)>,
        states: Vec<Observation>,
        values: Vec<Vec<u32>>,
        bytes: Vec<u8>,
        stats: Value,
    }

    fn run(
        model: &TextModel,
        ids: &[usize],
        n: usize,
        sampler: &Sampler,
        reference: Option<&PathTrace>,
    ) -> Result<PathTrace> {
        let mut history = History::from_tokens(&ids.iter().map(|&x| x as u32).collect::<Vec<_>>());
        let mut rng = seeded_state(42);
        let mut trace = PathTrace::default();
        let cancel = AtomicBool::new(false);
        let pick = |values: Vec<f32>| {
            assert_eq!(values.len(), 262144);
            assert!(values.iter().all(|x| x.is_finite()));
            let row = trace.decisions.len();
            if let Some(expected) = reference {
                assert_eq!(expected.values[row].len(), values.len());
                assert!(
                    values
                        .iter()
                        .zip(&expected.values[row])
                        .all(|(a, b)| a.to_bits() == *b),
                    "changed target logits at position {row}"
                );
            } else {
                trace
                    .values
                    .push(values.iter().map(|x| x.to_bits()).collect());
            }
            let token = sampler
                .distribution(values, &history, &[])?
                .sample(&mut rng);
            history.push(token);
            trace.decisions.push((token as usize, rng));
            if let Some(expected) = reference {
                assert_eq!(trace.decisions[row], expected.decisions[row]);
            }
            Ok(token as usize)
        };
        let emit = |token, chunk: &[u8]| {
            assert_eq!(model.tokenizer.bytes(token)?, chunk);
            trace.bytes.extend_from_slice(chunk);
            Ok(())
        };
        TRACE.set(Some(Vec::new()));
        let result = if reference.is_some() {
            model.decode_coupled(ids, n, &cancel, pick, emit)
        } else {
            model.decode_tokens(ids, n, &cancel, pick, emit)
        };
        trace.states = TRACE.take().unwrap();
        trace.stats = result?;
        assert_eq!(trace.states.len(), trace.decisions.len());
        assert!(trace.states.last().unwrap().is_some());
        assert_eq!(trace.stats["mtp_active"], reference.is_some());
        assert_eq!(trace.stats["prompt_tokens"], ids.len());
        assert_eq!(trace.stats["tokens"], n);
        assert_eq!(trace.stats["eos"], false);
        assert_eq!(trace.decisions.len(), n);
        assert!(!trace.bytes.is_empty());
        Ok(trace)
    }

    #[test]
    #[ignore = "physical M5, isolated coupled QAD comparison"]
    fn coupled_matches_target() -> Result<()> {
        let path = std::env::var("NEMO_TEST_SNAPSHOT")?;
        let model = TextModel::load(checkpoint::inspect(Path::new(&path))?)?;
        assert!(model.mtp_coupled());
        let mut prompt = model
            .tokenizer
            .encode(&std::env::var("NEMO_PROMPT")?, false)?;
        prompt.extend([34, 35]);
        assert_eq!(prompt.len(), 26);
        for (label, sampler, n) in [
            ("g", Sampler::greedy(), 64),
            (
                "s",
                Sampler::new(1., 0, 1., 1., 0.)?.with_filters(0.005, 0.)?,
                64,
            ),
            (
                "p",
                Sampler::new(0.8, 24, 0.9, 1.1, 0.25)?.with_filters(0.01, 0.15)?,
                32,
            ),
        ] {
            let reference = run(&model, &prompt, n, &sampler, None)?;
            let candidate = run(&model, &prompt, n, &sampler, Some(&reference))?;
            let stats = &candidate.stats;
            assert_eq!(reference.decisions, candidate.decisions);
            assert_eq!(reference.bytes, candidate.bytes);
            for key in ["ids", "tokens", "eos", "kv_bytes", "readout_retries"] {
                assert_eq!(reference.stats[key], stats[key]);
            }
            let bonuses = stats["mtp_bonus"].as_u64().unwrap() as usize;
            assert_eq!(stats["mtp_accepted"], bonuses);
            assert!(bonuses > 0 && stats["mtp_proposed"].as_u64().unwrap() > bonuses as u64);
            assert_eq!(stats["mtp_reductions"], 0);
            assert!(stats["mtp_windows"].as_u64().unwrap() > 0);
            let mut states = 0;
            for (i, state) in candidate.states.iter().enumerate() {
                if state.is_some() {
                    assert_eq!(reference.states[i], *state, "state at {i}");
                    states += 1;
                }
            }
            assert_eq!(states + bonuses, n);
            eprintln!(
                "MATCH {}",
                json!({"mode":label,"states":states,"decisions":candidate.decisions,
                "bytes":candidate.bytes,"windows":stats["mtp_windows"],"accepted":bonuses,"verified":stats["mtp_proposed"],
                "prefix":stats["mtp_triple_prefix"],"depth":model.mtp_depth(),"memory":stats["memory"]})
            );
            if label == "s" {
                let accepted = candidate.states.iter().position(Option::is_none).unwrap() + 1;
                // Simulate a delivery error and a user interrupt, at a position
                // where the next logits exist but the next choice must not run.
                for stop in 0..3 {
                    let cancel = AtomicBool::new(false);
                    let (mut picks, mut sends) = (0, 0);
                    let err = model
                        .decode_coupled(
                            &prompt,
                            n,
                            &cancel,
                            |values| {
                                assert_eq!(values.len(), 262144);
                                picks += 1;
                                if picks == accepted && stop == 2 {
                                    anyhow::bail!("pick failure");
                                }
                                Ok(reference.decisions[picks - 1].0)
                            },
                            |_, _| {
                                sends += 1;
                                if sends == accepted {
                                    if stop == 1 {
                                        anyhow::bail!("emit failure");
                                    }
                                    cancel.store(true, Ordering::Relaxed);
                                }
                                Ok(())
                            },
                        )
                        .unwrap_err();
                    assert_eq!(
                        err.to_string(),
                        ["generation cancelled", "emit failure", "pick failure"][stop]
                    );
                    assert_eq!(picks, accepted);
                    assert_eq!(sends, accepted - usize::from(stop == 2));
                }
                eprintln!("ABORT {accepted} 3");
            }
        }
        Ok(())
    }
}
