#!/bin/sh
# Qwen4 K2 expert projection. Address extraction, not a Metal memory model.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-qwen-grouped.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 -B - "$work/addresses.c" <<'PY'
from pathlib import Path
import re
import sys
src = Path("engine/src/shared/grouped.blood").read_text()
k = src.split("kernel void grouped_qmv_mul1_k2_mpp_opt(", 1)[1].split("\n}", 1)[0]
for name,value in (("BM",16),("BN",32),("BK",32),("S",4)):
    assert f"constexpr uint {name} = {value}u;" in k
assert "rows % 128u64 == 0u64 && cols % 128u64 == 0u64" in src
assert "threadgroup uint shared[3072];" in k
assert "constexpr uint WT = BK * BN;" in k and "constexpr uint XT = BM * BK;" in k
assert "x_tiles = w_tiles + S * WT;" in k
assert k.count("simdgroup_barrier(mem_flags::mem_threadgroup);")==2
assert "x_tiles + simd * XT" in k
assert "weights = w_tiles + bank * WT;" in k and "inputs = x_tiles + bank * XT;" in k
assert "wt = weights + u * 16u * BN;" in k and "xt = inputs + u * 16u;" in k
assert "steps = (m.rows >> 4u) / S;" in k
assert "for (uint pair = 0u; pair < steps; pair += 2u)" in k
assert "for (uint u = 0u; u < 2u; ++u)" in k
assert "for (uint j = 0u; j < 8u; ++j)" in k and "if (gm >= valid)" in k
assert "if (gm < valid)" in k and "for (uint j = 0u; j < 4u; ++j)" in k
assert "if (step + 1u < steps)" in k and "ulong(step + 1u) * ulong(w_step_words)" in k
assert "w_all + (ulong(simd) * ulong(col_tiles) + ulong(col_block * 2u)) * 16ul" in k
assert "ulong(my_pair) * ulong(m.rows) + ulong(k_tile) * 16ul + ulong(gk) + 2ul * j" in k
assert "array<int, 2>{1, int(BK)}" in k and "array<int, 2>{1, int(BN)}" in k
assert "if (base + BM < count) threadgroup_barrier" in k
assert "simd_shuffle_xor" not in k
assert "if (row >= valid) continue;" in k and "if (simd < S - 1u)" in k
assert "if (simd == S - 1u)" in k
assert "uint my_pair = (gm < valid) ? exp_lists[list_base + base + gm] : 0u;" in k
def var(name):
    return re.search(rf"uint {name} = [^;]+;", k)[0]
def variables(names):
    return "\n".join(var(n) for n in names.split())
x, = re.findall(r"xt \+ (.*?)\) = v;",k)
w = re.findall(r"wt\[(.*?)\] =", k)
assert len(w)==4
partial, read = re.findall(r"partials\[(.*?)\]",k)
Path(sys.argv[1]).write_text(f"""
#include <assert.h>
typedef unsigned int uint;
enum {{ BM=16, BN=32, BK=32, S=4, WT=BK*BN, XT=BM*BK }};
extern uint nondet_uint(void);
int main(void) {{
    uint rows=nondet_uint(), cols=nondet_uint(), lane=nondet_uint(), simd=nondet_uint();
    uint pair=nondet_uint(), u=nondet_uint(), j=nondet_uint(), rr=nondet_uint();
    uint col_block=nondet_uint(), id=nondet_uint();
    __CPROVER_assume(rows>0 && rows<=2048 && rows%128==0);
    __CPROVER_assume(cols>0 && cols<=2048 && cols%128==0 && col_block<cols/BN);
    uint steps=rows/64, col_tiles=cols/16;
    __CPROVER_assume(simd<S && lane<32 && pair<steps && pair%2==0 && u<2 && j<4 && rr<4 && id<1024);
    {variables("gm gk bank step k_tile ct t c grp w_prev w_cur w_next w_step_words shift")}
    assert(steps%2==0 && step<steps && k_tile<rows/16 && k_tile%4==simd);
    assert(bank<4 && bank==simd);
    assert(w_prev<32 && w_cur<32 && w_next<32 && shift<=24);
    uint start=(simd*col_tiles+col_block*2)*16;
    uint bytes=rows*cols/4;
    assert(start+step*w_step_words+31<bytes/4);
    if(step+1<steps) assert(start+(step+1)*w_step_words+31<bytes/4);
    uint off=k_tile*16+gk+2*j;
    assert(off+1<rows && id*rows+off+1<1024*rows);
    uint index=u*16+({x});
    assert(index/32==gm && index%32==u*16+lane%2*8+2*j);
    assert(index+1<XT && S*WT+bank*XT+index+1<3072*2);
    {{
        uint j=nondet_uint(); __CPROVER_assume(j<8);
        {var("addr")}
        assert(addr+1<XT && addr/32==gm && addr%32==lane%2*16+2*j);
    }}
    {variables("r0 r8")}
    uint wt=bank*WT+u*16*BN;
    uint a={w[0]}, b={w[1]}, c2={w[2]}, d={w[3]};
    assert(a==rr*2*BN+lane && b==a+BN && c2==a+8*BN && d==a+9*BN);
    assert(d<16*BN && wt+d<(bank+1)*WT && (bank+1)*WT<=S*WT);
    assert(a%BN==lane && a/BN==rr*2);
    uint row=nondet_uint(), col=nondet_uint(), sp=nondet_uint();
    uint count=nondet_uint(), base=nondet_uint(), expert=nondet_uint();
    __CPROVER_assume(row<16 && col<32 && sp<3 && expert<256);
    __CPROVER_assume(count>0 && count<=1024 && base<count && base%16==0);
    {var("list_base")}
    if(row<count-base) {{
        assert(list_base+base+row<256*1024);
        assert(id*cols+col_block*BN+col<1024*cols);
        if(simd<3) assert(({partial})<3072);
        assert(({read})<3072);
    }}
#ifdef COVER
    __CPROVER_cover(rows==128 && step==1 && simd==3 && off==126);
    __CPROVER_cover(rows==2048 && step==31 && id==1023 && id*rows+off+1==1024*2048-1);
    __CPROVER_cover(bank==3 && u==1 && index==510);
    __CPROVER_cover(lane==31 && bank==3 && u==1 && rr==3);
    __CPROVER_cover(count==17 && base==16 && row>=count-base);
    __CPROVER_cover(expert==255 && count==1024 && base==1008 && row==15);
#endif
}}
""")
PY
"${CBMC:-cbmc}" "$work/addresses.c" --unsigned-overflow-check --unwinding-assertions
"${CBMC:-cbmc}" "$work/addresses.c" -DCOVER --cover cover
