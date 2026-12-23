// MLX 0.32.2, base M5. Sum in F32 and allow slack for both this
// reduction and the online rescaling in MLX logsumexp_looped.
// The sentinel marks an ambiguous row: top_rows rejects a nonfinite
// threshold. The emitter retains a lazy full projection for that case.
uint tid=thread_index_in_threadgroup, row=threadgroup_position_in_grid.x;
uint base=row*128000u;
threadgroup float2 parts[32];
threadgroup uint counts[32];
uint skipped=0;
float peak=-INFINITY, missing=-INFINITY;
for(uint j=tid;j<128000;j+=1024){
    float v=float(y[base+j]);
    peak=max(peak,v);
    if(!isfinite(v)){++skipped;missing=max(missing,float(half(upper[base+j])));}
}
peak=simd_max(peak);
missing=simd_max(missing);
skipped=simd_sum(skipped);
if(!thread_index_in_simdgroup){
    parts[simdgroup_index_in_threadgroup]=float2(peak,missing);
    counts[simdgroup_index_in_threadgroup]=skipped;
}
threadgroup_barrier(mem_flags::mem_threadgroup);
skipped=simd_sum(counts[thread_index_in_simdgroup]);
float2 local=parts[thread_index_in_simdgroup];
peak=simd_max(local.x);
missing=simd_max(local.y);
threadgroup_barrier(mem_flags::mem_threadgroup);
float lo=0.0f,tail=0.0f;
for(uint j=tid;j<128000;j+=1024){
    float v=float(y[base+j]);
    if(isfinite(v))lo+=precise::exp(v-peak);
    else tail+=precise::exp(float(half(upper[base+j]))-peak);
}
lo=simd_sum(lo);
tail=simd_sum(tail);
if(!thread_index_in_simdgroup)parts[simdgroup_index_in_threadgroup]=float2(lo,tail);
threadgroup_barrier(mem_flags::mem_threadgroup);
local=parts[thread_index_in_simdgroup];
lo=simd_sum(local.x);
tail=simd_sum(local.y);
float floor=peak+precise::log(lo)-0.00048828125f;
float ceil=peak+precise::log(lo+tail)+0.00048828125f;
half norm=half(ceil);
bool valid=skipped>512 && isfinite(norm) && half(floor)==norm && peak>missing && abs(peak)<512.0f;
#if SHARED_HEAD
// Cover the entire supported top-k, including F16 ties introduced by
// subtraction. A penalty can still move a lower candidate into the set;
// all skipped entries then hit the compaction threshold and force a retry.
uint above=0;
half ceiling=half(missing)-norm;
for(uint j=tid;j<128000;j+=1024)
    above+=uint(y[base+j]-norm>ceiling);
above=simd_sum(above);
if(!thread_index_in_simdgroup)counts[simdgroup_index_in_threadgroup]=above;
threadgroup_barrier(mem_flags::mem_threadgroup);
valid=valid && simd_sum(counts[thread_index_in_simdgroup])>=256;
#endif
// Assign every omitted row the same upper bound. If that reaches the
// top-k threshold, compaction overflows or the tie forces a fallback.
for(uint j=tid;j<128000;j+=1024){
    half v=y[base+j];
    probs[base+j]=valid?(isfinite(v)?v:half(missing))-norm:half(-INFINITY);
}
