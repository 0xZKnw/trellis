// One SIMD per four output columns, in the same order as the reference
// GEMV. Every path writes the output buffer, including unused rows.
uint r=threadgroup_position_in_grid.y;
uint col=threadgroup_position_in_grid.x*16+simdgroup_index_in_threadgroup*4;
uint i=r*128000+col, lane=thread_index_in_simdgroup;
bool skip=isfinite(sparse[r*128000]);
float acc[4]={};
for(uint j=0;j<4;++j){
    if(skip || isfinite(y[i+j]))continue;
    for(uint k=lane*4;k<2048;k+=128){
        for(uint d=0;d<4;++d)
            acc[j]+=float(weight[(col+j)*2048+k+d])*float(x[r*2048+k+d]);
    }
    for(ushort offset=16;offset>=1;offset>>=1)
        acc[j]+=simd_shuffle_down(acc[j],offset);
}
if(!lane){
    for(uint j=0;j<4;++j)
        out[i+j]=skip?half(0):(isfinite(y[i+j])?y[i+j]:half(acc[j]));
}
