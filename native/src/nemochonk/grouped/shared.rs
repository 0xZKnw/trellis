use super::*;
use crate::nemochonk::share::{Block, PREFIX, Plan};

fn bind(label: &str, ty: &str, index: &str) -> (Vec<String>, String) {
    let mut names = vec!["x".to_owned(), "schedule".to_owned()];
    let mut source = format!("const device {ty}* {label} = bank0;\nswitch({index}) {{\n");
    for i in 0..TOP {
        names.push(format!("bank{i}"));
        source.push_str(&format!("case {i}u: {label}=bank{i};break;\n"));
    }
    source.push_str("}\n");
    (names, source)
}

struct Batch<'a> {
    pairs: &'a [&'a Pair],
    schedule: Array,
    n: i32,
    jobs: i32,
}

impl Batch<'_> {
    fn rotate(&self, x: &Array, width: i32, input: bool, pass: usize) -> Result<Array> {
        let initial = input && pass == 0;
        let activate = !input && pass == 0;
        let mut key = [0; 16];
        key[..3].copy_from_slice(&[width.into(), i64::from(initial), i64::from(activate)]);
        let kernel = array::prepared_kernel("nemo_shared_rotate", key, || {
            let mut header = linear::LANE_HADAMARD_HEADER.to_owned();
            if initial {
                header.push_str("\n#define NEMO_SHARED 1\n");
            }
            if activate {
                header.push_str(&linear::LANE_HADAMARD_HEADER.replace("half", "float"));
            }
            header.push_str(&format!("#define WIDTH {width}u\n#define INPUT_ROTATION {}\n#define ACTIVATE {}\n#define SCALE_BITS {}u\n",u8::from(input),u8::from(activate),(1./128f32.sqrt()).to_bits()));
            let (names, mut source) = bind(
                "scales",
                "half",
                "schedule[2u*threadgroup_position_in_grid.y]",
            );
            source.push_str(include_str!("../../../shaders/nemo_expert_rotation.metal"));
            array::PreparedKernel::new(
                &format!("nemo_shared_rot_{width}_{}", u8::from(input)),
                &names.iter().map(String::as_str).collect::<Vec<_>>(),
                &["y"],
                &header,
                &source,
            )
        })?;
        let mut inputs = [x; TOP + 2];
        inputs[1] = &self.schedule;
        for (src, dst) in self.pairs.iter().zip(&mut inputs[2..]) {
            *dst = if input {
                &src[pass].suh
            } else {
                &src[pass].svh
            };
        }
        let dtype = if input {
            Dtype::Float16
        } else {
            Dtype::Float32
        };
        Ok(kernel
            .run(
                &inputs,
                &[&[self.n, width]],
                &[dtype],
                [width / 128 * 8, self.n, 1],
                [8, 1, 1],
            )?
            .remove(0))
    }

    fn project(&self, x: &Array, pass: usize) -> Result<Array> {
        let (input, output, splits) = if pass == 0 {
            (768, 4096, 1)
        } else {
            (4096, 768, 8)
        };
        ensure!(
            x.shape() == [if pass == 0 { 3 } else { self.n }, input]
                && x.dtype() == Dtype::Float32
                && self.pairs.iter().map(|p| &p[pass]).all(|m| m.k == 2
                    && !m.fractional
                    && m.cb == Codebook::Mul1
                    && m.words.shape() == [196608]
                    && m.words.dtype() == Dtype::UInt32
                    && m.suh.shape() == [input]
                    && m.svh.shape() == [output]
                    && m.suh.dtype() == Dtype::Float16
                    && m.svh.dtype() == Dtype::Float16),
            "shared K2 shape"
        );
        let xhat = self.rotate(x, input, true, pass)?;
        let mut key = [0; 16];
        key[0] = pass as i64;
        let kernel = array::prepared_kernel("nemo_shared_k2", key, || {
            let header = linear::codebook_header(Codebook::Mul1)
                + include_str!("../../../shaders/nemo_sc_index.h")
                + &format!(
                    "\n#define INPUT_DIMS {input}\n#define OUTPUT_DIMS {output}\n#define TILES_K {}\n#define TILES_N {}\n#define N_SPLITS {splits}\n",
                    input / 16,
                    output / 16
                );
            let (mut names, select) = bind("trellis", "uint", "job[0]");
            names[0] = "xhat".to_owned();
            let mut source = format!(
                "const device uint* job=schedule+{PREFIX}u+7u*threadgroup_position_in_grid.y;\n{select}"
            );
            let (prologue, body) = include_str!("../../../shaders/nemo_k2_share.metal")
                .split_once("if (job[1] == MB)")
                .context("shared K2 template")?;
            source.push_str(prologue);
            for mb in 1..=3 {
                source.push_str(&format!("if (job[1] == {mb}u)"));
                source.push_str(
                    &body
                        .replace("MB", &format!("{mb}u"))
                        .replace("NT", &format!("{}u", 4 / mb)),
                );
            }
            array::PreparedKernel::new(
                &format!("nemo_shared_{pass}"),
                &names.iter().map(String::as_str).collect::<Vec<_>>(),
                &["yhat"],
                &header,
                &source,
            )
        })?;
        let mut inputs = [&xhat; TOP + 2];
        inputs[1] = &self.schedule;
        for (src, dst) in self.pairs.iter().zip(&mut inputs[2..]) {
            *dst = &src[pass].words;
        }
        let partial = kernel
            .run(
                &inputs,
                &[&[self.n, splits, output]],
                &[Dtype::Float32],
                [output / 64 * 256, self.jobs, splits],
                [256, 1, 1],
            )?
            .remove(0);
        let sum = if splits == 1 {
            partial.reshape(&[self.n, output])?
        } else {
            partial.sum(1, false)?
        };
        self.rotate(&sum, output, false, pass)
    }
}

