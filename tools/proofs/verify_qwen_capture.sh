#!/bin/sh
# One chunk of the production Qwen4 MTP capture. Verify cursor transition,
# a symbolic lane of the KV-only dispatch, scratch capacities and index ranges.
# No mathematical claim about RoPE, FP reductions, Metal or asynchronous work.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-qwen-mtp-cache.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 -B - "$work/cache.c" <<'PY'
from pathlib import Path
import re
import sys

root = Path("engine/src/models/qwen4")
mtp = (root / "q4_mtp.blood").read_text()
mix = (root / "q4_mix.blood").read_text()
pf = (root / "q4_prefill.blood").read_text()
model = (root / "q4_model.blood").read_text()
proj = Path("engine/src/shared/nano_projection_batch.blood").read_text()
def body(src, name):
    return " ".join(src.split(name+"(",1)[1].split(" {\n",1)[1].split("\n}",1)[0].split())

span = body(mtp,"fn q4mtp_hidden_fits")
assert "enc.set_buffer(0, hidden_buf, hidden_off_elems * 4)?" in mtp
assert "if !q4mtp_hidden_fits(hidden_buf.length(), hidden_off_elems)" in mtp
assert "mt.hid_norm, mt.hid_proj, mt.tmp_in, mt.tmp_out, Q4MD_HC" in mtp
assert "let tmp_in = dev.new_buffer(12288u64 * 2u64)?" in mtp
assert "let tmp_out = dev.new_buffer(262144u64 * 4u64)?" in mtp
guard = body(mtp,"fn q4mtp_capture_fits")
guard = guard.replace("if start == 0 { pos == 0 && !has_hidden } else { has_hidden && pos == start - 1 }",
                      "start == 0 ? pos == 0 && !has_hidden : has_hidden && pos == start - 1")
capture = body(mtp, "fn Q4Mtp.capture_prefill_hidden")
for s in ["!q4mtp_capture_fits(mt.pos, mt.capacity, mt.has_hidden, start_pos, chunk_len)",
          "mt.extend_one(m, mt.last_hidden, 0, ids[0])?",
          "q4mtp_capture_rows(mt, m, enc, ids[1..])?",
          "(chunk_len - 1) * Q4MD_WIDTH * 4"]:
    assert s in capture
transition = re.search(r"mt.pos = (.*?) mt.has_hidden",capture)[1]
for s in ["Q4PF_MAX_T: u64 = 128u64", "Q4PF_PAIRS: u64 = Q4PF_MAX_T * 8u64",
          "e_gate = dev.new_buffer(Q4PF_PAIRS * Q4MD_EXPERT_DIM * 4u64)",
          "tmp_out = dev.new_buffer(Q4PF_MAX_T * Q4MD_QSA_Q * 4u64)"]:
    assert s in pf
for s in ["Q4MD_QSA_Q: u64 = 8192", "Q4MD_EXPERT_DIM: u64 = 512",
          "Q4MD_HC: u64 = 4","Q4MD_HIDDEN: u64 = 2048"]:
    assert s in model
assert "if k.verify_only && batch > 4u64 && m.rate2 != 8u64" in proj
assert "const uint BT = K >= 5u ? 4u : MOE_BATCH_BT;" in proj
assert "#define MOE_PROJECTION_BATCH_BT 16u" in proj
assert "x, y, pf.e_gate, pf.tmp_out, rows" in mtp
assert "pf.e_down, pf.qkv, t * Q4MD_HC" in mtp
assert "enc.dispatch(t * (Q4MD_WIDTH / 256), 1, 1, 256, 1, 1)" in mtp
assert mtp.count("x += row * 8192u;")==2
assert "out += row * 2048u;" in mtp and "out += row * 8192u;" in mtp
embedding = re.search(r"out\[gid\] = emb\[(.+)\] \+ hid\[gid\];",mtp)[1]
assert "enc.dispatch(4, batch, 1, 32, 1, 1)" in mix
entries = [body(mix,"kernel void "+k) for k in ("q4m_attn_prepare_batch","q4m_long_attn_prepare_batch")]
groups = [re.search(r"uint g = ([^;]+);",b)[1] for b in entries]
assert groups[0] == groups[1]
for b in entries:
    assert "if (g >= 18u)" in b and "uint h = g - 18u;" in b
    assert "bool is_q = g < 16u;" in b and "uint h = is_q ? g : g - 16u;" in b
    assert "ulong(h) * ulong(capacity) + ulong(pos)" in b

