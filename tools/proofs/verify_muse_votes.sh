#!/bin/sh
# Translate the scalar decisions in a successful Muse cycle. Target votes
# and proposals are unconstrained. This does not model Metal or its logits.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/trellis-votes.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 -IB - "$work/votes.c" <<'PY'
from pathlib import Path
import re
import sys

root = Path("engine/src/models/muse")
src = (root / "muse_verify.blood").read_text()
model = (root / "muse_model.blood").read_text()
assert "const MD_BLOCK: u64 = 16\n" in (root / "muse_draft_weights.blood").read_text()
assert "const MUSE_LIMIT: u64 = 1_048_576\n" in model

def body(name):
    start = "fn " + name + "("
    if src.count(start) != 1:
        raise ValueError(f"review definition of {name}")
    code = src.split(start)[1].split("\n}", 1)[0].split("{\n", 1)[1]
    return " ".join(code.split())

def extract(name, pattern):
    m = re.fullmatch(pattern, body(name))
    if m is None:
        raise ValueError(f"review Blood translation of {name}")
    return m.groups()

empty, choose, first, second, fits, small, clipped = extract(
    "muse_proposal_count",
    r"if (.+?) \{ return 0 \} let n = if (.+?) \{ (.+?) \} else \{ (.+?) \} "
    r"if (.+?) \{ (.+?) \} else \{ (.+?) \}",
)
shape, compare = extract(
    "muse_matches",
    r'if (.+?) \{ fail metal.Error \{ message: "[^"]+" \} \} '
    r'let n = 0u64 while (.+?) \{ n \+= 1 \} n',
)
excess, bonus, keep, stop = extract(
    "muse_finish_votes",
    r'if (.+?) \{ fail metal.Error \{ message: "[^"]+" \} \} '
    r'let accepted = muse_matches\(proposals, target.view_of\(\)\)\? '
    r'target.truncate\(if (.+?) \{ (.+?) \} else \{ (.+?) \}\) accepted',
)
def lengths(expr):
    return (expr.replace("proposals.is_empty()", "(count == 0)")
                .replace("proposals.len()", "count")
                .replace("target.len()", "votes"))

# A prefix computed with a different budget or consumed with a different
# length needs a new model, even if the arithmetic helpers did not change.
cycle = body("MuseModel.cycle_target")
for step in (
    "let n = muse_proposal_count(m.active_width, remaining, m.limit - m.pos)",
    "if n == 0 || !m.tensor",
    "m.reserve(m.pos + n + 1)?",
    "let proposals = a.draft.propose(mut m.bank, m.embed, anchor, m.pos, n)?",
    "m.settle_pending_append()?",
    "let ids = Vec.with_capacity<u32>(n+1)",
    "ids.push(anchor) for id in proposals { ids.push(id) }",
    "let target = muse_verify_rows(m, a, ids.view_of())?",
    "let accepted = if draw is .Some(seed)",
    "let matched = muse_sample_rows(m, a, ids.view_of(), remaining, mut rng, mut target)?",
    "draw = .Some(rng) matched } else { muse_finish_votes(proposals.view_of(), mut target, remaining)? }",
    "let retained = target.len()",
    "m.defer_append(a, retained)?",
    "for i in 0u64..retained { m.history.push(ids[i]) } m.pos += retained",
):
    if cycle.count(step) != 1:
        raise ValueError(f"review use of {step}")
    cycle = cycle.split(step)[1]

# The draft append is committed on the same queue and joined by the next
# proposal or prefill wait instead of blocking at the end of every block.
defer = body("MuseModel.defer_append")
for step in (
    "m.settle_pending_append()?",
    "let start = m.pos",
    "a.draft.append(e, a.taps, start, count)?",
    "cb.commit()?",
    "m.pending_append = .Some(cb)",
):
    if defer.count(step) != 1:
        raise ValueError(f"review deferred append use of {step}")
assert "cb.wait()" not in defer
assert defer.index("a.draft.append(") < defer.index("e.end()?") < defer.index("cb.commit()?")
assert defer.index("cb.commit()?") < defer.index("m.pending_append = .Some(cb)")
settle = body("MuseModel.settle_pending_append")
assert settle.count("cb.wait()?") == 1 and settle.count("cb.close()") == 1
assert settle.count("m.pending_append = .None") == 2
assert "pending_append: Option<metal.CommandBuffer> = .None" in model
close = model.split("fn MuseModel.close(", 1)[1].split("\n}", 1)[0]
assert close.index("match move m.pending_append") < close.index("cb.wait()?") < close.index("cb.close()")
chunk = model.split("fn MuseModel.chunk(", 1)[1].split("\n}", 1)[0]
assert chunk.count("m.settle_pending_append()?") == 1
assert chunk.index("cb.wait()?") < chunk.index("m.settle_pending_append()?") < chunk.index("m.pos += count")
vision = model.split("fn MuseModel.prefill_vision(", 1)[1].split("\n}", 1)[0]
assert vision.count("m.settle_pending_append()?") == 1
assert vision.index("cb.wait()?") < vision.index("m.settle_pending_append()?") < vision.index("m.pos += count")

