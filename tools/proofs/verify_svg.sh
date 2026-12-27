#!/bin/sh
# Check the renderer and router indexing and the command partition of a
# 12-layer SVG decoder. No abstraction of FMA, SIMD reductions or GPU fences
# is taken to establish numerical parity. Those need the Metal replay.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-svg.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 - "$work/svg.c" <<'PY'
from pathlib import Path
import re
import sys
root = Path("engine/src/models/svg")
lm = (root / "svg_lm_metal.blood").read_text()
clip = (root / "svg_clip_metal.blood").read_text()
vision = (root / "svg_vision_metal.blood").read_text()
s = lm.split("kernel void svg_lm_router64(",1)[1].split("\n}",1)[0]
for token in (
    "cfg.y != 1280u || cfg.z != 64u || cfg.w > 16u",
    "for (uint i = lane; i < 1280u; i += 32u)",
    "for (uint j = 0u; j < 8u; ++j)", "logits[sg + 8u*j]",
    "b = logits[lane + 32u]", "if (sg != 0u) return",
    "simd_min(a == best_p ? lane : (b == best_p ? lane + 32u : 64u))",
):
    assert token in s, token
assert 'if n_experts == 64 && h == 1280 { 256u64 } else { 32u64 }' in lm
assert 'let router64 = cfg.n_routed_experts == 64 && h == 1280' in lm
assert 'if rows == 1 && cnt == 1' in lm
assert clip.count("svg_clip_groups(g.count)") == 1
assert vision.count("svg_clip_groups(count)") == 2
assert "((n + 3u64) / 4u64) * 16u64" in clip
assert "min(base+j,n-1u)" in clip and "if (base+j<n) out[" in clip
chunk=lm.split("fn SvgLmGpu.run_chunk(",1)[1].split("\n}",1)[0]
assert chunk.count("svg_lm_commit(")==1
for token in (
    "let next = 0u64", "loop {", "if next == 0", "m.p_embed",
    "m.encode_routed(e, m.layers[next-1], rows)?", "let routed = false",
    "while next < m.layers.len()", "let l = m.layers[next]", "next += 1",
    "m.p_router", "if l.is_moe {", "routed = true", "break",
    "if !routed && want_logits {", "m.p_head", "svg_lm_commit(e, cb)?",
    "if !routed { break }", "m.offset = prefix + rows",
):
    assert token in chunk, token
    chunk=chunk.split(token,1)[1]

def one(pattern, text):
    token, = re.findall(pattern,text)
    return token
program="""
#include <assert.h>
typedef unsigned int uint;
uint nondet_uint(void);
int main(void) {
    uint sg=nondet_uint(), j=nondet_uint(), lane=nondet_uint(), row=nondet_uint();
    uint i=nondet_uint(), rows=nondet_uint(), topk=nondet_uint(), slot=nondet_uint();
    __CPROVER_assume(sg < 8 && j < 8 && lane < 32);
    __CPROVER_assume(i < 1280 && i % 32 == lane);
    __CPROVER_assume(rows > 0 && rows <= 128 && row < rows);
    __CPROVER_assume(slot < topk && topk <= 16);
    uint expert=sg+8*j;
    assert(expert < 64 && expert % 8 == sg && expert / 8 == j);
    uint w=@WEIGHT@;
    assert(w < 64*1280 && w/1280 == expert && w%1280 == i);
    assert(@INPUT@ < rows*1280 && row*topk+slot < 128*16);
    assert(lane+32 < 64 && (lane+32)%32==lane);
#ifdef COVER
    __CPROVER_cover(expert==63 && i==1279 && row==127 && slot==15);
    __CPROVER_cover(row==0 && expert==0 && i==0 && slot==5);
#endif
    {
        uint n=nondet_uint(), job=nondet_uint(), j=nondet_uint(), i=nondet_uint();
        __CPROVER_assume(n>=2 && n<=1025 && job<((n+3)/4)*16 && j<4 && i<n);
        @BASE@
        uint r=base+j<n?base+j:n-1;
        assert(r<n && col<512 && job/16*4<=r);
        assert(@QUERY@ < n*1536 && @KEY@ < n*1536 && @VALUE@ < n*1536);
        if (base+j<n) {
            uint dest=@OUT@;
            assert(dest<n*512 && dest/512==base+j);
            assert((dest/512)/4*16+(dest%512)/32 == job);
            assert((dest/512)%4==j && dest%32==lane);
        }
#ifdef COVER
        __CPROVER_cover(n==1025 && job==4111 && lane==31 && j==0);
        __CPROVER_cover(n==2 && j==3 && base+j>=n);
        __CPROVER_cover(n==1024 && base+j==1023 && col==511);
#endif
    }
    // Any pattern of dense or routed layers. A routed attention is
    // followed by exactly one expert calculation on the next submission.
    uint mask=nondet_uint(), layers=nondet_uint(), want=nondet_uint();
    __CPROVER_assume(layers>=1 && layers<=12 && want<=1 && mask<4096);
    uint next=0, finished=0, commands=0, heads=0, routes=0;
    do {
        if (next!=0) {
            assert(next>0 && next<=layers && finished==next-1);
            assert(mask & (1u<<(next-1)));
            ++finished;
        }
        uint routed=0;
        while (next<layers) {
            assert(finished==next);
            uint moe=mask & (1u<<next);
            ++next;
            if (moe) {routed=1; ++routes; break;}
            ++finished;
        }
        if (!routed && want) ++heads;
        ++commands;
        if (!routed) break;
    } while(1);
    assert(finished==layers && next==layers);
    assert(heads==want && commands==1+routes && commands<=layers+1);
#ifdef COVER
    __CPROVER_cover(layers==12 && routes==11 && commands==12 && heads==1);
    __CPROVER_cover(layers==12 && routes==12 && commands==13 && heads==0);
    __CPROVER_cover(layers==12 && routes==0 && commands==1);
    __CPROVER_cover(layers==1 && routes==1 && heads==1);
#endif
}
"""
for k, expr in {
    "@WEIGHT@": one(r"gate_w\[([^\]]+)\]",s),
    "@INPUT@": one(r"float a = x\[([^\]]+)\]",s),
    "@BASE@": one(r"(uint base=\(job/[^;]+;)",clip),
    "@QUERY@": one(r"q\[j\]=qkv\[([^\]]+)\]",clip),
    "@KEY@": one(r"float2 k=qkv\[([^\]]+)\]",clip),
    "@VALUE@": one(r"float2 v=qkv\[([^\]]+)\]",clip),
    "@OUT@": one(r"if \(base\+j<n\) out\[([^\]]+)\]",clip),
}.items():
    program=program.replace(k,expr)
Path(sys.argv[1]).write_text(program)
PY
"${CBMC:-cbmc}" "$work/svg.c" --unwind 14 --unwinding-assertions --unsigned-overflow-check
"${CBMC:-cbmc}" "$work/svg.c" -DCOVER --cover cover --unwind 14
