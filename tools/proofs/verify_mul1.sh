#!/bin/sh
# Extract the address expressions from both Mul1 specializations. Floating
# point equality is tested on Metal with TB_MUL1_PARITY=1.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-mul1.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 - "$work/lanes.c" <<'PY'
from pathlib import Path
import re
import sys

source = Path("engine/patches/exl3/kernels.blood").read_text()
def body(name):
    return source.split(f" {name}(", 1)[1].split("\n}", 1)[0]

def expr(text, name):
    return re.search(rf"\b{name} = ([^;]+);", text)[1]

v, m = body("qmv_coal16_fast"), body("qmm_coal_fast")
for name in ["r", "c", "t0", "words", "stride", "l_old"]:
    assert expr(v, name) == expr(m, name)
assert "t += 8, w += stride, xp += 64" in v and "t += 8, w += stride, xp += 64" in m
assert m.count("all_rows || b0 + b < m.batch") == 3
coal = body("coal_weights")
assert "const uint odd = (Rate + 1u) / 2u;" in coal
assert "uint lo = window(w, Rate, end);" in coal
assert "uint hi = Rate <= 10u ? lo >> Rate : window(w, Rate, end - Rate);" in coal
assert "half2 a = mul1_lookup_pair(ushort(hi >> odd), ushort(hi));" in coal
assert "half2 b = mul1_lookup_pair(ushort(lo >> odd), ushort(lo));" in coal
assert "lo = window(w, Rate, end + 2u * Rate);" in coal
assert "hi = Rate <= 10u ? lo >> Rate : window(w, Rate, end + Rate);" in coal
assert "out.lo = float4(fa.x, fa.y, fb.x, fb.y);" in coal
assert "out.hi = float4(fa.x, fa.y, fb.x, fb.y);" in coal
assert "return 0x6400u + (sums & 65535u) + (sums >> 16);" in body("mul1_half_bits")
assert "half2 h = as_type<half2>(h0 | (h1 << 16u));" in body("mul1_lookup_pair")
assert "return fma(h, as_type<half2>(0x1eee1eeeu), as_type<half2>(0xc931c931u));" in body("mul1_lookup_pair")
for rate in range(5, 9):
    full = f"qmm_coal_fast<R, {rate}, true, true>"
    partial = f"qmm_coal_fast<R, {rate}, false, true>"
    assert f"if (b0 + R <= m.batch)\n            {full}" in body("qmm_coal_rows")
    assert f"else\n            {partial}" in body("qmm_coal_rows")
