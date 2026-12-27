#!/bin/sh
# Verify one route step under the table invariant, the wave cut, and the
# actual Metal FFN buffer indices. No claim about eviction or GPU arithmetic.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-nano.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 - "$work/pool.c" <<'PY'
from pathlib import Path
import re
import sys

pf = Path("engine/src/models/nano/nano_prefill.blood").read_text()
grouped = Path("engine/src/shared/grouped.blood").read_text()
select = pf.split("fn nano_wave_routes(", 1)[1].split("\n}", 1)[0]
defines = []
for k in ["MAX_T", "WAVE_TOKENS", "MAX_PAIRS", "TOP", "LATENT", "EXPERTS"]:
    name = "NANO_PF_" + k
    value = int(pf.split(f"const {name}: u64 = ", 1)[1].split("u64", 1)[0])
    defines.append(f"#define {name} {value}u")
assert "if id >= NANO_PF_EXPERTS { return .None }" in select
assert "let prev = last[id].to_u64()" in select
assert "indices[pair] = unique.to_u32()" in select
assert "last[id] = (pair + 1).to_u32()" in select
assert "if pair + 1 == NANO_PF_WAVE_TOKENS * NANO_PF_TOP { first = unique }" in select
assert "if unique > capacity {" in select and "first > capacity" in select
assert "pairs = NANO_PF_WAVE_TOKENS * NANO_PF_TOP" in select
dup, = re.findall(r"if (prev > .+?) \{ return .None \}", select)
index, = re.findall(r"indices\[pair\] = indices\[(.+?)\]", select)
off, = re.findall(r"let off = (.+)", select)
msl = grouped.split("kernel void grouped_nano_w1_relu2_in2(", 1)[1].split("\n}", 1)[0]
assert "uint expert = group.y;" in msl
assert "uint slot = ids[expert];" in msl
assert msl.count("+ ulong(slot) * ulong(m.cols) + ulong(col);") == 2
assert "float4(rp[0], rp[32], rp[64], rp[96])" in msl
assert "device half* tp = tmp2 + output;" in msl
assert "enc.dispatch(8u64, pair_count, 1u64, 128u64, 1u64, 1u64)?" in grouped
block, = re.findall(r"uint colblock = (.+?);", msl)
col, = re.findall(r"uint col = (.+?);", msl)
dst, = re.findall(r"ulong output = (.+?);", msl)
Path(sys.argv[1]).write_text("\n".join(defines) + """
#include <stdint.h>
#include <assert.h>
typedef uint32_t uint;
#define ulong(x) ((uint64_t)(x))
extern uint nondet_uint(void);
int main(void) {
    const uint t = nondet_uint(), pair = nondet_uint(), id = nondet_uint(), prev = nondet_uint(), unique = nondet_uint();
    __CPROVER_assume(t > 0 && t <= NANO_PF_MAX_T && pair < t * NANO_PF_TOP);
    __CPROVER_assume(id < NANO_PF_EXPERTS);
    // Last stores one plus an earlier position, or zero. The number of
    // assigned ranks before processing pair cannot exceed pair.
    __CPROVER_assume(prev <= pair && unique <= pair);
    const uint off = """ + off + """;
    assert(off + 4 <= 1280 && off + 4 <= t * NANO_PF_TOP * 4);
    assert(id < 512 && pair < 320 && pair < NANO_PF_MAX_PAIRS);
    const _Bool duplicate = """ + dup + """;
    assert(duplicate == (prev != 0 && (prev-1)/NANO_PF_TOP == pair/NANO_PF_TOP));
    if (!duplicate) {
        const uint next = unique + (prev == 0);
        if (prev != 0) {
            uint prior = """ + index + """;
            assert(prior < pair && prior / NANO_PF_TOP < pair / NANO_PF_TOP);
            uint rank = nondet_uint();
            __CPROVER_assume(rank < unique);
            assert(rank < next && rank < 320);
        } else {
            assert(unique < next && unique < 320);
        }
        assert(next <= pair+1 && pair+1 <= NANO_PF_MAX_PAIRS);
    }
    const uint cap = nondet_uint(), total = nondet_uint(), first = nondet_uint();
    const uint cut = NANO_PF_WAVE_TOKENS * NANO_PF_TOP;
    __CPROVER_assume(cap > 0 && cap <= 224 && total > 0 && total <= t*NANO_PF_TOP);
    __CPROVER_assume(first <= total && first <= cut);
    _Bool split = total > cap;
    __CPROVER_assume(!split || (t > NANO_PF_WAVE_TOKENS && first <= cap));
    uint rows = split ? NANO_PF_WAVE_TOKENS : t;
    uint taken = rows * NANO_PF_TOP;
    assert(taken > 0 && taken <= NANO_PF_MAX_PAIRS && taken <= t*NANO_PF_TOP);
    assert((split ? first : total) <= cap && cap <= 224);
    assert(!split || (t-rows > 0 && (t-rows)*NANO_PF_TOP <= 160));
    assert(!split || taken*4 + (t-rows)*NANO_PF_TOP*4 <= 1280);
    uint expert = nondet_uint(), slot = nondet_uint(), lane = nondet_uint(), warp = nondet_uint();
    struct { uint x; } group = { nondet_uint() };
    struct { uint cols; } m = { 4096u };
    __CPROVER_assume(expert < taken && slot < cap && group.x < 8 && warp < 4 && lane < 32);
    uint colblock = """ + block + """;
    uint col = """ + col + """;
    uint64_t output = """ + dst + """;
    assert(col + 96 < m.cols);
    assert(output + 96 < taken*m.cols);
    assert((output + 97)*4 <= NANO_PF_MAX_PAIRS*m.cols*4);
    assert((output + 97)*2 <= NANO_PF_MAX_PAIRS*m.cols*2);
    assert(ulong(slot)*m.cols + col + 96 < cap*m.cols);
    assert((expert/NANO_PF_TOP+1)*NANO_PF_LATENT <= rows*768);
#ifdef COVER
    __CPROVER_cover(pair == 0 && prev == 0 && unique == 0 && id == 511);
    __CPROVER_cover(duplicate && pair == 319 && prev == 319);
    __CPROVER_cover(!duplicate && pair == 10 && prev == 10);
    __CPROVER_cover(t == 32 && total == 225 && first == 160 && split && cap == 224);
    __CPROVER_cover(total == 224 && !split && output + 97 == 320*4096 && slot == 223);
    __CPROVER_cover(t == 17 && split && rows == 16 && cap == 160);
#endif
}
""")
PY
"${CBMC:-cbmc}" "$work/pool.c" --unsigned-overflow-check
"${CBMC:-cbmc}" "$work/pool.c" -DCOVER --cover cover
