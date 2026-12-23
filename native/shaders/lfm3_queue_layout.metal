// Select the highest-priority closed prefix, then stably order by depth.
// Bound every index before any subsequent embedding or convolution load;
// the host checks the original producer's result before accepting either cycle.
if(thread_position_in_grid.x!=0)return;
uint depth[16]={}, local[16]={}, mask[16]={}, parent[16]={};
uint n=ROWS;
for(uint j=1;j<n;++j){
    parent[j]=min(j-1,raw[2*j-1]);
    depth[j]=depth[parent[j]]+1;
}
uint r=0;
for(uint d=0;d<n;++d){
    for(uint j=0;j<n;++j){
        if(depth[j]!=d)continue;
        local[j]=r;
        uint prev=local[parent[j]];
        mask[r]=(j?mask[prev]:0u)|(1u<<r);
        ids[r]=min(127999u,j?raw[2*j-2]:anchor[0]);
        parents[r]=prev;
        paths[r]=mask[r];
        depths[r]=d+popcount(base[0]);
        visible[r]=base[0]|(mask[r]<<PRIOR);
        int k=int(r);
        for(int i=6;i>=0;--i){
            ancestors[7*r+i]=k;
            k=k>0?int(parents[k]):k-1;
        }
        ++r;
    }
}
