// Match the single-query MLX vector attention reduction. Each branch's logical sequence
// is packed by skipping siblings *before* assigning the stripes.
uint g=simdgroup_index_in_threadgroup, lane=thread_index_in_simdgroup;
uint h=threadgroup_position_in_grid.x, row=threadgroup_position_in_grid.y;
#ifdef PF_GROUPS
// Disjoint, whole 16 KiB stripes of the following EXL3 output projection.
// A separate sink keeps the reads observable without touching attention.
if(h>=16u){
    uint stripe=row*PF_GROUPS+(h-16u);
    uint i=stripe*1024u+g*32u+lane;
    uint4 w=reinterpret_cast<device const uint4*>(weights)[i];
    uint fingerprint=simd_sum(w.x^w.y^w.z^w.w);
    if(lane==0u) sink[stripe*32u+g]=fingerprint;
    return;
}
#endif
uint rows=q_shape[2], total=keys_shape[2], prefix=total-rows-PRIOR;
uint mask=paths[row], end=prefix+popcount(mask);
uint start=end-min(end,uint(WINDOW));
uint origin=(h*rows+row)*128;
float4 query=float4(*reinterpret_cast<device const half4*>(q+origin+4*lane))*0.08838834764831845f;
bool split=end-start>=4096;
uint bands=split?64:32;
threadgroup float2 stats[64];
threadgroup float scratch[1024];
float4 sums[2]={};
for(uint band=g;band<bands;band+=32){
float peak=-FLT_MAX, denom=0;
float4 sum=0;
for(uint t=start+band;t<end;t+=bands){
    uint slot=t;
    if(t>=prefix){
        uint visible=mask;
        for(uint i=prefix;i<t;++i) visible&=visible-1;
        slot=prefix+ctz(visible);
    }
    uint index=((h/4)*total+slot)*128+4*lane;
    float4 key=float4(*reinterpret_cast<device const half4*>(keys+index));
    float4 value=float4(*reinterpret_cast<device const half4*>(vals+index));
    float dotp=0;
    for(uint i=0;i<4;++i) dotp+=query[i]*key[i];
    float score=simd_sum(dotp);
    float m=max(score,peak), a=fast::exp(peak-m), b=fast::exp(score-m);
    denom=denom*a+b;
    sum=sum*a+b*value;
    peak=m;
}
if(!lane) stats[band]=float2(peak,denom);
// The MLX two-pass kernel stores the numerators in an F16 temporary.
sums[band/32]=split?float4(half4(sum)):sum;
}
threadgroup_barrier(mem_flags::mem_threadgroup);
float2 part=stats[lane];
float peak=simd_max(split?max(part.x,stats[lane+32].x):part.x);
float factor=fast::exp(part.x-peak);
float denom=part.y*factor;
float4 sum=sums[0];
if(split){
    denom+=stats[lane+32].y*fast::exp(stats[lane+32].x-peak);
    sum*=fast::exp(stats[g].x-peak);
    sum+=sums[1]*fast::exp(stats[g+32].x-peak);
    factor=1.0f;
}
float z=simd_sum(denom);
for(uint d=0;d<4;++d){
    scratch[lane*32+g]=sum[d];
    threadgroup_barrier(mem_flags::mem_threadgroup);
    float v=simd_sum(scratch[g*32+lane]*factor);
    if(!lane) out[origin+4*g+d]=half(z==0?v:v/z);
    threadgroup_barrier(mem_flags::mem_threadgroup);
}
