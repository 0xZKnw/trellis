#!/bin/sh
# Check the actual Muse TensorOps window and scalar address expressions.
# This proves the integer mapping within the stated bounds, not Metal FP.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-muse-qmm.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 - "$work/addresses.c" <<'PY'
import re
import sys
from pathlib import Path

src = Path("engine/src/models/muse/muse_qmm_shader.blood").read_text()


def body(name):
    return src.split(" " + name + "(", 1)[1].split("{", 1)[1].split("\n}", 1)[0]


def expr(name, block):
    item, = re.findall(r"\b" + name + r" = ([^;]+);", block)
    return item


split = body("muse_split")
assert "threadgroup float partials[8u * 16u * 32u]" in src
assert "muse_split(xhat, trellis, yhat, shape, pos.x, lane, sg, partials)" in src
assert "constexpr uint BM = 16u, BN = 32u, SK = 8u;" in split
assert "partials + sg * BM * BN" in split
assert "uint3 words[4];" in split and "uint shifts[8];" in split
assert "uint odd = (rate + 1u) / 2u;" in split
assert "uint3 a = muse_address(j + 8u, lane, rate);" in split
assert "shifts[j + 1u] = a.z - odd;" in split
assert "for (uint tile = sg; tile < K / 16u; tile += 2u * SK)" in split
assert "uint stride = (N / 16u) * (4u * rate);" in split
assert "trellis + ulong(src) * stride + column * 8u * rate" in split
assert "uint3 a = words[k];" in split
assert "half2 v0 = muse_mul1_pair(uint(pair >> shifts[j]), rate);" in split
assert "half2 v1 = muse_mul1_pair(uint(pair >> shifts[j + 1u]), rate);" in split
assert "buf[slot] = v0.x" in split and "buf[slot + 256u] = v0.y" in split
assert "buf[slot + BN] = v1.x" in split and "buf[slot + BN + 256u] = v1.y" in split
assert split.count("simdgroup_barrier(") == 2
assert split.index("simdgroup_barrier(") < split.index("op.run(") < split.rindex("simdgroup_barrier(")
assert split.rindex("simdgroup_barrier(") < split.index("partials[sg * BM * BN + r * BN + c]")
assert "for (uint split = 0u; split < SK; ++split) sum += partials[split * BM * BN + idx]" in split
rotate = body("muse_qmm_in")
assert "shape.z == 1u && shape.x % 256u == 0u" in rotate
assert "if (shape.x % 256u == 0u)" in body("muse_qmm_split8") or "if (shape.x % 256u == 0u)" in src
assert "count.to_u32(), plan.product.to_u32(), 0u32" in Path("engine/src/models/muse/muse_qmm.blood").read_text()
assert "uint at = start + 32u * i;" in rotate
assert "xhat[at] = v[i]" in rotate and "xhat + start" in split
rotate_expr = rotate.split("at = (at",1)[1].split(";",1)[0]
assert "for (uint u = 0u; u < 2u; ++u)" in split
small = body("muse_small")
wide = body("muse_prefill")
address = body("muse_address")
window = body("muse_window")
assert "uint4 a = windows[c];" in small
assert "windows[c] = muse_window(lane, c, rate)" in small
assert "for (uint tile = sg; tile < K / 16u; tile += SK)" in small
assert "partials[sg * BM * BN + r * BN + c] = acc[j]" in small
assert "for (uint split = 0u; split < SK; ++split) sum += partials[split * BM * BN + idx]" in small
assert "PER_THREAD = 256u / THREADS" in wide
assert "muse_address(e / BN + 8u, e % BN, rate)" in wide
assert "half2 values = muse_mul1_pair(uint(pair >> a.z), rate)" in wide
assert "buf[tid + j * THREADS] = values.x" in wide
assert "buf[tid + j * THREADS + 256u] = values.y" in wide
assert "threadgroup half shared[1024u * muse_steps(BM, GROUP)]; muse_prefill" in src
assert "constexpr uint STEPS = muse_steps(BM, GROUP), BK = 16u * STEPS;" in wide
assert "for (uint base = 0u; base < K / 16u; base += STEPS)" in wide
assert "for (uint u = 0u; u < STEPS; ++u)" in wide
assert "tensor(bank, dextents<int, 2>{int(BN), int(BK)}" in wide
assert "block * BM) * K + base * 16u" in wide
assert "m.rows % 128u64 != 0u64" in Path("engine/src/models/muse/muse_qmm.blood").read_text()
bank = wide.split("half *bank = shared + ",1)[1].split(";",1)[0]
buf = wide.split("half *buf = bank + ",1)[1].split(";",1)[0]
assert wide.index("threadgroup_barrier(") < wide.index("if (!active) continue;")
assert "uint K = shape.x, N = shape.y, rate = shape.z;" in small
assert "uint K = shape.x, N = shape.y, rate = shape.z;" in wide
assert "uint stride = (N / 16u) * packed_words;" in small
assert "uint stride = (N / 16u) * (4u * rate);" in wide
assert "uint packed_words = 4u * rate;" in small
assert "trellis + ulong(tile) * stride + column * 2u * packed_words" in small
assert "trellis + ulong(tile) * stride + pos.x * 8u * rate" in wide
assert "half2 values = muse_mul1_pair(uint(pair >> a.w), rate)" in small
assert "right[ushort(half_tile * 8u + c)] = values.x" in small
assert "right[ushort(half_tile * 8u + c + 4u)] = values.y" in small
assert "uint2 states = uint2(tail >> rate, tail)" in body("muse_mul1_pair")

