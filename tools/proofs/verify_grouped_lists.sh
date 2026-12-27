#!/bin/sh
# A single arbitrary 32-route tile. Prefix and suffix are the numbers of
# matches before/after this lane, assuming the Metal integer SIMD contract.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-grouped-lists.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 - "$work/lists.c" <<'PY'
from pathlib import Path
import re
import sys

source = Path("engine/src/shared/grouped.blood").read_text()
s = source.split("kernel void grouped_build_expert_lists(", 1)[1].split("\n}", 1)[0]
assert "uint expert [[threadgroup_position_in_grid]]" in s
assert "uint lane [[thread_index_in_simdgroup]]" in s
assert "const GROUPED_BATCH_LIST_STRIDE: u64 = 1024u64" in source
assert "const GROUPED_BATCH_PAIRS: u64 = 1024u64" in source
for name in ("prepare_pool_lists", "prepare_records_batch_lists"):
    caller = source.split("pub fn Grouped." + name + "(", 1)[1].split("\n}", 1)[0]
    assert "pair_count == 0u64 || pair_count > GROUPED_BATCH_PAIRS" in caller
    assert "ids.length() < pair_count * 4u64" in caller
    assert "enc.dispatch(256u64, 1u64, 1u64, 32u64, 1u64, 1u64)?" in caller
body = " ".join(s.split(") {", 1)[1].split())
match = re.fullmatch(
    r"uint count = 0u; for \(uint base = 0u; base < pair_count; base \+= 32u\) \{ "
    r"uint p = ([-a-z 0-9+*]+); uint hit = uint\(p < pair_count && ids\[p\] == expert\); "
    r"uint rank = simd_prefix_exclusive_sum\(hit\); uint total = simd_sum\(hit\); "
    r"if \(hit != 0u\) lists\[([-a-z 0-9+*]+)\] = p; (count \+= total;) "
    r"\} if \(lane == 0u\) counts\[expert\] = count;", body)
if not match:
    raise ValueError("review grouped list kernel")
program = """
#include <assert.h>
typedef unsigned int uint;
uint nondet_u32(void);
int main(void) {
    uint pair_count=nondet_u32(), base=nondet_u32(), lane=nondet_u32(), expert=nondet_u32(), count=nondet_u32();
    __CPROVER_assume(pair_count > 0 && pair_count <= 1024);
    __CPROVER_assume(base < pair_count && base % 32 == 0 && count <= base);
    __CPROVER_assume(lane < 32 && expert < 256);
    uint p = @P@;
    assert(p == base + lane);
    uint width = pair_count - base < 32 ? pair_count - base : 32;
    uint rank = nondet_u32(), after = nondet_u32(), hit = (p < pair_count && nondet_u32() == expert);
    __CPROVER_assume(rank <= (lane < width ? lane : width));
    __CPROVER_assume(after <= (lane+1 < width ? width - lane - 1 : 0));
    uint total = rank + hit + after;
    uint old = count;
    if (hit) {
        uint address = @ADDR@;
        assert(p < pair_count);
        assert(address >= expert * 1024 + old);
        assert(address < expert * 1024 + old + total);
        assert(address == expert * 1024 + old + rank);
        assert(address < (expert+1) * 1024 && address < 256 * 1024);
        if (after > 0) {
            uint later = nondet_u32();
            __CPROVER_assume(later >= rank + 1 && later < total);
            assert(address < expert * 1024 + old + later);
        }
    }
    @INC@
    assert(count >= old && count == old + total);
    assert(count <= base + 32 && count <= pair_count);
    assert(base + 32 <= 1024);
#ifdef COVER
    __CPROVER_cover(hit && p == 1023 && count == 1024 && expert == 255);
    __CPROVER_cover(hit && p == 0 && after == 31);
    __CPROVER_cover(!hit && p == 1023 && pair_count == 993 && count == 1);
    __CPROVER_cover(hit && p == 319 && pair_count == 320 && count == 32);
    __CPROVER_cover(hit && p == 32 && pair_count == 33 && count == 33);
    __CPROVER_cover(!hit && p == 31 && pair_count == 1 && count == 0);
#endif
}
"""
for k, value in zip(("@P@", "@ADDR@", "@INC@"), match.groups(), strict=True):
    program = program.replace(k, value)
Path(sys.argv[1]).write_text(program)
PY
"${CBMC:-cbmc}" "$work/lists.c" --unsigned-overflow-check
"${CBMC:-cbmc}" "$work/lists.c" -DCOVER --cover cover
