// SPDX-License-Identifier: GPL-3.0-or-later
// Keep the last complete block and one fallback for branches sharing the
// first 2048 tokens. Never mix serial and blocked states or attention modes.
struct NanoSnapshots {
    serial: bool,
    latest: NanoPrefix,
    anchor: Option<NanoPrefix>,
}

impl NanoSnapshots {
    fn resume(
        self,
        complete: &[usize],
        long: bool,
        serial: bool,
    ) -> Option<(NanoPrefix, Option<NanoPrefix>)> {
        if self.serial != serial {
            return None;
        }
        let matches = |entry: &NanoPrefix| {
            entry.matches(complete) && entry.mixers.iter().any(|m| m.dsa.is_some()) == long
        };
        if matches(&self.latest) {
            Some((self.latest, self.anchor))
        } else {
            self.anchor.filter(matches).map(|entry| (entry, None))
        }
    }
}

struct NanoPrefix {
    ids: Vec<usize>,
    mixers: Vec<Mixer>,
}

impl Mixer {
    // All updates replace arrays instead of changing them in place. Clone
    // handles, not the underlying buffers, before continuing past the boundary.
    fn snapshot(&self) -> Result<Self> {
        let copy = |a: &Option<Array>| a.as_ref().map(Array::try_clone).transpose();
        Ok(Self {
            cache: Cache::default(),
            history: [
                copy(&self.history[0])?,
                copy(&self.history[1])?,
                copy(&self.history[2])?,
            ],
            state: copy(&self.state)?,
            dsa: self.dsa.as_ref().map(DsaCache::snapshot).transpose()?,
            kv: match &self.kv {
                Some((k, v)) => Some((k.try_clone()?, v.try_clone()?)),
                None => None,
            },
        })
    }
}

impl NanoPrefix {
    fn matches(&self, complete: &[usize]) -> bool {
        !self.ids.is_empty()
            && self.ids.len().is_multiple_of(128)
            && complete.starts_with(&self.ids)
    }

    fn capture(ids: &[usize], mixers: &[Mixer]) -> Result<Self> {
        ensure!(
            !ids.is_empty()
                && ids.len().is_multiple_of(128)
                && ids.len() < TEXT_CONTEXT
                && mixers.len() == PATTERN.len(),
            "invalid Nano prefix snapshot"
        );
        Ok(Self {
            ids: ids.to_vec(),
            mixers: mixers.iter().map(Mixer::snapshot).collect::<Result<_>>()?,
        })
    }
}

#[test]
fn nano_snapshot_requires_matching_complete_blocks() {
    let ids = (0..256).collect::<Vec<usize>>();
    let mut entry = NanoPrefix {
        ids: ids[..128].to_vec(),
        mixers: Vec::new(),
    };
    assert!(entry.matches(&ids[..128]));
    assert!(entry.matches(&ids));
    assert!(!entry.matches(&ids[..127]));
    assert!(!entry.matches(&ids[1..]));
    for i in [0, 63, 127] {
        let mut changed = ids.clone();
        changed[i] += 1;
        assert!(!entry.matches(&changed));
    }
    entry.ids.pop();
    assert!(!entry.matches(&ids));
    assert!(NanoPrefix::capture(&[], &[]).is_err());
    assert!(NanoPrefix::capture(&ids, &[]).is_err());

    let snapshots = || {
        let at = |n| NanoPrefix {
            ids: ids[..n].to_vec(),
            mixers: Vec::new(),
        };
        NanoSnapshots {
            serial: false,
            latest: at(256),
            anchor: Some(at(128)),
        }
    };
    assert!(snapshots().resume(&ids, true, false).is_none());
    assert!(snapshots().resume(&ids, false, true).is_none());
    assert!(snapshots().resume(&ids[..127], false, false).is_none());
    for i in 0..=256 {
        let mut branch = ids.clone();
        if i < 256 {
            branch[i] ^= 1;
        }
        let saved = snapshots().resume(&branch, false, false);
        assert_eq!(saved.map_or(0, |(p, _)| p.ids.len()), i / 128 * 128);
    }
}

