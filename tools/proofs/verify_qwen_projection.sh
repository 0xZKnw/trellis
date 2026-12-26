#!/bin/sh
# Check the actual Q4 K6 shader address and bit expressions. This models one
# arbitrary active thread, not floating-point math or barrier scheduling.
set -eu
src=${1:-"$(dirname "$0")/../../engine/src/models/qwen4/q4_projection.blood"}
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-qwen-projection.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 -B - "$src" "$work/projection.c" <<'PY'
from pathlib import Path
import re
import sys

path = Path(sys.argv[1])
src = path.read_text()
inner = src.split("kernel void q4p_inner(", 1)[1].split("\n}", 1)[0]
pack = src.split("kernel void q4p_pack(", 1)[1].split("\n}", 1)[0]
check = src.split("inline void q4p_check_scales(", 1)[1].split("\n}", 1)[0]
rotate = src.split("inline float q4p_rotate(", 1)[1].split("\n}", 1)[0]
model = path.with_name("q4_model.blood").read_text()
mtp = path.with_name("q4_mtp.blood").read_text()
for text, anchors in [
    (model, ["Q4MD_HIDDEN: u64 = 2048\n", "Q4MD_VOCAB: u64 = 248320\n"]),
    (mtp, ["Q4MTP_SHORTLIST_GROUPS: u64 = 32u64", "Q4MTP_SHORTLIST_WORDS: u64 = 256u64"]),
    (src, ["Q4P_CHUNK: u64 = 2048\n", "rows == 0 || rows >= Q4MD_VOCAB",
           "ids[i].to_u64() >= Q4MD_VOCAB", "ids[i - 1] >= ids[i]",
           "let start = ids[first].to_u64() / Q4P_CHUNK * Q4P_CHUNK",
           "let cols = if Q4MD_VOCAB - start < Q4P_CHUNK { Q4MD_VOCAB - start } else { Q4P_CHUNK }",
           "while last < rows && ids[last].to_u64() < start + cols { last += 1 }",
           "dev.new_buffer(Q4P_CHUNK * Q4MD_HIDDEN * 4)", "dev.new_buffer(rows * 4)",
           "dev.new_buffer(rows * Q4MTP_SHORTLIST_WORDS * 4)",
           "enc.set_u32s(2, [start.to_u32()])", "enc.set_u32s(8, [start.to_u32(), first.to_u32()])",
           "enc.dispatch(cols / 128, Q4MD_HIDDEN, 1, 128, 1, 1)",
           "enc.dispatch(Q4MD_HIDDEN / 128, last - first, 1, 128, 1, 1)"]),
    (inner, ["threadgroup float work[128]", "q4p_rotate(float(x), t, work)"]),
    (check, ["if (row != 0u) return;", "uint i = input; i < 248320u; i += 2048u",
             "!isfinite(factors[i])"]),
    (pack, ["threadgroup float work[128]", "work[t] = isfinite(x)", "id = ids[row]",
            "q4p_check_scales(sv, invalid, row, input);"]),
]:
    for anchor in anchors:
        if anchor not in text:
            raise ValueError(f"review changed launch or shape: {anchor}")
if src.count("dev.new_buffer(rows * Q4MTP_SHORTLIST_GROUPS * 2)") != 2:
    raise ValueError("review scale and bias sizes")


def subs(body, array):
    return re.findall(r"\b" + array + r"\[([^]]+)\]", body)


def one(body, array):
    index, = subs(body, array)
    return index


def decl(body, name):
    return body.split("const uint " + name + " = ", 1)[1].split(";", 1)[0]


# Model only the two values actually fetched. Prove the slot and the bit
# position separately, including when both slots refer to the same word.
hi, lo = subs(inner, "packed")
pair = inner.split("const ulong pair = ", 1)[1].split(";", 1)[0]
pair = pair.replace(f"packed[{hi}]", "high").replace(f"packed[{lo}]", "low")
code = inner.split("const uint code = ", 1)[1].split(" * 0x83dcd12du;", 1)[0]
indices = inner.split("const uint input", 1)[1].split("const ulong pair", 1)[0]
pair_a, pair_b = subs(pack, "work")[-2:]
if subs(pack, "work")[:2] != ["128", "t"] or len(subs(pack, "work")) != 4:
    raise ValueError("review pack scratch")
guard = pack.split("if (", 2)[2].split(") return;", 1)[0]
leader = pack.split("const uint byte", 1)[1].split("if (", 1)[1].split(") {", 1)[0]
row, ids = decl(pack, "row").split(", ")
if ids != "id = ids[row]":
    raise ValueError("review ID lookup")
