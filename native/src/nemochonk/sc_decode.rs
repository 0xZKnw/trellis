//! M5 single-token SC kernels. All projections still use the checkpoint's
//! own scales. Only the reads of the 92 small control matrices stay in half.
use super::*;
use crate::linear::nemo::GdpPlan;
use sc::geometry;
use std::rc::Rc;

pub(in crate::nemochonk) struct ScDecode {
    pub(super) gdp: HashMap<String, GdpPlan>,
    links: HashMap<String, Connection>,
}

unsafe extern "C" {
    fn mlxl3_nano_mode(mode: u8) -> u8;
    #[cfg(test)]
    fn mlxl3_nano_counts(out: *mut u64, reset: bool);
}

pub(super) struct Scope(u8, std::marker::PhantomData<Rc<()>>);
impl Drop for Scope {
    fn drop(&mut self) {
        unsafe {
            mlxl3_nano_mode(self.0);
        }
    }
}

#[cfg(test)]
pub(super) fn counts(reset: bool) -> [u64; 4] {
    let mut result = [0; 4];
    // SAFETY: the C side copies exactly four thread-local counters.
    unsafe {
        mlxl3_nano_counts(result.as_mut_ptr(), reset);
    }
    result
}

impl Weights {
    pub(super) fn reuse_mode(&self) -> u8 {
        geometry::scope(
            self.sc_decode().is_some(),
            self.checkpoint.bits == Some(2.12),
        )
    }
    pub(super) fn kernel_scope(&self) -> Scope {
        // SAFETY: scopes restore the previous thread-local value on all exits.
        // The guard cannot cross threads, and no MLX callbacks use this state.
        Scope(
            unsafe { mlxl3_nano_mode(self.reuse_mode()) },
            std::marker::PhantomData,
        )
    }

    // Reference comparisons switch modes on one live set of weights.
    pub(in crate::nemochonk) fn sc_decode(&self) -> Option<&ScDecode> {
        self.sc_decode
            .as_ref()
            .filter(|_| self.mode == Mode::Grouped(32) && self.fused_gdp)
    }
}

impl ScDecode {
    pub(super) fn new(
        plans: &HashMap<String, Plan>,
        tensors: &HashMap<String, Array>,
        coefficients: &HashMap<String, Array>,
    ) -> Result<Self> {
        let mut gdp = HashMap::new();
        for (i, _) in PATTERN.match_indices('M') {
            let p = format!("layers.{i}.attention");
            let parts = ["q", "k", "v", "o_gate"].map(|s| plans.get(&format!("{p}.w{s}")));
            if let [Some(q), Some(k), Some(v), Some(g)] = parts
                && let Some(plan) = GdpPlan::new([q, k, v, g])?
            {
                gdp.insert(p, plan);
            }
        }
        let mut links = HashMap::new();
        // The last mixer returns raw streams to readout(). Its FFN may
        // be retried in float; never advance this state on a retry.
        for i in 0..PATTERN.len() - 2 {
            let (layer, part, _) = geometry::connection(i).context("invalid SC writer")?;
            let writer = format!("layers.{layer}.{part}");
            let (next, part, shortcut) =
                geometry::connection(i + 1).context("invalid SC reader")?;
            let reader = format!("layers.{next}.{part}");
            let mut args = Vec::new();
            let mut bind =
                |map: &HashMap<String, Array>, name: String, shape: &[i32]| -> Result<()> {
                    let a = map.get(&name).with_context(|| format!("missing {name}"))?;
                    ensure!(
                        a.shape() == shape && a.dtype() == Float32,
                        "invalid SC coefficient {name}"
                    );
                    args.push(a.try_clone()?);
                    Ok(())
                };
            bind(
                coefficients,
                format!("{writer}_connection.writer.discount.retention_logit"),
                &[3, 1],
            )?;
            bind(
                coefficients,
                format!("{writer}_connection.writer.write_logit"),
                &[3, 1],
            )?;
            bind(
                coefficients,
                format!("{reader}_connection.reader.read_logit"),
                &[1, 3],
            )?;
            bind(tensors, format!("{reader}_norm.weight"), &[3072])?;
            if shortcut {
                bind(
                    coefficients,
                    format!("layers.{next}.shortcut_moe_reader.read_logit"),
                    &[1, 3],
                )?;
                bind(
                    tensors,
                    format!("layers.{next}.shortcut_moe_pre_norm.weight"),
                    &[3072],
                )?;
            }
            let routed = PATTERN.as_bytes()[i] == b'E';
            let kernel = Connection::kernel(routed, shortcut)?;
            links.insert(
                writer,
                Connection {
                    kernel,
                    args,
                    routed,
                    shortcut,
                },
            );
        }
        Ok(Self { gdp, links })
    }
}

