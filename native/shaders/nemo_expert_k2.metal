// One SIMD lane owns eight consecutive states. Decode the two halfwords
// that contain the packet and its history, including wraparound at lane 0.
const uint lane = thread_index_in_simdgroup;
const uint simd = simdgroup_index_in_threadgroup;
const uint tid = thread_position_in_threadgroup.x;
const uint tile = threadgroup_position_in_grid.x * 4u;
const uint row = threadgroup_position_in_grid.y;
const uint split = threadgroup_position_in_grid.z;
constexpr uint step = TILES_K / N_SPLITS;
float acc[4][8] = {};
for (uint k = split * step + simd; k < (split + 1u) * step; k += 8u) {
    const device uint* tiles = trellis + (k * TILES_N + tile) * 16u;
    half4 x = reinterpret_cast<const device half4*>(xhat + row * INPUT_DIMS + 16u * k)[lane & 3u];
    #pragma clang loop unroll(full)
    for (uint t = 0; t < 4; ++t) {
        const device ushort* halves = reinterpret_cast<const device ushort*>(tiles + 16u * t);
        uint current = halves[nemo_k2_half(lane)];
        uint previous = halves[nemo_k2_half(lane + 31u)];
        #pragma clang loop unroll(full)
        for (uint i = 0; i < 8; ++i) {
            uint c = nemo_k2_code(previous, current, i);
            acc[t][i] = fma(float(x[i & 3u]), mlxl3_decode_codeword(c, 2), acc[t][i]);
        }
    }
}
threadgroup float partials[8][64];
#pragma clang loop unroll(full)
for (uint t = 0; t < 4; ++t) {
    float a = quad_sum(acc[t][0] + acc[t][1]) + quad_sum(acc[t][2] + acc[t][3]);
    float b = quad_sum(acc[t][4] + acc[t][5]) + quad_sum(acc[t][6] + acc[t][7]);
    if ((lane & 3u) == 0u) {
        partials[simd][16u * t + lane / 4u] = a;
        partials[simd][16u * t + lane / 4u + 8u] = b;
    }
}
threadgroup_barrier(mem_flags::mem_threadgroup);
if (tid < 64u) {
    float total = 0.0f;
    for (uint i = 0; i < 8; ++i) total += partials[i][tid];
    yhat[(row * N_SPLITS + split) * OUTPUT_DIMS + tile * 16u + tid] = total;
}
