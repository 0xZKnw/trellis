// The two sets of eight SIMD groups handle disjoint columns; every
// decoded weight feeds all query rows, keeping the T1 reduction order.
constexpr uint queries=MLXL3_MATRIX_ROWS;
static_assert(queries==4 || queries==8 || queries==16);
uint lane=thread_index_in_simdgroup, sg=simdgroup_index_in_threadgroup;
uint tile=threadgroup_position_in_grid.x, split=threadgroup_position_in_grid.z;
#ifdef DF22_BANK
static_assert(queries==4 && GROUPS==1 && K>=4 && K<=6);
uint colbank=tile%2, shard=sg, word=lane*2+colbank;
tile/=2;
#else
uint colbank=sg/8, shard=sg%8, word=lane*2+colbank;
#endif
#ifdef PAIR_K
    static_assert(TILES_N==960 && TILES_K==128 && N_SPLITS==1 && PAIR_K>=4 && PAIR_K<=6);
    uint group=tile/480u;
    uint rate=group==0 ? K : PAIR_K;
    device const uint* source=group==0 ? trellis : second;
    uint stride=480u, local_tile=tile%480u;
#else
    uint group=GROUPS==1 ? 0u : tile_sub[tile];
    #if K != 8
        constexpr uint rate=K, stride=TILES_N;
        device const uint* source=trellis;
        uint local_tile=tile;
    #endif
#endif
uint span=(TILES_K+N_SPLITS-1)/N_SPLITS;
float4 acc[queries]={};
#if K != 8
    static_assert(K >= 4 && K <= 6);
    uint words = rate * 8;
    uint end = (word + 1u) * (4u * rate);
    uint last = (end - 1u) / 32u;
    #ifdef PAIR_K
        uint prev = last==0 ? words-1u : last-1u;
    #else
        uint prev = (last + words - 1u) % words;
    #endif
    uint shift = (last + 1u) * 32u - end;
#endif
for(uint k=split*span+shard;k<min(uint(TILES_K),(split+1)*span);k+=8){
#if K == 8
    device const uint* packed=trellis+(k*TILES_N+tile)*64;
    uint hi=packed[(word+63)%64], lo=packed[word];
    float4 w=float4(mlxl3_decode_codeword(((hi<<8)|(lo>>24))&65535,0),
                    mlxl3_decode_codeword((lo>>16)&65535,0),
                    mlxl3_decode_codeword((lo>>8)&65535,0),
                    mlxl3_decode_codeword(lo&65535,0));
#else
    device const uint* packed=source+(k*stride+local_tile)*words;
#ifdef DF22_BANK
    // Bits [0,31] of the aligned window suffice except for the first
    // K6 codeword. Two shifts avoid shifting a uint by 32 at shift=0.
    uint hi=packed[prev], lo=packed[last];
    uint window=(lo>>shift)|((hi<<(31u-shift))<<1u);
    uint first=window>>(3u*K);
    #if K == 6
        first|=(hi>>shift)<<(32u-3u*K);
    #endif
    float4 w=float4(mlxl3_decode_codeword(first&65535,0),
                    mlxl3_decode_codeword((window>>(2*K))&65535,0),
                    mlxl3_decode_codeword((window>>K)&65535,0),
                    mlxl3_decode_codeword(window&65535,0));
#else
    ulong window = ((ulong(packed[prev]) << 32) | packed[last]) >> shift;
    float4 w=float4(mlxl3_decode_codeword(uint(window>>(3*rate))&65535,0),
                    mlxl3_decode_codeword(uint(window>>(2*rate))&65535,0),
                    mlxl3_decode_codeword(uint(window>>rate)&65535,0),
                    mlxl3_decode_codeword(uint(window)&65535,0));
#endif
#endif
    for(uint r=0;r<queries;++r){
        device const half* x=xhat+(r*GROUPS+group)*INPUT_DIMS+k*16;
        uint j=lane%4;
#if MLXL3_QMV_LANE_ORDER
        half4 v=*reinterpret_cast<device const half4*>(x+j*4);
#else
        half4 v=half4(x[j*2],x[j*2+1],x[j*2+8],x[j*2+9]);
#endif
        acc[r]=fma(float4(v),w,acc[r]);
    }
}
#ifdef DF22_BANK
constexpr uint columns=8;
uint base=colbank*8;
#else
constexpr uint columns=16;
uint base=0;
#endif
threadgroup float partials[8][queries*columns];
for(uint r=0;r<queries;++r){
    float4 a=acc[r];
    float value=quad_sum(a.x+a.y)+quad_sum(a.z+a.w);
    if(lane%4==0) partials[shard][r*columns+colbank*8-base+lane/4]=value;
}
threadgroup_barrier(mem_flags::mem_threadgroup);
uint idx=thread_index_in_threadgroup;
if(idx<queries*columns){
    float sum=0;
    for(uint s=0;s<8;++s) sum+=partials[s][idx];
    yhat[((idx/columns)*N_SPLITS+split)*(TILES_N*16)+tile*16+base+idx%columns]=sum;
}
