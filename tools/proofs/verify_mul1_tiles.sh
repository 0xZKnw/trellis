#!/bin/sh
# Extract the altered FWHT placement and K-tile indices. This checks one
# arbitrary tile/split/lane, not SIMD scheduling, FP or compiler semantics.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-mul1-tiles.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 - "$work" <<'PY'
from pathlib import Path
import re
import sys

src = Path("engine/patches/exl3/mpp_mul1.blood").read_text()
normal = src.split("inline void qmul1_mpp_body(", 1)[1].split("#define QMUL1_MPP", 1)[0]
ext = src.split("inline void qmul1_mpp_body_ext(", 1)[1].split("#define QMUL1_MPP", 1)[0]
project = src.split("kernel void project_in_batch(", 1)[1].split("kernel void project_out_batch", 1)[0]
assert "if constexpr (R == 1u) simdgroup_barrier(mem_flags::mem_threadgroup);" in normal
assert "else threadgroup_barrier(mem_flags::mem_threadgroup);" in normal
for block in (normal, ext):
    assert "const uint split = simd / R;" in block
    assert "const uint tid = r * 32u + lane;" in block
    assert "slots[n] = (2u * rr) * BN + ct * 16u + c + grp * 8u;" in block
    assert "tile[slot + 9u * BN] =" in block
    assert block.split("op.run(left, right, acc);", 1)[1].count("threadgroup_barrier(mem_flags::mem_threadgroup)") >= 2
assert "m.rows % 128u64 != 0u64" in src and "batch <= 16u64" in src
assert "ext_pad == 128u64 && m.rate2 == 10u64 { 4u32 }" in src
assert "batch > 16u64 && batch <= 32u64 { 2u32 }" in src
assert "uint dy = 32u, dz = 64u;" in project
mapping = project.split("uint dy = 32u, dz = 64u;", 1)[1].split("tmp[col]", 1)[0]
assert re.fullmatch(r"[a-z0-9>+*\s;=().{}]+", mapping)
assert re.findall(r"tmp\[(.+?)\] = half", project) == ["col", "col + dy", "col + dz", "col + dy + dz"]
assert "for (uint u = 0u; u < STEPS; ++u)" in ext
assert "(BM == 32u && R == 4u && S == 2u && K == 5u) ? 4u : 1u" in ext
assert "(BM == 32u && R == 1u && S == 4u) ? 2u : 1u" in normal

def expr(block, pattern):
    hits = re.findall(pattern, block)
    if len(hits) != 1:
        raise ValueError(f"review tile expression {pattern}")
    return hits[0]

program = """
#include <assert.h>
typedef unsigned int uint;
uint nondet_uint(void);
int main(void) {
    enum { S=@S@, R=@R@, BM=@BM@, STEPS=@N@, BK=16*STEPS, BN=32, SW=@SW@ };
    uint rows=nondet_uint(), lane=nondet_uint(), split=nondet_uint();
    uint step=nondet_uint(), u=nondet_uint(), field=nondet_uint(), w=nondet_uint();
    __CPROVER_assume(rows>=128 && !(rows%128));
    __CPROVER_assume(lane<32 && field<4 && split<S && u<STEPS && w<128);
    __CPROVER_assume(step < rows / (BK * S));
    uint col=lane, dy=32, dz=64;
    @MAPPING@
    uint tmp = col + ((field&1)?dy:0) + (field>=2?dz:0);
    uint orig = lane + 32*field;
    assert(S*BK==128);
    assert(tmp<128);
    assert(tmp/BK==(orig/16)%S && (tmp%BK)/16==orig/(16*S) && tmp%16==orig%16);
    uint k_tile = @KTILE@;
    assert(k_tile < rows/16 && k_tile%S==split && k_tile/S==step*STEPS+u);
    uint left = @LEFT@;
    assert(left+BK<=rows);
    if (split==(orig/16)%S && u==orig/(16*S)) {
        assert(left+u*16+orig%16==step*128+tmp);
        assert(k_tile*16+orig%16==step*128+orig);
    }
    uint ct = (w>>6)%(BN/16), lane_w=(w>>1)&31, grp=w&1;
    uint rr=lane_w&3, c=lane_w>>2;
    uint base_slot = 2*rr*BN + ct*16 + c + grp*8;
    uint slot = @SLOT@;
    uint tile = @TILE@;
    assert(slot/BN==u*16+2*rr && slot%BN==ct*16+c+grp*8);
    assert(64*ct+8*c+2*rr+grp==w);
    assert((slot+9*BN)/(16*BN)==u && slot+9*BN<BK*BN);
    assert(tile+slot+9*BN<2*SW);
    uint stride=STEPS==2 && SW==3072 ? BK*BN : 2*BK*BN;
    assert(tile>=split*stride && tile+BK*BN<=(split+1)*stride);
    if (stride>BK*BN) assert(tile==split*stride+(step%2)*BK*BN);
    assert((S-1)*R*BM*BN<=SW);
#ifdef COVER
    __CPROVER_cover(step==0 && w==0 && lane==0 && field==0 && u==0 && split==0);
    __CPROVER_cover(rows==128 && lane==31 && field==3 && tmp==127 && split==S-1 && u==STEPS-1);
    __CPROVER_cover(rows==12288 && k_tile==767 && w==127 && slot+9*BN+1==BK*BN);
    __CPROVER_cover(step==1 && w==127 && lane==31 && field==1);
#endif
}
"""
for name, block, bm, r, splits, steps in (
    ("m16", normal, 16, 1, 8, 1), ("m32", normal, 32, 1, 4, 2),
    ("m128", ext, 32, 4, 2, 4),
):
    size = int(expr(src, rf"(?m)^[^\n]*\(qmul1_mpp_{name}_k5, 5, {bm}, {r}, {splits}, (\d+)\)\s*$")) if name!="m128" else 4096
    if name == "m128":
        assert "QMUL1_MPP_EXT_KERNEL(qmul1_mpp_m128_k5, 5, 32, 4, 2, 4096)" in src
    if name=="m32" and size==3072:
        assert "if constexpr (STEPS == 2u) simdgroup_barrier" in normal.split("op.run(left, right, acc);", 1)[1]
    sub = {
        "S":splits, "BM":bm, "R":r, "N":steps, "SW":size,
        "MAPPING":mapping.replace("m.steps", "STEPS"),
        "KTILE":expr(block,r"uint k_tile = ([^;]+);"),
        "LEFT":expr(block,r"row_base \* m.rows \+ ([^,]+),"),
        "SLOT":expr(block,r"uint slot = ([^;]+);").replace("slots[n]", "base_slot"),
        "TILE":expr(block,r"threadgroup half\* tile = tiles \+ ([^;]+);")
    }
    text=program
    for k,v in sub.items():
        text=text.replace("@"+k+"@", str(v))
    (Path(sys.argv[1])/(name+".c")).write_text(text)
PY
for name in m16 m32 m128; do
    "${CBMC:-cbmc}" "$work/$name.c" --unsigned-overflow-check
    "${CBMC:-cbmc}" "$work/$name.c" -DCOVER --cover cover
done
