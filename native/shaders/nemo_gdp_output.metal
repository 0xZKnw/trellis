// Match the four-element tiles of MLX 0.32.2 RMSNorm.
{
    #pragma clang fp contract(off)
    uint lane = thread_index_in_simdgroup;
    uint base = threadgroup_position_in_grid.x * 64u + lane * 4u;
    float data[4];
    float total = 0.0f;
    if (lane < 16u) {
        for (uint i = 0; i < 4; ++i) {
            float z = gate[base + i];
            float tail = 1.0f / (1.0f + precise::exp(abs(z)));
            float silu = z * (z < 0.0f ? tail : 1.0f - tail);
            data[i] = y[base + i] * silu;
            total = fma(data[i], data[i], total);
        }
    }
    float inv = metal::precise::rsqrt(simd_sum(total) * (1.0f / 64.0f) + 1.0e-5f);
    if (lane < 16u) {
        for (uint i = 0; i < 4; ++i) out[base + i] = (data[i] * inv) * gain[base + i];
    }
}
