#!/bin/sh
# Check the sampled draft ceiling over all unsigned counters and the tail
# ownership transitions for one block. The C model represents each index
# row by a tag. It does not simulate Metal, QSA or floating-point results.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-q4-cycle.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
python3 - "$work/cycle.c" <<'PY'
from pathlib import Path
import re
import sys

source = Path("engine/src/models/qwen4/q4_mtp.blood").read_text()
def body(name):
    return source.split("fn " + name + "(", 1)[1].split("\n}", 1)[0].split(" {\n", 1)[1]

def require_order(s, patterns):
    for p in patterns:
        assert p in s, p
        s = s.split(p, 1)[1]

cycle = body("Q4Mtp.cycle")
step = body("q4mtp_draft_one")
rule = body("q4mtp_draft_width").strip()
condition = re.fullmatch(r"if (.*?) \{ 1u64 \} else \{ width \}", rule, re.S).group(1)
require_order(cycle, [
    "if used_lookup {", "width = proposals.len()", "} else {",
    "width = q4mtp_draft_width(width, mt.evict, !(sampling_mode(draw.settings) is .Greedy),",
    "mt.blocks_run, mt.proposed, mt.accepted)", "for d in 0..width {",
    "q4mtp_draft_one(mut mt, mut m, src_hid, cur_tok, d)?",
    "if width > 1u64 { mt.pos = start_mt_pos + 1u64 }",
    "if mt.evict {", "q4mtp_evict_width(tops.view_of())",
])
copy = re.search(r"if (mt.long_mode && step == \du64) \{", step).group(1)
use = re.search(r"let tail = if (.*?) \{ mt.saved_itail \} else \{ mt.itail \}", step).group(1)
require_order(step, [
    "if " + copy, "cb.blit_encoder()?",
    "bl.copy_buffer(mt.itail, 0u64, mt.saved_itail, 0u64, QL_TAIL_BYTES)?",
    "bl.end()?", "let tail = if " + use, "cb.compute_encoder()?",
    "q4mtp_encode_qsa(mt, m, enc, pos, tail)?", "enc.end()?", "cb.commit()?", "cb.wait()?",
])
assert "mt.kcache, mt.vcache, mt.blocks, tail, ql, mt.mix_y, pos)?" in body("q4mtp_encode_qsa")
assert "q4mtp_encode_qsa(mt, m, enc, pos, mt.itail)?" in body("Q4Mtp.extend_one")
assert "q4mtp_encode_qsa(mt, m, enc, pos + i, mt.itail)?" in body("q4mtp_extend_many")
assert "saved_itail" not in cycle
code = r"""
#include <stdint.h>
#include <assert.h>
#include <stdbool.h>
extern uint64_t nondet_u64(void);
extern _Bool nondet_bool(void);
int main(void) {
    uint64_t width = nondet_u64(), blocks = nondet_u64(), proposed = nondet_u64();
    uint64_t accepted = nondet_u64(), start = nondet_u64();
    bool evict = nondet_bool(), sampled = nondet_bool(), long_mode = nondet_bool();
    // Call site clips to the supported depth and enters only for nonzero
    // windows. start is the residue of the committed cursor modulo four.
    __CPROVER_assume(width >= 1 && width <= 3 && start < 4);
    uint64_t n = @RULE@ ? 1u : width;
    bool low = 4 * (unsigned __int128)accepted < 3 * (unsigned __int128)proposed;
    bool clip = evict && sampled && blocks > 3 && low;
    assert(n == (clip ? 1u : width));
    assert(n >= 1 && n <= width);
    uint64_t live[4] = {10,11,12,13}, scratch[4] = {0,0,0,0};
    uint64_t copies = 0;
    for (uint64_t step = 0; step < n; ++step) {
        if (@COPY@) {
            for (unsigned j=0; j<4; ++j) scratch[j] = live[j];
            ++copies;
        }
        bool private_tail = @USE@;
        assert(private_tail == (long_mode && step != 0));
        if (long_mode) {
            uint64_t *row = private_tail ? scratch : live;
            unsigned slot = (unsigned)((start+step)%4);
            for (unsigned j=0; j<slot; ++j) {
                unsigned pos = (unsigned)((start+step)/4)*4+j;
                assert(row[j] == (pos < start ? 10+pos : 20+pos-start));
            }
            row[slot] = 20+step;
            for (unsigned j=0; j<4; ++j)
                assert(live[j] == (j == start ? 20 : 10+j));
        }
    }
    assert(copies == (long_mode && n >= 2 ? 1 : 0));
#ifdef COVER
    __CPROVER_cover(long_mode && n==3 && start==3);
    __CPROVER_cover(long_mode && n==3 && start==2);
    __CPROVER_cover(long_mode && n==3 && start==1);
    __CPROVER_cover(long_mode && n==2 && start==0);
    __CPROVER_cover(!long_mode && n==3);
    __CPROVER_cover(evict && sampled && width==3 && blocks==4 && proposed==8 && accepted==5 && n==1);
    __CPROVER_cover(evict && sampled && width==3 && blocks==8 && proposed==12 && accepted==9 && n==3);
    __CPROVER_cover(!sampled && evict && width==3 && n==3 && low);
    __CPROVER_cover(proposed==UINT64_MAX && accepted==UINT64_MAX && n==3);
#endif
}
"""
for k, expr in [("RULE", condition),("COPY", copy),("USE", use)]:
    code = code.replace("@"+k+"@",expr.replace("u64","ull").replace("mt.long_mode","long_mode"))
Path(sys.argv[1]).write_text(code)
PY
"${CBMC:-cbmc}" "$work/cycle.c" --unwind 6 --unwinding-assertions --unsigned-overflow-check
"${CBMC:-cbmc}" "$work/cycle.c" --unwind 6 -DCOVER --cover cover
