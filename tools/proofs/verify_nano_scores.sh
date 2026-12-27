#!/bin/sh
# Extract row guards, readout offsets and loop arithmetic from the Blood/Metal
# sources. Check a symbolic dispatch, adjacent reduction lanes and one MTP
# choice. No model of floating point, driver scheduling or GPU visibility.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-nano-scores.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 -B - "$work/scores.c" <<'PY'
from pathlib import Path
import re
import sys

nano = Path("engine/src/models/nano")
mtp = (nano / "nano_mtp.blood").read_text()
pf = (nano / "nano_prefill.blood").read_text()
arg = Path("engine/src/shared/gpu_argmax.blood").read_text()
assert "NANO_LOGIT_COUNT: u64 = 262144u64" in (nano / "nano_model.blood").read_text()
assert "NMT_MAX_DEPTH: u64 = 2u64" in mtp and "GPU_ARGMAX_MAX_ROWS: u64 = 3u64" in arg
assert "dev.new_buffer(GPU_ARGMAX_MAX_ROWS * 8u64)" in arg
def body(src, name):
    return " ".join(src.split(name+"(",1)[1].split("\n}",1)[0].split())

enc = body(arg, "fn GpuArgmax.encode_rows")
assert "enc.dispatch(rows, 1u64, 1u64, 256u64, 1u64, 1u64)" in enc
guard = re.search(r"if (.*?) \{ fail", enc)[1]
guard = guard.replace("GPU_ARGMAX_MAX_ROWS","3u").replace("logits.length()","len").replace("u64","ull")
read = body(arg, "fn GpuArgmax.read_row")
assert "if row >= GPU_ARGMAX_MAX_ROWS" in read and "a.out_buf.read(row * 8, mut raw)" in read
reduce = body(arg,"kernel void lfm3_argmax_checked_f32")
in_offset = re.search(r"logits \+= ([^;]+);",reduce)[1].replace("ulong(","(uint64_t)(")
out_offset = re.search(r"out \+= ([^;]+);",reduce)[1]
inc = re.search(r"for \(uint i = tid; i < vocab; i \+= (\d+u)\)", reduce)[1]
assert "for (uint s = 128u; s > 0u; s >>= 1u)" in reduce and "if (tid < s)" in reduce
for s in ["NANO_PF_MAX_T: u64 = 32u64", "NANO_PF_DIM: u64 = 3072u64",
          "NANO_PF_STREAM_ELEMS: u64 = 9216u64", "NANO_PF_MAX_PAIRS: u64 = 320u64",
          "pool_tmp_in = dev.new_buffer(NANO_PF_MAX_PAIRS * 4096u64 * 2u64)",
          "pool_tmp_out = dev.new_buffer(NANO_PF_MAX_PAIRS * 4096u64 * 4u64)",
          "tmp_in = dev.new_buffer(NANO_PF_MAX_T * 12288u64 * 2u64)"]:
    assert s in pf
rows = body(pf,"fn NanoBatch.read_rows")
for s in ["rows == 0 || rows > n", "(n - rows).to_u32()", "enc.dispatch(rows,",
          "nano_pf_need(y, rows * NANO_PF_DIM * 4u64", "nano_pf_need(streams, n * NANO_PF_STREAM_ELEMS"]:
    assert s in rows
readout = body(pf,"kernel void np_read_last")
src = re.search(r"uint row = ([^;]+);",readout)[1]
dst = re.search(r"y \+= ([^;]+);",readout)[1].replace("NP_DIM","3072u")
forward = body(mtp,"fn nmt_forward")
for s in ["ids.is_empty() || ids.len() > NMT_MAX_DEPTH + 1", "let bytes = ids.len() * NANO_LOGIT_COUNT * 4",
          "if m.pf.pool_tmp_in.length() < bytes", "m.bank.dev.new_buffer(bytes)", "m.pf.pool_tmp_in = move wider"]:
    assert s in forward
