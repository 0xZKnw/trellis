// One thread owns four columns in all three residual streams.
{
    #pragma clang fp contract(off)
    uint t = thread_position_in_grid.x;
    float data[READERS][4];
    float norm[READERS] = {};
    for (uint j = 0u; j < 4u; ++j) {
        uint col = t * 4u + j;
        float u = y[col];
#if ADD_ROUTED
        u += routed[col];
#endif
        float mix = 0.0f;
        float shortcut = 0.0f;
        for (uint s = 0u; s < 3u; ++s) {
            uint offset = s * 3072u + col;
            float value = streams[offset] * keep[s] + write[s] * u;
            next[offset] = value;
            mix = fma(reader[s], value, mix);
#if READERS == 2
            shortcut = fma(other[s], value, shortcut);
#endif
        }
        data[0][j] = mix;
#if READERS == 2
        data[1][j] = shortcut;
#endif
        for (uint r = 0u; r < READERS; ++r)
            norm[r] = fma(data[r][j], data[r][j], norm[r]);
    }
    uint sg = simdgroup_index_in_threadgroup;
    uint lane = thread_index_in_simdgroup;
    threadgroup float partials[READERS][24];
    threadgroup float factor[READERS];
    for (uint r = 0u; r < READERS; ++r) {
        float sum = simd_sum(norm[r]);
        if (lane == 0u) partials[r][sg] = sum;
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    if (sg < READERS) {
        float sum = simd_sum(lane < 24u ? partials[sg][lane] : 0.0f);
        if (lane == 0u)
            factor[sg] = precise::rsqrt(sum / float(gain_shape[0]) + 1.0e-5f);
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    for (uint r = 0u; r < READERS; ++r) {
        device float* out = primary;
        device const float* scale = gain;
#if READERS == 2
        if (r == 1u) {
            out = secondary;
            scale = other_gain;
        }
#endif
        for (uint j = 0u; j < 4u; ++j) {
            uint col = t * 4u + j;
            out[col] = (data[r][j] * factor[r]) * scale[col];
        }
    }
}
