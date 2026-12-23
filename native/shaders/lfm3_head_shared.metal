// One SIMD group per vocabulary entry. All active rows use the same
// weight load. Match forward_dense_rows_shared's order within each lane
// and its reduction tree; never use a low-precision dot product here.
uint col=threadgroup_position_in_grid.x*4+simdgroup_index_in_threadgroup;
uint lane=thread_index_in_simdgroup;
bool need[BATCH];
float acc[BATCH]={};
bool active=false;
for(uint r=0;r<BATCH;++r){
    uint idx=r*128000+col;
#if COMPLETE
    // first = exact candidates, control = sparse probabilities.
    bool skip=isfinite(control[r*128000]);
    need[r]=!skip && !isfinite(first[idx]);
    if(!lane && !need[r])out[idx]=skip?half(0):first[idx];
#else
    // first = upper bounds, control = per-row thresholds.
    need[r]=!isfinite(first[idx]) || first[idx]>=control[r];
#if !UNION_HEAD
    if(!lane && !need[r])out[idx]=half(-INFINITY);
#endif
#endif
    active=active || need[r];
}
#if UNION_HEAD
// Once a column is loaded, use it for all rows, including those
// whose normalizer might need completion. No second load for them.
for(uint r=0;r<BATCH;++r){
    need[r]=active;
    if(!lane && !active)out[r*128000+col]=half(-INFINITY);
}
#endif
if(!active)return;
for(uint k=lane*4;k<2048;k+=128){
    float4 w=float4(*reinterpret_cast<device const half4*>(weight+col*2048+k));
    for(uint r=0;r<BATCH;++r){
        if(!need[r])continue;
        float4 v=float4(*reinterpret_cast<device const half4*>(x+r*2048+k));
        for(uint j=0;j<4;++j)acc[r]+=w[j]*v[j];
    }
}
for(ushort offset=16;offset>=1;offset>>=1)
    for(uint r=0;r<BATCH;++r)acc[r]+=simd_shuffle_down(acc[r],offset);
if(!lane){
    for(uint r=0;r<BATCH;++r)
        if(need[r])out[r*128000+col]=half(acc[r]);
}
