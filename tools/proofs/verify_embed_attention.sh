#!/bin/sh
# Check the production indexing expressions for 64-wide heads. The hardware
# regression in embed_tests.blood checks the separate floating-point question.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-embed.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 - "$work/addresses.c" <<'PY'
import sys
from pathlib import Path
src=Path('engine/src/models/embedding/embed_model.blood').read_text().split('kernel void emb_attn(',1)[1].split('threadgroup float red[128]',1)[0]
def extract(fragment):
    return next(line.strip() for line in src.splitlines() if fragment in line)
for needle in ['if (hd == 64u && tgs.x == 32u)', 'k[ix + 32u]', 'v[ix + 32u]', 'q[col + 32u]', 'out[col + 32u]', 'for (ushort s = 16; s > 0; s >>= 1)', 'simd_shuffle(dot, ushort(0))']:
    assert needle in src
head='''
#include <stdint.h>
#include <assert.h>
typedef uint32_t uint;
typedef uint64_t ulong;
#define ulong(expr) ((uint64_t)(expr))
#define simd_shuffle_xor(lane,step) ((lane) ^ (step))
extern uint nondet_uint(void);
int main(void){
    uint n=nondet_uint(), lo=nondet_uint(), hi=nondet_uint(), row=nondet_uint(), t=nondet_uint();
    uint tid=nondet_uint(), h=nondet_uint(), hkv=nondet_uint(), hd=64u, hq=16u;
    __CPROVER_assume(n>0 && n<=2048 && lo<=row && row<hi && hi<=n && lo<=t && t<hi);
    __CPROVER_assume(tid<32 && h<16 && (hkv==1 || hkv==2 || hkv==4 || hkv==8 || hkv==16));
'''
body='\n'.join(extract(needle) for needle in ['uint groups =','uint kvh =','ulong col =','ulong ix ='])
tail='''
    assert(groups >= 1u && kvh < hkv);
    assert(col >= ((ulong)row*hq+h)*hd && col+32u<((ulong)row*hq+h+1u)*hd);
    assert(col+32u<(ulong)n*hq*hd);
    assert(ix >= ((ulong)t*hkv+kvh)*hd && ix+32u<((ulong)t*hkv+kvh+1u)*hd);
    assert(ix >= (ulong)lo*hkv*hd && ix+32u<(ulong)hi*hkv*hd);
    assert(ix+32u<(ulong)n*hkv*hd);
    uint dot=tid;
    for (uint s=16; s>0; s>>=1) {
        uint peer=PEER;
        assert(peer < 32u && peer != tid);
        if(tid<s) assert(peer==tid+s);
    }
#ifdef COVER
    __CPROVER_cover(n==2048 && tid==31 && h==15 && row==2047 && t==2047);
    __CPROVER_cover(n==1 && t==0 && tid==0 && hkv==1);
    __CPROVER_cover(n==327 && lo==32 && row==59 && t==326 && hkv==4);
#endif
}
'''.replace('PEER',extract('dot += simd_shuffle_xor').split('+= ')[1][:-1])
Path(sys.argv[1]).write_text(head+body+tail)
PY
"${CBMC:-cbmc}" "$work/addresses.c" --unwind 6 --unwinding-assertions --unsigned-overflow-check
"${CBMC:-cbmc}" "$work/addresses.c" -DCOVER --unwind 6 --cover cover
