#!/bin/sh
# Check the tile schedule in the production embedding GEMM. MPP operations are
# modeled as accesses to logical tiles, not as implementations of Metal math.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-embed-gemm.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 - "$work/tiles.c" <<'PY'
import sys
from pathlib import Path

src = Path("engine/src/models/embedding/embed_model.blood").read_text()
kernel = src.split("kernel void emb_gemm_mpp(", 1)[1].split("\n}", 1)[0]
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
