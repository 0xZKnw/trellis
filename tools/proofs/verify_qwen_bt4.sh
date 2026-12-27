#!/bin/sh
# Check the production Mul1 token masks, addressing and SIMD reduction slots
# on Qwen, Nano and Muse verification batches. No arithmetic reassociation is modeled.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-qwen-mtp-bt4.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 -B - "$work/tiles.c" <<'PY'
from pathlib import Path
import re
import sys
src = Path("engine/src/shared/nano_projection_batch.blood").read_text()
mtp = Path("engine/src/models/qwen4/q4_mtp.blood").read_text()
tile = src.split("inline void moe_qmv_mul1_batch_tile(",1)[1].split("\n}",1)[0]
entry = src.split("inline void moe_qmv_mul1_batch_entry(",1)[1].split("\n}",1)[0].split(") {",1)[1].split("if (valid >= BT)",1)[0]
for n, flag in [(2, "pair"), (3, "triple")]:
    special, = re.findall(r"if \(m\.batch == "+str(n)+r"u\) \{[^}]+\}", entry)
    assert f"moe_qmv_mul1_batch_tile<K, {n}u, {n}u, true>(packed, x, y, m, col_tile, token_group, {n}u, simd, lane, partials);" in special
    assert "return;" in special
    entry = entry.replace(special, f"const uint {flag} = m.batch == {n}u;")
eight, = re.findall(r"if \(m\.batch == 8u\) \{[^}]+\}", entry)
assert "moe_qmv_mul1_batch_tile<K, 8u, 4u, true>(packed, x, y, m, col_tile, token_group, 8u, simd, lane, partials);" in eight
assert "return;" in eight
entry = entry.replace(eight, "const uint full8 = m.batch == 8u;")
shape = "\n".join(re.findall(r"^#define MOE_.*$",src,re.M))
group = re.search(r"fn moe_batch_token_groups\(batch: u64\) -> u64 \{\n +(.+)",src)[1].replace('u64','u')
assert "if k.verify_only && batch > 4u64" in src and "let token_groups = moe_batch_token_groups(batch)" in src
assert "let lm_batch = MoeProjectionBatch.new_verify(dev)?" in mtp
assert "const Q4MTP_MAX_DEPTH: u64 = 3u64" in mtp
assert tile.count("if (ALL || bi < valid)")==3 and tile.count("uint bi = chunk + ci;")==2
assert tile.count("partials + ci * 512u;")==2
assert "for (; t < rows16; t += 8u, w += stride)" in tile
assert "acc[bi].x += dot(a, ww.lo);" in tile and "acc[bi].y += dot(a, ww.hi);" in tile
def lines(names):
    return "\n".join(re.search(rf"uint {name} = [^;]+;",tile)[0] for name in names.split())
