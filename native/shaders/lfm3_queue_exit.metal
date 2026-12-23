// Resolve the exit, RNG and recent tokens without making tentative
// decisions visible to the emitter. A failed certificate invalidates cycle 2.
if(thread_position_in_grid.x!=0)return;
uint n=uint(ids_shape[0]), row=0, count=0;
bool valid=true;
uint trail[16]={};
for(uint i=0;i<n;++i){
    uint id=draws[row*4], next=draws[row*4+1];
    if(id>=128000u){valid=false;break;}
    trail[count++]=id;
    if(!next)break;
    if(next<=row || next>=n || ids[next]!=id){valid=false;break;}
    row=next;
}
uint path=paths[row];
uint length=popcount(path);
info[0]=min(127999u,draws[4*row]);
info[1]=row;
info[2]=path;
info[3]=length;
info[4]=uint(valid && count==length);
for(uint i=0;i<n;++i){
    indices[i]=path?ctz(path):0u;
    path&=path-1;
}
for(uint i=0;i<20;++i)
    recent[i]=i<count?trail[count-1-i]:history[i-count];
for(uint i=0;i<7;++i)updated[i]=params[i];
updated[7]=draws[row*4+2];
updated[8]=draws[row*4+3];
updated[9]=count;
for(uint i=0;i<n+16;++i)pad[i]=uint(clamp(int(i)-int(length),0,15));
for(uint i=0;i<16;++i)positions[i]=i+length;
for(uint i=0;i<prefix[0]+n+16;++i)
    mask[i]=(i>=prefix[0]+length && i<prefix[0]+n)?half(-INFINITY):half(0);