pub(super) fn mixed_weight(name: &str, a: &Array) -> bool {
    a.dtype() == Dtype::Float16
        && geometry::gemv(a.shape()).is_some()
        && [".gate.weight", ".w_beta.weight", ".w_decay.weight"]
            .iter()
            .any(|key| name.ends_with(key))
}

pub(super) fn gemv(x: &Array, weight: &Array) -> Result<Array> {
    let (bm, bn) = geometry::gemv(weight.shape()).context("invalid SC GEMV weight")?;
    let n = weight.shape()[0];
    ensure!(
        weight.dtype() == Dtype::Float16 && x.shape() == [1, 3072] && x.dtype() == Float32,
        "invalid SC GEMV input"
    );
    let mut key = [0; 16];
    key[0] = n.into();
    let kernel = array::prepared_kernel("nemo_mixed_gemv", key, || {
        array::PreparedKernel::new(
            &format!("nemo_mixed_{n}"),
            &["x", "weight"],
            &["out"],
            &format!("#define K 3072\n#define N {n}\n#define BM {bm}\n#define BN {bn}\n"),
            include_str!("../../shaders/flash_hc_gemv.metal"),
        )
    })?;
    Ok(kernel
        .run(
            &[x, weight],
            &[&[1, n]],
            &[Float32],
            [n / 4 * bn * 32, 1, 1],
            [bm * bn * 32, 1, 1],
        )?
        .remove(0))
}

struct Connection {
    kernel: Rc<array::PreparedKernel>,
    args: Vec<Array>,
    routed: bool,
    shortcut: bool,
}

impl Connection {
    fn kernel(routed: bool, shortcut: bool) -> Result<Rc<array::PreparedKernel>> {
        let mut key = [0; 16];
        key[..2].copy_from_slice(&[routed.into(), shortcut.into()]);
        array::prepared_kernel("nemo_wide", key, || {
            let mut inputs = vec!["streams", "y", "keep", "write", "reader", "gain"];
            let mut outputs = vec!["next", "primary"];
            if shortcut {
                inputs.extend(["other", "other_gain"]);
                outputs.push("secondary");
            }
            if routed {
                inputs.push("routed");
            }
            let readers = 1 + usize::from(shortcut);
            let add = u8::from(routed);
            array::PreparedKernel::new(
                &format!("nemo_wide_{add}_{readers}"),
                &inputs,
                &outputs,
                &format!("#define READERS {readers}u\n#define ADD_ROUTED {add}\n"),
                include_str!("../../shaders/nemo_wide.metal"),
            )
        })
    }

    fn apply(&self, streams: &Array, y: &Array, routed: Option<&Array>) -> Result<Residual> {
        let valid = |x: &Array| x.shape() == [1, 3072] && x.dtype() == Float32;
        ensure!(
            streams.shape() == [3, 3072]
                && streams.dtype() == Float32
                && valid(y)
                && routed.is_some() == self.routed
                && routed.is_none_or(valid),
            "invalid SC residual input"
        );
        let mut inputs = Vec::with_capacity(9);
        inputs.extend([streams, y]);
        inputs.extend(&self.args);
        inputs.extend(routed);
        let count = 2 + usize::from(self.shortcut);
        let mut rows = self
            .kernel
            .run(
                &inputs,
                &[&[3, 3072][..], &[1, 3072], &[1, 3072]][..count],
                &[Float32; 3][..count],
                [768, 1, 1],
                [768, 1, 1],
            )?
            .into_iter();
        Ok(Residual {
            streams: rows.next().context("missing residual streams")?,
            primary: Some(rows.next().context("missing residual reader")?),
            shortcut: rows.next(),
        })
    }
}

/// Keep both readers of a shortcut layer on the same incoming streams.
/// The generic path reads on demand and never queues a second reader.
pub(super) struct Residual {
    pub(super) streams: Array,
    primary: Option<Array>,
    pub(super) shortcut: Option<Array>,
}

impl Residual {
    pub(super) fn new(streams: Array) -> Self {
        Self {
            streams,
            primary: None,
            shortcut: None,
        }
    }

    pub(super) fn input(&mut self, w: &Weights, p: &str) -> Result<Array> {
        match self.primary.take() {
            Some(x) => Ok(x),
            None => w.read(
                &self.streams,
                &format!("{p}_connection.reader.read_logit"),
                &format!("{p}_norm.weight"),
            ),
        }
    }

