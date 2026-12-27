#!/bin/sh
# Extract the GDP checkpoint stores, with the launch geometry checked below.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-gdp.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 -B - "$work/gdp.c" <<'PY'
from pathlib import Path
import re
import sys

root = Path("engine/src/models/nano")
src = (root / "nano_prefill.blood").read_text()
mtp = (root / "nano_mtp.blood").read_text()
long = (root / "nano_long.blood").read_text()
kernel = src.split("kernel void np_gdp_batch(", 1)[1].split("\n}", 1)[0]
assert "enc.dispatch(24u64, 1u64, 1u64, NANO_PF_THREADS, 1u64, 1u64)" in src
assert "NANO_PF_THREADS: u64 = 256u64" in src and "NMT_MAX_DEPTH: u64 = 2u64" in mtp
assert "const bool save = tt < shape.y;" in kernel and kernel.count("if (save)") == 4
assert "target = tt == 0u ? after_anchor : after_first" in kernel
assert "if retained < inputs.len()" in mtp
assert 'if retained == 1 { "mtp.gdp" } else { "mtp.gdp.2" }' in mtp
assert "offset + NANO_LONG_GDP_HISTORY_BYTES + NANO_LONG_GDP_STATE_BYTES" in src
assert "ordinal * (NANO_LONG_GDP_HISTORY_BYTES + NANO_LONG_GDP_STATE_BYTES)" in mtp
defs = "\n".join(re.findall(r"^#define NP_.*", src, re.M))
for k, expr in re.findall(r"pub const (NANO_LONG_GDP_\w+): u64 = (.*)", long):
    defs += "\n#define " + k + " (" + expr.replace("u64", "u") + ")"
def locals_for(branch):
    body = kernel.split("if (" + branch + ") {", 1)[1].split("const float", 1)[0]
    return "\n".join(re.findall(r"const uint [^;]+;", body))
history = re.findall(r"float[24]\*>\(target \+ (.+?)\) = (\w+);", kernel)
assert len(history) == 9 and history[:3] == history[3:6] == history[6:]
assert [v for _, v in history[:3]] == ["h1", "h2", "inp"]
assert [v for _, v in history] == re.findall(r"float[24]\*>\(history \+ .+?\) = (\w+);", kernel)
start, = re.findall(r"uint start = (.+?);", kernel)
idx, = re.findall(r"target\[([^]]+)\] = column\[i\]", kernel)
assert "#pragma clang fp contract(off)" in kernel
assert "for (uint j = 0u; j < 3u; ++j)" in kernel
assert "dot += sh_k[i] * v;" in kernel and "dot += next[i] * v;" in kernel
assert "sh_yraw[tid] = dot *" in kernel
assert kernel.index("dot += sh_k[i] * v;") < kernel.index("float change =") < kernel.index("dot += next[i] * v;")
key, = re.findall(r"float\* kj = ([^;]+);", kernel)
follow, = re.findall(r"float\* next = ([^;]+);", kernel)
vix, = re.findall(r"float change = \(sh_v\[([^\]]+)\] - dot\)", kernel)
assert "float column[NP_KEY_DIM]" in kernel
assert "column[i] = saved[i * NP_VAL_DIM + tid]" in kernel
assert "saved[i * NP_VAL_DIM + tid] = column[i]" in kernel
assert kernel.index("column[i] = saved[") < kernel.index("for (uint tt =") < kernel.index("saved[i * NP_VAL_DIM + tid] =")
Path(sys.argv[1]).write_text(f"""
#include <stdint.h>
#include <assert.h>
typedef uint32_t uint;
{defs}
static void check(uint head, uint tid, uint i, uint ordinal, uint n, uint retained) {{
    const uint stride = NANO_LONG_GDP_HISTORY_BYTES + NANO_LONG_GDP_STATE_BYTES;
    const uint lane = tid % 32, warp = tid >> 5;
    const uint off = ordinal * stride;
    assert(off+stride <= NANO_LONG_GDP_LAYERS*stride && off % 16 == 0);
    if (warp != 7) {{
        uint g_out, width;
        if (warp == 0) {{
            {locals_for("warp == 0u")}
            g_out=g; width=4;
            assert(g==head*128+lane*4 && g+4<=3072);
        }} else if (warp <= 3) {{
            {locals_for("warp >= 1u && warp <= 3u")}
            g_out=g; width=4;
            assert(g==3072+head*384+(warp-1)*128+lane*4 && g+4<=12288);
        }} else {{
            {locals_for("warp >= 4u && warp <= 6u")}
            g_out=g; width=2;
            assert(g==12288+head*192+(warp-4)*64+lane*2 && g+2<=16896);
        }}
        uint g = g_out;
        uint a={history[0][0]}, b={history[1][0]}, c={history[2][0]};
        assert(a==g && b==a+16896 && c==b+16896);
        assert(a%width==0 && b%width==0 && c%width==0);
        assert((c+width)*4<=NANO_LONG_GDP_HISTORY_BYTES);
    }}
    if (tid<NP_VAL_DIM) {{
        uint start={start}, ix={idx};
        uint sh_k=0, sh_q=3u*NP_KEY_DIM;
        for (uint j=0; j<3u; ++j) {{
            uint kj={key}, next={follow}, vi={vix};
            assert(kj+i==j*128u+i && kj+i<384u);
            assert(next+i==(j+1u)*128u+i && next+i<512u);
            assert(vi==j*64u+tid && vi<192u);
#ifdef COVER
            __CPROVER_cover(j==2u && next+i==511u && vi==191u);
#endif
        }}
        assert(ix==50688u+head*8192u+i*64u+tid);
        assert(ix*4>=NANO_LONG_GDP_HISTORY_BYTES && (ix+1)*4<=stride);
        assert(off+ix*4<31653888u);
    }}
    uint captured = n-1;
    if (retained<n) {{
        uint tt=retained-1;
        assert(tt<captured && tt<2);
        assert((tt==0)==(retained==1));
    }} else assert(retained==n);
#ifdef COVER
    __CPROVER_cover(ordinal==31 && head==23 && tid==223 && retained==2 && n==3);
    __CPROVER_cover(ordinal==31 && head==23 && tid==63 && i==127 && retained==1 && n==2);
    __CPROVER_cover(tid==0 && n==1);
    __CPROVER_cover(tid==255 && retained==3);
    __CPROVER_cover(tid==127 && n==3 && retained==1);
#endif
}}
#ifdef SYMBOLIC
extern uint nondet_uint(void);
int main(void) {{
    uint head=nondet_uint(), tid=nondet_uint(), i=nondet_uint(), ordinal=nondet_uint();
    uint n=nondet_uint(), kept=nondet_uint();
    __CPROVER_assume(head<24 && tid<256 && i<128 && ordinal<32);
    __CPROVER_assume(n>0 && n<=3 && kept>0 && kept<=n);
    check(head,tid,i,ordinal,n,kept);
}}
#else
int main(void) {{
    for (uint n=1;n<=3;n++) for (uint k=1;k<=n;k++)
      for (uint h=0;h<24;h++) for (uint t=0;t<256;t++) for (uint i=0;i<128;i++) {{
          check(h,t,i,0,n,k);
          check(h,t,i,31,n,k);
      }}
}}
#endif
""")
PY
clang -std=c17 -O1 -Wall -Wextra -Werror -fsanitize=address,undefined "$work/gdp.c" -o "$work/check"
"$work/check"
"${CBMC:-cbmc}" "$work/gdp.c" -DSYMBOLIC --unsigned-overflow-check
"${CBMC:-cbmc}" "$work/gdp.c" -DSYMBOLIC -DCOVER --cover cover
