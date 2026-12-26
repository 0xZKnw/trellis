#!/bin/sh
# Replay the Metal reduction with each SIMD group running from one barrier
# to the next before any other group. Symbolically check scratch separation.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-qwen-argmax.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 -B - "$work/argmax.c" <<'PY'
from pathlib import Path
import re
import sys

source = Path("engine/src/models/qwen4/q4_mtp.blood").read_text()
kernel = source.split("kernel void q4mtp_argmax_rows(", 1)[1].split("\n}", 1)[0]
before, middle, after = kernel.split("threadgroup_barrier(mem_flags::mem_threadgroup);")
scratch = "\n".join(re.findall(r"threadgroup ((?:uint|float) \w+\[\d+\];)", before))
maximum = middle.split("if (want_lp", 1)[0]
publish = middle.split("float wse = simd_sum(se);", 1)[1]
slot = publish.split("if (lane == 0u) ", 1)[1].split(" = wse;", 1)[0]
sum_loop = after.split("if (tid == 0u) {", 1)[1].split("out[", 1)[0]
assert "sv[sg] = wmax;" in before and "si[sg] = widx;" in before
assert "exp(r[i] - gm)" in middle and "i += 256u" in middle
assert slot.replace("[sg]", "[k]") in sum_loop
Path(sys.argv[1]).write_text(f"""
#include <assert.h>
#ifndef SYMBOLIC
#include <math.h>
#include <stdio.h>
#endif
typedef unsigned int uint;
#ifdef SYMBOLIC
extern uint nondet_uint(void);
int main(void) {{
    {scratch}
    uint sg=nondet_uint(), k=nondet_uint(), lane=nondet_uint();
    __CPROVER_assume(sg < 8 && k < 8 && lane < 32);
    float wse=1.0f;
    sv[k]=4.0f;
    si[k]=32u;
    {publish}
    assert(&{slot} != &sv[k]);
    assert((void*)&{slot} != (void*)&si[k]);
    assert(sv[k]==4.0f && si[k]==32u);
    if (lane==0) assert({slot}==1.0f);
#ifdef COVER
    __CPROVER_cover(sg==1 && k==1 && lane==0);
    __CPROVER_cover(sg==7 && k==0 && lane==31);
    __CPROVER_cover(sg==7 && k==7 && lane==0);
#endif
}}
#else
static uint checked;
static void run(const uint order[8]) {{
    // 256 logits, all -128 except r[0]=2 and r[32]=4.
    const float peaks[8]={{2,4,-128,-128,-128,-128,-128,-128}};
    {scratch}
    for (uint s=0; s<8; ++s) {{ sv[s]=peaks[s]; si[s]=s*32; }}
    uint result=0;
    for (uint step=0; step<8; ++step) {{
        uint sg=order[step], lane=0;
        {maximum}
        if (sg==0) result=gi;
        float wse=expf(peaks[sg]-gm)+31.0f*expf(-128.0f-gm);
        {publish}
    }}
    {sum_loop}
    float lp=-logf(total_se);
    if (result!=32 || !(fabsf(lp+log1pf(expf(-2.0f)))<1e-6f)) {{
        fprintf(stderr,"first group %u, token %u, logprob %.8f (expected 32, -0.12692801)\\n",order[0],result,lp);
        assert(0);
    }}
    ++checked;
}}
static void enumerate(uint order[8], uint count, uint used) {{
    if (count==8) {{ run(order); return; }}
    for (uint s=0; s<8; ++s) if (!(used&(1u<<s))) {{
        order[count]=s;
        enumerate(order,count+1,used|(1u<<s));
    }}
}}
int main(void) {{
    uint order[8];
    enumerate(order,0,0);
    assert(checked==40320);
    puts("40320 orders of 8 SIMD groups passed");
}}
#endif
""")
PY
clang -std=c17 -O1 -Wall -Wextra -Werror -fsanitize=address,undefined "$work/argmax.c" -o "$work/check"
"$work/check"
if [ "${1:-}" = --cbmc ]; then
    "${CBMC:-cbmc}" "$work/argmax.c" -DSYMBOLIC --bounds-check --pointer-check --unsigned-overflow-check --unwinding-assertions
    "${CBMC:-cbmc}" "$work/argmax.c" -DSYMBOLIC -DCOVER --cover cover
fi
