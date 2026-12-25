// Small-M QMM specialization of `_qmm_tensor_kernel.metal` for the fixed TensorOps geometry
// BM=16, BN=32, BK=16 (qmm_tensor M<=16 path). Bit-exact: same descriptor, right/accumulator,
// EXL3 word/shift/codeword decoding (full K and MLXL3_K_HALF), zero init, operation.run order
// and half store.
//
// M5 cooperative right layout (lane l, element e in 0..15), with lane bits l0..l4 and
//   g = e >> 3, hr = (e >> 2) & 1, c = e & 3:
//     col = 4*l0 + 8*l3 + c + 16*g
//     row = l1 + 2*l2 + 4*l4 + 8*hr
//     local = (row & 15) * 16 + (col & 15); source = mlxl3_perm_inv[local]
// For codec::permutation_inverse() this source is:
//   source = 128*l0 + 32*c + 8*l2 + 16*l4 + 4*l3 + l1 + 2*hr
//          = 8*q + 4*group + i,
//   q = 16*l0 + 4*c + l2 + 2*l4, group = l3, i = l1 + 2*hr.
// Each c therefore selects one QMV four-codeword trellis window (states
// 8*q + 4*group + 0..3) in each of the two 16-column weight tiles g=0/1; this lane keeps the
// two states i=l1 (hr=0) and i=l1+2 (hr=1). A window reads two u32 words and yields both
// codewords, so four windows x two words x two tiles = 16 u32 loads per depth step instead
// of the stock kernel's 32 (two words per element).
//
// Window extraction, identical bit for bit to the stock per-element formula:
//   first = 8*q + 4*group
//   end = (first + 4)*K_BITS + 256*K_BITS                    (full K)
//   end = ((first + 4)/2)*MLXL3_K_PAIR + 128*MLXL3_K_PAIR    (MLXL3_K_HALF, first is even)
//   last = (end - 1) / 32
//   word1 = last % PACKED_U32, word0 = (last - 1) % PACKED_U32
//   shift = (last + 1) * 32 - end
//   merged = (words[word0] << 32) | words[word1]
// State j (0..3) of the group is the 16-bit window (merged >> (shift + offset(j))) & 0xffff.
// With d = 3 - j: offset(j) = d*K_BITS for full K; for half-K even positions carry K_BITS
// bits and odd positions K_BITS+1 (a pair carries 2*K_BITS+1), and groups start at an even
// position, so offset(j) = d*K_BITS + ceil(d/2). This is exactly the stock per-element
// begin/end/shift extraction including the modulo-PACKED_U32 ring wrap, followed by the same
// mlxl3_decode_codeword(codeword, 0) and half cast.
//
// The layout check runs once per launch before the depth loop and fails closed as NaN; there
// is no per-iteration layout branch. The window loop over c stays rolled so the compiler does
// not inline sixteen decoders and inflate register pressure.
#ifndef MLXL3_K_HALF
#define MLXL3_K_HALF 0
#endif
#ifndef MLXL3_K_PAIR
#define MLXL3_K_PAIR 1
#endif
#if BM != 16u || BN != 32u || BK != 16u
#error "_qmm_tensor_small_kernel.metal requires BM=16, BN=32, BK=16"
#endif

uint column_block = threadgroup_position_in_grid.x;
uint row_block = threadgroup_position_in_grid.y;
device half* activation = const_cast<device half*>(xhat);

constexpr auto descriptor = tensor_ops::matmul2d_descriptor(
    BM,
    BN,
    BK,
    false,
    false,
    false,
    tensor_ops::matmul2d_descriptor::mode::multiply_accumulate
);
tensor_ops::matmul2d<descriptor, execution_simdgroup> operation;
auto right = operation.get_right_input_cooperative_tensor<half, half, float>();
auto first_left = tensor(
    activation + ulong(row_block * BM) * INPUT_DIMS,
    dextents<int, 2>{int(BK), int(BM)},
    array<int, 2>{1, int(INPUT_DIMS)}
);
using right_type = tensor_ops::matmul2d<descriptor, execution_simdgroup>
    ::cooperative_tensor_right_input_t<half, half, float>;
auto accumulator = operation.get_destination_cooperative_tensor<
    tensor<device half, dextents<int, 2>, tensor_inline>, right_type, float
>();
for (ushort index = 0; index < accumulator.get_capacity(); ++index) {
    if (accumulator.is_valid_element(index)) accumulator[index] = 0.0f;
}

