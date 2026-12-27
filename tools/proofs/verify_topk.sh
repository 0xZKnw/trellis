#!/bin/sh
# Integer offsets and rank selection extracted from the TopK Metal program.
# Binary cut: for any threshold in the strict score/id order, a sorted list
# contains a prefix of winners. Comparisons on the same side are arbitrary.
# Does not verify the SIMD sort, barriers or floating-point comparisons.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-topk.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 - "$work/rank.c" <<'PY'
from pathlib import Path
import re
import sys

source = Path("engine/sampling_metal/topk.blood").read_text()
for token in (
    "const TOPK_TILE: u64 = 2048", "constant uint TOPK_TILE = 2048u;",
    "const TOPK_MAX_COUNT: u64 = 16777216", "const TOPK_MAX_K: u64 = 128",
    "const TOPK_MERGE_THREADS: u64 = 32", "const TOPK_THREADS: u64 = 256",
    "if (width == 32u)", "if (side == step)", "if (side == 0u)",
    "for (uint step = 1u; step <= 4u; step <<= 1u)",
    "for (uint o = tid; o < m.k; o += 32u)",
    "if (a.score != b.score) return a.score > b.score;", "return a.id < b.id;",
):
    assert token in source, token
def one(pattern, text=source):
    match, = re.findall(pattern, text)
    return match
rank = one(r"(uint lo = 0u, hi = o;.*?out\[out_base \+ o\] = topk_better\(r, l\) \? r : l;)",
           " ".join(source.split()))
rank = re.sub(r"TopKCandidate ([rl]) = src\[(right|left)_base \+ (.*?)\];",
              r"uint \1 = cut(\2, \3, k);", rank)
rank = rank.replace("out[out_base + o]", "uint answer")
assert rank.count("cut(") == 4 and rank.count("topk_better(") == 2
program = """
#include <assert.h>
typedef unsigned int uint;
uint nondet_u32(void);
uint topk_better(uint r, uint l) { return r == l ? nondet_u32() & 1u : r > l; }
uint cut(uint winners, uint index, uint k) {
    assert(index < k);
    return index < winners;
}
int main(void) {
    uint g=nondet_u32(), sg=nondet_u32(), lane=nondet_u32(), j=nondet_u32(), step=nondet_u32(), stride=nondet_u32();
    __CPROVER_assume(g < 8192 && sg < 8 && lane < 32 && j < 4);
    __CPROVER_assume(step == 1 || step == 2 || step == 4);
    __CPROVER_assume(stride && stride <= 16 && (stride & (stride-1)) == 0);
    uint start=g*2048, base=@BASE@;
    assert(base+32*j+128 < start+2048);
    assert(base+32*j+128 < 16777216);
    uint partner=lane^stride;
    assert(partner < 32 && partner != lane && (partner^stride)==lane);
    uint side=@SIDE@, stride_index=32*j+lane;
    if (side == step) {
        uint address=@WRITE@;
        assert(address/128 == sg && address%128 == 127-stride_index && address < 2048);
        assert((sg & (step-1)) == 0 && (sg & step) != 0);
    }
    if (side == 0) {
        uint address=@READ@;
        assert(sg+step < 8 && address < 2048 && address/128 == sg+step);
        assert(address%128 == stride_index && ((sg+step) & (2*step-1)) == step);
    }
    uint k=nondet_u32(), lists=nondet_u32(), group=nondet_u32(), o=nondet_u32(), left=nondet_u32(), right=nondet_u32();
    __CPROVER_assume(k >= 1 && k <= 128 && o < k);
    __CPROVER_assume(lists >= 2 && lists <= 8192 && group < (lists+1)/2);
    __CPROVER_assume(left <= k && right <= k);
    assert(2*group < lists && (2*group)*k+o < 8192*128);
    assert(group*k+o < 4096*128);
    if (2*group+1 < lists) {
        assert((2*group+1)*k+o < 8192*128);
        @RANK@
        assert(lo == hi && lo <= o);
        assert(answer == (o < left+right));
#ifdef COVER
        __CPROVER_cover(lo==0 && o==127 && answer);
        __CPROVER_cover(lo==127 && o==127 && !answer);
        __CPROVER_cover(lo==63 && o==127 && answer);
        __CPROVER_cover(k==1 && left==0 && right==1);
        __CPROVER_cover(group==4095 && k==128 && o==127);
#endif
    } else {
        assert(2*group+1==lists);
#ifdef COVER
        __CPROVER_cover(group==4095 && lists==8191 && o==127);
#endif
    }
#ifdef COVER
    __CPROVER_cover(side==1 && step==1 && sg==7 && lane==31);
    __CPROVER_cover(side==2 && step==2 && sg==6 && j==3);
    __CPROVER_cover(side==4 && step==4 && sg==4);
    __CPROVER_cover(side==0 && step==4 && sg==0 && j==3 && lane==31);
#endif
}
"""
for key, value in {
    "@BASE@": one(r"uint base = (start \+ sg [^;]+);"),
    "@SIDE@": one(r"uint side = ([^;]+);"),
    "@WRITE@": one(r"sh\[(sg\*128u[^\]]+)\] = a\[j\];"),
    "@READ@": one(r"TopKCandidate v = sh\[([^\]]+)\];"),
    "@RANK@": rank,
}.items():
    program = program.replace(key, value)
Path(sys.argv[1]).write_text(program)
PY
"${CBMC:-cbmc}" "$work/rank.c" --unsigned-overflow-check --unwind 8 --unwinding-assertions
"${CBMC:-cbmc}" "$work/rank.c" -DCOVER --cover cover --unwind 8
