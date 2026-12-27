#!/bin/sh
# Check the token tail, partial-sum transpose and output addresses from Metal.
# q4_hc_tests.blood separately checks the actual floating-point results.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-qwen-hc.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 -B - "$work/tile.c" <<'PY'
from pathlib import Path
import re
import sys
src = Path("engine/src/models/qwen4/q4_ops.blood").read_text()
k = src.split("kernel void q4_hc_down_batch(", 1)[1].split("\n}", 1)[0]
for name, value in (("WIDTH",8192),("DIM",2048),("STREAMS",4),("LOWRANK",256),("THREADS",256),("DOWN_ROWS",8),("DOWN_TOKENS",8)):
    assert f"constant uint Q4_{name} = {value}u;" in src
assert "Q4_BATCH_MAX: u64 = 128u64" in src and "Q4_BATCH_CHUNK: u64 = 8u64" in src
assert "enc.dispatch(Q4_LOWRANK / Q4_DOWN_ROWS, (count + Q4_BATCH_CHUNK - 1u64) / Q4_BATCH_CHUNK, 1u64, Q4_THREADS," in src
assert "normalized += first * Q4_WIDTH;" in k and "weight += row0 * Q4_WIDTH;" in k
assert "uint c = tid; c < Q4_WIDTH; c += Q4_THREADS" in k
assert "threadgroup float4 partial[8 * 8 * 2];" in k
assert "if (lane <= last)" in k and "lane < 4u ? lo[lane & 3u] : hi[lane & 3u]" in k
assert re.findall(r"normalized\[(.*?)\]", k) == [v+"."+f+"+c" for v in "ab" for f in "xyzw"]
for row in range(8):
    assert f"q4_down_add(sums[{row}u], float(weight[{row}u * Q4_WIDTH + c]), left, right);" in k
    assert f"q4_down_partial(partial + ({row}u * 8u + sg) * 2u, sums[{row}u], lane);" in k
for base, vector in ((0,"a"),(4,"b")):
    lanes = ", ".join(str(base+i) for i in range(4))
    assert f"uint4 {vector} = min(uint4({lanes}), last) * Q4_WIDTH;" in k
assert "lane < 8u ? partial[index]" in k and "lane < 8u ? partial[index + 1u]" in k
def expression(var):
    return k.split("const uint "+var+" = ",1)[1].split(";",1)[0]
out = k.split("active[",1)[1].split("]",1)[0]
pair = src.split("inline float2 q4_hc_pair_dot(",1)[1].split("// streams[stream",1)[0]
dispatch = src.split("fn Q4Ops.mix_rows(",1)[1].split("\n}",1)[0]
assert dispatch.count("if count == 2u64 {")==3
assert "let groups = if count == 2u64 { 1u64 } else { count }" in dispatch
for pipe in ("hc_down_pair_pipe","hc_up_mix_pair_pipe"):
    assert f"if count == 2u64 {{\n        enc.set_pipeline(o.{pipe})?" in dispatch
for expr in ("Q4_LOWRANK","Q4_HIDDEN / 8u64","Q4_HIDDEN / 8u64 + Q4_STREAMS"):
    assert f"enc.dispatch({expr}, groups, 1u64, Q4_THREADS, 1u64, 1u64)" in dispatch
assert "for (uint c = tid; c < Q4_WIDTH; c += Q4_THREADS)" in pair
assert "if (lane == 0u) partial[sg] = acc;" in pair and "lane < 8u ? partial[lane]" in pair
assert "weight + row * Q4_WIDTH" in pair and "inject + row * Q4_WIDTH" in pair
assert "if (group < 256u)" in pair and "const uint row = group - 256u;" in pair
assert "if (lane == part) mine = p;" in pair and "lane < 8u ? mine" in pair
assert "for (uint part = 0u; part < 8u; ++part)" in pair
assert "for (uint s = 0u; s < 4u; ++s)" in pair
def offsets(name):
    return re.findall(rf"\b{name}\[([^\]]+)\]",pair)