    pub(super) fn write(
        self,
        w: &Weights,
        p: &str,
        y: &Array,
        routed: Option<&Array>,
    ) -> Result<Self> {
        if let Some(link) = w.sc_decode().and_then(|d| d.links.get(p)) {
            return link.apply(&self.streams, y, routed);
        }
        let sum;
        let update = if let Some(other) = routed {
            sum = y.add(other)?;
            &sum
        } else {
            y
        };
        Ok(Self::new(w.write(&self.streams, p, update)?))
    }
}

impl Mixer {
    pub(super) fn sc_gdp_row(
        &mut self,
        w: &Weights,
        p: &str,
        x: &Array,
        [q, k, v]: [&Array; 3],
        gate: &Array,
    ) -> Result<Array> {
        let tensor = |key: &str| w.tensor(&format!("{p}.{key}"));
        let beta = w.dense(&format!("{p}.w_beta.weight"), x)?;
        let decay = w.dense(&format!("{p}.w_decay.weight"), x)?;
        let bias = tensor("decay.dt_bias")?;
        let a = w
            .coefficients
            .get(&format!("{p}.decay.A_log"))
            .context("missing GDP decay")?;
        let filters = [
            tensor("q_conv1d.weight")?,
            tensor("k_conv1d.weight")?,
            tensor("v_conv1d.weight")?,
        ];
        let row = self.sc_prepare([q, k, v], filters, [&beta, &decay, bias, a])?;
        let zero;
        let (state, factor) = match &self.state {
            Some(state) => (state, Some(&row.decay)),
            None => {
                zero = Array::zeros_dtype(&[24, 128, 64], Float32)?;
                (&zero, None)
            }
        };
        let (next, y) = fused_delta(state, &row.q, &row.k, &row.v, &row.beta, factor)?;
        self.state = Some(next);
        sc_output(&y, gate, tensor("o_norm.weight")?)
    }

    fn sc_prepare(
        &mut self,
        inputs: [&Array; 3],
        filters: [&Array; 3],
        controls: [&Array; 4],
    ) -> Result<GdpRow> {
        let [b, d, bias, a] = controls;
        ensure!(
            b.shape() == [1, 72]
                && d.shape() == [1, 24]
                && bias.shape() == [24]
                && a.shape() == [24],
            "invalid GDP controls"
        );
        let mut histories = Vec::with_capacity(3);
        for (i, n) in [3072, 9216, 4608].into_iter().enumerate() {
            ensure!(
                inputs[i].shape() == [1, n]
                    && filters[i].shape() == [n, 4]
                    && self.history[i].as_ref().is_none_or(|h| h.shape() == [3, n]),
                "invalid GDP channels"
            );
            histories.push(match &self.history[i] {
                Some(h) => h.try_clone()?,
                None => Array::zeros_dtype(&[3, n], Float32)?,
            });
        }
        let [q, k, v] = inputs;
        let [fq, fk, fv] = filters;
        let args = [
            q,
            k,
            v,
            &histories[0],
            &histories[1],
            &histories[2],
            fq,
            fk,
            fv,
            b,
            d,
            bias,
            a,
        ];
        ensure!(
            args.iter().all(|arg| arg.dtype() == Float32),
            "invalid GDP dtype"
        );
        let kernel = array::prepared_kernel("nemo_gdp_prepare", [0; 16], || {
            array::PreparedKernel::new(
                "nemo_gdp_prepare",
                &[
                    "q_in", "k_in", "v_in", "q_hist", "k_hist", "v_hist", "q_f", "k_f", "v_f",
                    "b_in", "d_in", "bias", "a_exp",
                ],
                &["q", "k", "v", "nq", "nk", "nv", "beta", "decay"],
                "",
                include_str!("../../shaders/nemo_gdp_prepare.metal"),
            )
        })?;
        let [q, k, v, nq, nk, nv, beta, decay]: [Array; 8] = kernel
            .run(
                &args,
                &[
                    &[24, 1, 128],
                    &[24, 3, 128],
                    &[24, 3, 64],
                    &[3, 3072],
                    &[3, 9216],
                    &[3, 4608],
                    &[24, 3, 1],
                    &[24, 1, 1],
                ],
                &[Float32; 8],
                [135 * 32, 1, 1],
                [32, 1, 1],
            )?
            .try_into()
            .map_err(|_| anyhow::anyhow!("missing GDP preparation outputs"))?;
        self.history = [Some(nq), Some(nk), Some(nv)];
        Ok(GdpRow {
            q,
            k,
            v,
            beta,
            decay,
        })
    }
}