#[test]
#[ignore = "physical Apple GPU and local Nano SC snapshot required"]
fn serial_sc_cache_preserves_logits_and_states() -> Result<()> {
    use std::sync::atomic::AtomicBool;
    let path = std::env::var_os("NEMO_TEST_SNAPSHOT").context("set NEMO_TEST_SNAPSHOT")?;
    let model = TextModel::load(checkpoint::inspect(Path::new(&path))?)?.with_prefix_reuse();
    let slot = model.prefix.as_ref().unwrap();
    let first = json!({"role":"user","content":format!(
        "Remember the key CEDAR-42. Here is a list of colors. {}What was the key at the beginning? Reply with only the key.",
        "Red green blue orange purple. ".repeat(25))});
    let ids = model.conversation(std::slice::from_ref(&first))?;
    let extended = model.conversation(&[
        first,
        json!({"role":"assistant","content":"CEDAR-42"}),
        json!({"role":"user","content":"Return only the digits from the key."}),
    ])?;
    assert_eq!((ids.len(), extended.len()), (184, 199));
    let run = |input: &[usize], expected: &[u8], reused: usize| -> Result<_> {
        let mut logits = Vec::new();
        let mut text = vec![];
        // Force paged attention by budget while keeping the input small.
        let stats = model.decode(
            input,
            2048,
            &AtomicBool::new(false),
            |values| {
                assert_eq!(values.len(), 262144);
                assert!(values.iter().all(|v| v.is_finite()));
                let id = greedy(&values)?;
                assert!(logits.len() < 12);
                logits.push(values.into_iter().map(f32::to_bits).collect::<Vec<_>>());
                Ok(id)
            },
            |chunk| {
                text.extend_from_slice(chunk);
                Ok(())
            },
        )?;
        assert_eq!(text, expected);
        assert_eq!(stats["nano_prefill_tokens"], 0);
        assert_eq!(stats["nano_reused_tokens"], reused);
        assert!(stats["dsa_fp8_tokens"].as_u64().unwrap() >= input.len() as u64);
        Ok((stats["ids"].clone(), logits))
    };
    run(&ids, b"CEDAR-42", 0)?;
    let warm = run(&extended, b"42", 128)?;
    let saved = slot.take().unwrap();
    let cold = run(&extended, b"42", 0)?;
    assert!(warm == cold);
    let fresh = slot.take().unwrap();
    assert!(saved.serial && fresh.serial);
    assert_eq!(saved.latest.ids, extended[..128]);
    let mut checked = (0, 0);
    for (a, b) in saved.latest.mixers.iter().zip(&fresh.latest.mixers) {
        if let Some(state) = &a.state {
            checked.0 += 1;
            identical(state, b.state.as_ref().unwrap(), &[24, 128, 64])?;
        }
        if let Some(dsa) = &a.dsa {
            checked.1 += 1;
            identical(
                &dsa.page(0)?,
                &b.dsa.as_ref().unwrap().page(0)?,
                &[128, 640],
            )?;
        }
    }
    assert_eq!(checked, (32, 8));
    slot.set(Some(fresh));
    assert!(
        model
            .decode(
                &extended,
                2048,
                &AtomicBool::new(true),
                |_| unreachable!(),
                |_| unreachable!()
            )
            .is_err()
    );
    assert!(slot.take().is_none());
    Ok(())
}

