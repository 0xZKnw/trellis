// Independent copies of _qmv_inner's accumulation, sharing the
// decoded weight. The 128-thread reduction order is part of T1.
uint tid=thread_index_in_threadgroup, lane=thread_index_in_simdgroup;
uint sg=simdgroup_index_in_threadgroup, n=threadgroup_position_in_grid.x;
uint t=mlxl3_perm_inv[((tid&15u)<<4)|(n&15u)];
uint end=(t+1u)*7u, last=(end-1u)>>5;
uint prev=last==0u ? 55u : last-1u;
uint shift=(last+1u)*32u-end;
static_assert(QUERIES==4 || QUERIES==8 || QUERIES==16);
float acc[QUERIES]={};
for(uint i=tid;i<2048u;i+=128u) {
    uint base=((i>>4)*TILES_N+(n>>4))*56u;
    ulong bits=(ulong(words[base+prev])<<32)|words[base+last];
    float w=mlxl3_decode_codeword(uint(bits>>shift)&65535u,0);
    for(uint r=0;r<QUERIES;++r)
        acc[r]=fma(float(xhat[r*2048u+i]),w,acc[r]);
}
threadgroup float partial[QUERIES][4];
for(uint r=0;r<QUERIES;++r) {
    float s=simd_sum(acc[r]);
    if(lane==0) partial[r][sg]=s;
}
threadgroup_barrier(mem_flags::mem_threadgroup);
for(uint r=0;r<QUERIES;++r) {
    float total=tid<4 ? partial[r][tid] : 0.0f;
    total=simd_sum(total);
    if(tid==0) yhat[r*TILES_N*16u+n]=total;
}