sample = body("muse_sample_rows")
limit = re.search(
    r"let count = if (.+?) \{ (.+?) \} else \{ (.+?) \} for i in 0u64\.\.count \{", sample
)
end = re.search(
    r"tokens.push\(token\) if (.+?) \{ break \} accepted \+= 1 "
    r'if nb_is_eos\("muse_glimmer", token\) \{ break \} \} accepted$', sample
)
if not limit or not end:
    raise ValueError("review sampled Muse loop")
for step in (
    "if penalties { generated.push(ids[i]) }",
    "let result = m.ranker.read_row(k, i)?",
    "compact.read_f32(i * MUSE_VOCAB, mut dst)?",
    "tokens.push(token)",
):
    assert sample.count(step) == 1
def sample_len(value):
    return value.replace("ids.len()", "rows")
test, left, right = map(sample_len, limit.groups())
mismatch = sample_len(end.group(1))
bridge = (root.parent.parent / "bridge/nano_bridge.blood").read_text()
eos = re.search(r'if arch == "muse_glimmer" \{ return (token == [0-9]+u32 \|\| token == [0-9]+u32) \}', bridge)
if not eos:
    raise ValueError("review Muse EOS")
eos_check = eos.group(1).replace("u32", "u")
msl = re.search(
    r'kernel void muse_scores\([^{}]+\{[\s]*if \(([^)]+)\) return;\s*'
    r'float raw = logits\[([^\]]+)\];\s*scores\[([^\]]+)\] =', src
)
if not msl:
    raise ValueError("review compact Muse scores")
skip, load, store = (x.replace("p.", "") for x in msl.groups())
assert "const MD_LOGIT_STRIDE: u64 = 202112\n" in (root / "muse_draft_weights.blood").read_text()
assert "const MUSE_VOCAB: u64 = 202048\n" in (root / "muse_model.blood").read_text()
assert 'md_alloc(dev, mut w, "tmp_out", MD_BLOCK * MD_LOGIT_STRIDE * 4)' in (root / "muse_draft.blood").read_text()
assert 'md_alloc(dev, mut w, "logits", MD_BLOCK * MD_LOGIT_STRIDE * 4)' in (root / "muse_draft.blood").read_text()
assert "e.dispatch((MUSE_VOCAB + 255) / 256, count, 1, 256, 1, 1)?" in body("muse_vote_rows")