scratch = "\n".join(f"assert(({idx}) < 128u);" for idx in dict.fromkeys(subs(rotate, "work")))
states = "\n".join(f"HIT(state=={i}u);" for i in range(256))
Path(sys.argv[2]).write_text(f"""
#include <assert.h>
typedef unsigned int uint;
typedef unsigned long long ulong;
#define ulong(x) ((ulong)(x))
#define uint(x) ((uint)(x))
#define ushort(x) ((unsigned short)(x))
extern uint nondet_uint(void);
enum {{ H=2048, V=248320, C=2048 }};
#ifdef COVER
#define HIT(x) __CPROVER_cover(x)
#else
#define HIT(x) ((void)0)
#endif
int main(void) {{
    struct {{ uint x,y; }} group = {{nondet_uint(),nondet_uint()}};
    uint t=nondet_uint(), first_id=nondet_uint();
    __CPROVER_assume(t<128 && first_id<V);
    uint start=first_id/C*C, cols=V-start<C ? V-start : C;
    assert(start%128==0 && cols%128==0 && cols>0 && start+cols<=V);
    uint k={decl(rotate,"k")};
    {scratch}
    if (nondet_uint() & 1u) {{
        __CPROVER_assume(group.x<cols/128u && group.y<H);
        const uint input{indices}
        assert(col-start==128u*group.x+t);
        assert(input==group.y && col>=start && col<start+cols && col<V);
        // codec.rs permutation maps this state back to the tile coordinate.
        assert(lane<32 && state<256);
        uint r=2u*((state/8u)%4u)+(state%2u)+8u*((state/2u)%2u);
        uint c=state/32u+8u*((state/4u)%2u);
        assert(r==input%16u && c==col%16u);
        uint block=(input/16u*(V/16u)+col/16u)*48u;
        uint ia={hi}, ib={lo};
        assert(tile==block && ia>=block && ib>=block && ia<block+48u && ib<block+48u);
        assert(ia<(H/16u)*(V/16u)*48u && ib<(H/16u)*(V/16u)*48u);
        assert(shift<32u);
        uint high=nondet_uint(), low=nondet_uint();
        ulong pair={pair};
        uint code={code};
        // Check all sixteen output bits against a circular MSB-first bit
        // stream. State 0 crosses word 47 -> 0. No packed array is allocated.
        uint bit=nondet_uint();
        __CPROVER_assume(bit<16u);
        uint pos=(1535u+6u*(state+1u)-bit)%1536u;
        uint source_bit=shift+bit;
        assert((source_bit<32u?ib:ia)==block+pos/32u);
        assert(source_bit%32u==31u-pos%32u);
        uint src_word=(source_bit<32u?low:high);
        assert(((code>>bit)&1u)==((src_word>>(31u-pos%32u))&1u));
        uint dst={one(inner,"inner")};
        assert(dst<cols*H && dst<C*H && dst/H==col-start && dst%H==input);
        {states}
        HIT(state==0 && col==0 && input==0 && bit==15 && ia==47 && ib==0);
        HIT(state==5 && ia!=ib && bit==0);
        HIT(state==255 && col==V-1 && input==H-1 && cols==512 && dst==512u*H-1u);
    }} else {{
        uint rows=nondet_uint(), first=nondet_uint(), id=nondet_uint();
        __CPROVER_assume(rows>0 && rows<V && first<rows);
        __CPROVER_assume(group.x<H/128u && group.y<rows-first);
        // The host gives pack a contiguous interval of sorted IDs in this
        // chunk. Abstract its length by the row and its chunk membership.
        __CPROVER_assume(id>=first_id && id<start+cols && (!group.y ? id==first_id : id>first_id));
        struct {{ uint x,y; }} range={{start,first}};
        uint row={row}, input={decl(pack,"input")};
        assert(row==first+group.y && row<rows);
        assert(input==128u*group.x+t);
        // The first dispatched row has all H input lanes. Every vocabulary
        // index therefore belongs to exactly one lane and one loop iteration.
        uint scale=nondet_uint();
        __CPROVER_assume(scale<V);
        uint lane=scale%H, step=scale/H;
        assert(lane<H && lane+step*H==scale);
        assert((lane/128u)*128u+lane%128u==lane && lane/128u<H/128u);
        assert(scale+H>scale);
        HIT(row==0 && input==lane && scale==V-1);
        assert(input<H && ({one(pack,"su")})==input && ({one(pack,"sv")})==id && id<V);
        uint ix={one(pack,"inner")};
        assert(ix<cols*H && ix<C*H && ix/H==id-start && ix%H==input);
        assert(({guard})==(t>=64u));
        HIT(id==V-1 && t==127 && input==H-1 && ix==512u*H-1u);
        if ({guard}) return 0;
        uint a={pair_a}, b={pair_b};
        assert(a==2u*t && b==a+1u && b<128u);
        uint byte={decl(pack,"byte")}, out={one(pack,"weights")};
        assert(out<rows*1024u && out==byte);
        assert(2u*out==row*H+128u*group.x+a && 2u*out+1u==row*H+128u*group.x+b);
        assert(({leader})==(t%32u==0));
        if ({leader}) {{
            uint s={one(pack,"scales")}, z={one(pack,"biases")};
            assert(s<rows*32u && z==s && s==row*32u+2u*group.x+t/32u);
            HIT(rows==79616 && row==79615 && id==248076 && s==2547711u);
        }}
        HIT(rows==1 && row==0 && out==0 && id==0);
        HIT(rows==79616 && row==79615 && id==248076 && out==81526783u);
        HIT(rows==V-1 && row==V-2 && id==V-1 && out==rows*1024u-1u);
    }}
}}
""")
PY
"${CBMC:-cbmc}" "$work/projection.c" --bounds-check --pointer-check --unsigned-overflow-check --unwinding-assertions
"${CBMC:-cbmc}" "$work/projection.c" -DCOVER --cover cover > "$work/coverage"
cat "$work/coverage"
grep -Eq '265 of 265 covered' "$work/coverage"
