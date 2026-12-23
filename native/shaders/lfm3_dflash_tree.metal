// One SIMD group: lanes 0..15 own the corresponding child rank of
// each expanded parent. Each step adds one new parent to the frontier.
uint lane = thread_index_in_simdgroup;
float frontier[16];
#if COST_RANK
// Keep path log-probabilities separate from the scheduling heuristic.
// Each group starts with its anchor and can admit three more nodes.
float continuation[16];
uint owner[16]={}, used[16]={};
used[0]=1;
constexpr float verify_ms=20.15f, block_ms=25.85f;
#endif
uint depth[16];
uint parents[16];
uint parent_depth = 0, parent_rank = 0;
float reach = 0.0f;
#if TREE_BUDGET
float path_logp = 0.0f;
#endif
for (uint step = 0; step < NODES; ++step) {
    depth[step] = parent_depth;
    float s = -INFINITY;
    if (lane < 16 && parent_depth < NODES) {
        s = float(unary[16 * parent_depth + lane])
          + edges[(16 * parent_depth + parent_rank) * 16 + lane];
    }
    float peak = simd_max(s);
    float z = simd_sum(exp(s - peak));
    frontier[step] = lane < 16 && parent_depth < NODES
        ? reach + mass[parent_depth] + (s - peak) - log(z)
        : -INFINITY;
#if COST_RANK
    // The next lattice row is conditional on this candidate's rank.
    // Estimate the probability of extending the path by one more token.
    continuation[step]=0.0f;
    uint d=parent_depth+1;
    if(lane<16 && d<NODES && step+1<NODES){
        float hi=-INFINITY,total=0.0f;
        for(uint j=0;j<16;++j){
            float v=float(unary[d*16+j])+edges[(d*16+lane)*16+j];
            float next=max(hi,v);
            total=total*exp(hi-next)+exp(v-next);
            hi=next;
        }
        if(isfinite(total) && total>0)
            continuation[step]=min(1.0f,exp(mass[d])/total);
    }
    float priority=-INFINITY;
    uint best=0;
    for(uint p=0;p<=step;++p){
        uint occupied=used[owner[p]];
        bool opens=occupied==4;
        bool spare=opens || occupied<3;
        float extra=(spare && step+1<NODES)?continuation[p]:0.0f;
        float cost=opens?block_ms+verify_ms:block_ms;
        float score=frontier[p]+log((1.0f+extra)*block_ms/cost);
        if(score>priority){priority=score;best=p;}
    }
    float winning_score=simd_max(priority);
    uint winner=simd_min(priority==winning_score ? best*16+lane : 0xffffffffu);
    reach=simd_shuffle(frontier[best],ushort(winner%16));
#elif ROOT_THREE
    // A deeper edge relies on every preceding prediction. Discount
    // its scheduling priority, never the reach of the selected path.
    static_assert(NODES==3);
    uint best=0;
    float priority=frontier[0];
    for(uint p=1;p<=step;++p){
        float score=frontier[p]-0.28768207245f*float(depth[p]);
        if(score>priority){priority=score;best=p;}
    }
    float winning_score=simd_max(priority);
    uint winner=simd_min(priority==winning_score ? best*16+lane : 0xffffffffu);
    reach=simd_shuffle(frontier[best],ushort(winner%16));
#else
    uint best = 0;
    for (uint p = 1; p <= step; ++p)
        if (frontier[p] > frontier[best]) best = p;
    reach = simd_max(frontier[best]);
    uint winner = simd_min(frontier[best] == reach ? best * 16 + lane : 0xffffffffu);
#endif
    if (winner == 0xffffffffu || !isfinite(reach)) {
        if (!lane) result[0] = 0xffffffffu;
        return;
    }
    uint parent = winner / 16;
#if TREE_BUDGET
    // Each output lane retains its own unmodified path probability.
    if (lane == step + 1) path_logp = reach;
#endif
    parents[step+1]=parent;
#if COST_RANK
    uint group=owner[parent];
    if(used[group]==4)group=step+1;
    owner[step+1]=group;
    ++used[group];
#endif
    parent_rank = winner % 16;
    parent_depth = depth[parent] + 1;
    if (lane == parent_rank) {
        frontier[parent] = -INFINITY;
        result[2 * step] = ids[(parent_depth - 1) * 16 + lane];
        result[2 * step + 1] = parent;
    }
}
depth[NODES]=parent_depth;
// One lane per possible root. Take its first four reachable nodes in
// priority order, then pack the stable breadth-first order (one-based).
if(lane<=NODES){
    uint mask=1u<<lane, packed=0, count=1;
    for(uint i=lane+1;i<=NODES && count<4;++i){
        if((mask>>parents[i])&1u){mask|=1u<<i;++count;}
    }
    uint shift=0;
    for(uint d=depth[lane];d<depth[lane]+count;++d){
        for(uint i=lane;i<=NODES;++i)
            if((mask&(1u<<i)) && depth[i]==d){
                packed|=(i+1)<<shift;
                shift+=5;
            }
    }
#if TREE_BUDGET
    packed |= uint(clamp(exp(path_logp),0.0f,1.0f)*4095.0f+0.5f)<<20;
#endif
    result[2*NODES+lane]=packed;
}