fn sc_output(y: &Array, gate: &Array, gain: &Array) -> Result<Array> {
    let inputs = [y, gate, gain];
    ensure!(
        y.shape() == [24, 1, 64]
            && gate.shape() == [1, 1536]
            && gain.shape() == [1536]
            && inputs.iter().all(|a| a.dtype() == Float32),
        "invalid GDP output gate"
    );
    let kernel = array::prepared_kernel("nemo_gdp_output", [0; 16], || {
        array::PreparedKernel::new(
            "nemo_gdp_output",
            &["y", "gate", "gain"],
            &["out"],
            "",
            include_str!("../../shaders/nemo_gdp_output.metal"),
        )
    })?;
    Ok(kernel
        .run(
            &inputs,
            &[&[1, 1536]],
            &[Float32],
            [24 * 32, 1, 1],
            [32, 1, 1],
        )?
        .remove(0))
}

#[cfg(test)]
pub(super) fn check_plans(w: &Weights) -> Result<()> {
    let sc = w.sc_decode().context("missing SC kernels")?;
    let old = unsafe { mlxl3_nano_mode(255) };
    assert_eq!(old, 255);
    let fail = || -> Result<()> {
        let _scope = w.kernel_scope();
        let _nested = w.kernel_scope();
        anyhow::bail!("expected unwinding of nested kernel scopes");
    };
    assert!(fail().is_err());
    assert_eq!(unsafe { mlxl3_nano_mode(255) }, 255);
    assert_eq!(sc.gdp.len(), 32);
    assert_eq!(sc.links.len(), 70);
    assert_eq!(sc.links.values().filter(|c| c.shortcut).count(), 28);
    assert_eq!(sc.links.values().filter(|c| c.routed).count(), 28);
    assert!(!sc.links.contains_key("layers.70.attention"));
    let x = Array::from_f32(
        &(0..3072)
            .map(|j| ((j * 7) % 29 - 14) as f32 * 0.015625)
            .collect::<Vec<_>>(),
        &[1, 3072],
    )?;
    let batched = Array::concatenate(&[&x, &x.negative()?], 0)?;
    let mut count = 0;
    for (name, weight) in &w.tensors {
        if weight.dtype() == Dtype::Float16 {
            assert!(mixed_weight(name, weight));
            let full = weight.astype(Float32)?.transpose(&[1, 0])?;
            for input in [&x, &batched] {
                let expected = input.matmul(&full)?;
                identical(
                    &expected,
                    &w.dense(name, input)?,
                    &[input.shape()[0], weight.shape()[0]],
                )?;
            }
            count += 1;
        }
    }
    assert_eq!(count, 92);
    for (p, plan) in &sc.gdp {
        let rows = plan.run(&x)?;
        for ((key, width), row) in [("q", 3072), ("k", 9216), ("v", 4608), ("o_gate", 1536)]
            .into_iter()
            .zip(rows)
        {
            identical(&w.project(&format!("{p}.w{key}"), &x)?, &row, &[1, width])?;
        }
        assert!(plan.run(&batched).is_err());
    }
    let p = "layers.0.attention";
    let parts = ["q", "k", "v", "o_gate"].map(|s| &w.plans[&format!("{p}.w{s}")]);
    let [q, k, v, g] = parts;
    assert!(GdpPlan::new([q, v, k, g])?.is_none());
    let wrong = x.astype(Dtype::Float16)?;
    assert!(sc.gdp[p].run(&wrong).is_err());
    assert!(gemv(&x, &wrong).is_err());
    assert!(sc_output(&x, &x, &x).is_err());
    let link = &sc.links["layers.0.attention"];
    let streams = x.broadcast_to(&[3, 3072])?;
    let update = x.negative()?;
    assert!(link.apply(&streams, &wrong, None).is_err());
    assert!(link.apply(&streams, &update, Some(&x)).is_err());
    let result = link.apply(&streams, &update, None)?;
    let expected = w.write(&streams, "layers.0.attention", &update)?;
    identical(&expected, &result.streams, &[3, 3072])?;
    let want = w.read(
        &expected,
        "layers.1.ffn_connection.reader.read_logit",
        "layers.1.ffn_norm.weight",
    )?;
    identical(&want, &result.primary.unwrap(), &[1, 3072])?;
    assert_ne!(
        want.to_bytes()?,
        link.apply(&streams, &x, None)?
            .primary
            .unwrap()
            .to_bytes()?
    );
    Ok(())
}
