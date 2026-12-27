#!/bin/sh
# Check the addressing expressions extracted from the actual Metal verifier.
# This is a bounded check of the two LFM3 shapes, not a proof of float results.
set -eu
cd "$(dirname "$0")/../.."
cbmc=${CBMC:-cbmc}
"$cbmc" --version
mkdir -p .bench
work=$(mktemp -d .bench/dflash-proof.XXXXXX)
echo "Reports in $PWD/$work"

python3 - "$work/addresses.c" <<'PY'
from pathlib import Path
import re
import sys

source = Path("engine/patches/exl3/kernels.blood").read_text()
kernel = source.split("inline void verify_tiles(", 1)[1]
window = source.split("inline FastWindow fast_window(uint c, uint r) {", 1)[1].split("}", 1)[0]

def expr(lhs):
    (rhs,) = re.findall(r"\b" + re.escape(lhs) + r" = ([^;]+);", kernel)
    return rhs

assert "v[0], v[4]" in kernel
assert "y[col] = half(s.x);" in kernel and "y[col + 8u] = half(s.y);" in kernel
assert "if (r == 0u)" in kernel and "full ||" not in kernel
assert "t < m.rows / 16u" in kernel and kernel.count("i < R;") == 2
host = Path("engine/patches/exl3/exl3.blood").read_text()
assert "if decode_order && (batch < 2 || batch > 7 || !m.project_fused_supported())" in host
selector = kernel.split("inline void verify_rows(",1)[1].split(") {",1)[1].split("\n}",1)[0]
selector, substitutions = re.subn(r"verify_tiles<K, (\d+)>\(packed, x, y, m, tile, lane\)", r"R = \1", selector)
assert substitutions == 6 and "switch (m.batch)" in selector

Path(sys.argv[1]).write_text(f"""
#include <assert.h>
#include <stdbool.h>
typedef unsigned int uint;
typedef struct {{ uint offset, i0, i1, i2; bool third; }} FastWindow;
static FastWindow fast_window(uint K, uint c, uint r) {{
{window}
}}
extern uint nondet_uint(void);
int main(void) {{
    struct {{ uint rows, cols, batch; }} m = {{2048, nondet_uint(), nondet_uint()}};
    uint K = nondet_uint(), group = nondet_uint(), simd = nondet_uint(), lane = nondet_uint();
    uint i = nondet_uint(), t = nondet_uint();
    __CPROVER_assume(m.cols == 6144 || m.cols == 7680);
    __CPROVER_assume(K >= 4 && K <= 8 && m.batch >= 2 && m.batch <= 7);
    __CPROVER_assume(group < m.cols / 64 && simd < 4 && lane < 32);
    __CPROVER_assume(t < m.rows / 16);
    uint R = 0;
    {selector}
    assert(R == m.batch);
    __CPROVER_assume(i < R);
    const uint r = {expr("r")}, c = {expr("c")};
    const uint tile = {expr("tile")}, stride = {expr("stride")};
    const uint packed = 0, x = 0;
    const uint start = {expr("w")};
    const uint input = {expr("v")};
    const uint col = {expr("col")};
    FastWindow f = fast_window(K, c, r);
    uint words = m.rows * m.cols * K / 32u;
    assert(tile < m.cols / 16 && i < m.batch);
    assert(f.i0 < 8 * K && f.i1 < 8 * K && f.i2 < 8 * K);
    assert(start + f.i0 < words && start + f.i1 < words);
    assert(!f.third || start + f.i2 < words);
    assert(input >= i * m.rows / 2 && input + 4 < (i + 1) * m.rows / 2);
    assert(col >= i * m.cols && col + 8 < (i + 1) * m.cols);
    // Invert the store index to check that no two active writers alias.
    if (r == 0) {{
        assert((col % m.cols) / 16 == 4 * group + simd);
        assert(col % 16 == lane / 4 && (col + 8) % 16 == lane / 4 + 8);
        assert(col / m.cols == i && (col + 8) / m.cols == i);
    }}
#ifdef CHECK_COVERAGE
    __CPROVER_cover(m.cols == 6144 && i == 1 && m.batch == 2 && r == 0);
    __CPROVER_cover(m.cols == 7680 && i == 3 && R == 4 && lane == 31);
    __CPROVER_cover(R == 3 && i == 2);
    __CPROVER_cover(R == 5 && i == 4);
    __CPROVER_cover(R == 6 && i == 5);
    __CPROVER_cover(K == 8 && f.third && t == 127 && i == 6);
    __CPROVER_cover(K == 4 && t == 0 && lane == 0 && group == 0);
    __CPROVER_cover(col + 8 == 7 * 7680 - 1 && r == 0);
#endif
}}
""")
PY
check_addresses() {
    "$cbmc" --arch arm64 --os macos --unwind 1 --slice-formula \
        "$@" "$work/addresses.c"
}
if ! check_addresses --unwinding-assertions > "$work/proof.log" 2>&1; then
    tail -25 "$work/proof.log"
    exit 1
fi
tail -2 "$work/proof.log"
check_addresses --cover cover -DCHECK_COVERAGE > "$work/coverage.log" 2>&1
grep '8 of 8 covered' "$work/coverage.log"
