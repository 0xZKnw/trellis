// One 16x32 TensorOps tile per SIMD group. The packed depth stride is
// shared by every projection; only the input scale changes between groups.
constexpr auto desc = tensor_ops::matmul2d_descriptor(
    16, 32, 16, false, false, false,
    tensor_ops::matmul2d_descriptor::mode::multiply_accumulate);
using Op = tensor_ops::matmul2d<desc, execution_simdgroup>;
Op op;
auto rhs = op.get_right_input_cooperative_tensor<half, half, float>();
auto acc = op.get_destination_cooperative_tensor<
    tensor<device half, dextents<int, 2>, tensor_inline>,
    Op::cooperative_tensor_right_input_t<half, half, float>, float>();
for (ushort i = 0; i < acc.get_capacity(); ++i)
    if (acc.is_valid_element(i)) acc[i] = 0.0f;

uint block = threadgroup_position_in_grid.x;
uint group = uint(block >= END0) + uint(block >= END1);
auto activation = const_cast<device half*>(xhat) + group * INPUT_DIMS;
// Coordinates are invariant along K. Hoist the permutation and both
// addresses out of the inner loop; neither load crosses a 16x16 tile.
uint prev[16], curr[16], shift[16];
if (rhs.get_capacity() <= 16) {
    for (ushort i = 0; i < rhs.get_capacity(); ++i) {
        if (!rhs.is_valid_element(i)) continue;
        auto ij = rhs.get_multidimensional_index(i);
        uint col = uint(ij[0]);
        uint src = mlxl3_perm_inv[uint(ij[1]) * 16 + (col & 15)];
        uint index = src / 4;
        prev[i] = (col / 16) * 64 + ((index + 63) & 63);
        curr[i] = (col / 16) * 64 + index;
        shift[i] = (3 - (src & 3)) * 8;
    }
}
for (uint depth = 0; depth < INPUT_DIMS; depth += 16) {
    auto tile = trellis + (depth / 16 * (OUTPUT_DIMS / 16) + block * 2) * 64;
    for (ushort i = 0; i < rhs.get_capacity(); ++i) {
        if (!rhs.is_valid_element(i)) continue;
        uint a, b, s;
        if (rhs.get_capacity() <= 16) {
            a = prev[i];
            b = curr[i];
            s = shift[i];
        } else {
            auto ij = rhs.get_multidimensional_index(i);
            uint col = uint(ij[0]);
            uint src = mlxl3_perm_inv[uint(ij[1]) * 16 + (col & 15)];
            a = (col / 16) * 64 + ((src / 4 + 63) & 63);
            b = (col / 16) * 64 + src / 4;
            s = (3 - (src & 3)) * 8;
        }
        uint code = uint(((ulong(tile[a]) << 32) | tile[b]) >> s);
        rhs[i] = half(mlxl3_decode_codeword(code & 65535, 0));
    }
    auto lhs = tensor(activation + depth, dextents<int, 2>{16, 16},
                      array<int, 2>{1, int(GROUPS * INPUT_DIMS)});
    op.run(lhs, rhs, acc);
}
for (ushort i = 0; i < acc.get_capacity(); ++i) {
    if (!acc.is_valid_element(i)) continue;
    auto ij = acc.get_multidimensional_index(i);
    yhat[uint(ij[1]) * OUTPUT_DIMS + block * 32 + uint(ij[0])] = half(acc[i]);
}