for s in ["if rows == 0 || rows > NMT_MAX_DEPTH + 1", "if rows == 1 { return }",
          "pf.x, pf.pool_tmp_in, pf.tmp_in, pf.pool_tmp_out, rows", "pf.x, rows, rows",
          "m.argmax.encode_rows(enc, pf.pool_tmp_in, NANO_LOGIT_COUNT, rows)"]:
    assert s in body(mtp, "fn nmt_score_rows")
for s in ["row >= rows || rows > NMT_MAX_DEPTH + 1", "m.pf.pool_tmp_in.read_f32(row * NANO_LOGIT_COUNT, mut dst)",
          "logits.len() != NANO_LOGIT_COUNT"]:
    assert s in body(mtp, "fn nmt_read_row")
selection = body(mtp,"fn nmt_selected")
ret = re.search(r"let retained = (.*?) let compared",selection)[1].replace("w.row","index").replace("u64","ull")
assert "let compared = retained < n let advance = compared && more && token != NB_NANO_EOS && token == w.inputs[retained]" in selection
assert "w.row = if advance { retained } else { n }" in selection
model = (nano / "nano_model.blood").read_text()
assert "NANO_DENSE_CONTEXT: u64 = 2048u64" in (nano/"nano_long.blood").read_text()
for s in ["k = dev.new_buffer(NANO_PF_MAX_T * 9216u64 * 4u64)",
          "v = dev.new_buffer(NANO_PF_MAX_T * 4608u64 * 4u64)",
          "ff = dev.new_buffer(NANO_PF_MAX_T * 12288u64 * 4u64)",
          "x = dev.new_buffer(NANO_PF_MAX_T * NANO_PF_DIM * 4u64)",
          "y = dev.new_buffer(NANO_PF_MAX_T * NANO_PF_DIM * 4u64)",
          "tmp_out = dev.new_buffer(NANO_PF_MAX_T * 12288u64 * 4u64)"]:
    assert s in pf
assert "if base_pos > NANO_DENSE_CONTEXT - n" in body(pf,"fn NanoBatch.mqa_store")
assert 'tok_bytes.push_u32_le(ids[local_start + i])' in model
assert model.index("m.pf.tokens.write(")<model.index("nmt_prime(m, t, base_pos, false)")
assert "nmt_prime(m, retained, base, true)" in body(mtp, "fn nmt_commit")
for name in ("nmt_cycle", "nmt_coupled_next"):
    caller = body(mtp, "fn "+name)
    assert caller.index("if width == 0") < caller.index("for d in 0..width") < caller.index("nmt_propose(")
assert 'if depth == 0u64 { "mtp.prev" } else { "mtp.activation" }, token, m.pos - 1u64 + depth' in body(mtp,"fn nmt_propose")
assert "if rows == 1 { b.project(enc, key, x, y)?; return }" in body(mtp, "fn nmt_project_rows")
prime = body(mtp, "fn nmt_prime")
for s in ["if !nmt_capture_fits(count, base)", "pf.tokens, pf.k, count",
          "let first = if base == 0 || anchored { 1u64 } else { 0u64 }", "let rows = count - first",
          "pf.x, count - 1, count - 1", "pf.ff, pf.y, rows", "pf.read_last(enc, pf.streams, read, norm, prev, count)",
          "pf.x, pf.k, rows", "pf.x, pf.v, rows"]:
    assert s in prime
