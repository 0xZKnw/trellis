#!/bin/sh
# Extract the two snapshot guards and their arithmetic. Blood's u64 and
# the absence of an implicit signed conversion are essential to this check.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-nano-cache.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 - "$work/cache.c" <<'PY'
from pathlib import Path
import re
import sys

src = Path("engine/src/models/nano/nano_long.blood").read_text()
model = Path("engine/src/models/nano/nano_model.blood").read_text()
pf = Path("engine/src/models/nano/nano_prefill.blood").read_text()
defs = []
for k in ["NANO_LONG_TEXT_CONTEXT", "NANO_DENSE_CONTEXT", "NANO_LONG_CACHE_BLOCK",
          "NANO_LONG_CACHE_TAIL", "NANO_PF_MAX_T"]:
    text = pf if k == "NANO_PF_MAX_T" else src
    match = re.findall(rf"const {k}: u64 = ([0-9_]+)u64\b", text)
    if len(match) != 1:
        raise ValueError(f"review constant {k}")
    defs.append(f"#define {k} {int(match[0])}ULL")


def body(name):
    marker = "pub fn " + name + "("
    if src.count(marker) != 1:
        raise ValueError(f"review {name}")
    code = src.split(marker)[1].split("\n}", 1)[0].split("{\n", 1)[1]
    return re.sub(r"(\d+)u64\b", r"\1ULL", " ".join(code.split()))


def expr(name):
    result = body(name)
    if not re.fullmatch(r"[a-zA-Z0-9_ ()<>=&%]+", result):
        raise ValueError(f"review expression {name}")
    return result


# This expression is only used with a nonzero constant block of 128.
assert body("nano_long_block_prefix") == (
    "if block == 0ULL || tail == 0ULL || n <= tail { return 0ULL } "
    "let count = n - tail let partial = count % block "
    "if partial < 4ULL { count - partial } else { count }")
assert body("nano_long_checkpoint_end") == (
    "if block == NANO_LONG_CACHE_BLOCK { prefix - prefix % NANO_LONG_CACHE_BLOCK } else { 0ULL }")
assert body("nano_long_snapshot_boundary") == (
    "let prefix = nano_long_block_prefix(total, NANO_LONG_CACHE_BLOCK, NANO_LONG_CACHE_TAIL) "
    "nano_long_checkpoint_end(prefix, NANO_LONG_CACHE_BLOCK)")
assert "if !has_vis && !m.cache_owner.is_empty() && nano_long_snapshot_due(m.capacity, start_pos, checkpoint, total)" in model
assert "if !has_vis && cursor == 0u64 && nano_long_reuse_allowed(m.capacity, start_pos, m.long_cache_pos, total)" in model
assert "&& nano_long_prefix_ids_match(m.long_cache_ids.view_of(), ids, m.long_cache_pos)" in model

program = r"""
#include <assert.h>
#include <stdint.h>
#include <stdbool.h>
typedef uint64_t U;
U nondet_u64(void);
static bool nano_long_active(U capacity) { return @ACTIVE@; }
static U nano_long_snapshot_boundary(U total) {
    if (total <= NANO_LONG_CACHE_TAIL) return 0;
    U count = total - NANO_LONG_CACHE_TAIL;
    U part = count % NANO_LONG_CACHE_BLOCK;
    U prefix = part < 4 ? count - part : count;
    return prefix - prefix % NANO_LONG_CACHE_BLOCK;
}
static bool store(U capacity, U start_pos, U checkpoint, U total) { return @SAVE@; }
static bool load(U capacity, U start_pos, U cache_pos, U total) { return @LOAD@; }
int main(void) {
    const U capacity = nondet_u64(), total = nondet_u64();
    const U at = nondet_u64(), start = nondet_u64();
    bool valid = capacity > 2048 && capacity <= 327680 && total <= capacity && !start;
    bool due = store(capacity, start, at, total);
    bool resume = load(capacity, start, at, total);
    const U expected = total < 136 ? 0 : (total - 8) / 128 * 128;
    assert(due == (valid && expected != 0 && at == expected));
    assert(resume == (valid && at >= 128 && !(at % 128) && at < total));
    if (due) {
        assert(resume);
        assert(total - at >= 8 && total - at < 136);
    }
    if (resume) {
        assert(at > 0 && at < total && total <= capacity);
        assert(at % NANO_PF_MAX_T == 0);
        const U rest = total - at;
        const U chunks = (rest + NANO_PF_MAX_T - 1) / NANO_PF_MAX_T;
        assert(chunks >= 1 && chunks <= 10240);
        assert(at + (chunks - 1) * NANO_PF_MAX_T < total);
        assert(at + chunks * NANO_PF_MAX_T >= total);
        assert(at * 8 * 660 <= capacity * 8 * 660);
    }
#ifdef COVER
    __CPROVER_cover(resume && total == 129 && at == 128);
    __CPROVER_cover(!resume && at == 128 && total == 128 && valid);
    __CPROVER_cover(due && total == 136);
    __CPROVER_cover(due && total == 929 && at == 896);
    __CPROVER_cover(due && total == 2048 && at == 1920);
    __CPROVER_cover(resume && total == 2049 && at == 1920);
    __CPROVER_cover(due && total == 327680 && at == 327552);
    __CPROVER_cover(!resume && capacity == 8192 && total == 929 && at == 896 && start);
#endif
}
"""
program = program.replace("@ACTIVE@", expr("nano_long_active"))
program = program.replace("@SAVE@", expr("nano_long_snapshot_due"))
program = program.replace("@LOAD@", expr("nano_long_reuse_allowed"))
Path(sys.argv[1]).write_text("\n".join(defs) + "\n" + program)
PY
"${CBMC:-cbmc}" "$work/cache.c" --unsigned-overflow-check
"${CBMC:-cbmc}" "$work/cache.c" -DCOVER --cover cover
