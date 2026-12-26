#!/bin/sh
# Two scalar scores exercise all float classes and ties. No SIMD/Metal scheduling modeled.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-qwen-mtp-id.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 -B - "$work/ids.c" <<'PY'
from pathlib import Path
import re
import sys
src = Path("engine/src/models/qwen4/q4_mtp.blood").read_text()
kernel = src.split("kernel void q4mtp_argmax_rows(",1)[1].split("\n}",1)[0]
body = kernel.split("for (uint i = tid; i < vocab; i += 256u) {",1)[1].split("\n    }",1)[0]
end = "if (want_lp" + kernel.split("if (want_lp",1)[1].split("    float se",1)[0]
check = src.split("priv fn q4mtp_checked_index(",1)[1].split("\n}",1)[0]
sentinel, bounds = [g.replace("u32","u").replace("id.to_u64()","(unsigned long)id") for g in re.findall(r"if (.*) \{",check)]
assert src.index("q4mtp_checked_index(read_u32_le(top_bytes), vocab)?") < src.index("c.token_ids[top_idx.to_u64()]")
assert "greedy.push(q4mtp_checked_index(id, Q4MD_VOCAB)?)" in src
Path(sys.argv[1]).write_text(f"""
#include <assert.h>
#include <math.h>
typedef unsigned int uint;
extern uint nondet_uint(void);
static void winner(float r[2], uint want_lp, uint out[1], float logprob[1]) {{
    float best_v=-INFINITY;
    uint best_i=0;
    for (uint i=0;i<2;++i) {{
        {body}
    }}
    float gm=best_v;
    uint gi=best_i;
    uint tid=0, out_off=0, row=0;
    {end}
    out[0]=gi;
}}
int main(void) {{
    union {{ uint bits; float f; }} a={{nondet_uint()}}, b={{nondet_uint()}};
    uint want=nondet_uint(), rows=nondet_uint(), id=nondet_uint();
    __CPROVER_assume(want<=1 && rows<=248320);
    float r[2]={{a.f,b.f}}, lp[1]={{-1.0f}};
    uint out[1]={{123}};
    winner(r,want,out,lp);
    uint invalid=(a.bits & 0x7f800000u)==0x7f800000u || (b.bits & 0x7f800000u)==0x7f800000u;
    if (invalid) {{
        assert(out[0]==0xffffffffu);
        if (want) assert(lp[0]==-INFINITY);
    }} else {{
        assert(out[0]==(b.f>a.f ? 1u : 0u));
    }}
    if (!want) assert(lp[0]==-1.0f);
    uint rejected=({sentinel}) || ({bounds});
    assert(rejected==(id>=rows));
#ifdef COVER
    __CPROVER_cover(a.bits==0x7fc00000u && out[0]==0xffffffffu && want);
    __CPROVER_cover(b.bits==0xff800000u && out[0]==0xffffffffu && !want);
    __CPROVER_cover(a.bits==0x80000000u && b.bits==0u && out[0]==0);
    __CPROVER_cover(rows==248320 && id==248319 && !rejected);
    __CPROVER_cover(rows==1 && id==1 && rejected);
#endif
}}
""")
PY
"${CBMC:-cbmc}" "$work/ids.c" --unwind 3 --unwinding-assertions --unsigned-overflow-check
"${CBMC:-cbmc}" "$work/ids.c" -DCOVER --unwind 3 --cover cover
