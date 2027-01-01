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
assert src.count("threadgroup float partials[8u * 16u * 32u]") == 2
assert "template<uint BM>\ninline void muse_split(" in src
assert "muse_split<16u>(xhat, trellis, yhat, shape, pos.x, lane, sg, partials)" in src
assert "muse_split<8u>(xhat, trellis, yhat, shape, pos.x, lane, sg, partials)" in src
assert "muse_small<1u, 8u>(xhat, trellis, yhat, shape, pos.x, lane, sg, dummy)" in src
assert "muse_small<8u, 8u>(xhat, trellis, yhat, shape, pos.x, lane, sg, partials)" in src
assert "constexpr uint BN = 32u, SK = 8u;" in split
assert "matmul2d_descriptor(BM, BN, 32, false, false, false," in split
assert "dextents<int, 2>{32, int(BM)}" in split
assert "auto right = op.template get_right_input_cooperative_tensor<half, half, float>();" in split
assert "using Right = typename Op::template cooperative_tensor_right_input_t<half, half, float>;" in split
assert "auto acc = op.template get_destination_cooperative_tensor<Left, Right, float>();" in split
assert "threadgroup half" not in split and "reinterpret_cast" not in split
assert "simdgroup_barrier(" not in split
assert "bool layout = right.get_capacity() == 32u;" in split
assert "for (ushort j = 0; j < 32u; ++j)" in split
assert "&& uint(xy[0]) == col_base + (j & 3u) + 16u * ((j >> 3u) & 1u)" in split
assert "&& uint(xy[1]) == row_base + 8u * ((j >> 2u) & 1u) + 16u * ((j >> 4u) & 1u);" in split
assert "bool fast = simd_all(layout);" in split
assert "uint4 windows[4];" in split
assert "windows[c] = muse_window(lane, c, rate);" in split
assert "if (fast) {" in split and "} else {" in split
assert split.count("for (uint tile = sg; tile < K / 16u; tile += 2u * SK)") == 2
assert "uint stride = (N / 16u) * (4u * rate);" in split
assert "trellis + ulong(src) * stride + column * 8u * rate" in split
assert "uint src = tile + u * SK;" in split
assert "uint4 a = windows[c];" in split
assert "uint offset = half_tile * packed_words;" in split
assert "ulong pair = (ulong(w[offset + a.x]) << 32u) | ulong(w[offset + a.y]);" in split
assert "half2 values = muse_mul1_pair(uint(pair >> a.w), rate);" in split
assert "right[ushort(u * 16u + half_tile * 8u + c)] = values.x;" in split
assert "right[ushort(u * 16u + half_tile * 8u + c + 4u)] = values.y;" in split
assert "uint row = uint(xy[1]), col = uint(xy[0]);" in split
assert "uint src = tile + (row >> 4u) * SK;" in split
assert "right[j] = muse_at(w, muse_address(row & 15u, col, rate));" in split
assert split.count("op.run(left, right, acc);") == 2
assert "uint start = (tile + sg) * 16u;" in split
assert split.rindex("op.run(") < split.index("partials[sg * 512u + r * BN + c]")
assert split.index("partials[sg * 512u + r * BN + c]") < split.index("threadgroup_barrier(")
assert "for (uint split = 0u; split < SK; ++split) sum += partials[split * 512u + idx]" in split
split_src = re.findall(r"\bsrc = ([^;]+);", split)[0]
split_start = re.findall(r"\bstart = ([^;]+);", split)[0]
rotate = body("muse_qmm_in")
assert "(shape.z == 1u || shape.z == 9u) && shape.x % 256u == 0u" in rotate
for kernel in ("muse_qmm_split8", "muse_qmm_split8_m8"):
    assert "if (shape.x % 256u == 0u)" in body(kernel)
