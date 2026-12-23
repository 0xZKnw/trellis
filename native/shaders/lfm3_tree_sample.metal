// The compacted input contains every log probability at or above the
// threshold. Negative-only penalties cannot promote an omitted token.
uint row=threadgroup_position_in_grid.x, tid=thread_index_in_threadgroup;
device const uint *src=compact+row*4100;
device uint *dst=choices+4*row;
const uint count=src[0], k=params[0], mask=paths[row]&~1u;
float temperature=as_type<float>(params[1]), rep=as_type<float>(params[2]);
float presence=as_type<float>(params[3]), frequency=as_type<float>(params[4]);
float minp=as_type<float>(params[5]), topp=as_type<float>(params[6]);
if(tid==0){dst[0]=0xffffffffu;dst[1]=0;dst[2]=0;dst[3]=0;}
if(count<k || count>512 || params[9]>16 || src[2] || !isfinite(as_type<float>(src[1])))return;
threadgroup float values[512], best[257];
threadgroup uint ids[512], top[257];
uint id=0xffffffffu;
float value=-INFINITY;
if(tid<count){
    id=src[4+2*tid];
    value=as_type<float>(src[5+2*tid]);
    uint hits=0, remaining=mask;
    while(remaining){
        uint j=ctz(remaining);
        hits+=uint(tokens[j]==id);
        remaining&=remaining-1;
    }
    if(rep!=1.0f){
        for(uint i=0;i<hits;++i)value*=rep;
        for(uint i=0;i<20-popcount(mask);++i)if(history[i]==id)value*=rep;
    }
    if(presence!=0 || frequency!=0){
        // The sorted table covers the history at the start of the pair.
        // Count the first cycle's outputs even if the second path pushes
        // them out of the sliding repetition window.
        for(uint i=0;i<params[9];++i)hits+=uint(history[i]==id);
        uint lo=0, hi=(history_shape[0]-20)/2;
        while(lo<hi){
            uint mid=(lo+hi)/2;
            if(history[20+2*mid]<id)lo=mid+1;else hi=mid;
        }
        if(20+lo*2<uint(history_shape[0]) && history[20+lo*2]==id)hits+=history[21+lo*2];
        volatile float scaled=frequency*float(hits);
        if(hits)value-=presence+scaled;
    }
}
values[tid]=value;
ids[tid]=id;
threadgroup_barrier(mem_flags::mem_threadgroup);
if(tid<count){
    uint rank=0;
    for(uint i=0;i<count;++i)
        rank+=uint(values[i]>value || (values[i]==value && ids[i]<id));
    if(rank<=k){best[rank]=value;top[rank]=id;}
}
threadgroup_barrier(mem_flags::mem_threadgroup);
if(tid!=0)return;
if(!isfinite(best[k-1]) || best[k-1]<as_type<float>(src[1]))return;
bool tied=count>k && best[k-1]==best[k];
if(tied && temperature==0.0f)return;
ulong random=ulong(params[7])|(ulong(params[8])<<32);
uint chosen=top[0];
if(temperature!=0.0f){
    // Keep an exclusion interval around each comparison with FP64.
    // The full row remains available when a threshold is too close.
    const float slack=0.000244140625f;
    float total=0,peak=best[0];
    uint kept=0;
    for(uint i=0;i<k;++i){
        float w=metal::precise::exp((best[i]-peak)/temperature);
        if(!isfinite(w))return;
        if(minp>0 && abs(w-minp)<slack && best[i]!=peak)return;
        if(w<minp)break;
        values[kept++]=w;
        total+=w;
    }
    if(!kept || !isfinite(total))return;
    if(topp<1.0f){
        float cut=topp*total, mass=0;
        for(uint i=0;i<kept;++i){
            mass+=values[i];
            if(abs(mass-cut)<slack*total)return;
            if(mass>cut){kept=i+1;total=mass;break;}
        }
    }
    // Rust may retain any subset tied across the k-th boundary. Their
    // weights are equal; filtering fixes how many survive. For a strict
    // token the left CDF endpoint can shift by at most their total mass.
    float uncertain=0.0f;
    bool uncertain_ids=tied && kept && best[kept-1]==best[k-1];
    if(tied){
        while(kept && best[kept-1]==best[k-1])uncertain+=values[--kept];
        if(!kept)return;
    }
    // Canonical token order, matching Distribution::canonical().
    for(uint i=1;i<kept;++i){
        uint token=top[i], j=i;
        float w=values[i];
        while(j && top[j-1]>token){
            top[j]=top[j-1];values[j]=values[j-1];--j;
        }
        top[j]=token;values[j]=w;
    }
    for(uint step=0;step<=popcount(mask);++step){
        random^=random<<13;
        random^=random>>7;
        random^=random<<17;
    }
    float sample=float(uint(random>>32))*0x1p-32f*total;
    if(uncertain_ids){
        float left=0.0f;
        chosen=0xffffffffu;
        for(uint i=0;i<kept;++i){
            float right=left+values[i];
            if(sample>left+uncertain+slack*total && sample<right-slack*total){
                chosen=top[i];break;
            }
            left=right;
        }
        if(chosen==0xffffffffu)return;
    }else{
        chosen=top[kept-1];
        for(uint i=0;i+1<kept;++i){
            if(abs(sample-values[i])<slack*total)return;
            if(sample<values[i]){chosen=top[i];break;}
            sample-=values[i];
        }
    }
}
uint next=0;
for(uint j=row+1;j<uint(tokens_shape[0]);++j)
    if(parents[j]==row && tokens[j]==chosen)next=j;
dst[0]=chosen;dst[1]=next;dst[2]=uint(random);dst[3]=uint(random>>32);
