#!/bin/sh
# Check the tile schedule in the production embedding GEMM. MPP operations are
# modeled as accesses to logical tiles, not as implementations of Metal math.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-embed-gemm.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 - "$work/tiles.c" <<'PY'
import re
import subprocess
import sys
from pathlib import Path

src = Path("engine/src/models/embedding/embed_model.blood").read_text()
# One decision controls the two libraries and the in-place conversion of
# the dense projection buffers. Other weights retain their BF16 storage.
assert "let layout = emb_layout(cfg, dir)" in src
assert "let lib = emb_library(dev, layout.cls_half)?" in src
assert "let gemm_pipe = emb_mpp_pipeline(dev, layout.cls_half)?" in src
assert "if layout.cls_half { emb_cast_layers(dev, lib, queue, layers.view_of())? }" in src
assert "mean_pooling: layout.mean_pooling," in src
assert "if cls_half { mpp_opts.set_fast_math(false) }" in src
mpp = src.split('priv const EMB_MPP_MSL: str = r#"', 1)[1].split('"#', 1)[0]
raw = "\n".join(line for line in mpp.splitlines() if not line.startswith("#include"))


def preprocess(*flags):
    shader = subprocess.check_output(
        ["clang", "-E", "-P", "-x", "c++", *flags, "-"], text=True, input=raw
    )
    return shader.split("kernel void emb_gemm_mpp(", 1)[1].split("\n}", 1)[0]


kernel = preprocess()
cls = preprocess("-DEMB_CLS_HALF")
# CLS delegates the full K extent to one MPP operation. Check the NT view
# origins and logical extents. Hardware tests check the implementation.
barrier = "threadgroup_barrier(mem_flags::mem_device);"
before, multiply, after = cls.split(barrier)
assert before.count("if (mode == 1u)") == 1
assert before.count("half carry[16];") == 1
assert "if (m0 >= M || n0 >= N) return;" in before
assert "constexpr int TM = 32;" in before and "constexpr int TN = 64;" in before
assert "int m0 = int(g.y) * TM;" in before and "int n0 = int(g.x) * TN;" in before
assert "int M = int(cfg.x);" in before and "int K = int(cfg.y);" in before and "int N = int(cfg.z);" in before
layout = " ".join(before.split())
assert "tA( const_cast<device half *>(x), dextents<int, 2>{K, M}, array<int, 2>{1, K});" in layout
assert "tB( const_cast<device half *>(w), dextents<int, 2>{K, N}, array<int, 2>{1, K});" in layout
assert "tC( y, dextents<int, 2>{N, M}, array<int, 2>{1, N});" in layout
assert "auto c_slice = tC.slice(n0, m0);" in before
assert "TM, TN, static_cast<int>(metal::dynamic_extent), false, true, false," in multiply
assert "matmul2d_descriptor::mode::multiply);" in multiply
assert "matmul2d<desc, execution_simdgroups<4>> full;" in multiply
assert cls.count(".run(") == 1 and "full.run(left, right, c_slice);" in multiply
(ak, am), = re.findall(r"auto left = tA\.slice\(([^,]+), ([^)]+)\);", multiply)
(bk, bn), = re.findall(r"auto right = tB\.slice\(([^,]+), ([^)]+)\);", multiply)
for phase in (before, after):
    assert phase.count("for (uint j = 0u; j < 16u; ++j)") == 1
    assert phase.count("if (row < cfg.x && col < cfg.z)") == 1
assert "half dot = half(y[index]);" in after and "y[index] = mode == 1u ?" in after
assert "float(carry[j])" in after
assert "if (gid < count) bits[gid] = " in src
assert "let count = matrix.length() / 2u64" in src
assert "enc.dispatch((count + 255u64) / 256u64, 1, 1, 256, 1, 1)?" in src


def expression(phase, var):
    expr, = re.findall(r"\b" + var + " = ([^;]+);", phase)
    return expr


load, = re.findall(r"carry\[j\] = half\(y\[([^]]+)\]\);", before)
# Model one arbitrary per-thread iteration at both barriers. The inverse
# determines its thread and iteration uniquely for every logical tile cell.
edge = f"""
#include <stdint.h>
#include <assert.h>
typedef uint32_t uint;
typedef uint64_t ulong;
#define uint(x) ((uint)(x))
#define ulong(x) ((ulong)(x))
extern uint nondet_uint(void);
int main(void) {{
    struct {{ uint x,z; }} cfg = {{nondet_uint(),nondet_uint()}};
    uint tid=nondet_uint(), j=nondet_uint(), gx=nondet_uint(), gy=nondet_uint();
    __CPROVER_assume(cfg.x>0 && cfg.x<=2048 && cfg.z>0 && cfg.z<=4608);
    __CPROVER_assume(tid<128u && j<16u && gx<(cfg.z+63u)/64u && gy<(cfg.x+31u)/32u);
    uint n0=gx*64u, m0=gy*32u;
    uint K=nondet_uint(), depth=nondet_uint();
    __CPROVER_assume(K>0 && K<=4608 && depth<K);
    uint ak={ak}, bk={bk}, am={am}, bn={bn};
    assert(ak==0 && bk==0 && am==m0 && bn==n0);
    assert(ak+depth==depth && bk+depth==depth);
    assert(am<cfg.x && bn<cfg.z);
    uint row0={expression(before,"row0")}, col={expression(before,"col")};
    uint row={expression(before,"row")};
    assert(row==({expression(after,"row")}));
    assert(row/32u==gy && col/64u==gx);
    assert((row%32u)/2u==j && (row&1u)*64u+col%64u==tid);
    if (row<cfg.x && col<cfg.z) {{
        ulong index={expression(after,"index")};
        assert(index==({load}) && index==ulong(row)*cfg.z+col);
        assert(index<2048u*4608u);
    }}
    uint count=nondet_uint(), gid=nondet_uint();
    __CPROVER_assume(count>0 && count<=750000000u);
    __CPROVER_assume(gid < 256u*((count+255u)/256u));
    if (gid<count) assert(2u*gid+1u<2u*count);
#ifdef COVER
    __CPROVER_cover(cfg.x==33 && cfg.z==65 && row==32 && col==64 && gid==count-1u);
    __CPROVER_cover(cfg.x==33 && cfg.z==65 && row==63 && col==127 && gid>=count);
    __CPROVER_cover(cfg.x==2048 && cfg.z==4608 && row==2047 && col==4607 && depth==4607);
    __CPROVER_cover(cfg.x==1 && cfg.z==1 && row==0 && col==0 && K==17 && depth==16);
#endif
}}
"""
Path(sys.argv[1]).with_name("epilogue.c").write_text(edge)