assert "uint b0 = bgroup * R;" in body("qmm_coal_rows")
v_lo, v_hi = re.findall(r"partials\[(.*?)\] = acc", v)
m_lo, m_hi = re.findall(r"shared\[(.*?)\] = acc", m)
Path(sys.argv[1]).write_text(f"""
#include <assert.h>
#include <stdint.h>
typedef uint32_t uint;
static void check(uint Rate, uint simd, uint lane, uint b, uint iter, uint col_tiles, uint col_tile) {{
    const uint Mul1 = 1, R = 8, packed = 0, x = 0, row_pairs = 19968/2, b0 = 56;
    const uint r = {expr(v, 'r')}, c = {expr(v, 'c')}, t0 = {expr(v, 't0')};
    const uint l_old = {expr(v, 'l_old')};
    const uint words = {expr(v, 'words')}, stride = {expr(v, 'stride')};
    const uint t = t0, tile_row = t0 + iter * 8;
    const uint start = {expr(v, 'w')}, start_batch = {expr(m, 'w')};
    const uint xp = {expr(m, 'xp')}, xb = {expr(m, 'xb')};
    const uint xv = {expr(v, 'xp')};
    const uint end = {expr(body('coal_weights'), 'end')};
    // Invert the store permutation. Each result gets exactly one partial
    // per lane, in the same lane as the original uncoalesced dot product.
    assert(c < 8 && r < 4 && l_old < 32);
    assert((l_old / 4) == simd && c * 4 + l_old % 4 == lane);
    assert(({v_lo}) == c * 32 + l_old && ({v_hi}) == (c + 8) * 32 + l_old);
    assert(({m_lo}) == (c * 8 + b) * 32 + l_old);
    assert(({m_hi}) == ((c + 8) * 8 + b) * 32 + l_old && ({m_hi}) < 4096);
    assert(tile_row == l_old / 4 + 8 * iter);
    assert(xv + iter * 64 == tile_row * 8 + l_old % 4);
    assert(xb + iter * 64 == (b0 + b) * row_pairs + tile_row * 8 + l_old % 4);
    assert(xb + iter * 64 + 4 < (b0 + b + 1) * row_pairs);
    assert(end == ((c * 4 + l_old % 4) * 4 + 2) * Rate);
    assert(end > 0 && end + 2 * Rate <= words * 32);
    assert(start == start_batch && start + stride * iter == (tile_row * col_tiles + col_tile) * 4 * Rate);
    assert(start + stride * iter + words <= 1248 * col_tiles * 4 * Rate);
}}
#ifdef SYMBOLIC
extern uint nondet_uint(void);
int main(void) {{
    uint rate = nondet_uint(), simd = nondet_uint(), lane = nondet_uint(), b = nondet_uint();
    uint iter = nondet_uint(), cols = nondet_uint(), col = nondet_uint();
#ifndef COVERAGE
    __CPROVER_assume(rate == RATE && cols == COLS);
#endif
    __CPROVER_assume(rate >= 5 && rate <= 8 && simd < 8 && lane < 32 && b < 8);
    __CPROVER_assume(iter < 156 && col < cols);
    __CPROVER_assume(cols == 1 || cols == 16 || cols == 256 || cols == 416 || cols == 1248 || cols == 12632);
    uint batch=nondet_uint(), group=nondet_uint();
    __CPROVER_assume(batch>=1u && batch<=4294967295u/16u);
    __CPROVER_assume(group < (batch + 7u)/8u);
    uint b0 = group*8u;
    assert(b0 < batch);
    if (b0+8u <= batch) assert(b0+b < batch);
    else assert(batch-b0 < 8u);
    check(rate, simd, lane, b, iter, cols, col);
#ifdef COVERAGE
    __CPROVER_cover(b0==8u && batch==16u && b==7u);
    __CPROVER_cover(b0==8u && batch==9u && b==1u);
#endif
#ifdef COVERAGE
    __CPROVER_cover(rate == 5 && lane == 0 && simd == 0 && iter == 0 && col == 0);
    __CPROVER_cover(rate == 7 && lane == 31 && simd == 7 && iter == 155 && col == 415 && b == 7);
    __CPROVER_cover(rate == 8 && lane == 31 && col == 12631);
#endif
}}
#else
int main(void) {{
    for (uint rate = 5; rate <= 8; ++rate)
        for (uint i = 0; i < 256; ++i)
            for (uint b = 0; b < 8; ++b)
                for (uint j = 0; j < 156; ++j)
                    check(rate, i / 32, i % 32, b, j, 12632, j ? 12631 : 0);
}}
#endif
""")
PY
clang -std=c17 -O1 -Wall -Wextra -Werror -fsanitize=undefined,address "$work/lanes.c" -o "$work/lanes"
"$work/lanes"
if [ "${1:-}" = --cbmc ]; then
    for rate in 5 6 7 8; do
        for cols in 1 16 256 416 1248 12632; do
            "${CBMC:-cbmc}" "$work/lanes.c" -DSYMBOLIC -DRATE="$rate" -DCOLS="$cols" --unsigned-overflow-check
        done
    done
    "${CBMC:-cbmc}" "$work/lanes.c" -DSYMBOLIC -DCOVERAGE --cover cover
fi
