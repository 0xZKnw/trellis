// Integer screen weights are exact half values. Keep the accumulator in
// float through the last tile, including the scale multiplication.
constexpr auto desc=tensor_ops::matmul2d_descriptor(
    BM,32,32,false,false,false,
    tensor_ops::matmul2d_descriptor::mode::multiply_accumulate);
using Op=tensor_ops::matmul2d<desc,execution_simdgroup>;
Op op;
auto rhs=op.get_right_input_cooperative_tensor<half,half,float>();
auto sums=op.get_destination_cooperative_tensor<
    tensor<device half,dextents<int,2>,tensor_inline>,
    Op::cooperative_tensor_right_input_t<half,half,float>,float>();
for(ushort i=0;i<sums.get_capacity();++i)
    if(sums.is_valid_element(i)) sums[i]=0.0f;
uint base=threadgroup_position_in_grid.x*32;
auto weights=reinterpret_cast<device const char*>(q);
for(uint d=0;d<2048;d+=32){
    for(ushort i=0;i<rhs.get_capacity();++i){
        if(!rhs.is_valid_element(i)) continue;
        auto ij=rhs.get_multidimensional_index(i);
        rhs[i]=half(weights[(base+uint(ij[0]))*2048+d+uint(ij[1])]);
    }
    auto lhs=tensor(const_cast<device half*>(x)+d,dextents<int,2>{32,int(BM)},
                    array<int,2>{1,2048});
    op.run(lhs,rhs,sums);
}
for(ushort i=0;i<sums.get_capacity();++i){
    if(!sums.is_valid_element(i)) continue;
    auto ij=sums.get_multidimensional_index(i);
    uint row=uint(ij[1]), col=base+uint(ij[0]);
    if(row<BATCH) scores[row*128000+col]=sums[i]*scale[col];
}
