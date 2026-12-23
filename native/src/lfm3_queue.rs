//! Two lazy cycles linked entirely by device arrays. Only the emitter
//! commits a path. Pending tensors never replace the live cache on an exit.
use super::*;
use crate::{array::metal_kernel, lfm2::DeviceTree};

pub(super) fn parameters(s: &Sampler, k: usize, rng: u64) -> Result<Array> {
    let temp = if s.deterministic() { 0. } else { s.temperature };
    Array::from_u32(
        &[
            k as u32,
            temp.to_bits(),
            s.repetition_penalty.to_bits(),
            s.presence_penalty.to_bits(),
            s.frequency_penalty.to_bits(),
            s.min_p.to_bits(),
            s.top_p.to_bits(),
            rng as u32,
            (rng >> 32) as u32,
            0, // Tokens in the recent window newer than the sorted count table.
        ],
        &[10],
    )
}

pub(super) fn sample_buffer(
    probs: &Array,
    rank: usize,
    params: &Array,
    tokens: &Array,
    parents: &Array,
    paths: &Array,
    history: &Array,
) -> Result<Array> {
    let n = probs.shape()[0];
    let compact = crate::topk_readback::top_rows(probs, rank)?;
    ensure!(
        compact.shape() == [n, 4100]
            && crate::sampling::REPETITION_WINDOW == 20
            && params.shape() == [10]
            && history.shape()[0] >= 20
            && (history.shape()[0] - 20) % 2 == 0
            && [tokens, parents, paths].iter().all(|a| a.shape() == [n])
    );
    Ok(metal_kernel(
        "lfm3_tree_sample_v5",
        &["compact", "params", "tokens", "parents", "paths", "history"],
        &["choices"],
        "",
        include_str!("../shaders/lfm3_tree_sample.metal"),
        &[&compact, params, tokens, parents, paths, history],
        &[vec![n, 4]],
        &[Dtype::UInt32],
        [512 * n, 1, 1],
        [512, 1, 1],
    )?
    .remove(0))
}

struct Layout {
    raw: Array,
    ids: Array,
    parents: Array,
    paths: Array,
    depths: Array,
    visible: Array,
    ancestors: Array,
    prior: i32,
}

impl Layout {
    fn new(raw: Array, anchor: &Array, n: i32, base: Option<&Array>) -> Result<Self> {
        let prior = if base.is_some() { n } else { 0 };
        let zero = Array::from_u32(&[0], &[1])?;
        ensure!((2..=16).contains(&n) && raw.shape()[0] > 3 * (n - 1));
        let mut a = metal_kernel(
            &format!("lfm3_layout_{n}_{prior}"),
            &["raw", "anchor", "base"],
            &["ids", "parents", "paths", "depths", "visible", "ancestors"],
            &format!("#define ROWS {n}u\n#define PRIOR {prior}u\n"),
            include_str!("../shaders/lfm3_queue_layout.metal"),
            &[&raw, anchor, base.unwrap_or(&zero)],
            &[vec![n], vec![n], vec![n], vec![n], vec![n], vec![n, 7]],
            &[
                Dtype::UInt32,
                Dtype::UInt32,
                Dtype::UInt32,
                Dtype::UInt32,
                Dtype::UInt32,
                Dtype::Int32,
            ],
            [1, 1, 1],
            [1, 1, 1],
        )?
        .into_iter();
        Ok(Self {
            raw,
            ids: a.next().unwrap(),
            parents: a.next().unwrap(),
            paths: a.next().unwrap(),
            depths: a.next().unwrap(),
            visible: a.next().unwrap(),
            ancestors: a.next().unwrap(),
            prior,
        })
    }
    fn plan(&self) -> DeviceTree<'_> {
        DeviceTree {
            ids: &self.ids,
            depths: &self.depths,
            masks: &self.visible,
            ancestors: &self.ancestors,
            prior: self.prior,
        }
    }
    fn draw(
        &self,
        target: &Lfm2,
        pending: &Lfm3Verification,
        logits: &Array,
        rank: usize,
        params: &Array,
        history: &Array,
    ) -> Result<Array> {
        let probs = match target.screen_tree_sample(pending)? {
            Some(probs) => probs,
            None => logits.log_probs()?,
        };
        sample_buffer(
            &probs,
            rank,
            params,
            &self.ids,
            &self.parents,
            &self.paths,
            history,
        )
    }
}

