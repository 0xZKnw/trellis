//! Diagnostic only. Uses the same screen, provisional row and exact F16 products as L2.
use super::*;

impl Int4Head {
    pub(crate) fn draw_bounds(&self, weight: &Array, x: &Array) -> Result<(u32, f32, f32)> {
        ensure!(self.rows == 128000 && self.dims == 2048 && INT4_DELTA == "0.125f");
        let [upper, partial, rows, norm]: [Array; 4] = self
            .screen(x)?
            .try_into()
            .map_err(|_| anyhow::anyhow!("INT4 screen outputs"))?;
        let limit = self
            .provisional(weight, x, &partial, &rows)?
            .scalar_add(-2.375)?;
        let y = self.inner.exact(weight, x, &upper, &limit)?;
        let source = r#"
            uint tid = thread_position_in_threadgroup.x;
            float best = -INFINITY, second = -INFINITY;
            uint id = 0xffffffffu;
            for (uint i = tid; i < 128000u; i += 1024u) {
                float value = float(y[i]);
                if (value > best) {
                    second = best;
                    best = value;
                    id = i;
                } else {
                    second = max(second, value);
                }
            }
            threadgroup float firsts[1024], seconds[1024];
            threadgroup uint ids[1024];
            firsts[tid] = best;
            seconds[tid] = second;
            ids[tid] = id;
            for (uint stride = 512u; stride > 0u; stride >>= 1u) {
                threadgroup_barrier(mem_flags::mem_threadgroup);
                if (tid < stride) {
                    float a = firsts[tid], b = firsts[tid + stride];
                    if (a >= b) {
                        seconds[tid] = max(seconds[tid], b);
                    } else {
                        firsts[tid] = b;
                        seconds[tid] = max(a, seconds[tid + stride]);
                        ids[tid] = ids[tid + stride];
                    }
                }
            }
            threadgroup_barrier(mem_flags::mem_threadgroup);
            if (tid == 0u) {
                float floor = limit[0] + fabs(limit[0]) * 0.0009765625f + 9.5367431640625e-07f;
                out[0] = ids[0];
                out[1] = as_type<uint>(firsts[0]);
                out[2] = as_type<uint>(max(seconds[0], floor));
                out[3] = as_type<uint>(norm[0]);
                out[4] = as_type<uint>(limit[0]);
            }
        "#;
        let result = array::metal_kernel(
            "mlxl3_lfm3_ar9_bounds_v1",
            &["y", "limit", "norm"],
            &["out"],
            "",
            source,
            &[&y, &limit, &norm],
            &[vec![5]],
            &[Dtype::UInt32],
            [1024, 1, 1],
            [1024, 1, 1],
        )?
        .remove(0)
        .to_u32()?;
        ensure!(result.len() == 5 && result[1..].iter().all(|&v| f32::from_bits(v).is_finite()));
        Ok((
            result[0],
            f32::from_bits(result[1]),
            f32::from_bits(result[2]),
        ))
    }
}