qmm = Path("engine/src/models/muse/muse_qmm.blood").read_text()
assert "count.to_u32(), plan.product.to_u32(), 0u32" in qmm
assert "padded: 8u64, bm: 8u64" in qmm
assert "product: if split { 9u64 } else { 8u64 }" in qmm
assert "Vec.with_capacity<metal.Pipeline>(10u64)" in qmm
assert '("muse_qmm_small8", 32u64), ("muse_qmm_split8_m8", 256u64)' in qmm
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
assert "dextents<int, 2>{16, int(BM)}" in small
assert "matmul2d_descriptor(BM, 32, 16, false, false, false," in small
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
    uint u0=nondet_uint(), sz=nondet_uint(), group0=nondet_uint(), x0=nondet_uint();
    __CPROVER_assume(u0<2u && sz>=256u && sz<=33280u && sz%256u==0 && group0<sz/256u && x0<16u);
    uint tile0=group0*16u+sg;
    uint src0={split_src.replace("tile","tile0").replace("u *","u0 *")};
    uint pos0={split_start.replace("tile","tile0")};
    uint at=src0*16u+x0;
    uint rotated=(at{rotate_expr};
    assert(src0<sz/16u && src0%8u==sg && tile0+SK<sz/16u && pos0+31u<sz);
    assert(rotated==pos0+16u*u0+x0 && rotated<sz);
    assert((rotated/256u)*256u+(rotated%32u/16u)*128u+(rotated%256u/32u)*16u+rotated%16u==at);
    // Cooperative layout: fast-path indices place values.x/y on the two rows
    // of this lane's 16-column half-block, and u selects the +16 K tile.
    uint jx=u0*16u+half_tile*8u+c, jy=jx+4u;
    assert(jx<32u && jy<32u);
    assert((jx>>4u)==u0 && ((jx>>3u)&1u)==half_tile && (jx&3u)==c && ((jx>>2u)&1u)==0u);
    assert((jy>>4u)==u0 && ((jy>>3u)&1u)==half_tile && (jy&3u)==c && ((jy>>2u)&1u)==1u);
    uint jx_col=col_base+(jx&3u)+16u*((jx>>3u)&1u);
    uint jx_row=row_base+8u*((jx>>2u)&1u)+16u*((jx>>4u)&1u);
    uint jy_col=col_base+(jy&3u)+16u*((jy>>3u)&1u);
    uint jy_row=row_base+8u*((jy>>2u)&1u)+16u*((jy>>4u)&1u);
    assert(jx_col==col && jx_row==row_base+16u*u0);
    assert(jy_col==col && jy_row==row_base+8u+16u*u0);
    // Public-coordinate fallback: row selects the K16 tile and local row.
    uint frow=nondet_uint(), fcol=nondet_uint();
    __CPROVER_assume(frow<32u && fcol<32u);
    uint fu=frow>>4u, floc=frow&15u;
    assert(fu<2u && floc<16u && frow==fu*16u+floc);
    assert(tile0+fu*SK<sz/16u);
    addr fa=scalar(floc,fcol,rate);
    uint fofs=(fcol/16u)*packed_words;
    assert(fofs==0u || fofs==packed_words);
    assert(fa.x>=fofs && fa.x<fofs+packed_words);
    assert(fa.y>=fofs && fa.y<fofs+packed_words);
    assert(fa.x<2u*packed_words && fa.y<2u*packed_words);
    assert(fa.x==fofs+(fa.y-fofs+packed_words-1u)%packed_words);
    assert(fa.z<=48u && fa.z+rate<=48u);
    assert((((uint)(bits >> fa.z) >> rate) & 65535u) == ((bits >> (fa.z+rate)) & 65535u));
    // Partials use a fixed 512-float slot per split for both BM=16 and BM=8.
    assert((sg*512u+idx)/512u==sg && (sg*512u+idx)%512u==idx);
    uint BM8=8u, r8=nondet_uint(), c8=nondet_uint(), s8=nondet_uint(), idx8=nondet_uint();
    __CPROVER_assume(r8<BM8 && c8<32u && s8<8u && idx8<BM8*32u);
    uint p8=sg*512u+r8*32u+c8;
    assert(p8/512u==sg && p8%512u<BM8*32u && p8%512u==r8*32u+c8 && p8<4096u);
    assert(s8*512u+idx8<4096u && (s8*512u+idx8)/512u==s8);
    assert(s8*512u+idx8 < 8u*512u && idx8/32u<8u && idx8%32u<32u);
    uint BMv=nondet_uint();
    __CPROVER_assume(BMv==8u || BMv==16u);
    uint ridx=sg*32u+lane;
    assert(ridx<BMv*32u && ridx/32u<BMv && ridx%32u==lane);
    if (BMv==8u) assert(ridx+256u>=BMv*32u);
    if (BMv==16u) assert(ridx+256u<BMv*32u && ridx+512u>=BMv*32u);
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
    __CPROVER_cover(jx==16u && jy==20u && u0==1u && half_tile==0u && c==0u);
    __CPROVER_cover(jx==27u && jy==31u && u0==1u && half_tile==1u && c==3u);
    __CPROVER_cover(frow==31u && fcol==31u && fu==1u && floc==15u);
    __CPROVER_cover(source==0u && half_tile==0u && b.x==packed_words-1u);
    __CPROVER_cover(source==255u && half_tile==1u && b.y==packed_words-1u);
    __CPROVER_cover(e+256u==511u && sg==7u && tile==2079u && idx==511u);
    __CPROVER_cover(K==33280u && base+STEPS==2080u && u==STEPS-1u && dst+e+256u==8191u);
    __CPROVER_cover(GROUP==1u && STEPS==2u && dst+e+256u==1024u*STEPS-1u);
    __CPROVER_cover(GROUP==2u && BM==32u && STEPS==4u && dst+e+256u==1024u*STEPS-1u);
    __CPROVER_cover(e+256u==511u && GROUP==1u && j==7u);
    __CPROVER_cover(p8==3839u && sg==7u && r8==7u && c8==31u);
    __CPROVER_cover(s8==7u && idx8==255u);
#endif
}}
"""
Path(sys.argv[1]).write_text(text)
PY
for rate in 2 3 4 5 6 7 8 10 12; do
  "${CBMC:-cbmc}" "$work/addresses.c" -DRATE="$rate" --unwinding-assertions --unsigned-overflow-check
done
"${CBMC:-cbmc}" "$work/addresses.c" -DRATE=7 -DCOVER --cover cover
