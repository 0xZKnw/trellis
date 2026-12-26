#!/bin/sh
# Check the actual Muse TensorOps window and scalar address expressions.
# This proves the integer mapping within the stated bounds, not Metal FP.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-muse-qmm.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 - "$work/addresses.c" <<'PY'
import re
import sys
from pathlib import Path

src = Path("engine/src/models/muse/muse_qmm_shader.blood").read_text()


def body(name):
    return src.split(" " + name + "(", 1)[1].split("{", 1)[1].split("\n}", 1)[0]


def expr(name, block):
    item, = re.findall(r"\b" + name + r" = ([^;]+);", block)
    return item


small = body("muse_small")
wide = body("muse_prefill")
address = body("muse_address")
window = body("muse_window")
assert "uint4 a = windows[c];" in small
assert "windows[c] = muse_window(lane, c, rate)" in small
assert "for (uint tile = sg; tile < K / 16u; tile += SK)" in small
assert "partials[sg * BM * BN + r * BN + c] = acc[j]" in small
assert "for (uint split = 0u; split < SK; ++split) sum += partials[split * BM * BN + idx]" in small
assert "muse_address(e / BN, e % BN, rate)" in wide
assert "buf[tid + j * THREADS] = muse_at(w, addresses[j])" in wide
assert "shared + (tile & 1u) * 512u" in wide
assert wide.index("threadgroup_barrier(") < wide.index("if (!active) continue;")
assert "uint K = shape.x, N = shape.y, rate = shape.z;" in small
assert "uint K = shape.x, N = shape.y, rate = shape.z;" in wide
assert "uint stride = (N / 16u) * packed_words;" in small
assert "uint stride = (N / 16u) * (4u * rate);" in wide
assert "uint packed_words = 4u * rate;" in small
assert "trellis + ulong(tile) * stride + column * 2u * packed_words" in small
assert "trellis + ulong(tile) * stride + pos.x * 8u * rate" in wide
assert "right[ushort(half_tile * 8u + c)] = muse_mul1(uint(pair >> a.z))" in small
assert "right[ushort(half_tile * 8u + c + 4u)] = muse_mul1(uint(pair >> a.w))" in small

text = f"""
#include <stdint.h>
#include <assert.h>
typedef uint32_t uint;
typedef struct {{ uint x,y,z; }} addr;
typedef struct {{ uint x,y,z,w; }} win;
#define uint3(a,b,c) ((addr){{(a),(b),(c)}})
#define uint4(a,b,c,d) ((win){{(a),(b),(c),(d)}})
extern uint nondet_uint(void);
static addr scalar(uint row, uint col, uint rate) {{{address}
}}
static win pair(uint lane, uint c, uint rate) {{{window}
}}
int main(void) {{
    uint rate=RATE, lane=nondet_uint(), c=nondet_uint(), h=nondet_uint(), half_tile=nondet_uint();
    __CPROVER_assume(lane<32u && c<4u && h<2u && half_tile<2u);
    uint col_base={expr("col_base", small)}, row_base={expr("row_base", small)};
    uint row=row_base+8u*h, col=col_base+c+16u*half_tile;
    assert(row<16u && col<32u);
    // Inverse of the cooperative layout and of codec::permutation().
    assert((col%8u/4u)+(row%4u)*2u+(col%16u/8u)*8u+(row%8u/4u)*16u == lane);
    assert(col%4u==c && row/8u==h && col/16u==half_tile);
    uint source_lane=(col%8u)*4u+(row%8u)/2u;
    uint source=source_lane*8u+(col%16u/8u)*4u+(row/8u)*2u+row%2u;
    assert(source<256u);
    uint end=(source/2u+1u)*rate-((source%2u)==0u ? (rate+1u)/2u : 0u);
    uint packed_words=4u*rate, start={expr("start", small)};
    addr a=scalar(row,col,rate);
    win b=pair(lane,c,rate);
    uint shift=h ? b.w : b.z;
    // Word 0 wraps to the preceding word inside this 16x16 tile.  The
    // shifted concatenation must end exactly on the requested symbol.
    assert(b.y<packed_words && b.x==(b.y+packed_words-1u)%packed_words);
    assert(a.y>=start && a.y<start+packed_words);
    assert(a.x==start+(a.y-start+packed_words-1u)%packed_words);
    assert(shift<=48u && a.z<=48u);
    assert((b.y+1u)*32u==end+shift);
    assert((a.y-start+1u)*32u==end+a.z);
    assert(start+b.x<2u*packed_words && start+b.y<2u*packed_words);

    uint SK=8u, sg=nondet_uint(), idx=nondet_uint(), iter=nondet_uint();
    __CPROVER_assume(sg<SK && idx<512u && iter<260u);
    uint tile=sg+iter*SK;
    assert(tile%SK==sg && tile/SK==iter && tile<33280u/16u);
    assert(sg*512u+idx<4096u);
    assert((idx%256u)/32u<8u && (idx%256u)%32u<32u);
    uint GROUP=nondet_uint(), j=nondet_uint();
    __CPROVER_assume(GROUP==1u || GROUP==2u || GROUP==4u || GROUP==8u);
    __CPROVER_assume(sg<GROUP && j<512u/(32u*GROUP));
    uint tid={expr("tid",wide)}, THREADS=32u*GROUP;
    uint e={expr("e",wide)};
    assert(e<512u && e%THREADS==tid && e/THREADS==j);
    assert((tile&1u)*512u+e<1024u);
#ifdef COVER
    __CPROVER_cover(source==0u && half_tile==0u && b.x==packed_words-1u);
    __CPROVER_cover(source==255u && half_tile==1u && b.y==packed_words-1u);
    __CPROVER_cover(e==511u && sg==7u && tile==2079u && idx==511u);
    __CPROVER_cover(e==511u && GROUP==1u && j==15u);
#endif
}}
"""
Path(sys.argv[1]).write_text(text)
PY
for rate in 2 3 4 5 6 7 8 10 12; do
  "${CBMC:-cbmc}" "$work/addresses.c" -DRATE="$rate" --unwinding-assertions --unsigned-overflow-check
done
"${CBMC:-cbmc}" "$work/addresses.c" -DRATE=7 -DCOVER --cover cover