#[test]
#[ignore = "physical M5 GPU and local Nano SC or MCG snapshot required"]
fn full_prefix_reuse_matches_cold_continuation() -> Result<()> {
    use std::sync::atomic::AtomicBool;
    ensure!(
        array::supports_exl3_tensor_ops()?,
        "requires M5 cooperative tensor support"
    );
    let path = std::env::var_os("NEMO_TEST_SNAPSHOT").context("set NEMO_TEST_SNAPSHOT")?;
    let model = TextModel::load(checkpoint::inspect(Path::new(&path))?)?.with_prefix_reuse();
    let prompt = format!(
        "Remember the key CEDAR-42. Here is a list of colors. {}What was the key at the beginning? Reply with only the key.",
        "Red green blue orange purple. ".repeat(25)
    );
    let first = json!({"role":"user","content":prompt});
    let ids = model.conversation(std::slice::from_ref(&first))?;
    let extended = model.conversation(&[
        first,
        json!({"role":"assistant","content":"CEDAR-42"}),
        json!({"role":"user","content":"Return only the digits from the key."}),
    ])?;
    assert_eq!((ids.len(), extended.len()), (184, 199));
    let test = |input: &[usize]| -> Result<_> {
        // Compare every prediction including EOS, as in HENK0O's #324.
        let mut logits = Vec::new();
        let mut reply = Vec::new();
        let stats = model.decode_with_block(
            input,
            12,
            &AtomicBool::new(false),
            128,
            |values| {
                assert_eq!(values.len(), 262144);
                assert!(values.iter().all(|v| v.is_finite()));
                let id = greedy(&values)?;
                logits.push(values.into_iter().map(f32::to_bits).collect::<Vec<_>>());
                Ok(id)
            },
            |bytes| {
                reply.extend_from_slice(bytes);
                Ok(())
            },
        )?;
        assert!(stats["ids"].as_array().is_some_and(|ids| !ids.is_empty()));
        assert_eq!(stats["eos"], true);
        assert_eq!(logits.len(), stats["ids"].as_array().unwrap().len() + 1);
        assert_eq!(stats["prefill_mode"], "blocked");
        assert_eq!(stats["nano_prefill_tokens"], input.len() - 8);
        assert_eq!(stats["mtp_active"], false);
        let reused = stats["nano_reused_tokens"]
            .as_u64()
            .context("missing reuse count")?;
        assert_eq!(
            stats["nano_new_block_tokens"],
            input.len() as u64 - 8 - reused
        );
        eprintln!(
            "prompt={} reused={reused} vectors={}",
            input.len(),
            logits.len()
        );
        Ok((logits, stats["ids"].clone(), reply, reused))
    };
    let slot = model.prefix.as_ref().unwrap();
    let (_, _, answer, _) = test(&ids)?;
    assert_eq!(answer, b"CEDAR-42");
    let saved = slot.take().context("missing prefix snapshot")?;
    assert_eq!(saved.latest.ids, ids[..128]);
    assert!(saved.latest.matches(&extended[..128]));
    slot.set(Some(saved));
    let warm = test(&extended)?;
    assert_eq!(warm.2, b"42");
    assert!(slot.take().is_some());
    let cold = test(&extended)?;
    assert_eq!((warm.1, warm.2), (cold.1, cold.2));
    assert!(warm.0 == cold.0, "cached continuation changed logits");
    // Three complete blocks followed by a partial block and the scalar suffix.
    // The warm request starts at the saved boundary and must replay that partial.
    let longer = format!(
        "Remember the key CEDAR-42. Here is a list of colors. {}What was the key at the beginning? Reply with only the key.",
        "Blue green red orange purple. ".repeat(65)
    );
    let repeated = model.conversation(&[json!({"role":"user","content":longer})])?;
    assert_eq!(repeated.len(), 424);
    let initial = test(&repeated)?;
    assert_eq!(initial.2, b"CEDAR-42");
    let checkpoint = slot.take().context("missing multi-block snapshot")?;
    assert_eq!(checkpoint.latest.ids, repeated[..384]);
    slot.set(Some(checkpoint));
    let reused = test(&repeated)?;
    assert_eq!((initial.1, initial.2), (reused.1, reused.2));
    assert!(initial.0 == reused.0, "multi-block snapshot changed logits");

    // The snapshot includes two sparse blocks after the dense prefix.
    // Replay the eight-row partial block and the scalar suffix from that state.
    let sparse = format!(
        "Remember the key CEDAR-42. Here is a list of colors. {}What was the key at the beginning? Reply with only the key.",
        "Red green blue orange purple. ".repeat(381)
    );
    let long = model.conversation(&[json!({"role":"user","content":sparse})])?;
    assert_eq!(long.len(), 2320);
    let cold = test(&long)?;
    let warm = test(&long)?;
    assert_eq!((cold.3, warm.3), (0, 2304));
    assert_eq!(cold.2, b"CEDAR-42");
    assert_eq!((warm.1, warm.2), (cold.1, cold.2));
    assert!(warm.0 == cold.0, "DSA snapshot changed logits");

    // A changed file in the next tool result invalidates the last checkpoint,
    // but leaves the first 16 full blocks identical.
    let mut branch = long.clone();
    branch[2112] = long[2113];
    assert_ne!(branch[2112], long[2112]);
    let fork = test(&branch)?;
    assert_eq!(fork.3, 2048);
    let fork_state = slot.take().context("missing branch snapshot")?;
    // Independent cold continuation uses the original one-query index kernel.
    let fresh = DsaCache::with_scalar_index(|| test(&branch))?;
    assert_eq!(fresh.3, 0);
    assert_eq!((fork.1, fork.2), (fresh.1, fresh.2));
    assert!(fork.0 == fresh.0, "branch changed logits");
    let fresh_state = slot.take().context("missing cold snapshot")?;
    assert_eq!(fork_state.latest.ids, fresh_state.latest.ids);
    assert_eq!(fork_state.anchor.unwrap().ids, branch[..2048]);
    let mut checked = (0, 0);
    for (a, b) in fork_state
        .latest
        .mixers
        .iter()
        .zip(&fresh_state.latest.mixers)
    {
        if let Some(state) = &a.state {
            checked.0 += 1;
            identical(state, b.state.as_ref().unwrap(), &[24, 128, 64])?;
        }
        if let Some(dsa) = &a.dsa {
            checked.1 += 1;
            assert_eq!(dsa.positions(), 2304);
            let other = b.dsa.as_ref().unwrap();
            assert_eq!(other.positions(), dsa.positions());
            identical(&dsa.page(0)?, &other.page(0)?, &[2304, 640])?;
        }
    }
    assert_eq!(checked, (32, 8));
    slot.set(Some(fresh_state));

    // Discard the entry on cancellation and never publish an incomplete turn.
    assert!(
        model
            .decode_with_block(
                &extended,
                1,
                &AtomicBool::new(true),
                128,
                |_| unreachable!(),
                |_| unreachable!()
            )
            .is_err()
    );
    assert!(slot.take().is_none());
    Ok(())
}
