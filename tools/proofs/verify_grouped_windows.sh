#!/bin/sh
# One of two consecutive words-only tiles, any lane and one of its eight
# overlapping 16-bit states. Metal SIMD and little-endian loads use their
# documented semantics. Input memory is arbitrary. No FP or timing claims.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-k2-windows.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 - "$work/windows.c" <<'PY'
from pathlib import Path
import re
import sys

source = Path("engine/src/shared/grouped.blood").read_text()
def body(name):
    return " ".join(source.split(name+"(",1)[1].split(") {",1)[1].split("\n}",1)[0].split())

fetch = body("grouped_k2_words")
pair = body("grouped_k2_windows")
for call, count in [
    ("words = grouped_k2_words(w, lane);", 4),
    ("words = nwords;", 2),
    ("uint2 windows = grouped_k2_windows(words, lane);", 4),
    ("grouped_fast_weights_k2(windows.x);", 4),
    ("grouped_fast_weights_k2(windows.y);", 4),
]:
    assert source.count(call) == count
for j in range(8):
    assert f"ushort s{j} = ushort(lo >> {16 - 2*j}u);" in source

assert "device const ushort* p = reinterpret_cast<device const ushort*>(w);" in fetch
assert fetch.endswith("return ushort4(p[i], p[32u + i], p[j], p[32u + j]);")
assert pair.startswith("return ")
indices = fetch.split("; ",1)[1].split("return ")[0].replace("uint j =", "uint second =")
expr = pair[7:].replace("uint2(words.xy)", "a").replace("uint2(words.zw)", "b")
prologue = """
uint halfword(uint w[32],uint pos) {
    assert(pos<64u);
    return (uint16_t)(w[pos/2u] >> ((pos%2u)*16u));
}
"""
reader = f"""
    {indices}
    assert(i<32u && second<32u);
    uint a = halfword(w, 32u*tile+i);
    uint b = halfword(w, 32u*tile+second);
    uint window = {expr}
"""

program = """
#include <assert.h>
#include <stdint.h>
typedef unsigned int uint;
uint nondet_u32(void);

@PROLOGUE@

int main(void) {
    uint w[32]={@WORDS@};
    uint lane=nondet_u32(), tile=nondet_u32(), j=nondet_u32();
    __CPROVER_assume(lane < 32u && tile < 2u && j < 8u);
    @READER@
    uint state=(uint16_t)(window >> (16u-2u*j));

    // The first state contains 14 bits of history and two new bits.
    uint first=(512u+16u*lane+2u*j-14u)%512u;
    uint start=first/32u;
    uint base=tile*16u;
    uint64_t bits=((uint64_t)w[base+start]<<32) | w[base+(start+1u)%16u];
    uint ref=(uint16_t)(bits >> (48u-first%32u));
    assert(state==ref);
#ifdef COVER
    __CPROVER_cover(lane==0 && j==0 && tile==0);
    __CPROVER_cover(lane==0 && j==7 && tile==1);
    __CPROVER_cover(lane==31 && j==0 && tile==1);
    __CPROVER_cover(lane==31 && j==7 && tile==0);
    __CPROVER_cover(first%32u>16u && start!=15u);
    __CPROVER_cover(first%32u==16u && tile==1);
#endif
}
"""
program = program.replace("@WORDS@", ",".join(["nondet_u32()"]*32))
Path(sys.argv[1]).write_text(program.replace("@READER@",reader).replace("@PROLOGUE@",prologue))
PY
"${CBMC:-cbmc}" "$work/windows.c"
"${CBMC:-cbmc}" "$work/windows.c" -DCOVER --cover cover