addresses = re.findall(r"p\[([^]]+)\] = acc\[bi\]",tile)
assert len(addresses)==2
Path(sys.argv[1]).write_text(f"""
#include <assert.h>
#include <stdio.h>
typedef unsigned int uint;
typedef struct {{uint rows, cols, batch;}} Shape;
{shape}
#ifndef MUSE
#define LFM3_MOE_BATCH_VERIFY 1
#endif
static void check(Shape m,uint K,uint lane,uint simd,uint bi,uint t,uint col_tile) {{
    uint batch=m.batch;
    assert(({group})==1);
    uint token_group=0;
    {entry}
#ifdef MUSE
    uint fallback=full8 ? 8u : BT;
    uint full=pair || triple || full8;
#else
    uint fallback=BT;
    uint full=pair || triple;
#endif
    uint width=pair ? 2u : triple ? 3u : fallback;
    uint staged=pair ? 2u : triple ? 3u : PT;
    assert(width==2 || width==3 || width==4 || width==8 || width==16);
    assert(width>=m.batch && staged<=4 && width%staged==0);
    assert(!full || (m.batch==width && token_group*width==base_token));
    uint active=bi<width && (full || valid>=BT || bi<valid);
    assert(active==(bi<m.batch));
    if (!active) return;
    uint ci=bi%staged;
    assert(ci<4 && (bi/staged)*staged+ci==bi && base_token==0);
    {lines("r c t0 half_rows b xi l_old slot pslot0 pslot1 col_base col_out0 col_out1 y_row")}
    assert(b==bi && xi+4<batch*half_rows);
    assert(xi==bi*(m.rows/2)+t*8+lane%4);
    uint lo={addresses[0]}, hi={addresses[1]};
    assert(lo<256 && hi==lo+256 && ci*512+hi<2048);
    assert((lo/32)*4+lo%4==lane && (lo%32)/4==simd);
    assert(pslot0==2*simd*32+lane && pslot1==pslot0+32);
    assert(ci*512+pslot1<2048);
    assert(col_out0==col_tile*16+2*simd && col_out1==col_out0+1);
    assert(y_row==bi*m.cols && y_row+col_out1<batch*m.cols);
#ifdef COVER
#ifdef MUSE
    __CPROVER_cover(K==3 && pair && m.rows==3072 && bi==1 && col_out1==262143);
    __CPROVER_cover(K==3 && triple && m.rows==3072 && bi==2 && col_out1==262143);
    __CPROVER_cover(K==6 && full8 && bi==7 && col_out1==202111);
    __CPROVER_cover(K==3 && full8 && lane==31 && bi==4 && t==415);
    __CPROVER_cover(K==4 && batch==7 && bi==6);
    __CPROVER_cover(K==5 && batch==9 && bi==8);
    __CPROVER_cover(K==3 && batch==16 && bi==15 && ci==3);
#else
    __CPROVER_cover(K==6 && batch==4 && bi==3 && t==127 && col_out1==248319);
    __CPROVER_cover(K==6 && batch==2 && lane==31 && valid<BT && pair && bi==1);
    __CPROVER_cover(K==5 && pair && width==2 && ci==1 && t==511);
    __CPROVER_cover(K==5 && triple && width==3 && bi==2 && m.rows==8192 && t==511);
    __CPROVER_cover(K==5 && batch==1 && t==0 && lane==0);
#endif
#endif
}}
#ifdef SYMBOLIC
extern uint nondet_uint(void);
int main(void) {{
    Shape m={{nondet_uint(),nondet_uint(),nondet_uint()}};
    uint K=nondet_uint(), lane=nondet_uint(), bi=nondet_uint(), t=nondet_uint(), tile=nondet_uint();
#ifdef MUSE
    __CPROVER_assume(m.rows>=128 && m.rows<=12288 && m.rows%128==0 && m.batch<=16);
#else
    __CPROVER_assume(m.rows>=128 && m.rows<=8192 && m.rows%128==0 && m.batch<=4);
#endif
    __CPROVER_assume(m.cols>=128 && m.cols<=262144 && m.cols%128==0);
    __CPROVER_assume(m.batch>=1 && K>=2 && K<=6);
    __CPROVER_assume(lane<32 && bi<16 && t<m.rows/16 && tile<m.cols/16);
    check(m,K,lane,t%8,bi,t,tile);
}}
#else
int main(void) {{
    for (uint K=5;K<=6;++K) for (uint n=1;n<=4;++n) {{
        Shape m={{K==6?2048:8192,K==6?248320:2048,n}};
        for (uint lane=0;lane<32;++lane) for (uint bi=0;bi<16;++bi)
            for (uint t=0;t<m.rows/16;++t) {{
                check(m,K,lane,t%8,bi,t,0);
                check(m,K,lane,t%8,bi,t,m.cols/16-1);
            }}
    }}
    puts("2621440 Mul1 lane and tile checks passed");
}}
#endif
""")
PY
clang -std=c17 -O1 -Wall -Wextra -Werror -fsanitize=address,undefined "$work/tiles.c" -o "$work/check"
"$work/check"
if [ "${1:-}" = --cbmc ]; then
    "${CBMC:-cbmc}" "$work/tiles.c" -DSYMBOLIC --unsigned-overflow-check --unwinding-assertions
    "${CBMC:-cbmc}" "$work/tiles.c" -DSYMBOLIC -DCOVER --cover cover
    "${CBMC:-cbmc}" "$work/tiles.c" -DSYMBOLIC -DMUSE --unsigned-overflow-check --unwinding-assertions
    "${CBMC:-cbmc}" "$work/tiles.c" -DSYMBOLIC -DMUSE -DCOVER --cover cover
fi
