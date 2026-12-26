#!/bin/sh
# Extract the scalar Blood guards. This covers byte accounting, not the
# decoder, allocator, JSON parser, transport scheduling or code generator.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/trellis-vision.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 -IB - "$work/limits.c" <<'PY'
from pathlib import Path
import re
import sys

transport = Path("desktop/app/engine/transport.blood").read_text()
protocol = Path("desktop/app/engine/protocol.blood").read_text()
images = Path("desktop/app/chat/attachments.blood").read_text()
bridge = Path("engine/src/bridge/bridge.blood").read_text()
nano = Path("engine/src/bridge/nano_bridge.blood").read_text()

def match(source, pattern):
    hits = re.findall(pattern, source)
    if len(hits) != 1:
        raise ValueError(f"review changed guard {pattern!r} ({len(hits)} matches)")
    return hits[0]

def constant(source, name):
    return int(match(source, rf"const {name}: u64 = ([0-9_]+)"))

def capacity(source, name, fallback):
    return int(match(source, rf"fn {name}\(vision: bool\) -> u64 \{{\s*if vision \{{ ([0-9_]+)u64 \}} else \{{ {fallback} \}}"))

text = constant(transport, "TRANSPORT_MAX_OUTBOX_BYTES")
vision = capacity(transport, "transport_request_limit", "TRANSPORT_MAX_OUTBOX_BYTES")
assert text == constant(bridge, "bridge_MAX_LINE_BYTES") == 8_000_000
assert vision == capacity(nano, "nb_line_capacity", "bridge_MAX_LINE_BYTES") == 16_777_216
assert "max_line_bytes: nb_line_capacity(images_ok)" in nano

send = transport.split("fn transport_send_request(", 1)[1].split("\n}", 1)[0]
line_guard = match(send, r"let limit = transport_request_limit\(vision\)\s+if (.+?) \{").replace("line.len()", "length")
addition = match(send, r"let add: u64 = (.+)").replace("line.len()", "length").replace("u64", "ULL")
full = match(send, r"if (.*) \{\s*t.error = \"engine stdin is backpressured\"")
assert send.index("let add: u64") > send.index("if line.len()")
assert send.index(full) < send.index("t.outbox.push_str(line)")

turn = protocol.split("fn count_turn_images(", 1)[1].split("\n}", 1)[0]
guards = re.findall(r"if (.*) \{ return false \}", turn)
assert len(guards) == 2 and turn.index("count += 1") < turn.index("bytes += size")
assert turn.index(guards[1]) < turn.index("count += 1")
Path(sys.argv[1]).write_text(f"""
#include <assert.h>
#include <stdint.h>
#include <stdbool.h>
extern uint64_t nondet_u64(void);
extern _Bool nondet_bool(void);
#define ATTACHMENT_IMAGE_MAX_COUNT {constant(images, 'ATTACHMENT_IMAGE_MAX_COUNT')}ULL
#define ATTACHMENT_SNAPSHOT_IMAGE_BYTES {constant(images, 'ATTACHMENT_SNAPSHOT_IMAGE_BYTES')}ULL
int main(void) {{
    uint64_t length = nondet_u64(), pending = nondet_u64();
    uint64_t limit = nondet_bool() ? {vision}ULL : {text}ULL;
    bool accepted = false;
    if (!({line_guard})) {{
        uint64_t add = {addition};
        accepted = !({full});
        if (accepted) assert(pending + add <= limit);
    }}
    assert(accepted == ((__uint128_t)pending + length + 1 <= limit));
    uint64_t count = nondet_u64(), bytes = nondet_u64(), size = nondet_u64();
    __CPROVER_assume(count <= 8 && bytes <= 8388608);
    bool take = !({guards[0]}) && !({guards[1]});
    assert(take == (count < 8 && size > 0 && (__uint128_t)bytes + size <= 8388608));
    if (take) assert(bytes + size <= 8388608 && count + 1 <= 8);
#ifdef WITNESS
    __CPROVER_cover(accepted && length >= 8000000);
    __CPROVER_cover(!accepted && pending > limit && length == 1);
    __CPROVER_cover(accepted && pending + length + 1 == limit);
    __CPROVER_cover(take && bytes + size == 8388608 && count == 7);
    __CPROVER_cover(!take && count == 8 && size == 1);
    __CPROVER_cover(!take && bytes == 8388608 && size == 1);
#endif
}}
""")
PY
"${CBMC:-cbmc}" "$work/limits.c" --unwinding-assertions --unsigned-overflow-check
"${CBMC:-cbmc}" "$work/limits.c" -DWITNESS --cover cover