program = """
#include <stdint.h>
#include <stdbool.h>
#include <assert.h>
typedef unsigned int uint;
uint nondet_u32(void);
uint64_t nondet_u64(void);
_Bool nondet_bool(void);
#define Q4PF_MAX_T 128u
int main(void) {
    const uint64_t bytes=nondet_u64(), offset=nondet_u64();
    const _Bool fits=@SPAN@;
    assert(fits == (bytes>=8192u*4u && offset<=(bytes-8192u*4u)/4u));
    if (fits) {
        uint64_t first=offset*4u;
        uint64_t end=first+4u*8192u;
        assert(end<=bytes);
        uint stream=nondet_u32(), element=nondet_u32();
        __CPROVER_assume(stream<4 && element<2048);
        uint row=stream*2048u+element;
        assert(row<12288u && row<262144u && row<8192u);
        assert(first+row*4u+3u<end);
    }
#ifdef COVER
    __CPROVER_cover(fits && offset==3u*8192u && bytes==4u*8192u*4u);
    __CPROVER_cover(!fits && offset==UINT64_MAX && bytes==UINT64_MAX);
#endif
    uint64_t start=nondet_u64(), capacity=nondet_u64();
    uint64_t pos=nondet_u64(), count=nondet_u64();
    _Bool has_hidden=nondet_bool();
    _Bool ok=@GUARD@;
    assert(ok==(count>0 && count<=128 && count<=capacity && start<=capacity-count &&
         (has_hidden ? (pos<start && start-pos==1) : (pos==0 && start==0))));
#ifdef COVER
    __CPROVER_cover(!ok && count==129);
    __CPROVER_cover(!ok && start==UINT64_MAX && count==1);
    __CPROVER_cover(ok && start==0 && count==1);
    __CPROVER_cover(ok && start==2048 && count==128);
    __CPROVER_cover(ok && start==UINT64_MAX-1 && count==1);
#endif
    if (!ok) return 0;
    uint64_t start_pos=start,chunk_len=count;
    uint64_t cursor=@NEXT@;
    uint64_t base=pos+(has_hidden?1:0);
    uint t=(uint)(count-1);
    assert(base==start && cursor==base+t && cursor<capacity);
    assert(t*8192u*4u+8192u*4u<=128u*8192u*4u);
    assert(4u*t*2048u*2u<=128u*8u*512u*4u);
    assert(4u*t*2048u*4u<=128u*8192u*4u);
    if (!t) return 0;
    uint gid=nondet_u32(), lane=nondet_u32(), group=nondet_u32();
    __CPROVER_assume(gid<t*8192u && lane<32 && group<4);
    uint row=gid/8192u;
    uint emb=@EMB@;
    assert(emb==row*2048u+gid%2048u && emb<t*2048u);
    assert(row+1<count && base+row<cursor);
    uint grid=4;
    uint g=@G@;
    assert(g>=16u && g<20u && g==group+16u);
    grid=20;
    uint legacy=nondet_u32();
    __CPROVER_assume(legacy<20);
    assert((@LEGACY@)==legacy);
    uint h=g>=18u?g-18u:g-16u;
    assert(h<2 && h==group%2);
    __CPROVER_assume(capacity<=UINT32_MAX);
    uint64_t dst=(h*capacity+base+row)*256u+lane*8u;
    assert(dst+7<capacity*512u);
    assert(row*512u+h*256u+lane*8u+7u<t*512u);
    uint rows=nondet_bool()?t*4u:t;
    uint r=nondet_u32();
    __CPROVER_assume(r<rows);
    uint bt=rows<=3u && rows>1u?rows:16u;
    uint block=r/bt;
    assert(block<(rows+15u)/16u);
    assert(block*bt<=r && r-block*bt<rows-block*bt);
    assert(base/4+(base%4+t)/4==cursor/4);
    assert((base%4+t)%4==cursor%4);
#ifdef COVER
    __CPROVER_cover(g==16 && row==0);
    __CPROVER_cover(g==19 && lane==31 && row==126);
    __CPROVER_cover(cursor%4==0 && start%4!=0);
    __CPROVER_cover(rows==2 && r==1);
    __CPROVER_cover(block==31 && r==507);
#endif
}
"""
for k, v in {"SPAN":span.replace("Q4MD_WIDTH","8192u"),"GUARD":guard, "NEXT":transition,"EMB":embedding,
             "LEGACY":groups[0].replace("group.x","legacy").replace("grid.x","grid"),
             "G":groups[0].replace("group.x","group").replace("grid.x","grid")}.items():
    program = program.replace("@"+k+"@",v)
Path(sys.argv[1]).write_text(program)
PY
"${CBMC:-cbmc}" "$work/cache.c" --unsigned-overflow-check
"${CBMC:-cbmc}" "$work/cache.c" -DCOVER --cover cover
