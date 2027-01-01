#!/bin/sh
# Extract scalar MSL functions, preserving unsigned Metal index arithmetic.
# The CBMC insertion proof fixes a sorted 16-entry table with repeated scores.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-muse-draft.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 -B - "$work" <<'PY'
from pathlib import Path
import re
import sys
base = Path("engine/src/models/muse")
work = Path(sys.argv[1])
s = "\n".join((base / name).read_text() for name in
              ("muse_draft_metal.blood", "muse_draft_metal_selector.blood"))
def func(name):
    f=re.search(r'(?ms)^inline [a-z]+ '+name+r'\([^\n]*\) \{.*?^\}',s)
    if not f: raise ValueError(name)
    return 'static '+f.group()+'\n'
preamble="""
#include <assert.h>
#include <stdbool.h>
typedef unsigned int uint;
#define thread
static uint arbitrary(void){uint x; __CPROVER_havoc_object(&x); return x;}
static float arbitrary_f(void){float x; __CPROVER_havoc_object(&x); return x;}
#ifdef COVERAGE
#define COVER(x) __CPROVER_cover(x)
#else
#define COVER(x)
#endif
"""
fns=''.join(func(n) for n in ('md_slot','md_context','md_visible_slot','md_coef_index'))
batch = int((base / "muse_model.blood").read_text().split("const MUSE_BATCH: u64 = ", 1)[1].splitlines()[0])
assert 64 <= batch <= 256
draft = (base / "muse_draft.blood").read_text()
assert "count > MUSE_BATCH" in draft
assert 'md_alloc(dev, mut w, "logits", MD_BLOCK * MD_LOGIT_STRIDE * 4)' in draft
assert 'x, d.w.get(y)?, d.w.get("logits")?, d.w.get("tmp_out")?, count)?' in draft
# The draft caches the target mask embedding row per embedding tensor.
assert 'd.mask_ready && d.mask_shard == embed.shard && d.mask_off == embed.file_off && d.mask_len == embed.byte_len' in draft
assert 'table.write(row_bytes, bytes.view_of())?' in draft
# RoPE is precomputed once per chunk and read from the float4 table.
assert 'MdPipes { embed, norm, dense, conv, swiglu, qk, rope, attention, top, edges, pick }' in draft
assert 'md_alloc(dev, mut w, "rope", MUSE_BATCH * 32 * 16)' in draft
assert 'e.set_buffer(7, d.w.get("rope")?, 0)?' in draft
assert 'd.rope_table(enc, start, count)?' in draft
assert 'd.rope_table(e, start, MD_BLOCK)?' in draft
# md_attention groups four query heads per shared KV head. Each head keeps
# the original online update and final F32-to-F16 rounding.
assert 'e.dispatch(8, MD_BLOCK, 1, 256, 1, 1)?' in draft
assert 'e.dispatch(32, MD_BLOCK, 1, 256, 1, 1)?' not in draft
assert 'threadgroup float4 partial[4*256];' in s
assert 'y[row+(h0+sg)*32u+lane]=float4(half4(result/sum));' in s
assert 'float2 ang=float(base+row)*precise::pow(float2(500000.f),-float2(lane,lane+32u)/64.f);' in s
assert 'float2 cs=precise::cos(ang),sn=precise::sin(ang);' in s
assert 'float4 cs=rope[row*32u+lane];' in s
assert 'device const float4 *rope [[buffer(7)]]' in s
qk_body = s.split("kernel void md_qk", 1)[1].split("\n}", 1)[0]
assert "precise::pow" not in qk_body and "precise::cos" not in qk_body and "precise::sin" not in qk_body
# md_edges computes one predecessor context per candidate pair, without a
# second context task for the upper eight edges.
assert 'for(uint p=sg;p<(pos?16u:1u);p+=8u)' in s
assert 'uint p=task/2u, c0=(task%2u)*8u;' not in s
# No out buffer remains; projections write norm, both convolutions read norm,
# and append normalizes norm in place after every input element was reduced.
assert '"out"' not in draft
assert 'md_alloc(dev, mut w, "out"' not in draft
assert 'd.project(enc, d.w, "fc", taps, "norm", count)?' in draft
assert 'd.norm(enc, "hidden_norm.weight", "norm", 0, count)?' in draft
assert 'd.project(e, d.w, "$p.self_attn.o_proj", d.w.get("attended")?, "norm", MD_BLOCK)?' in draft
assert 'd.project(e, d.w, "$p.mlp.down_proj", d.w.get("gate")?, "norm", MD_BLOCK)?' in draft
assert 'e.set_buffer(0, d.w.get("norm")?, 0)?' in draft
norm_body = s.split("kernel void md_norm", 1)[1].split("\n}", 1)[0]
assert norm_body.index("sum+=x[i]*x[i];") < norm_body.index("threadgroup_barrier")
assert norm_body.index("threadgroup_barrier") < norm_body.index("y[i]=md_half(x[i]*r*md_bf(weight[i]));")
constants = (base / "muse_draft_weights.blood").read_text()
def value(name):
    return int(constants.split("const " + name + ": u64 = ", 1)[1].splitlines()[0])