struct Exit {
    info: Array,
    indices: Array,
    recent: Array,
    updated: Array,
    pad: Array,
    positions: Array,
    mask: Array,
}
impl Exit {
    fn new(
        layout: &Layout,
        draws: &Array,
        params: &Array,
        history: &Array,
        offset: i32,
    ) -> Result<Self> {
        let n = layout.ids.shape()[0];
        let mut a = metal_kernel(
            "lfm3_queue_exit_v2",
            &["ids", "paths", "draws", "params", "history", "prefix"],
            &[
                "info",
                "indices",
                "recent",
                "updated",
                "pad",
                "positions",
                "mask",
            ],
            "",
            include_str!("../shaders/lfm3_queue_exit.metal"),
            &[
                &layout.ids,
                &layout.paths,
                draws,
                params,
                history,
                &Array::from_u32(&[offset as u32], &[1])?,
            ],
            &[
                vec![5],
                vec![n],
                vec![20],
                vec![10],
                vec![16 + n],
                vec![16],
                vec![1, 1, 1, offset + n + 16],
            ],
            &[
                Dtype::UInt32,
                Dtype::UInt32,
                Dtype::UInt32,
                Dtype::UInt32,
                Dtype::UInt32,
                Dtype::UInt32,
                Dtype::Float16,
            ],
            [1, 1, 1],
            [1, 1, 1],
        )?
        .into_iter();
        Ok(Self {
            info: a.next().unwrap(),
            indices: a.next().unwrap(),
            recent: a.next().unwrap(),
            updated: a.next().unwrap(),
            pad: a.next().unwrap(),
            positions: a.next().unwrap(),
            mask: a.next().unwrap(),
        })
    }
}

impl Layer {
    // Pad the provisional context on the right, mask that hole in draft
    // attention and use the accepted length to gather absolute rotations.
    fn following(&mut self, h: &Array, context: &Array, start: i32, exit: &Exit) -> Result<Array> {
        let (prefix_k, prefix_v) = Self::kv(&self.k_norm, context, start)?;
        let h = self.attn_conv.residual(h, &self.input, |x| {
            let qkv = self.qkv.apply(x)?;
            let rotate = |a: &Array, norm: &Array, heads| {
                rotary(&a.take(&exit.pad, 0)?, norm, heads, start)?.take(&exit.positions, 2)
            };
            let q = rotate(&qkv.slice(1, 0, H)?, &self.q_norm, 16)?;
            let k = rotate(&qkv.slice(1, H, H + 512)?, &self.k_norm, 4)?;
            let v = qkv
                .slice(1, H + 512, H + 1024)?
                .reshape(&[1, 16, 4, 128])?
                .transpose(&[0, 2, 1, 3])?;
            let k = Array::concatenate(&[&prefix_k, &k], 2)?;
            let v = Array::concatenate(&[&prefix_v, &v], 2)?;
            let (k, v) = DraftKv::write(&mut self.cache, start, k, v, false, reserve_kv())?;
            let attn = Array::sdpa_mask(&q, &k, &v, 128f32.sqrt().recip(), &exit.mask)?
                .transpose(&[0, 2, 1, 3])?
                .reshape(&[16, H])?;
            self.out.apply(&attn)
        })?;
        self.mlp_conv.residual(&h, &self.post, |x| {
            let both = self.gate_up.apply(x)?;
            self.down.apply(
                &both
                    .slice(1, 0, 6144)?
                    .swiglu(&both.slice(1, 6144, 12288)?)?,
            )
        })
    }
}

struct Cycle {
    layout: Layout,
    taps: Vec<Array>,
    logits: Array,
    pending: Lfm3Verification,
    choices: Array,
}

