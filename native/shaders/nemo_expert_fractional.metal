// Nano SC K2.5. Keep exl3_packed's accumulation order: one SIMD group
// per column and expert, 20 uints per 16x16 tile. The lane and column
// determine the same 16-bit window in every tile along the input axis.
uint lane = thread_index_in_simdgroup;
uint row = threadgroup_position_in_grid.y;
uint col = threadgroup_position_in_grid.x;
uint t = exl3_inv[((lane & 15u) << 4) | (col & 15u)];
uint end = ((t + 1u) * 5u) >> 1;
uint last = (end - 1u) >> 5;
uint prev = last ? last - 1u : 19u;
uint shift = (0u - end) & 31u;
#if MLXL3_QMV_LANE_ORDER
// Invert the half4 packing performed by nemo_expert_rotation.
uint src = (lane & 17u) | ((lane & 6u) << 1) | ((lane & 8u) >> 2);
#else
uint src = lane;
#endif
float acc = 0.0f;
for (uint i = lane; i < uint(INPUT_DIMS); i += 32u) {
    uint tile = ((i >> 4) * uint(TILES_N) + (col >> 4)) * 20u;
    uint state = (trellis[tile + last] >> shift)
               | ((trellis[tile + prev] << 1) << (31u - shift));
    acc = fma(float(xhat[row * uint(INPUT_DIMS) + src]),
              mlxl3_decode_codeword(state & 65535u, 2), acc);
    src += 32u;
}
acc = simd_sum(acc);
if (lane == 0u) yhat[row * uint(OUTPUT_DIMS) + col] = acc;
