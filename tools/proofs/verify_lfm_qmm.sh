#!/bin/sh
# Extract the host selector, MCG dispatch and indices for one SIMD lane of an
# LFM3 verification projection. No assumption about the proposal accept rate.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-lfm-qmm.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 -B - "$work/rows.c" <<'PY'
from pathlib import Path
import re
import sys
root = Path("engine/patches/exl3")
shader = (root/"kernels.blood").read_text()
host = (root/"exl3.blood").read_text().split("fn Kernels.qmm_impl(",1)[1].split("\n}",1)[0]
def let(key):
    return re.search("let "+key+" = (.*)",host)[1]

assert "if use_coal || fractional" in host and "let fractional = m.book == 2" in host
assert "else if batch <= 4 { 4u64 } else if batch <= 8 { 8u64 }" in let("per_group")
assert "let cgroups = m.cols / 16" in host and "let bgroups = (batch + per_group - 1) / per_group" in host
assert "enc.dispatch(bgroups * cgroups, 1, 1, 256, 1, 1)" in host
assert "if per_group == 4 { k.qmm4c_pipe } else if per_group == 8 { k.qmm8c_pipe }" in host

def body(name):
    return shader.split("void "+name+"(",1)[1].split(") {",1)[1].split("\n}",1)[0]

def dispatch(group):
    s = body(f"qmm{group}c")
    assert f"threadgroup float shared[512 * {group}];" in s
    lines = []
    for n, rows in re.findall(r"if \(m.book == 1 && m.batch == (\d+)u\) \{\s+qmm_coal_rows<(\d+), true>\(packed, x, y, m, gid, simd, lane, shared\);\s+return;",s):
        lines.append(f"if (m.book==1 && m.batch=={n}u) return {rows}u;")
    assert len(lines)==s.count("qmm_coal_rows<")-1
    assert s.endswith(f"qmm_coal_rows<{group}>(packed, x, y, m, gid, simd, lane, shared);")
    return "\n".join(lines)+f"\n    return {group}u;"

sel = body("qmm_coal_rows")
assert sel.count("if (complete || b0 + R <= m.batch)")==5
assert "uint b0 = bgroup * R" in sel and "uint bgroup = gid / cgroups" in sel
kernel=body("qmm_coal_fast")
assert kernel.count("if (all_rows || b0 + b < m.batch)")==3
assert "t += 8, w += stride, xp += 64" in kernel and "xb[0], xb[4]" in kernel
def expr(key):
    v, = re.findall(r"\b"+key+r" = ([^;]+);",kernel)
    return v
indices = re.findall(r"shared\[([^\]]+)\]",kernel)
assert len(indices)==4
program=f"""
#include <stdint.h>
#include <stdbool.h>
#include <assert.h>
typedef unsigned int uint;
typedef struct {{uint rows,cols,book,rate2,batch;}} Shape;
uint nondet_u32(void);
static uint four(Shape m) {{
    {dispatch(4)}
}}
static uint eight(Shape m) {{
    {dispatch(8)}
}}
int main(void) {{
    uint batch=nondet_u32(), Rate=nondet_u32();
    Shape m={{nondet_u32(),nondet_u32(),1u,2u*(Rate&15u),batch}};
    __CPROVER_assume(Rate>=4u && Rate<=8u && batch>=2u && batch<=7u);
    __CPROVER_assume(m.rows>=128u && m.rows<=8192u && m.rows%128u==0);
    __CPROVER_assume(m.cols==512u || m.cols==1024u || m.cols==2048u);
    bool fast={let("fast")};
    bool wide={let("wide")};
    assert({let("use_coal")});
    uint per=batch<=4u?4u:8u;
    assert((batch+per-1u)/per==1u);
    uint R=per==4u?four(m):eight(m), b0=0u;
    assert(R<=per && R>=batch && (R==per || R==batch));
    uint b=nondet_u32();
    __CPROVER_assume(b<8u);
    bool all_rows=R<per || b0+R<=batch;
    bool live=b<R && (all_rows || b0+b<batch);
    assert(live==(b<batch));
    if (!live) return 0;
    uint lane=nondet_u32(), simd=nondet_u32(), tile=nondet_u32(), i=nondet_u32();
    __CPROVER_assume(lane<32u && simd<8u && tile<m.cols/16u && i<m.rows/128u);
    uint col_tile=tile;
    uint r={expr("r")}, c={expr("c")}, t0={expr("t0")};
    uint Mul1=0u, words={expr("words")}, col_tiles={expr("col_tiles")}, row_pairs={expr("row_pairs")};
    uint x=0u, packed=0u, w={expr("w")}, xp={expr("xp")}, stride={expr("stride")};
    w+=i*stride;
    xp+=i*64u;
    uint xb={expr("xb")}, l_old={expr("l_old")};
    assert(w+words<=m.rows*m.cols*Rate/32u);
    assert(xb+4u<batch*row_pairs);
    assert(xb==b*row_pairs+(i*8u+simd)*8u+r);
    uint lo={indices[0]}, hi={indices[1]}, a={indices[2]}, z={indices[3]};
    assert(lo<hi && hi<512u*R && a<z && z<512u*R);
    assert(lo%32u==4u*simd+r && lo/32u/R==c);
    assert(a%32u==lane && a/32u/R==simd);
    uint base={expr("base")};
    assert(base+8u<m.cols*batch && base/m.cols==b);
#ifdef COVER
    __CPROVER_cover(batch==2 && b==1 && R==2);
    __CPROVER_cover(batch==3 && b==2 && R==3);
    __CPROVER_cover(batch==4 && b==3 && R==4 && m.cols==512);
    __CPROVER_cover(batch==5 && b==4 && all_rows && R==5);
    __CPROVER_cover(batch==6 && b==5 && all_rows && R==6);
    __CPROVER_cover(batch==7 && b==6 && R==7 && base+8u==7u*2048u-1u);
#endif
}}
"""
Path(sys.argv[1]).write_text(program)
PY
"${CBMC:-cbmc}" "$work/rows.c" --unsigned-overflow-check
"${CBMC:-cbmc}" "$work/rows.c" -DCOVER --cover cover
