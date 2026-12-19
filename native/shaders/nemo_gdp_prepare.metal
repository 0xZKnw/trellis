// One SIMD group processes 128 contiguous channels. The final three
// groups evaluate the other two projections, already accumulated in FP32.
{
    #pragma clang fp contract(off)
    uint group = threadgroup_position_in_grid.x;
    uint lane = thread_index_in_simdgroup;
    if (group >= 132u) {
        uint i = (group - 132u) * 32u + lane;
        if (i < 72u) {
            float b = b_in[i];
            float tail = 1.0f / (1.0f + precise::exp(abs(b)));
            beta[i] = b < 0.0f ? tail : 1.0f - tail;
        } else {
            uint head = i - 72u;
            float d = d_in[head] + bias[head];
            float dt = max(d, 0.0f) + precise::log(1.0f + precise::exp(-abs(d)));
            decay[head] = precise::exp(-(a_exp[head] * dt));
        }
        return;
    }
    bool query = group < 24u;
    bool value = group >= 96u;
    uint width = query ? 3072u : value ? 4608u : 9216u;
    uint start = query ? 0u : value ? 96u : 24u;
    uint base = (group - start) * 128u + lane * 4u;
    device const float* input = query ? q_in : value ? v_in : k_in;
    device const float* hist = query ? q_hist : value ? v_hist : k_hist;
    device const float* filter = query ? q_f : value ? v_f : k_f;
    device float* output = query ? q : value ? v : k;
    device float* next = query ? nq : value ? nv : nk;
    float data[4];
    float total = 0.0f;
    for (uint j = 0; j < 4; ++j) {
        uint col = base + j;
        float s0 = hist[col];
        float s1 = hist[width + col];
        float s2 = hist[2u * width + col];
        float s3 = input[col];
        next[col] = s1;
        next[width + col] = s2;
        next[2u * width + col] = s3;
        float z = 0.0f;
        z += s0 * filter[4u * col];
        z += s1 * filter[4u * col + 1u];
        z += s2 * filter[4u * col + 2u];
        z += s3 * filter[4u * col + 3u];
        float tail = 1.0f / (1.0f + precise::exp(abs(z)));
        data[j] = z * (z < 0.0f ? tail : 1.0f - tail);
        total += data[j] * data[j];
    }
    float inv = value ? 1.0f : precise::rsqrt(simd_sum(total) + 1.0e-6f);
    for (uint j = 0; j < 4; ++j) output[base + j] = data[j] * inv;
}
