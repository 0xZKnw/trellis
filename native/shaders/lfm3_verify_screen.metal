// Same int8 dot products, norm inflation and tile maxima as CertifiedHead.
// Stream the four input rows through a single read of each weight vector.
uint lane = thread_index_in_simdgroup;
uint sg = simdgroup_index_in_threadgroup;
uint tg = threadgroup_position_in_grid.x;
float norm[BATCH], lower[BATCH];
for (uint b=0; b<BATCH; ++b) {
    float squares=0;
    for (uint it=0; it<4; ++it)
        for (uint j=0; j<16; ++j) {
            float value=float(x[b*2048 + it*512 + lane*16 + j]);
            squares=fma(value,value,squares);
        }
    norm[b]=metal::precise::sqrt(simd_sum(squares))*1.0009765625f;
    lower[b]=-INFINITY;
}
for (uint r=0; r<8; ++r) {
    uint row=tg*64+sg*8+r;
    float acc[BATCH]={};
    for (uint it=0; it<4; ++it) {
        uint4 w=reinterpret_cast<device const uint4*>(q)[row*128+it*32+lane];
        for (uint c=0; c<4; ++c) {
            float4 f=float4(as_type<char4>(w[c]));
            for (uint b=0; b<BATCH; ++b) {
                uint start=b*2048+it*512+lane*16+c*4;
                for (uint j=0; j<4; ++j)
                    acc[b]=fma(f[j],float(x[start+j]),acc[b]);
            }
        }
    }
    for (uint b=0; b<BATCH; ++b) {
        float score=simd_sum(acc[b])*scale[row], error=norm[b]*bound[row];
        if (!lane) upper[b*128000+row]=score+error;
        lower[b]=max(lower[b],score-error);
    }
}
threadgroup float maxima[BATCH][8];
if (!lane)
    for (uint b=0; b<BATCH; ++b) maxima[b][sg]=lower[b];
threadgroup_barrier(mem_flags::mem_threadgroup);
if (thread_index_in_threadgroup==0) {
    for (uint b=0; b<BATCH; ++b) {
        float value=maxima[b][0];
        for (uint s=1; s<8; ++s) value=max(value,maxima[b][s]);
        partial[b*2000+tg]=value;
        if (!tg) norms[b]=norm[b];
    }
}