assert prime.index("pf.embed_batch(")<prime.index("nmt_project_rows(")<prime.index("pf.mqa_store(")<prime.index("pf.read_last(")
fits = body(mtp,"fn nmt_capture_fits").split("-> bool {",1)[1].rsplit("}",1)[0].strip()
index = re.search(r"let i = (.*?) let dst",prime)[1]
dest = re.search(r"let dst = (.*?) nmt_norm_at",prime)[1]
cache = re.search(r'b.get\("mtp.values"\)\?, (.*?), rows\)',prime)[1]
assert "pf.k, i * NANO_PF_STREAM_ELEMS * 4" in prime
assert "pf.x, (i - 1) * NANO_PF_DIM * 4" in prime
assert "prev, 0, hw, pf.ff" in prime
adaptive = body(mtp, "fn nmt_keep_speculating").split("-> bool { ", 1)[1]
policy = re.fullmatch(r"if (.*?) \{ return false \} let slots = (.*?) (accepted <= .*)", adaptive)
assert policy
for fn in ("fn nmt_cycle", "fn nmt_coupled_next"):
    assert "if width == 0u64 || !nmt_keep_speculating(m.mt_blocks, m.mt_accepted, m.mt_depth)" in body(mtp,fn)
assert "m.pf.mul1_mpp = .None let _ = try { m.prefill_into(ids, false, mut empty)?" in forward
assert forward.count("m.pf.mul1_mpp = saved") == 2
assert "m.mt_blocks = 0u64 m.mt_proposed = 0u64 m.mt_accepted = 0u64" in body(model, "fn NanoModel.reset")
program = """
#include <stdint.h>
#include <stdbool.h>
#include <assert.h>
typedef unsigned int uint;
uint nondet_u32(void);
uint64_t nondet_u64(void);
_Bool nondet_bool(void);
#define NANO_DENSE_CONTEXT 2048u
#define NANO_PF_MAX_T 32u
#define NANO_PF_DIM 3072u
#define NMT_MAX_DEPTH 2u
static bool keep(uint64_t blocks, uint64_t accepted, uint64_t depth) {
    if (@BAD@) return false;
    uint64_t slots = @SLOTS@;
    return @KEEP@;
}
int main(void) {
    {
        uint64_t b=nondet_u64(), a=nondet_u64(), d=nondet_u64();
        bool go=keep(b,a,d);
        if (!d || d>2 || b>2048 || a>b*d) assert(!go);
        else {
            assert(go == (b<4 || 4*a>=3*b*d));
            if (b<4) assert(go);
            if (!go) assert(b>=4 && a<b*d);
        }
#ifdef COVER
        __CPROVER_cover(b==3 && a==0 && d==2 && go);
        __CPROVER_cover(b==4 && a==3 && d==1 && go);
        __CPROVER_cover(b==4 && a==5 && d==2 && !go);
        __CPROVER_cover(b==2048 && a==3072 && d==2 && go);
#endif
    }
    {
        uint64_t count=nondet_u64(), base=nondet_u64();
        _Bool fits=@FITS@;
        assert(fits == (base<2048u && count>0 && count<=2048u-base && count<=32u));
        if (fits) {
            _Bool anchored=nondet_bool();
            __CPROVER_assume(!anchored || base>0);
            uint64_t first=base==0u || anchored?1u:0u;
            uint64_t rows=count-first, r=nondet_u32();
            assert(rows<=count && count<=32u && base+count<=2048u);
            assert((rows==0)==(count==1 && (base==0 || anchored)));
            assert((count-1u)*9216u+9215u<32u*9216u);
            if (r<rows) {
                uint64_t i=@INDEX@, dest=@DEST@;
                uint64_t pos=@CACHE@;
                assert(i<count && base+i>0 && i*9216u+3071u<32u*9216u);
                assert(dest+2u*3072u*4u<=32u*12288u*4u);
                assert(dest/4u==r*6144u);
                if (i==0) assert(r==0 && base>0);
                else assert((i-1u)*3072u+3071u<(count-1u)*3072u);
                assert(r*3072u+3071u<32u*3072u);
                assert(r*256u+255u<32u*4608u);
                assert(pos+r==base+i-1u);
                if (anchored) assert(pos+r>base-1u && i>0);
                assert(pos+rows==base+count-1u);
                assert((pos+r)*256u+255u<2048u*256u);
#ifdef COVER
                __CPROVER_cover(i==0 && base==32 && count==1);
                __CPROVER_cover(i==31 && base==0 && rows==31);
                __CPROVER_cover(r==31 && rows==32 && pos+r==2046);
#endif
            }
#ifdef COVER
            __CPROVER_cover(rows==0 && base==0);
            __CPROVER_cover(rows==0 && anchored && base==2047);
            __CPROVER_cover(anchored && rows==2);
#endif
        }
    }
    uint64_t len=nondet_u64(), rows=nondet_u64(), vocab=nondet_u64();
    _Bool invalid = @GUARD@;
    assert(invalid == (rows==0 || rows>3 || vocab==0 || vocab>UINT32_MAX-255u || rows*vocab>len/4));
    if (!invalid) {
        uint row=nondet_u32(), i=nondet_u32(), tid=nondet_u32();
        __CPROVER_assume(row<rows && i<vocab && tid<256);
        uint64_t in=@IN@;
        uint out=@OUT@;
        assert(in+i < rows*vocab && (in+i+1)*4<=len);
        assert(out*4==row*8 && out+1u<6u);
        uint next = i + @INC@;
        assert(next>i && next%256u==i%256u);
        uint s=nondet_u32();
        __CPROVER_assume(s>0 && s<=128);
        if (tid<s) assert(tid+s<256 && tid+s>=s);
#ifdef COVER
        __CPROVER_cover(i==UINT32_MAX-256u && row==2 && next==UINT32_MAX);
        __CPROVER_cover(vocab==1 && rows==1);
#endif
    }
    uint count=nondet_u32(), suffix=nondet_u32(), local_row=nondet_u32();
    __CPROVER_assume(count>0 && count<=32 && suffix>0 && suffix<=count && local_row<suffix);
    uint first=count-suffix;
    uint source=@SRC@, dest=@DST@;
    assert(source<count && source+suffix==count+local_row);
    assert(source*9216u+9215u<count*9216u);
    assert(dest+3071u<suffix*3072u && dest/3072u==local_row);
    uint n=nondet_u32(), index=nondet_u32();
    __CPROVER_assume(n>0 && n<=3 && index<n);
    uint bytes=n*262144u*4u;
    uint old=320u*4096u*2u;
    uint space=old<bytes?bytes:old;
    assert((old<bytes)==(n==3u));
    assert(space>=old && space-old<=524288u);
    assert(bytes<=space && bytes<=320u*4096u*4u && n*3072u*2u<=32u*12288u*2u);
    assert(index*262144u+262143u<space/4u);
    uint64_t retained=@RET@;
    _Bool more=nondet_bool(), matches=nondet_bool();
    _Bool advance = retained<n && more && matches;
    uint64_t cursor=advance?retained:n;
    assert(retained>0 && retained<=n && cursor>index && cursor<=n);
    assert((cursor<n)==advance);
    if (advance) assert(cursor*262144u+262143u<space/4u && cursor<3);
#ifdef COVER
    __CPROVER_cover(suffix==1 && source==31);
    __CPROVER_cover(suffix==3 && local_row==1);
    __CPROVER_cover(n==1 && !advance);
    __CPROVER_cover(n==2 && advance);
    __CPROVER_cover(n==3 && index==1 && advance);
    __CPROVER_cover(n==3 && index==2 && !advance);
#endif
}
"""
for k,v in {"BAD":policy[1], "SLOTS":policy[2], "KEEP":policy[3], "FITS":fits, "INDEX":index, "DEST":dest, "CACHE":cache, "GUARD":guard, "IN":in_offset, "OUT":out_offset, "INC":inc, "SRC":src, "DST":dst, "RET":ret}.items():
    program = program.replace("@"+k+"@",v)
Path(sys.argv[1]).write_text(program)
PY
"${CBMC:-cbmc}" "$work/scores.c" --unsigned-overflow-check
"${CBMC:-cbmc}" "$work/scores.c" -DCOVER --cover cover