# A witness for each exact budget is essential. A bound that prevents every
# full match must not pass merely because it also prevents every overrun.
covers = "\n".join(
    f"    __CPROVER_cover(remaining == {i} && accepted == {i} && retained == {i});"
    for i in range(1, 16)
)
Path(sys.argv[1]).write_text(f"""
#include <stdint.h>
#include <assert.h>
#define MD_BLOCK 16ULL
extern uint64_t nondet_u64(void);
extern void __CPROVER_havoc_object(void *);
static uint64_t proposal_count(uint64_t width, uint64_t remaining, uint64_t room) {{
    if ({empty}) return 0;
    uint64_t n = ({choose}) ? ({first}) : ({second});
    return ({fits}) ? ({small}) : ({clipped});
}}
int main(void) {{
    uint64_t width = nondet_u64(), remaining = nondet_u64();
    uint64_t limit = nondet_u64(), pos = nondet_u64();
    __CPROVER_assume(pos <= limit && limit <= 1048576);
    // The error branch must reject invalid shapes before indexing either vector.
    uint64_t count = nondet_u64(), votes = nondet_u64();
    _Bool invalid = ({lengths(shape)});
    assert(invalid == (count == 0 || count > 15 || (__uint128_t)count + 1 != votes));
    assert(({lengths(excess)}) == (count > remaining));
#ifdef WITNESS
    __CPROVER_cover(invalid && count == 0 && votes == 1);
    __CPROVER_cover(invalid && count == 15 && votes == 15);
    __CPROVER_cover(!invalid && count == 15 && votes == 16);
#endif
    uint64_t room = limit - pos;
    count = proposal_count(width, remaining, room);
    assert((count == 0) == (width == 0 || width > 15 || remaining == 0 || room < 2));
#ifdef WITNESS
    __CPROVER_cover(width > 15 && remaining && room > 1 && count == 0);
    __CPROVER_cover(width == 15 && remaining && room == 1 && count == 0);
    __CPROVER_cover(width == 15 && !remaining && room > 1 && count == 0);
#endif
    if (!count) return 0;
    assert(count <= width && count <= remaining && count <= 15);
    assert(pos + count + 1 <= limit);
    assert(count == width || count == remaining || count + 1 == room);
    votes = count + 1;
    assert(!({lengths(shape)}) && !({lengths(excess)}));
    uint32_t proposals[15], target[16];
    __CPROVER_havoc_object(proposals);
    __CPROVER_havoc_object(target);
    uint64_t n = 0;
    while ({lengths(compare)}) n++;
    uint64_t accepted = n;
    uint64_t retained = ({bonus}) ? ({keep}) : ({stop});
    assert(accepted <= count);
    uint64_t i = nondet_u64();
    if (i < accepted) assert(proposals[i] == target[i]);
    if (accepted < count) assert(proposals[accepted] != target[accepted]);
    assert(retained == accepted + (accepted != remaining));
    assert(retained >= 1 && retained <= remaining && retained <= count + 1);
    assert(pos + retained <= limit);
    // Every committed input after the anchor equals the previous target vote.
    if (i > 0 && i < retained) assert(i <= accepted && proposals[i-1] == target[i-1]);
#ifdef WITNESS
{covers}
    __CPROVER_cover(accepted == 0 && count == 15 && retained == 1);
    __CPROVER_cover(accepted == 14 && count == 15 && retained == 15);
    __CPROVER_cover(count == 15 && accepted == count && retained == 16);
    __CPROVER_cover(limit == 1048576 && pos + retained == limit && retained == 2);
#endif
    // One sampled cycle. The chosen IDs are symbolic: the proof does not
// model floating-point probabilities, the ranker or the RNG.
    uint64_t rows = votes;
    uint64_t decisions = ({test}) ? ({left}) : ({right});
    assert(decisions == (remaining == count ? count : rows));
    uint32_t ids[16];
    __CPROVER_havoc_object(ids);
    uint64_t kept = 0, matched = 0;
    _Bool eos_seen = 0;
    for (uint64_t i = 0; i < decisions; ++i) {{
        assert(i < rows && i == matched);
        if (i) assert(ids[i] == target[i-1]);
        uint32_t token = target[i];
        kept++;
        if ({mismatch}) break;
        matched++;
        if ({eos_check}) {{ eos_seen = 1; break; }}
    }}
    assert(kept && kept <= rows && kept <= remaining && pos + kept <= limit);
    assert(matched <= count && (kept == matched || kept == matched + 1));
    if (matched < kept && kept < rows) assert(target[kept-1] != ids[kept]);
    if (matched == kept) assert(kept == remaining || eos_seen);
    if (i < matched) assert(ids[i+1] == target[i]);
    if (i + (__uint128_t)1 < kept) assert(ids[i+1] == target[i]);
    uint32_t x = nondet_u64(), y = nondet_u64();
    __CPROVER_assume(x < 790u * 256u && y < rows);
    assert(({skip}) == (x >= 202048u));
    if (!({skip})) {{
        uint32_t src = {load}, dst = {store};
        assert(src == y * 202112u + x && dst == y * 202048u + x);
        assert(src < rows * 202112u && dst < rows * 202048u);
        assert(4 * (src + 1) <= 16 * 202112 * 4);
        assert(4 * (dst + 1) <= 16 * 202112 * 4);
    }}
#ifdef WITNESS
    __CPROVER_cover(matched == 0 && kept == 1 && count == 15);
    __CPROVER_cover(kept == 16 && matched == 15);
    __CPROVER_cover(kept == 15 && matched == 15 && remaining == 15 && !eos_seen);
    __CPROVER_cover(kept == 1 && matched == 1 && eos_seen && remaining > 1);
    __CPROVER_cover(kept == 15 && matched == 15 && eos_seen && remaining > 15);
    __CPROVER_cover(x == 202047u && y == 15u);
    __CPROVER_cover(x == 202239u && y == 15u);
#endif
}}
""")
PY
"${CBMC:-cbmc}" "$work/votes.c" --unwind 17 --unwinding-assertions --unsigned-overflow-check
"${CBMC:-cbmc}" "$work/votes.c" -DWITNESS --unwind 17 --cover cover
