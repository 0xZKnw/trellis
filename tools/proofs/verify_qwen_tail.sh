#!/bin/sh
# Execute the actual MSL slot arithmetic as scalar C, without requiring Metal.
# Pass --cbmc to also check every bounded input symbolically.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-tail.XXXXXX")
trap 'rm -rf "$work"' EXIT
python3 - "$work/slots.c" <<'PY'
from pathlib import Path
import sys

source = Path("engine/src/models/qwen4/q4_mix.blood").read_text()
kernel = source.split("kernel void q4m_long_index_tail(", 1)[1].split("\n}", 1)[0]
body = kernel.split("]]) {", 1)[1].split("uint off =", 1)[0]
assert "raw + ulong(row) * 128ul + off" in kernel
assert "itail + ulong(k) * 128ul + off" in kernel
assert "uint off = lane * 4u;" in kernel

Path(sys.argv[1]).write_text("""
#include <stdint.h>
#include <assert.h>
#include <stdio.h>
typedef uint32_t uint;
static void select_slot(const uint p[2], uint k, uint *source) {
""" + body + """
    *source = row;
}
static void check(uint pending, uint rows, uint k, uint lane) {
    uint n = (pending + rows) % 4;
    uint p[2] = {rows, n};
    uint src = 4096u;
    select_slot(p, k, &src);
    uint pos = (pending + rows) / 4 * 4 + k;
    int write = k < n && pos >= pending;
#ifndef SYMBOLIC
    if (!write && src != 4096u) {
        fprintf(stderr, "pending=%u rows=%u slot=%u invalid source=%u\\n", pending, rows, k, src);
    }
#endif
    if (write) {
        assert(src < rows);
        assert(src + pending == pos);
        assert(src * 128 + lane * 4 + 3 < rows * 128);
        assert(k * 128 + lane * 4 + 3 < 4 * 128);
    } else {
        assert(src == 4096u);
        assert(k >= n || k < pending);
    }
#ifdef COVER
    __CPROVER_cover(write && rows == 128 && lane == 31);
    __CPROVER_cover(!write && pending == 1 && rows == 1 && k == 0);
    __CPROVER_cover(write && pending == 1 && rows == 1 && k == 1);
#endif
}
#ifdef SYMBOLIC
extern uint nondet_uint(void);
int main(void) {
    uint pending = nondet_uint(), rows = nondet_uint();
    uint k = nondet_uint(), lane = nondet_uint();
    __CPROVER_assume(pending < 4 && rows >= 1 && rows <= 128);
    __CPROVER_assume(k < 4 && lane < 32);
    check(pending, rows, k, lane);
}
#else
int main(void) {
    for (uint p = 0; p < 4; ++p)
        for (uint rows = 1; rows <= 128; ++rows)
            for (uint k = 0; k < 4; ++k)
                for (uint lane = 0; lane < 32; ++lane)
                    check(p, rows, k, lane);
    puts("65536 tail and lane checks passed");
}
#endif
""")
PY
"${CC:-cc}" -std=c17 -Wall -Wextra -Werror -fsanitize=undefined "$work/slots.c" -o "$work/check"
"$work/check"
if [ "${1:-}" = --cbmc ]; then
    "${CBMC:-cbmc}" "$work/slots.c" -DSYMBOLIC --bounds-check --pointer-check --unsigned-overflow-check
    "${CBMC:-cbmc}" "$work/slots.c" -DSYMBOLIC -DCOVER --cover cover
fi