assert offsets("normalized")==["c","Q4_WIDTH + c","row","Q4_WIDTH + row"]
assert offsets("active")==["row","Q4_LOWRANK + row","idx","Q4_LOWRANK + idx"]
assert offsets("weight")==["c","row * Q4_LOWRANK + idx"]
assert offsets("mixed")==["h","Q4_DIM + h"] and offsets("gate")==["row","Q4_STREAMS + row"]
def declaration(name):
    return re.search(rf"const uint {name} = [^;]+;", pair)[0]
Path(sys.argv[1]).write_text(f"""
#include <assert.h>
typedef unsigned int uint;
enum {{ Q4_DOWN_ROWS=8, Q4_DOWN_TOKENS=8, Q4_WIDTH=8192, Q4_LOWRANK=256, Q4_DIM=2048, Q4_STREAMS=4 }};
#define min(a,b) ((a)<(b)?(a):(b))
extern uint nondet_uint(void);
int main(void) {{
    struct {{ uint x,y; }} group = {{nondet_uint(),nondet_uint()}};
    uint token_count=nondet_uint(), tid=nondet_uint(), u=nondet_uint(), v=nondet_uint(), ri=nondet_uint();
    __CPROVER_assume(token_count>=1 && token_count<=128 && group.y<(token_count+7u)/8u);
    __CPROVER_assume(group.x<32 && tid<256 && u<32 && v<8 && ri<8);
    uint lane=tid%32, sg=tid/32, c=tid+256u*u;
    uint row0={expression("row0")}, first={expression("first")}, last={expression("last")};
    assert(first<token_count && last<8 && first+last<token_count);
    assert(last==7 || first+last+1==token_count);
    uint input=(first+min(v,last))*Q4_WIDTH+c;
    assert(input<token_count*Q4_WIDTH && input%Q4_WIDTH==c);
    assert((row0+ri)*Q4_WIDTH+c < Q4_LOWRANK*Q4_WIDTH);
    uint write=(ri*8u+sg)*2u;
    assert(write+1u<128u && write/16u==ri && write%16u==sg*2u);
    if(lane<8) {{
        uint index={expression("index")};
        assert(index+1u<128u && index/16u==sg && index%16u==lane*2u);
    }}
    if(lane<=last) {{
        uint dest={out};
        assert(dest<token_count*Q4_LOWRANK);
        assert(dest/256u==group.y*8u+lane && dest%256u==group.x*8u+sg);
    }} else assert(first+lane>=token_count || lane>=8);
#ifdef COVER
    __CPROVER_cover(token_count==1 && lane==0 && last==0);
    __CPROVER_cover(token_count==127 && group.y==15 && lane==7 && last==6);
    __CPROVER_cover(token_count==128 && group.y==15 && group.x==31 && sg==7 && lane==7);
#endif
    // Both MTP rows, all lanes, gate and final readout. Check the offsets
    // against the old row-major layout and that partial slots align.
    uint g=nondet_uint(), s=nondet_uint(), part=nondet_uint(), final=nondet_uint();
    __CPROVER_assume(final<=1 && g<(final?256:260) && s<4 && part<8);
    assert(sg<8 && c<8192 && Q4_WIDTH+c<16384);
    assert((g%256)*Q4_WIDTH+c<256*8192 && Q4_LOWRANK+g%256<512);
    if(g<256) {{
        uint group=g;
        {declaration("h")}
        {declaration("row")}
        {declaration("idx")}
        assert(h<2048 && h/8==g && h%8==sg && Q4_DIM+h<4096);
        assert(idx<256 && idx%32==lane && idx/32==part && Q4_LOWRANK+idx<512);
        uint w={offsets("weight")[1]};
        assert(w<8192*256 && w/256==s*2048+h && w%256==idx);
        assert(row<8192 && Q4_WIDTH+row<16384);
    }} else {{
        uint row=g-256u;
        assert(!final && row<4 && Q4_STREAMS+row<8 && row*Q4_WIDTH+c<4*8192);
    }}
#ifdef COVER
    __CPROVER_cover(final && g==255 && sg==7 && part==7 && lane==31);
    __CPROVER_cover(!final && g==259 && tid==255 && u==31);
#endif
}}
""")
PY
"${CBMC:-cbmc}" "$work/tile.c" --unsigned-overflow-check --unwinding-assertions
"${CBMC:-cbmc}" "$work/tile.c" -DCOVER --cover cover