pub(super) fn project(z: &Array, pairs: &[&Pair], block: &Block) -> Result<Array> {
    ensure!(
        pairs.len() == TOP && (1..=30).contains(&block.length) && (1..=40).contains(&block.jobs),
        "shared K2 block"
    );
    let size = PREFIX + 7 * block.jobs;
    let batch = Batch {
        pairs,
        schedule: Array::from_u32(&block.words[..size], &[size as i32])?,
        n: block.length as i32,
        jobs: block.jobs as i32,
    };
    batch.project(&batch.project(z, 0)?, 1)
}

pub(super) fn restore(plan: &Plan, outputs: [&Array; 3]) -> Result<[Array; 3]> {
    let mut pieces = Vec::with_capacity(3);
    for (out, block) in outputs.into_iter().zip(&plan.blocks) {
        if block.length != 0 {
            ensure!(out.shape() == [block.length as i32, 768], "shared output");
            pieces.push(out);
        }
    }
    let sorted =
        Array::concatenate(&pieces, 0)?.take(&Array::from_u32(&plan.inverse, &[30])?, 0)?;
    Ok([
        sorted.slice(0, 0, 10)?,
        sorted.slice(0, 10, 20)?,
        sorted.slice(0, 20, 30)?,
    ])
}

#[cfg(test)]
pub(super) fn check(
    w: &super::super::generate::Weights,
    p: &str,
    latent: &Array,
    ids: [u32; TOP],
) -> Result<()> {
    let z = Array::concatenate(
        &[latent, &latent.scalar_mul(-0.4)?, &latent.scalar_mul(1.7)?],
        0,
    )?;
    let a = ids;
    let b = std::array::from_fn(|i| 128 + i as u32);
    let c = std::array::from_fn(|i| 200 + i as u32);
    let mut perm = a;
    perm.rotate_right(3);
    let mixed = std::array::from_fn(|i| if i < 5 { a[i] } else { b[i] });
    for routes in [
        [a, b, c],
        [a, perm, a],
        [a, b, mixed],
        [a, perm, c],
        [mixed, b, a],
    ] {
        let plan = super::super::share::plan(routes).context("routes")?;
        let mut outs = [z.clone(), z.clone(), z.clone()];
        for (i, block) in plan.blocks.iter().enumerate() {
            if block.length != 0 {
                let ready = sc_pairs(&w.reader.layers[p], &routes[i])?.0;
                outs[i] = project(&z, &ready.iter().collect::<Vec<_>>(), block)?;
            }
        }
        let result = restore(&plan, outs.each_ref())?;
        for (i, row) in result.iter().enumerate() {
            let reference = w.individual(p, &z.slice(0, i as i32, i as i32 + 1)?, routes[i])?;
            super::super::generate::identical(&reference, row, &[10, 768])?;
        }
    }
    eprintln!("Shared K2 5x30 verified");
    Ok(())
}