assert value("MD_BLOCK") == 16 and value("MD_TAP_DIM") == 33280
# Enforce the ordering used by the storage reuse. This does not model Metal.
impl = (base / "muse_qmm.blood").read_text().split("fn MuseQmm.project_impl(", 1)[1].split("\n}", 1)[0]
before, product, after = impl.split("enc.memory_barrier(.Buffers)?")
assert "enc.set_buffer(2, tmp_in, 0)?" in before and "enc.dispatch(" in before
assert "enc.set_buffer(0, tmp_in, 0)?" in product and "enc.dispatch(" in product
assert "enc.set_buffer(2, y, 0)?" in after and "tmp_in" not in after
checks=f"#define BATCH {batch}u\n#define LOGIT_STRIDE {value('MD_LOGIT_STRIDE')}u\n"+"""
int main(void) {
    uint start=arbitrary(),row=arbitrary(),t=arbitrary(),append=arbitrary();
    uint c=arbitrary(),side=arbitrary(),tap=arbitrary();
    __CPROVER_assume(start<=1048576u && row<16u && append<BATCH);
    __CPROVER_assume(c<6656u && side<2u && tap<2u);
    // Largest draft input, one arbitrary padded row and one FP16 element.
    uint col=arbitrary();
    __CPROVER_assume(col<33280u);
    uint address=append*33280u+col;
    assert(2u*(address+1u)<=16u*LOGIT_STRIDE*4u);
    COVER(append==BATCH-1u && col==33279u);
    uint prefix=md_context(start,row);
    assert(prefix<=start && prefix+row<2048u);
    uint visible=start<2048u?start:2048u;
    uint lost=visible+row>=2048u?visible+row-2047u:0u;
    assert(prefix==visible-lost);
    __CPROVER_assume(t<prefix+16u);
    uint slot=md_visible_slot(start,prefix,t);
    assert(slot<2064u);
    if(t<prefix) {
        assert(slot<2048u);
        assert(slot==(start-prefix+t)%2048u);
    } else {
        assert(slot>=2048u);
        assert(slot==md_slot(start,t-prefix,1u));
    }
    assert(md_slot(start,append,0u)<2048u);
    assert(md_slot(start,row,1u)>=2048u && md_slot(start,row,1u)<2064u);
    assert(md_slot(start,append,0u)!=md_slot(start,row,1u));
    assert(md_coef_index(row,side,tap,c)<16u*1664u);
    assert(md_coef_index(row,side,tap,c)==row*1664u+side*832u+tap*416u+c/16u);
    COVER(start==0u && t==15u);
    COVER(start==2032u && row==15u && lost==0u);
    COVER(start==2033u && row==15u && lost==1u);
    COVER(start==2048u && row==0u && t==0u);
    COVER(start==1048560u && row==15u && slot==2063u);
    COVER(start==4095u && t<prefix && slot==0u);
    COVER(md_slot(start,append,0u)==2047u && append==BATCH-1u);
    COVER(md_coef_index(row,side,tap,c)==16u*1664u-1u);
    return 0;
}
"""
(work / "ranges.c").write_text(preamble+fns+checks)
(work / "bad.c").write_text(preamble+fns.replace('proposal ? 2048u+row','proposal ? 2047u+row')+checks)
(work / "insert.c").write_text(preamble+func('md_beats')+func('md_insert')+"""
int main(void) {
    float x=arbitrary_f(), scores[16];
    uint id=arbitrary(), at=arbitrary(), ids[16];
    __CPROVER_assume(id<202048u && !(id&1u) && at<16u);
    uint rank=0u;
    for(uint i=0u;i<16u;i++) {
        scores[i]=(float)(4u-i/4u); ids[i]=2u*i+1u;
        if(!(x>scores[i] || (x==scores[i] && id<ids[i]))) rank++;
    }
    md_insert(scores,ids,x,id);
    uint from=at>rank ? at-1u : at;
    assert(ids[at]==(at==rank?id:2u*from+1u));
    assert(scores[at]==(at==rank?x:(float)(4u-from/4u)));
    COVER(rank==0u); COVER(rank==15u); COVER(rank==16u);
    COVER(x==3.f && rank==6u);
    return 0;
}
""")
PY
proof() {
    "${CBMC:-cbmc}" --arch arm64 --os macos --slice-formula "$@"
}
for file in ranges insert; do
    loops=1
    if test "$file" = insert; then loops=17; fi
    proof --unwind "$loops" --unwinding-assertions "$work/$file.c"
    proof --unwind "$loops" --cover cover -DCOVERAGE "$work/$file.c" > "$work/coverage"
    cat "$work/coverage"
    if grep -q 'FAILED' "$work/coverage"; then exit 1; fi
done
# This mutation must be refuted by an actual counterexample.
if proof --unwind 1 --unwinding-assertions "$work/bad.c" > "$work/mutant"; then
    echo "mutant survived" >&2
    exit 1
else
    test "$?" = 10
    grep -q 'VERIFICATION FAILED' "$work/mutant"
    echo "out-of-range mutation rejected"
fi
