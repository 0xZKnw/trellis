#!/bin/sh
# One arbitrary thread of a full or partial dense tile on the real host grid.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-nano-dense.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 - "$work/dense.c" <<'PY'
from pathlib import Path
import re
import sys

src = Path("engine/src/models/nano/nano_prefill.blood").read_text()
k = src.split("kernel void np_dense_batch(", 1)[1].split("\n}", 1)[0]
host = src.split("pub fn NanoBatch.dense_batch(", 1)[1].split("\n}", 1)[0]
for item in ("constant uint NP_DIM = 3072u;", "constant uint NP_THREADS = 256u;",
             "const NANO_PF_THREADS: u64 = 256u64", "const NANO_PF_MAX_T: u64 = 32u64",
             "const NANO_PF_DIM: u64 = 3072u64"):
    assert item in src, item
for item in ("n = nano_pf_t(t)?", "rows == 0u64 || rows > 4294967295u64",
             "n * NANO_PF_DIM * 4u64", "rows * NANO_PF_DIM * 2u64",
             "n * rows * 4u64", "[rows.to_u32(), n.to_u32()]"):
    assert item in host, item
def expr(pattern):
    found = re.findall(pattern, k)
    if len(found) != 1:
        raise ValueError(f"review dense expression {pattern}")
    return found[0]
r = int(expr(r"const uint base = group.x \* (\d+)u;"))
assert r in (4,8)
assert f"enc.dispatch((rows + {r-1}) / {r}, (n + 3) / 4, 1u64, NANO_PF_THREADS" in host
for item in (f"float4 acc[{r}] = {{}};", f"threadgroup float4 partial[{r} * 8];",
             "const uint rows = shape.x;", "const uint first = group.y * 4u;",
             "const uint4 offset = min(uint4(0, 1, 2, 3), last) * NP_DIM;",
             "x += first * NP_DIM;", "for (uint k = tid; k < NP_DIM; k += NP_THREADS)",
             "const float4 sum = simd_sum(acc[r]);", "if (lane == 0u) partial[r * 8u + sg] = sum;",
             "lane < 8u ? partial[sg * 8u + lane]", "if (lane <= last)",
             "total[lane & 3u]"):
    assert item in k, item
assert k.count(f"for (uint r = 0u; r < {r}u; ++r)") == 2
assert re.findall(r"x\[(.*?)\]",k) == ["offset."+axis+" + k" for axis in "xyzw"]
cond = "sg < 4u && " if r==4 else ""
assert "if ("+cond+"base + sg < rows)" in k
program = """
#include <assert.h>
typedef unsigned int uint;
typedef unsigned long long U;
uint nondet_uint(void);
#define min(a,b) ((a)<(b)?(a):(b))
enum { R=@R@, NP_DIM=3072 };
int main(void) {
    uint rows=nondet_uint(), tokens=nondet_uint(), gx=nondet_uint(), gy=nondet_uint();
    uint lane=nondet_uint(), sg=nondet_uint(), r=nondet_uint(), v=nondet_uint(), i=nondet_uint();
    __CPROVER_assume(rows>0 && tokens>0 && tokens<=32);
    __CPROVER_assume(gx<((U)rows+R-1)/R && gy<(tokens+3)/4);
    __CPROVER_assume(lane<32 && sg<8 && v<4 && r<R && i<12);
    uint k=i*256+sg*32+lane, base=gx*R, first=gy*4;
    assert(k<NP_DIM && base<rows && first<tokens);
    uint last=@LAST@;
    uint row=@ROW@;
    U wi=@WEIGHT@;
    assert(row<rows && wi<(U)rows*NP_DIM);
    uint token=first+min(v,last);
    assert(token<tokens && token*NP_DIM+k<tokens*NP_DIM);
    assert(r*8+sg<R*8);
    if (sg<R && base+sg<rows) {
        if (lane<8) assert(sg*8+lane<R*8);
        if (lane<=last) {
            U out=@OUT@;
            // Row and column individually over the complete uint domain.
            // Avoid a nonlinear comparison against rows*tokens.
            U begin=(U)(first+lane)*rows;
            assert(first+lane<tokens);
            assert(out==begin+(base+sg));
            assert(out>=begin && out-begin<rows);
            assert((first+lane)/4==gy && (base+sg)/R==gx);
            assert(lane==(lane&3));
        }
    }
    uint t=nondet_uint(), target=nondet_uint();
    __CPROVER_assume(t<tokens && target<rows);
    assert(t/4<(tokens+3)/4 && target/R<((U)rows+R-1)/R);
    assert(t%4<=min(3u,tokens-(t/4)*4-1u));
    assert((target/R)*R+target%R==target);
#ifdef COVER
    __CPROVER_cover(tokens==1 && rows==1 && r==R-1 && v==3);
    __CPROVER_cover(tokens==32 && rows==512 && row==511 && k==3071);
    __CPROVER_cover(tokens==3 && rows==72 && lane==2 && sg==R-1);
    __CPROVER_cover(tokens==2 && rows==24 && lane==1 && sg==0);
    __CPROVER_cover(rows==4294967295u && r==R-1 && base+r==4294967295u);
    __CPROVER_cover(tokens==31 && first==28 && last==2 && rows==511);
#endif
}
"""
for key, value in {
    "R":str(r),
    "LAST":expr(r"const uint last = (.*?);").replace("shape.y","tokens"),
    "ROW":expr(r"const uint row = (.*?);"),
    "WEIGHT":expr(r"weight\[(.*?)\]").replace("ulong(", "(U)("),
    "OUT":expr(r"y\[(.*?)\] = total").replace("ulong(", "(U)("),
}.items():
    program = program.replace("@"+key+"@", value)
Path(sys.argv[1]).write_text(program)
PY
"${CBMC:-cbmc}" "$work/dense.c" --unsigned-overflow-check
"${CBMC:-cbmc}" "$work/dense.c" -DCOVER --cover cover
