// Small-M QMM specialization of `_qmm_tensor_kernel.metal` for the fixed TensorOps geometry
// BM=16, BN=32, BK=16 with SK simdgroups splitting the K tiles inside one threadgroup.
// Each simdgroup uses the same static cooperative right layout, window extraction and
// `mlxl3_decode_codeword` as `_qmm_tensor_small_kernel.metal`; partial FP32 accumulators are
// reduced in fixed simdgroup order 0..SK-1 (deterministic, independent of the row count).
// The K split changes the FP32 reduction order relative to the stock single-simdgroup kernel,
// so outputs match within tolerance (not bit for bit).
#ifndef MLXL3_K_HALF
#define MLXL3_K_HALF 0
#endif
#ifndef MLXL3_K_PAIR
#define MLXL3_K_PAIR 1
#endif
#ifndef MLXL3_SMALL_SK
#define MLXL3_SMALL_SK 8u
#endif
#if BM != 16u || BN != 32u || BK != 16u
#error "_qmm_tensor_splitk_kernel.metal requires BM=16, BN=32, BK=16"
#endif
constexpr uint SK = MLXL3_SMALL_SK;

uint column_block = threadgroup_position_in_grid.x;
uint row_block = threadgroup_position_in_grid.y;
uint sg = simdgroup_index_in_threadgroup;
uint lane = thread_index_in_simdgroup;
uint tid = thread_index_in_threadgroup;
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
using right_type = tensor_ops::matmul2d<descriptor, execution_simdgroup>
    ::cooperative_tensor_right_input_t<half, half, float>;
auto accumulator = operation.get_destination_cooperative_tensor<
    tensor<device half, dextents<int, 2>, tensor_inline>, right_type, float
>();
for (ushort index = 0; index < accumulator.get_capacity(); ++index) {
    if (accumulator.is_valid_element(index)) accumulator[index] = 0.0f;
}

constexpr uint RIGHT_ELEMENTS = 16u;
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

// Fail closed: all threads must agree before reading partials in the reduction.
constexpr uint THREADS = 32u * SK;
threadgroup uint layout_flags[THREADS];
threadgroup uint layout_all_ok;
layout_flags[tid] = layout_ok ? 1u : 0u;
threadgroup_barrier(mem_flags::mem_threadgroup);
if (tid == 0u) {
    uint ok = 1u;
    for (uint i = 0u; i < THREADS; ++i) ok &= layout_flags[i];
    layout_all_ok = ok;
}
threadgroup_barrier(mem_flags::mem_threadgroup);
bool tile_layout_ok = layout_all_ok != 0u;

if (tile_layout_ok) {
    uint tile_word_base =
        (column_block * (BN / 16u) + WEIGHT_TILE_OFFSET) * PACKED_U32;
    uint l0 = lane & 1u;
    uint l1 = (lane >> 1u) & 1u;
    uint l2 = (lane >> 2u) & 1u;
    uint l3 = (lane >> 3u) & 1u;
    uint l4 = (lane >> 4u) & 1u;
    uint q0 = (l0 << 4u) + l2 + (l4 << 1u);
    uint first0 = (q0 << 3u) + (l3 << 2u);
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
    const uint tile_count = INPUT_DIMS / 16u;
    for (uint tile_k = sg; tile_k < tile_count; tile_k += SK) {
        const device uint* words = trellis
            + ulong(tile_k) * TILES_N * PACKED_U32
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
            activation + ulong(row_block * BM) * INPUT_DIMS + tile_k * 16u,
            dextents<int, 2>{int(BK), int(BM)},
            array<int, 2>{1, int(INPUT_DIMS)}
        );
        operation.run(left, right, accumulator);
    }
}

// Fixed-order reduction across the K splits in threadgroup memory.
threadgroup float partials[SK][BM * BN];
if (tile_layout_ok) {
    for (ushort index = 0; index < accumulator.get_capacity(); ++index) {
        if (!accumulator.is_valid_element(index)) continue;
        auto coordinate = accumulator.get_multidimensional_index(index);
        uint local_row = uint(coordinate[1]);
        uint local_col = uint(coordinate[0]);
        partials[sg][local_row * BN + local_col] = accumulator[index];
    }
}
threadgroup_barrier(mem_flags::mem_threadgroup);
for (uint index = tid; index < BM * BN; index += THREADS) {
    float sum = 0.0f;
    if (tile_layout_ok) {
#pragma unroll
        for (uint s = 0u; s < SK; ++s) sum += partials[s][index];
    }
    uint local_row = index / BN;
    uint local_col = index % BN;
    uint output_row = row_block * BM + local_row;
    uint output_column = column_block * BN + local_col;
    yhat[ulong(output_row) * OUTPUT_DIMS + output_column] =
        tile_layout_ok ? half(sum) : half(NAN);
}
