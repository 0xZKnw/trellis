// One group per verification row. Choose the most selective of six
// cutoffs with a small estimated omitted mass. This is a work estimate:
// only the subsequent interval check can authorize a sparse result.
uint tid=thread_index_in_threadgroup, row=threadgroup_position_in_grid.x;
uint lane=thread_index_in_simdgroup, sg=simdgroup_index_in_threadgroup;
threadgroup float work[8];
float peak=-INFINITY;
for(uint t=tid;t<2000;t+=256)peak=max(peak,partial[row*2000+t]);
peak=simd_max(peak);
if(!lane)work[sg]=peak;
threadgroup_barrier(mem_flags::mem_threadgroup);
peak=simd_max(lane<8?work[lane]:-INFINITY);
threadgroup_barrier(mem_flags::mem_threadgroup);
#if SAMPLED
float lower=0;
for(uint t=tid;t<2000;t+=256)
    lower+=precise::exp(partial[row*2000+t]-peak);
float bins[6]={};
for(uint j=tid;j<128000;j+=256){
    float delta=peak-float(half(upper[row*128000+j]));
    if(delta>8.0f){
        // Put exact boundary values in the shallower bin.
        uint bin=uint(min(5.0f,ceil((delta-8.0f)*0.5f)-1.0f));
        bins[bin]+=precise::exp(-delta);
    }
}
threadgroup float totals[7][8];
lower=simd_sum(lower);
if(!lane)totals[6][sg]=lower;
for(uint i=0;i<6;++i){
    float sum=simd_sum(bins[i]);
    if(!lane)totals[i][sg]=sum;
}
threadgroup_barrier(mem_flags::mem_threadgroup);
if(!tid){
    float budget=0,tail=0,limit=-INFINITY;
    for(uint s=0;s<8;++s)budget+=totals[6][s];
    budget*=0.001953125f;
    for(int i=5;i>=0;--i){
        for(uint s=0;s<8;++s)tail+=totals[i][s];
        if(tail<=budget)limit=peak-(8.0f+2.0f*float(i));
    }
    limits[row]=isfinite(peak)?limit:-INFINITY;
}
#else
if(!tid)limits[row]=peak;
#endif
