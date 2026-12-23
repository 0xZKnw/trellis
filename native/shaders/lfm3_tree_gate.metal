// One group per (row, four heads). Match the single-row MLX GEMV:
// BM=1, BN=8, SM=1, SN=32, TM=TN=4, then cast to half before sigmoid.
uint row = threadgroup_position_in_grid.y;
uint head = threadgroup_position_in_grid.x * 4;
uint tid = thread_index_in_threadgroup;
uint lane = thread_index_in_simdgroup;
uint sg = simdgroup_index_in_threadgroup;
float acc[4] = {};
for (uint k = tid * 4; k < 2048; k += 1024) {
    for (uint m = 0; m < 4; ++m) {
        for (uint i = 0; i < 4; ++i) {
            acc[m] += float(weight[(head + m) * 2048 + k + i]) * float(x[row * 2048 + k + i]);
        }
    }
}
threadgroup float sums[8][4];
for (uint m = 0; m < 4; ++m) {
    for (ushort d = 16; d > 0; d >>= 1)
        acc[m] += simd_shuffle_down(acc[m], d);
    if (lane == 0) sums[sg][m] = acc[m];
}
threadgroup_barrier(mem_flags::mem_threadgroup);
threadgroup half scales[4];
if (tid < 4) {
    float v = sums[0][tid];
    for (uint s = 1; s < 8; ++s) v += sums[s][tid];
    scales[tid] = half(1.0f / (1.0f + exp(-float(half(v)))));
}
threadgroup_barrier(mem_flags::mem_threadgroup);
for (uint i = tid; i < 512; i += 256) {
    uint h = head + i / 128;
    uint src = (h * uint(x_shape[1]) + row) * 128 + i % 128;
    y[(row * 16 + h) * 128 + i % 128] = attention[src] * scales[i / 128];
}