text = f"""
#include <stdint.h>
#include <assert.h>
typedef uint32_t uint;
typedef struct {{ uint x,y,z; }} addr;
typedef struct {{ uint x,y,z,w; }} win;
#define uint3(a,b,c) ((addr){{(a),(b),(c)}})
#define uint4(a,b,c,d) ((win){{(a),(b),(c),(d)}})
extern uint nondet_uint(void);
static addr scalar(uint row, uint col, uint rate) {{{address}
}}
static win pair(uint lane, uint c, uint rate) {{{window}
}}
int main(void) {{
    uint rate=RATE, lane=nondet_uint(), c=nondet_uint(), h=nondet_uint(), half_tile=nondet_uint();
    __CPROVER_assume(lane<32u && c<4u && h<2u && half_tile<2u);
    uint col_base={expr("col_base", small)}, row_base={expr("row_base", small)};
    uint row=row_base+8u*h, col=col_base+c+16u*half_tile;
    assert(row<16u && col<32u);
    // Inverse of the cooperative layout and of codec::permutation().
    assert((col%8u/4u)+(row%4u)*2u+(col%16u/8u)*8u+(row%8u/4u)*16u == lane);
    assert(col%4u==c && row/8u==h && col/16u==half_tile);
    uint source_lane=(col%8u)*4u+(row%8u)/2u;
    uint source=source_lane*8u+(col%16u/8u)*4u+(row/8u)*2u+row%2u;
    assert(source<256u);
    uint end=(source/2u+1u)*rate-((source%2u)==0u ? (rate+1u)/2u : 0u);
    uint packed_words=4u*rate, start={expr("start", small)};
    addr a=scalar(row,col,rate);
    win b=pair(lane,c,rate);
    uint shift=h ? b.w : b.z;
    // Word 0 wraps to the preceding word inside this 16x16 tile.  The
    // shifted concatenation must end exactly on the requested symbol.
    assert(b.y<packed_words && b.x==(b.y+packed_words-1u)%packed_words);
    assert(a.y>=start && a.y<start+packed_words);
    assert(a.x==start+(a.y-start+packed_words-1u)%packed_words);
    assert(shift<=48u && a.z<=48u);
    uint64_t bits = ((uint64_t)nondet_uint() << 32u) | nondet_uint();
    assert(b.z == b.w + rate && b.z <= 48u && rate + 16u <= 32u);
    uint tail = (uint)(bits >> b.w);
    assert(((tail >> rate) & 65535u) == ((bits >> b.z) & 65535u));
    assert((tail & 65535u) == ((bits >> b.w) & 65535u));
    assert((b.y+1u)*32u==end+shift);
    assert((a.y-start+1u)*32u==end+a.z);
    assert(start+b.x<2u*packed_words && start+b.y<2u*packed_words);

    uint SK=8u, sg=nondet_uint(), idx=nondet_uint(), iter=nondet_uint();
    __CPROVER_assume(sg<SK && idx<512u && iter<260u);
    uint tile=sg+iter*SK;
    assert(tile%SK==sg && tile/SK==iter && tile<33280u/16u);
    assert(sg*512u+idx<4096u);
    assert((idx%256u)/32u<8u && (idx%256u)%32u<32u);
    uint BN0=32u, j0=nondet_uint();
    __CPROVER_assume(j0<8u);
    uint je=(j0/2u)*2u;
    addr s_even=scalar(je+8u,lane,rate), s_odd=scalar(je+9u,lane,rate);
    assert(s_even.x==s_odd.x && s_even.y==s_odd.y);
    assert(s_even.z==s_odd.z+(rate+1u)/2u);
    uint u0=nondet_uint(), sz=nondet_uint(), group0=nondet_uint(), x0=nondet_uint();
    __CPROVER_assume(u0<2u && sz>=256u && sz<=33280u && sz%256u==0 && group0<sz/256u && x0<16u);
    uint tile0=group0*16u+sg;
    uint src0={expr("src",split).replace("tile","tile0").replace("u *","u0 *")};
    uint pos0={expr("start",split).replace("tile","tile0")};
    uint at=src0*16u+x0;
    uint rotated=(at{rotate_expr};
    assert(src0<sz/16u && src0%8u==sg && pos0+31u<sz);
    assert(rotated==pos0+16u*u0+x0 && rotated<sz);
    assert((rotated/256u)*256u+(rotated%32u/16u)*128u+(rotated%256u/32u)*16u+rotated%16u==at);
    uint ix={expr("slot",split).replace("j","j0").replace("BN","BN0").replace("u *","u0 *",1)};
    assert(ix/512u==u0 && ix%512u<256u && ix%512u/32u==j0 && ix%32u==lane);
    uint ixe=u0*512u+je*BN0+lane;
    assert(ixe/512u==u0 && ixe%512u/32u==je && ixe%512u+BN0+256u<512u);
    uint off=sg*1024u+ix;
    assert(off/1024u==sg && (off+256u)/1024u==sg && off+256u<8192u);
    assert(ix+256u<1024u);
    addr sa=scalar(j0+8u,lane,rate);
    assert(sa.x<2u*packed_words && sa.y<2u*packed_words && sa.z+rate<=48u);
    uint k0=lane, ofs=(k0/16u)*packed_words;
    uint s0=((k0%8u)*4u+j0/2u)*8u+(k0%16u/8u)*4u+j0%2u;
    uint e0=(s0/2u+1u)*rate-((j0%2u)==0u ? (rate+1u)/2u : 0u);
    assert(sa.y>=ofs && sa.x==ofs+(sa.y-ofs+packed_words-1u)%packed_words);
    assert((sa.y-ofs+1u)*32u==e0+rate+sa.z);
    assert((((uint)(bits >> sa.z) >> rate) & 65535u) == ((bits >> (sa.z+rate)) & 65535u));
    uint GROUP=nondet_uint(), j=nondet_uint();
    __CPROVER_assume(GROUP==1u || GROUP==2u || GROUP==4u || GROUP==8u);
    __CPROVER_assume(sg<GROUP && j<256u/(32u*GROUP));
    uint tid={expr("tid",wide)}, THREADS=32u*GROUP;
    uint e={expr("e",wide)};
    assert(e<256u && e%THREADS==tid && e/THREADS==j);
    uint BM=nondet_uint();
    __CPROVER_assume(BM==32u || (BM==64u && (GROUP==2u || GROUP==4u)));
    uint STEPS={body("muse_steps").strip().removeprefix("return ")}
    assert(STEPS==2u || STEPS==4u || STEPS==8u);
    uint K=nondet_uint(), base=nondet_uint(), u=nondet_uint();
    __CPROVER_assume(K>=128u && K<=33280u && K%128u==0);
    __CPROVER_assume(base<K/16u && base%STEPS==0 && u<STEPS);
    uint wide_tile={expr("tile",wide)}, bank_off={bank}, dst=bank_off+({buf});
    assert(wide_tile==base+u && wide_tile*16u+15u<K && (base+STEPS)*16u<=K);
    assert(dst+e+256u<1024u*STEPS && (dst+e-bank_off)/512u==u);
    assert((dst+e+256u-bank_off)/512u==u);
    uint following=base+STEPS;
    uint next={bank.replace("base","following")};
    assert((next>bank_off?next-bank_off:bank_off-next)==STEPS*512u);
    uint r=e/32u, k=e%32u, offset=(k/16u)*packed_words;
    addr w=scalar(r+8u,k,rate);
    uint wide_source=((k%8u)*4u+r/2u)*8u+(k%16u/8u)*4u+r%2u;
    uint end0=(wide_source/2u+1u)*rate-((r%2u)==0u ? (rate+1u)/2u : 0u);
    assert(w.x>=offset && w.y>=offset && w.y<offset+packed_words);
    assert(w.x==offset+(w.y-offset+packed_words-1u)%packed_words);
    assert(w.z+rate<=48u);
    assert((w.y-offset+1u)*32u==end0+rate+w.z);
    assert((((uint)(bits >> w.z) >> rate) & 65535u) == ((bits >> (w.z+rate)) & 65535u));
#ifdef COVER
    __CPROVER_cover(at==33279u && rotated==33279u);
    __CPROVER_cover(at==128u && rotated==16u);
    __CPROVER_cover(off==0u && tile==0u);
    __CPROVER_cover(off+256u==8191u && tile==2079u);
    __CPROVER_cover(source==0u && half_tile==0u && b.x==packed_words-1u);
    __CPROVER_cover(source==255u && half_tile==1u && b.y==packed_words-1u);
    __CPROVER_cover(e+256u==511u && sg==7u && tile==2079u && idx==511u);
    __CPROVER_cover(K==33280u && base+STEPS==2080u && u==STEPS-1u && dst+e+256u==8191u);
    __CPROVER_cover(GROUP==1u && STEPS==2u && dst+e+256u==1024u*STEPS-1u);
    __CPROVER_cover(GROUP==2u && BM==32u && STEPS==4u && dst+e+256u==1024u*STEPS-1u);
    __CPROVER_cover(e+256u==511u && GROUP==1u && j==7u);
#endif
}}
"""
Path(sys.argv[1]).write_text(text)
PY
for rate in 2 3 4 5 6 7 8 10 12; do
  "${CBMC:-cbmc}" "$work/addresses.c" -DRATE="$rate" --unwinding-assertions --unsigned-overflow-check
done
"${CBMC:-cbmc}" "$work/addresses.c" -DRATE=7 -DCOVER --cover cover
