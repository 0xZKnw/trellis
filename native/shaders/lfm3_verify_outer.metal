// Keep the sixteen intra-tile K positions independent until the T1
// reduction. A native K=16 product would prematurely sum those positions.
constexpr auto desc=tensor_ops::matmul2d_descriptor(16,32,16,false,false,false,
    tensor_ops::matmul2d_descriptor::mode::multiply_accumulate);
using Op=tensor_ops::matmul2d<desc,execution_simdgroup>;
Op op;
auto a=op.get_left_input_cooperative_tensor<half,half,float>();
auto b=op.get_right_input_cooperative_tensor<half,half,float>();
auto c=op.get_destination_cooperative_tensor<Op::cooperative_tensor_left_input_t<half,half,float>,
    Op::cooperative_tensor_right_input_t<half,half,float>,float>();
uint tile=threadgroup_position_in_grid.x*2, split=threadgroup_position_in_grid.z;
uint shard=simdgroup_index_in_threadgroup;
uint group=GROUPS==1?0u:tile_sub[tile];
uint span=(TILES_K+N_SPLITS-1)/N_SPLITS;
threadgroup float partials[8][512];
float sums[16]={};
for(ushort i=0;i<a.get_capacity();++i) if(a.is_valid_element(i))a[i]=0;
for(ushort i=0;i<b.get_capacity();++i) if(b.is_valid_element(i))b[i]=0;
for(uint side=0;side<2;++side){
    float quad[4][16];
    for(uint j=0;j<4;++j){
        for(uint component=0;component<2;++component){
            for(ushort i=0;i<c.get_capacity();++i)if(c.is_valid_element(i))c[i]=0;
            uint field=side*2+component;
#if MLXL3_QMV_LANE_ORDER
            uint index=j*4+field;
#else
            uint index=j*2+side*8+component;
#endif
            for(uint k=split*span+shard;k<min(uint(TILES_K),(split+1)*span);k+=8){
                for(ushort i=0;i<a.get_capacity();++i)if(a.is_valid_element(i)){
                    auto ij=a.get_multidimensional_index(i);
                    if(ij[0]==0 && uint(ij[1])<MLXL3_MATRIX_ROWS)
                        a[i]=xhat[(uint(ij[1])*GROUPS+group)*INPUT_DIMS+k*16+index];
                }
                for(ushort i=0;i<b.get_capacity();++i)if(b.is_valid_element(i)){
                    auto ij=b.get_multidimensional_index(i);
                    if(ij[1]==0){
                        uint col=uint(ij[0]);
                        uint word=((col%8)*4+j)*2+(col%16)/8;
                        constexpr uint words=8*K;
                        device const uint *p=trellis+(k*TILES_N+tile+col/16)*words;
                        uint end=(word*4+field+1)*K;
                        uint last=(end-1)/32;
                        ulong pair=(ulong(p[(last+words-1)%words])<<32)|ulong(p[last]);
                        b[i]=half(mlxl3_decode_codeword(uint(pair>>((last+1)*32-end))&65535,0));
                    }
                }
                op.run(a,b,c);
            }
            for(ushort i=0;i<c.get_capacity();++i)if(c.is_valid_element(i)){
                quad[j][i]=component==0?c[i]:quad[j][i]+c[i];
            }
        }
    }
    for(ushort i=0;i<c.get_capacity();++i)if(c.is_valid_element(i)){
        float s=(quad[0][i]+quad[1][i])+(quad[2][i]+quad[3][i]);
        sums[i]+=s;
    }
}
for(ushort i=0;i<c.get_capacity();++i)if(c.is_valid_element(i)){
    auto ij=c.get_multidimensional_index(i);
    partials[shard][uint(ij[1])*32+uint(ij[0])]=sums[i];
}
threadgroup_barrier(mem_flags::mem_threadgroup);
for(uint idx=thread_index_in_threadgroup;idx<MLXL3_MATRIX_ROWS*32;idx+=256){
    float sum=0;
    for(uint s=0;s<8;++s)sum+=partials[s][idx];
    yhat[((idx/32)*N_SPLITS+split)*TILES_N*16+tile*16+idx%32]=sum;
}
