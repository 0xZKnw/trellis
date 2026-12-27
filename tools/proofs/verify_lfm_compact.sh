#!/bin/sh
# Q4 proposal dispatch. Extract the Blood host tile predicates and Metal
# template selection. Check each group, symbolic lane and output column.
# Does not model scale rounding or Metal SIMD scheduling.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-lfm-compact.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 -B - "$work/compact.c" <<'PY'
from pathlib import Path
import re
import sys
src = Path("engine/src/models/lfm3/draft_compact.blood").read_text()
rows = src.split("kernel void compact_rows(",1)[1].split("]]) {",1)[1].split("\n}",1)[0]
rows = rows.replace("threadgroup float4 stage[512];","")
rows = re.sub(r"compact_mul(?:_stage)?<(\d+),(\d+)(?:,(?:true|false))?>\([^;]+\);",
              r"return \1u * 16u + \2u;",rows)
assert "compact_mul" not in rows
tile, = re.findall(r"let tile = if (.+?) \{ batch \} else \{ 8u64 \}",src)
wide, dual = re.search(r"let ccols = if (.*?) \{\s*4u64\s*\} else if (.*?) \{\s*2u64",src).groups()
assert "out_rows / (8 * ccols), groups, 1, 256, 1, 1" in src
assert "uint base_col = (group.x * 8 + sg) * C;" in src
assert "uint first = group.y * B;" in src and "first + r < p.z" in src
prelude = """
#include <stdint.h>
#include <stdbool.h>
#include <assert.h>
typedef unsigned int uint;
uint nondet_u32(void);
typedef struct { uint y,z; } Grid;
static uint choose(Grid p) {
    @ROWS@
}
static void dispatch(void) {
    uint batch=nondet_u32(), out_rows=nondet_u32();
    __CPROVER_assume(batch>0 && batch<=16);
    __CPROVER_assume(out_rows>0 && out_rows%8u==0);
    uint tile=(@TILE@)?batch:8u;
    uint groups=(batch+tile-1u)/tile;
    uint ccols=(@WIDE@)?4u:(@DUAL@)?2u:1u;
    uint packed=choose((Grid){out_rows,batch});
    uint b=packed/16u, c=packed%16u;
    assert(ccols==c && out_rows%(8u*ccols)==0);
    assert((batch+b-1u)/b==groups);
    uint x=nondet_u32(), y=nondet_u32(), sg=nondet_u32(), k=nondet_u32();
    __CPROVER_assume(x<out_rows/(8u*ccols) && y<groups && sg<8u && k<c);
    uint col=(x*8u+sg)*c+k;
    assert(col<out_rows && y*b<batch);
    assert(col/c/8u==x && col%c==k && (col/c)%8u==sg);
    assert(groups*b>=batch && groups*b-b<batch);
#ifdef COVER
    __CPROVER_cover(batch==5 && out_rows==8 && b==8 && col==7);
    __CPROVER_cover(batch==4 && out_rows==2048 && c==4 && col==2047);
    __CPROVER_cover(batch==8 && out_rows==512 && c==2);
    __CPROVER_cover(batch==15 && y==1 && c==1);
    __CPROVER_cover(batch==16 && y==1 && c==2 && out_rows==512 && col==511);
#endif
}
"""
for k, v in {"ROWS":rows, "TILE":tile, "WIDE":wide, "DUAL":dual}.items():
    prelude = prelude.replace("@"+k+"@",v.replace("u64","u"))
program=prelude+"""
int main(void) {
    dispatch();
}
"""
Path(sys.argv[1]).write_text(program)
PY
"${CBMC:-cbmc}" "$work/compact.c" --unsigned-overflow-check --unwind 5 --unwinding-assertions
"${CBMC:-cbmc}" "$work/compact.c" -DCOVER --cover cover --unwind 5