assert "enc.dispatch((n + 63u64) / 64u64, (rows + 31u64) / 32u64, 1u64, 128u64, 1u64, 1u64)?" in src
assert "auto c_slice = tC.slice(n0, m0);" in kernel
assert "tC.slice<" not in kernel
assert kernel.count("matmul2d_descriptor::mode::multiply);") == 1
assert kernel.count("matmul2d_descriptor::mode::multiply_accumulate);") == 2

header = """
#include <stdint.h>
#include <assert.h>
typedef uint32_t uint;
extern uint nondet_uint(void);
int main(void) {
    // All model tiles, including partial last tiles on each axis.
    int M = (int)(nondet_uint() & 4095u);
    int N = (int)(nondet_uint() & 8191u);
    int K = (int)(nondet_uint() & 8191u);
    __CPROVER_assume(M > 0 && M <= 2048 && N > 0 && N <= 4608 && K > 0 && K <= 4608);
    int row = (int)(nondet_uint() & 2047u);
    int col = (int)(nondet_uint() & 8191u);
    int depth = (int)(nondet_uint() & 8191u);
    __CPROVER_assume(row < M && col < N && depth < K);
    uint mode = nondet_uint() & 1u;
    int gx = col / 64, gy = row / 32;
    assert(gx < (N + 63) / 64 && gy < (M + 31) / 32);
"""
tile = kernel[kernel.index("constexpr int TM"):kernel.index("if (m0 >=")]
tile = tile.replace("constexpr ", "").replace("int(g.y)", "gy").replace("int(g.x)", "gx")
setup = """
    assert(m0 <= row && row < m0 + TM && m0 < M);
    assert(n0 <= col && col < n0 + TN && n0 < N);
    int count = 0, hits = 0, overwrites = 0;
"""
schedule = kernel[kernel.index("if (mode =="):]
# Replace tensor and descriptor operations, preserving branch and loop bounds.
for name in ("op", "op0"):
    a = schedule.index("constexpr auto")
    b = schedule.index(">> " + name + ";", a)
    schedule = schedule[:a] + schedule[schedule.index(";", b) + 1:]
schedule = schedule.replace("matmul2d<desc_acc, execution_simdgroups<4>> op1;", "")
step = """
        assert(a == b && a == count * TK && a < K);
        hits += (a <= depth && depth < a + TK);
        ++count;"""
for code, model, number in (
    ("auto a0 = tA.slice(0, m0);", "int a0 = 0;", 1),
    ("auto b0 = tB.slice(0, n0);", "int b0 = 0;", 1),
    ("op0.run(a0, b0, c_slice);", """
        assert(mode == 0 && a0 == b0 && a0 == 0);
        ++overwrites;
        hits += depth < TK;
        ++count;""", 1),
    ("auto a_slice = tA.slice(k0, m0);", "int a = k0;", 2),
    ("auto b_slice = tB.slice(k0, n0);", "int b = k0;", 2),
    ("op.run(a_slice, b_slice, c_slice);", step, 1),
    ("op1.run(a_slice, b_slice, c_slice);", step, 1),
):
    assert schedule.count(code) == number, code
    schedule = schedule.replace(code, model)

checks = """
    assert(count == (K + 31) / 32);
    assert(hits == 1);
    assert(overwrites == (int)(mode == 0));
#ifdef COVER
    __CPROVER_cover(M == 2048 && N == 4608 && depth == 4607 && mode == 1);
    __CPROVER_cover(M == 1 && N == 1 && K == 1 && mode == 0);
    __CPROVER_cover(row == 32 && col == 64 && K == 99 && depth == 98 && mode == 1);
#endif
}
"""
Path(sys.argv[1]).write_text(header + tile + setup + schedule + checks)
PY
"${CBMC:-cbmc}" "$work/tiles.c" --unwind 145 --unwinding-assertions --unsigned-overflow-check
"${CBMC:-cbmc}" "$work/tiles.c" -DCOVER --unwind 145 --cover cover
"${CBMC:-cbmc}" "$work/epilogue.c" --unwinding-assertions --unsigned-overflow-check
"${CBMC:-cbmc}" "$work/epilogue.c" -DCOVER --cover cover
