//! One-row GDP Q, K, V and gate. Share launches, never input scales or
//! reduction trees. The gate is the only one with two input partitions.
use super::*;

pub(crate) struct GdpPlan {
    prepare: Rc<PreparedKernel>,
    product: Rc<PreparedKernel>,
    finish: Rc<PreparedKernel>,
    weights: [Array; 4],
    input_scale: Array,
    output_scale: Array,
}

impl GdpPlan {
    pub(crate) fn new(parts: [&Plan; 4]) -> Result<Option<Self>> {
        // Only called on SC, whose loader checks the MUL1 marker. Reuse
        // the immutable, evaluated buffers that back the individual plans.
        for (p, (width, splits)) in
            parts
                .into_iter()
                .zip([(3072, 1), (9216, 1), (4608, 1), (1536, 2)])
        {
            if (p.rows, p.input, p.output, p.splits) != (1, 3072, width, splits)
                || p.compact
                || p.suh.shape() != [3072]
                || p.svh.shape() != [width]
                || p.words.shape() != [192 * (width / 16) * 48]
            {
                return Ok(None);
            }
        }
        let input_scale = Array::concatenate(&parts.map(|p| &p.suh), 0)?;
        let output_scale = Array::concatenate(&parts.map(|p| &p.svh), 0)?;
        Array::eval_many(&[&input_scale, &output_scale])?;
        let scale = (1.0 / 128f32.sqrt()).to_bits();
        let prepare = input_kernel(3072, 4)?;
        let product = prepared_kernel("nemo_gdp_jobs", [0; 16], || {
            let header = codebook_header(Codebook::Mul1)
                + include_str!("../../shaders/nemo_sc_index.h")
                + r#"
#define MLXL3_INDEPENDENT_QMV_JOBS
#define MLXL3_QMV_LANE_ORDER 1
#define MLXL3_QMV_NT 4u
#define MLXL3_QMV_MB 1u
#define MLXL3_MATRIX_ROWS 1u
#define MLXL3_QMV_SG 8u
#define MLXL3_K_BITS 6u
#define MLXL3_FUSE_OUTPUT 0
#define K 6
#define CB 2
#define PACKED_U32 48u
#define INPUT_DIMS 3072
#define TILES_K length
#define TILES_N pitch
#define N_SPLITS 1u
#define OUTPUT_DIMS 1536
"#;
            PreparedKernel::new(
                "nemo_gdp_jobs",
                &["transformed", "qw", "kw", "vw", "gw", "svh"],
                &["sums"],
                &header,
                concat!(
                    include_str!("../../shaders/nemo_gdp_jobs.metal"),
                    "\n",
                    include_str!("../../shaders/_qmv_tile_kernel.metal")
                ),
            )
        })?;
        let finish = prepared_kernel("nemo_jobs_out", [0; 16], || {
            PreparedKernel::new(
                "nemo_jobs_out",
                &["partials", "svh"],
                &["y"],
                &format!(
                    "{LANE_HADAMARD_HEADER}#define OUTPUT_DIMS 18432u\n#define OUT_T float\n#define SCALE_BITS {scale}u\n#define NEMO_GATE_SPLITS 1\n#define PARTIAL_OFFSET(s, row) ((s) * 1536u)\n"
                ),
                include_str!("../../shaders/_lane_epilogue.metal"),
            )
        })?;
        let [q, k, v, gate] = parts;
        Ok(Some(Self {
            prepare,
            product,
            finish,
            input_scale,
            output_scale,
            weights: [
                q.words.try_clone()?,
                k.words.try_clone()?,
                v.words.try_clone()?,
                gate.words.try_clone()?,
            ],
        }))
    }

    pub(crate) fn run(&self, x: &Array) -> Result<[Array; 4]> {
        ensure!(
            x.shape() == [1, 3072] && x.dtype() == Dtype::Float32,
            "invalid GDP projection input"
        );
        let xhat = self
            .prepare
            .run(
                &[x, &self.input_scale],
                &[&[4, 3072]],
                &[Dtype::Float16],
                [24 * 8, 4, 1],
                [8, 1, 1],
            )?
            .remove(0);
        let [q, k, v, g] = &self.weights;
        let partials = self
            .product
            .run(
                &[&xhat, q, k, v, g, &self.output_scale],
                &[&[13, 1536]],
                &[Dtype::Float32],
                [24 * 256, 13, 1],
                [256, 1, 1],
            )?
            .remove(0);
        let y = self
            .finish
            .run(
                &[&partials, &self.output_scale],
                &[&[1, 18432]],
                &[Dtype::Float32],
                [144 * 8, 1, 1],
                [8, 1, 1],
            )?
            .remove(0);
        Ok([
            y.slice(1, 0, 3072)?,
            y.slice(1, 3072, 12288)?,
            y.slice(1, 12288, 16896)?,
            y.slice(1, 16896, 18432)?,
        ])
    }
}