impl Cycle {
    fn finish(
        mut self,
        anchor: u32,
        s: &Sampler,
        history: &History,
        rng: u64,
        prior: Option<(i32, &[i32])>,
    ) -> Result<Block> {
        let width = (self.layout.raw.shape()[0] - 1) / 3;
        let tree = parse_tree(anchor, &self.layout.raw.to_u32()?, width)?;
        let (group, order) = tree.group(0, self.layout.ids.shape()[0] as usize)?;
        ensure!(
            group.tokens == self.layout.ids.to_u32()?
                && group
                    .parents
                    .iter()
                    .map(|&i| i as u32)
                    .eq(self.layout.parents.to_u32()?),
            "invalid queued tree"
        );
        self.pending.bind_device_tree(&group, prior)?;
        let draws = TreeDraws::parse(
            &self.logits,
            &group,
            s,
            history,
            rng,
            &self.choices.to_u32()?,
        )?;
        Ok(Block {
            draws: Some(draws),
            preview: None,
            greedy: vec![],
            candidates: vec![],
            proposals: vec![],
            tree: Some(Branches { tree, order }),
            logits: self.logits,
            pending: self.pending,
            taps: self.taps,
            used: 1,
        })
    }
}

impl Draft {
    fn device_proposal(
        &mut self,
        target: &Lfm2,
        anchor: &Array,
        width: usize,
        prior: Option<(&Exit, &[Array])>,
    ) -> Result<Array> {
        let ids = Array::concatenate(&[anchor, &Array::from_u32(&[MASK; 15], &[15])?], 0)?;
        let mut h = target.device_embeddings(&ids)?;
        if let Some((exit, taps)) = prior {
            let selected = taps
                .iter()
                .map(|t| t.take(&exit.indices, 1))
                .collect::<Result<Vec<_>>>()?;
            let captured = Array::concatenate(&selected.iter().collect::<Vec<_>>(), 2)?
                .reshape(&[-1, 5 * H])?;
            let kv = self
                .context_kv
                .apply(&self.fc.apply(&captured)?.rms_norm(&self.hidden_norm, EPS)?)?;
            for (i, l) in self.layers.iter_mut().enumerate() {
                let c = i as i32 * 1024;
                h = l.following(&h, &kv.slice(1, c, c + 1024)?, self.offset, exit)?;
            }
        } else {
            for l in &mut self.layers {
                h = l.forward(&h, self.offset)?;
            }
        }
        let h = super::draft_norm(&h, &self.norm)?;
        let both = self.head.apply(&h.slice(0, 1, width as i32 + 1)?)?;
        let logits = both.slice(1, 0, 49152)?;
        let hidden = Array::concatenate(
            &[
                &h.slice(0, 0, 1)?.slice(1, 0, 256)?,
                &both.slice(1, 49152, 49152 + 256)?,
            ],
            0,
        )?;
        let selector = DraftSelector {
            predecessor: &self.pred,
            successor: &self.succ,
            vocabulary: VOCAB,
            edge: 1.,
        };
        let l = selector.lattice(
            &logits,
            &hidden,
            0,
            self.shortlist.as_ref(),
            Some(anchor),
            fused_mass(),
        )?;
        tree_buffer(&logits, &l.ids, &l.unary, &l.edges, l.mass.as_ref())
    }

