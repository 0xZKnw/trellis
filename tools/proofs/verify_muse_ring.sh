#!/bin/sh
# Check the actual Muse MSL slot arithmetic independently of a checkpoint.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-muse.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 - "$work/ring.c" <<'PY'
from pathlib import Path
import re
import sys

source = Path("engine/src/models/muse/muse_model.blood").read_text()
assert "MUSE_RING_ROWS: u64 = MUSE_SLIDING_WINDOW - 1 + MUSE_BATCH" in source
assert "if !sliding { return muse_initial_capacity(limit) }" in source
assert "if limit > MUSE_RING_ROWS { MUSE_RING_ROWS } else { limit }" in source
assert "m.reserve(m.pos + count)?" in source and "m.reserve(at + count)?" in source
growth = Path("engine/src/models/muse/muse_capacity.blood").read_text()
assert "if target < limit { target } else { limit }" in growth
assert "m.global_rows = target" in growth
assert "uint n=p.y?min(pos+1,2048u):(pos+1), start=pos+1-n;" in source
assert "#define MUSE_RING_ROWS ${MUSE_RING_ROWS}u" in source
write, read = re.findall(r"uint slot=(.*?);", source)
assert all("MUSE_RING_ROWS" in expr for expr in (write, read))
defines = []
for key in ["MUSE_BATCH", "MUSE_LIMIT", "MUSE_SLIDING_WINDOW"]:
    value = int(source.split(f"const {key}: u64 = ", 1)[1].splitlines()[0])
    defines.append(f"#define {key} {value}u")
assert "#define MUSE_SLIDING_WINDOW 2048u" in defines
Path(sys.argv[1]).write_text("\n".join(defines) + """
#include <stdint.h>
#include <assert.h>
typedef uint32_t uint;
#define MUSE_RING_ROWS (MUSE_SLIDING_WINDOW - 1u + MUSE_BATCH)
static void check(uint limit, uint first, uint count, uint sliding, uint pos, uint abs_t) {
    struct { uint y; } p = {sliding};
    // At dispatch the global layer has reserved at least the last write + 1.
    uint cap = !sliding ? first + count : limit > MUSE_RING_ROWS ? MUSE_RING_ROWS : limit;
    uint begin = sliding && first >= MUSE_SLIDING_WINDOW ? first - (MUSE_SLIDING_WINDOW - 1) : 0;
    assert(begin <= abs_t && abs_t < first + count);
    assert(first <= pos && pos < first + count);
    uint wr = """ + write + """;
    uint rd = """ + read + """;
    assert(wr < cap && rd < cap);
    assert(wr * 512u + 511u < cap * 512u);
    assert(rd * 128u + 127u < cap * 128u);
    assert((wr == rd) == (pos == abs_t));
}
#ifdef SYMBOLIC
extern uint nondet_uint(void);
int main(void) {
    uint limit = nondet_uint(), first = nondet_uint(), count = nondet_uint();
    uint sliding = nondet_uint(), wr = nondet_uint(), rd = nondet_uint();
    __CPROVER_assume(limit > 0 && limit <= MUSE_LIMIT && first < limit);
    __CPROVER_assume(count > 0 && count <= MUSE_BATCH && count <= limit - first);
    __CPROVER_assume(sliding <= 1 && first <= wr && wr < first + count);
    __CPROVER_assume(rd < first + count && (!sliding || rd + MUSE_SLIDING_WINDOW > first));
    check(limit, first, count, sliding, wr, rd);
#ifdef COVER
    __CPROVER_cover(first == 2047 && sliding && count == MUSE_BATCH && rd == 0 && wr == MUSE_RING_ROWS - 1);
    __CPROVER_cover(first + count == 32768 && !sliding && wr == rd);
    __CPROVER_cover(first + count == 32768 && sliding && wr == 32767 && rd == 32768 - MUSE_RING_ROWS);
    __CPROVER_cover(first + count == 1048576 && sliding && wr == 1048575 && rd == 1048576 - MUSE_RING_ROWS);
    __CPROVER_cover(first + count == 1048576 && !sliding && wr == 1048575 && rd == 0);
#endif
}
#else
int main(void) {
    // All possible starting positions, both the oldest and newest visible
    // row, and every write position of the longest chunk fitting that start.
    for (uint first = 0; first < MUSE_LIMIT; ++first) {
        uint count = MUSE_LIMIT - first;
        if (count > MUSE_BATCH) count = MUSE_BATCH;
        uint end = first + count;
        for (uint sliding = 0; sliding < 2; ++sliding) {
            uint oldest = sliding && first >= MUSE_SLIDING_WINDOW ? first + 1 - MUSE_SLIDING_WINDOW : 0;
            for (uint wr = first; wr < end; ++wr) {
                check(end, first, count, sliding, wr, oldest);
                check(end, first, count, sliding, wr, end - 1);
                check(end, first, count, sliding, wr, wr);
            }
        }
    }
}
#endif
""")
PY
clang -std=c17 -O1 -Wall -Wextra -Werror -fsanitize=undefined,address "$work/ring.c" -o "$work/ring"
"$work/ring"
if [ "${1:-}" = --cbmc ]; then
    "${CBMC:-cbmc}" "$work/ring.c" -DSYMBOLIC --unsigned-overflow-check
    "${CBMC:-cbmc}" "$work/ring.c" -DSYMBOLIC -DCOVER --cover cover
fi
