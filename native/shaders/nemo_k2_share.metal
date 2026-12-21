// One group handles 4, 2 or 1 consecutive 16-column tiles for 1, 2 or
// 3 distinct activations. All lanes in a threadgroup see the same meta.
const uint lane = thread_index_in_simdgroup;
const uint simd = simdgroup_index_in_threadgroup;
const uint tid = thread_position_in_threadgroup.x;
const uint split = threadgroup_position_in_grid.z;
constexpr uint step = TILES_K / N_SPLITS;
const uint tile = 4u * threadgroup_position_in_grid.x + job[6];
threadgroup float partials[8][64];
// The generator specializes the branch below for all three multiplicities.
if (job[1] == MB) {
    float acc[MB][NT][8] = {};
    for (uint k = split * step + simd; k < (split + 1u) * step; k += 8u) {
        half4 x[MB];
        #pragma clang loop unroll(full)
        for (uint m = 0; m < MB; ++m) {
            const uint offset = job[2u + m] * INPUT_DIMS + 16u * k;
            x[m] = reinterpret_cast<const device half4*>(xhat + offset)[lane & 3u];
        }
        #pragma clang loop unroll(full)
        for (uint t = 0; t < NT; ++t) {
            const device ushort* halves = reinterpret_cast<const device ushort*>(
                trellis + (k * TILES_N + tile + t) * 16u);
            uint cur = halves[nemo_k2_half(lane)];
            uint prev = halves[nemo_k2_half(lane + 31u)];
            #pragma clang loop unroll(full)
            for (uint i = 0; i < 8; ++i) {
                float weight = mlxl3_decode_codeword(nemo_k2_code(prev, cur, i), 2);
                #pragma clang loop unroll(full)
                for (uint m = 0; m < MB; ++m)
                    acc[m][t][i] = fma(float(x[m][i & 3u]), weight, acc[m][t][i]);
            }
        }
    }
    #pragma clang loop unroll(full)
    for (uint m = 0; m < MB; ++m) {
        #pragma clang loop unroll(full)
        for (uint t = 0; t < NT; ++t) {
            float a = quad_sum(acc[m][t][0] + acc[m][t][1]) + quad_sum(acc[m][t][2] + acc[m][t][3]);
            float b = quad_sum(acc[m][t][4] + acc[m][t][5]) + quad_sum(acc[m][t][6] + acc[m][t][7]);
            if ((lane & 3u) == 0u) {
                uint dest = 16u * (m * NT + t) + lane / 4u;
                partials[simd][dest] = a;
                partials[simd][dest + 8u] = b;
            }
        }
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    if (tid < MB * NT * 16u) {
        float total = 0.0f;
        for (uint i = 0; i < 8; ++i) total += partials[i][tid];
        uint row = job[5] + tid / (NT * 16u);
        yhat[(row * N_SPLITS + split) * OUTPUT_DIMS + tile * 16u + tid % (NT * 16u)] = total;
    }
}