    pub(super) fn queue_pair(
        &mut self,
        target: &mut Lfm2,
        token: u32,
        (remaining, width): (usize, usize),
        s: &Sampler,
        h: &History,
        rng: u64,
    ) -> Result<Option<Block>> {
        if std::env::var("MLXL3_LFM3_AHEAD").as_deref() != Ok("2")
            || matches!(
                std::env::var("MLXL3_LFM3_VERIFY_MB").as_deref(),
                Ok("t8g" | "t16g")
            )
            || self.shortlist.is_none()
            || !target.queue_available()
            || !crate::topk_readback::ar_enabled()
            || (!s.deterministic() && !(0.0001..=100.).contains(&s.temperature))
        {
            return Ok(None);
        }
        let Some(k) = s.certified_k(256) else {
            return Ok(None);
        };
        let n = if crate::linear::wide_queue().is_some() {
            crate::lfm3::mixed_tree_limit(crate::linear::mixed_tree_cap(), 0, width).min(width + 1)
                as i32
        } else if width == 15
            && matches!(
                std::env::var("MLXL3_LFM3_VERIFY_MB").as_deref(),
                Ok("16" | "mpp16" | "t16")
            )
            && crate::array::supports_exl3_tensor_ops()?
        {
            16
        } else {
            (width + 1).min(4) as i32
        };
        let room = (target.context_limit().min(LIMIT) - self.offset).max(0) as usize;
        if !crate::lfm3::pair_fits(remaining, room, width, n as usize) {
            return Ok(None);
        }
        let counts = s.presence_penalty != 0. || s.frequency_penalty != 0.;
        let words = h.tree_penalties(counts);
        // The second draw can see up to n accepted tokens and n-1 ancestors.
        // If tile_rank caps the estimate, the shader still checks the cutoff.
        let span = if counts {
            (words.len() - 20) / 2 + 2 * n as usize - 1
        } else {
            20
        };
        let rank = crate::topk_readback::tile_rank(k, span, 2000);
        let history = Array::from_u32(&words, &[i32::try_from(words.len())?])?;
        let params = parameters(s, k, rng)?;
        let anchor = Array::from_u32(&[token], &[1])?;
        let layout = Layout::new(
            self.device_proposal(target, &anchor, width, None)?,
            &anchor,
            n,
            None,
        )?;
        let mut taps = vec![];
        let (logits, pending) = target.verify_device(layout.plan(), &mut taps)?;
        let choices = layout.draw(target, &pending, &logits, rank, &params, &history)?;
        let exit = Exit::new(&layout, &choices, &params, &history, self.offset)?;
        let first = Cycle {
            layout,
            taps,
            logits,
            pending,
            choices,
        };
        let anchor = exit.info.slice(0, 0, 1)?;
        let raw = self.device_proposal(target, &anchor, width, Some((&exit, &first.taps)))?;
        let layout = Layout::new(raw, &anchor, n, Some(&exit.info.slice(0, 2, 3)?))?;
        let mut taps = vec![];
        let (logits, pending) = target.verify_following(
            &first.pending,
            &exit.info.slice(0, 1, 2)?,
            layout.plan(),
            &mut taps,
        )?;
        let following = if words.len() > 20 {
            Array::concatenate(
                &[&exit.recent, &history.slice(0, 20, history.shape()[0])?],
                0,
            )?
        } else {
            exit.recent
        };
        let choices = layout.draw(target, &pending, &logits, rank, &exit.updated, &following)?;
        let second = Cycle {
            layout,
            taps,
            logits,
            pending,
            choices,
        };
        // No eval, scalar extraction or host-side path selection between cycles.
        Array::eval_many(&[&first.choices, &second.choices, &exit.info])?;
        let mut b = first.finish(token, s, h, rng, None)?;
        let info = exit.info.to_u32()?;
        if info[4] == 0 {
            return Ok(Some(b));
        }
        let Some((leaf, id, count)) = b.exit(s, h, rng)? else {
            return Ok(Some(b));
        };
        let branch = b.tree.as_ref().unwrap();
        let group = branch.tree.group(0, n as usize)?.0;
        let path = crate::lfm3::tree_path(&group.parents, leaf).context("invalid queue path")?;
        ensure!(
            info[..4]
                == [
                    id,
                    leaf as u32,
                    crate::lfm3::path_mask(&path).context("queue mask")?,
                    count as u32
                ]
        );
        let draws = b.draws.as_ref().unwrap();
        let mut next_history = h.clone();
        for &r in &path {
            next_history.push(draws.rows[r as usize].id);
        }
        let second = second.finish(
            id,
            s,
            &next_history,
            draws.rows[leaf].after,
            Some((n, &path)),
        )?;
        b.preview = Some(Preview {
            leaf,
            token: id,
            position: self.offset + count as i32,
            width,
            tree: second.tree.unwrap().tree,
            result: (second.logits, second.pending),
            taps: second.taps,
            draws: second.draws,
            draft_seconds: 0.,
            graph_seconds: 0.,
        });
        Ok(Some(b))
    }
}