constexpr uint RIGHT_ELEMENTS = 16u;
uint lane = thread_index_in_simdgroup;
uint col_base = ((lane & 1u) << 2u) + (((lane >> 3u) & 1u) << 3u);
uint row_base = ((lane >> 1u) & 3u) + (((lane >> 4u) & 1u) << 2u);
bool layout_ok = right.get_capacity() == RIGHT_ELEMENTS;
#pragma clang loop unroll(disable)
for (ushort index = 0u; layout_ok && index < RIGHT_ELEMENTS; ++index) {
    if (!right.is_valid_element(index)) {
        layout_ok = false;
        break;
    }
    auto coordinate = right.get_multidimensional_index(index);
    uint e = index;
    uint col = col_base + (e & 3u) + ((e >> 3u) << 4u);
    uint row = row_base + (((e >> 2u) & 1u) << 3u);
    uint local = (row & 15u) * 16u + (col & 15u);
    uint source = (col & 7u) * 32u + ((row >> 1u) & 3u) * 8u
        + ((col >> 3u) & 1u) * 4u + (row & 1u) + ((row >> 3u) & 1u) * 2u;
    layout_ok = uint(coordinate[0]) == col && uint(coordinate[1]) == row
        && uint(mlxl3_perm_inv[local]) == source;
}

if (layout_ok) {
    uint tile_word_base =
        (column_block * (BN / 16u) + WEIGHT_TILE_OFFSET) * PACKED_U32;
    uint l0 = lane & 1u;
    uint l1 = (lane >> 1u) & 1u;
    uint l2 = (lane >> 2u) & 1u;
    uint l3 = (lane >> 3u) & 1u;
    uint l4 = (lane >> 4u) & 1u;
    uint q0 = (l0 << 4u) + l2 + (l4 << 1u);
    uint first0 = (q0 << 3u) + (l3 << 2u);
    // State offsets from the end of the four-state window: j=l1 for hr=0, j=l1+2 for hr=1.
    uint d0 = 3u - l1;
    uint d1 = 1u - l1;
#if MLXL3_K_HALF
    uint extra0 = d0 * K_BITS + ((d0 + 1u) >> 1u);
    uint extra1 = d1 * K_BITS + ((d1 + 1u) >> 1u);
    int end0 = int((first0 >> 1u) + 130u) * int(MLXL3_K_PAIR);
    int end_step = 16 * int(MLXL3_K_PAIR);
#else
    uint extra0 = d0 * K_BITS;
    uint extra1 = d1 * K_BITS;
    int end0 = int(first0 + 260u) * int(K_BITS);
    int end_step = 32 * int(K_BITS);
#endif
    // Every window's word indices/shifts depend only on the lane and its
    // position inside one 16x16 tile; precompute them once for all depths.
    uint window0[4], window1[4], shift0[4], shift1[4];
    {
        int end = end0;
#pragma unroll
        for (uint c = 0u; c < 4u; ++c) {
            int last_word = (end - 1) / 32;
            uint word1 = uint(last_word) % PACKED_U32;
            uint word0 = word1 == 0u ? PACKED_U32 - 1u : word1 - 1u;
            uint shift = uint((last_word + 1) * 32 - end);
            window0[c] = word0;
            window1[c] = word1;
            shift0[c] = shift + extra0;
            shift1[c] = shift + extra1;
            end += end_step;
        }
    }
    for (uint depth = 0u; depth < INPUT_DIMS; depth += BK) {
        const device uint* words = trellis
            + ulong(depth / 16u) * TILES_N * PACKED_U32
            + tile_word_base;
#pragma unroll
        for (uint c = 0u; c < 4u; ++c) {
            uint word0 = window0[c];
            uint word1 = window1[c];
            ulong merged =
                (ulong(words[word0]) << 32u) | ulong(words[word1]);
            right[ushort(c)] = half(mlxl3_decode_codeword(
                uint(merged >> shift0[c]) & 0xffffu, 0));
            right[ushort(c + 4u)] = half(mlxl3_decode_codeword(
                uint(merged >> shift1[c]) & 0xffffu, 0));
            merged = (ulong(words[PACKED_U32 + word0]) << 32u)
                | ulong(words[PACKED_U32 + word1]);
            right[ushort(c + 8u)] = half(mlxl3_decode_codeword(
                uint(merged >> shift0[c]) & 0xffffu, 0));
            right[ushort(c + 12u)] = half(mlxl3_decode_codeword(
                uint(merged >> shift1[c]) & 0xffffu, 0));
        }
        auto left = tensor(
            activation + ulong(row_block * BM) * INPUT_DIMS + depth,
            dextents<int, 2>{int(BK), int(BM)},
            array<int, 2>{1, int(INPUT_DIMS)}
        );
        operation.run(left, right, accumulator);
    }
}

for (ushort index = 0; index < accumulator.get_capacity(); ++index) {
    if (!accumulator.is_valid_element(index)) continue;
    auto coordinate = accumulator.get_multidimensional_index(index);
    uint output_row = row_block * BM + uint(coordinate[1]);
    uint output_column = column_block * BN + uint(coordinate[0]);
    yhat[ulong(output_row) * OUTPUT_DIMS + output_column] =
        layout_ok ? half(accumulator[index]) : half(NAN);
}
