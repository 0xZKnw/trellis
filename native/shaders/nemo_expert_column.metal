// Each SIMD group owns 8 columns. Two subtiles of 16 input rows
// together give the same lane assignment as the scalar SIMD reduction.
const uint lane = thread_index_in_simdgroup;
const uint row = threadgroup_position_in_grid.y;
const uint block = threadgroup_position_in_grid.x;
const uint tile_n = block / 2u;
const uint base = (block & 1u) * 4u;
const uint pair = lane / 8u;
const uint side = (lane / 4u) & 1u;
const uint r = lane & 3u;
const NemoPacket packet = nemo_packet((base + pair) * 4u + r);
float acc[8] = {};
for (uint i = 0u; i < uint(INPUT_DIMS); i += 32u) {
    uint tile = (((i >> 4u) + side) * uint(TILES_N) + tile_n) * 20u;
    NemoStates states = nemo_states(trellis[tile + packet.previous],
                                    trellis[tile + packet.last], packet.shift);
    uint xbase = row * uint(INPUT_DIMS) + i + 16u * side + 4u * r;
    for (uint j = 0; j < 4u; ++j) {
        float x = float(xhat[xbase + j]);
        for (uint c = 0; c < 2; ++c) {
            uint slot = c * 4u + j;
            uint word = states.code[slot] & 65535u;
            acc[slot] = fma(x, mlxl3_decode_codeword(word, 2), acc[slot]);
        }
    }
}
// Restore the reference's SIMD lane order before reducing each column.
threadgroup float partials[8][32];
for (uint j = 0; j < 4u; ++j) {
    uint row32 = side * 16u + r * 2u + (j >> 1u) * 8u + (j & 1u);
    partials[pair][row32] = acc[j];
    partials[pair + 4u][row32] = acc[4u + j];
}
simdgroup_barrier(mem_flags::mem_threadgroup);
for (uint k = 0; k < 8u; ++k) {
    float v = simd_sum(partials[k][lane]);
    uint col = tile_n * 16u + base + (k % 4u) + (k / 4u) * 8u;
    if (lane == 0u) yhat[row * uint(OUTPUT_DIMS) + col] = v;
}
