#!/bin/sh
# Model a single call, not the event loop or scheduling. FD readiness,
# the LF search and UTF-8 APIs use their contracts, not concrete buffers.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/tb-desktop.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 - "$work/desktop.c" <<'PY'
from pathlib import Path
import re
import sys

app = Path("desktop/app")
pi = (app / "engine/pi.blood").read_text()
main = (app / "main.blood").read_text()
agent = (app / "agent/agent.blood").read_text()
transport = (app / "engine/transport.blood").read_text()

def body(source, name):
    block = source.split(f"priv fn {name}(", 1)[1].split("\n}", 1)[0].split(" {\n", 1)[1]
    return " ".join(block.split())

def replace(text, values):
    for k, v in values.items():
        assert k in text
        text = text.replace(k, v)
    return text

idle = replace(body(pi,"pi_pipe_idle"), {
    "t.error.is_empty()":"no_error", "t.inbox.len()":"in_len", "t.outbox.len()":"out_len",
    "0i32":"0", "t.":""
})
burst = body(pi, "pi_burst")
# Model the passive poll with symbolic waitpid and string comparison
# results. Neither the child nor the OS is assumed to exit on EOF.
poll = transport.split("pub fn transport_poll(",1)[1].split("\n}",1)[0]
poll = " ".join(re.sub(r"//[^\n]*", "", poll).split())
assert "if !t.running {" in poll
late = re.search(
    r"if (t\.pid [^{}]+) \{ if (t\.eof [^{}]+) \{ "
    r"transport_set_error\(mut t, transport_exit_message\(exit\)\) \} \}", poll)
reap = replace(late[1], {"t.pid":"pid", "0u32":"0u",
    "transport_poll_exit(mut t) is .Some(exit)":"status"})
refine = replace(late[2], {"t.eof":"eof", "t.error == TRANSPORT_EOF_PENDING":"pending"})
assert ".None => TRANSPORT_EOF_PENDING," in transport
check = " ".join(main.split()).split("if msg is .PiWake { generation } && (",1)[1].split(") { return }",1)[0]
ignore = replace(check, {
    "s.tick":"tick", "s.poll_armed":"armed", "s.busy":"busy", "s.pi.rpc.running":"rpc",
    "t.is_server":"server", "s.pending_call.is_empty()":"clear"
})
assert "if msg is .Tick { s.poll_armed = false }" in main
assert body(main,"arm_poll") == (
    "if s.poll_armed { return } s.poll_armed = true cmds.after(std.time.millis(delay_ms), .Tick)")
assert "&& pi_pipe_idle(t) && pi_pipe_idle(s.pi.rpc)" in body(pi,"pi_wait_for_input")
search = body(agent, "agent_search_file")
assert "let skipped = bytes[pos..hit]" in search
assert "line_no += std.bytes.count_byte(skipped, 10u8) + 1u64" in search
assert "let first = if std.bytes.rfind_byte(skipped, 10u8) is .Some(i)" in search
assert "let nl = std.text.find_byte_in(head.text, hit, len, 10u8)" in search
assert "if nl >= len { break } pos = nl + 1u64" in search
clip = body(agent,"agent_excerpt")
assert "if nl > first && text.byte(nl - 1u64) == 13u8 { nl - 1u64 } else { nl }" in clip
assert "if end - first <= width { return text[first..end].clone() }" in clip
assert "text[first..cut].clone()" in clip
complete = body(agent,"agent_complete_end")
assert "if !cut { return text.len() }" in complete
assert "if std.bytes.rfind_byte(bytes, 10u8) is .Some(i) { return i + 1u64 } 0u64" in complete
read_limit = re.search(r"const AGENT_PROTO_READ_BYTES_MAX: u64 = (\d+)u64",agent)[1]
scan_limit = re.search(r"const AGENT_PROTO_SEARCH_FILE_BYTES: u64 = (\d+)u64",agent)[1]
program = """
#include <assert.h>
#include <stdbool.h>
typedef unsigned long long U;
U nondet_u64(void);
int nondet_int(void);
unsigned nondet_uint(void);
bool nondet_bool(void);
int main(void) {
    U previous=nondet_u64(), current=nondet_u64(), interval_ns=nondet_u64();
    bool wake=nondet_bool();
    bool burst=@BURST@;
    assert(!burst || current>previous);
    if (!wake) assert(burst==(previous<current));
    if (wake && previous<current) assert(burst==(interval_ns>current-previous));
    bool running=nondet_bool(), eof=nondet_bool(), no_error=nondet_bool(), backpressure=nondet_bool();
    int out_fd=nondet_int();
    U in_len=nondet_u64(), out_len=nondet_u64(), in_pos=nondet_u64(), out_pos=nondet_u64();
    bool idle=@IDLE@;
    unsigned pid=nondet_uint();
    bool pending=nondet_bool(), status=nondet_bool();
    bool update=false;
    if (!running && (@REAP@)) {
        if (@REFINE@) update=true;
    }
    if (update) assert(!running && pid>0 && status && eof && pending);
    if (!running && pid>0 && status && eof && pending) assert(update);
    if (!pending) assert(!update);
    bool invalid=out_fd<0 || !no_error || !running || eof || backpressure;
    assert(idle==(!invalid && in_pos==in_len && out_pos==out_len));
    bool armed=nondet_bool(), busy=nondet_bool(), rpc=nondet_bool(), server=nondet_bool(), clear=nondet_bool();
    U generation=nondet_u64(), tick=nondet_u64();
    bool ignore=@IGNORE@;
    assert(!ignore==(generation==tick && busy && server && rpc && clear && !armed));
    U len=nondet_u64(), pos=nondet_u64(), hit=nondet_u64(), nl=nondet_u64();
    U i=nondet_u64(), line_no=nondet_u64(), skipped=nondet_u64(), width=nondet_u64();
    bool found=nondet_bool(), cr=nondet_bool(), read=nondet_bool();
    __CPROVER_assume(len <= (read?@READ@: @SCAN@));
    __CPROVER_assume(pos<=hit && hit<=nl && nl<=len);
    __CPROVER_assume(read ? hit==pos : hit<len);
    __CPROVER_assume(line_no<=pos && skipped<=hit-pos);
    __CPROVER_assume(found==(skipped>0) && (!found || i<hit-pos));
    U first=found ? @FIRST@ : pos;
    assert(pos<=first && first<=hit);
    assert(line_no+skipped+1<=len+1);
    if (nl<len) assert(nl+1>pos && nl+1<=len);
    U end=nl>first && cr ? nl-1 : nl;
    assert(first<=end && end<=len);
    if (end-first>width) {
        U stop=@STOP@;
        assert(stop>=first && stop<end);
        // floor_char_boundary on a valid string whose first is a boundary.
        U cut=nondet_u64();
        __CPROVER_assume(cut>=first && cut<=stop);
        assert(cut-first<=width);
    }
#ifdef COVER
    __CPROVER_cover(update && pid==0xffffffffu);
    __CPROVER_cover(!running && !update && pid>0 && status && eof && !pending);
    __CPROVER_cover(!running && !update && pid>0 && !status && eof && pending);
    __CPROVER_cover(burst && wake);
    __CPROVER_cover(!burst && wake && current>previous && current-previous==interval_ns);
    __CPROVER_cover(!burst && !wake && current<previous);
    __CPROVER_cover(idle && !ignore);
    __CPROVER_cover(ignore && generation!=tick && !armed && busy && rpc && clear && server);
    __CPROVER_cover(!idle && in_len>in_pos && !invalid);
    __CPROVER_cover(!idle && out_len>out_pos && !invalid);
    __CPROVER_cover(nl==first && nl==0 && cr && read);
    __CPROVER_cover(found && nl==262144 && first==hit && !read);
    __CPROVER_cover(read && nl==1048576 && width==300 && end-first>width);
    __CPROVER_cover(!read && cr && found && width==200 && end-first>width);
#endif
}
"""
for k, v in {"IDLE":idle, "BURST":burst, "IGNORE":ignore,
             "REAP":reap, "REFINE":refine,
             "READ":read_limit, "SCAN":scan_limit,
             "FIRST":re.search(r"\.Some\(i\) \{ (.*?) \} else \{ pos \}",search)[1].replace("u64","ULL"),
             "STOP":re.search(r"floor_char_boundary\(([^)]+)\)",clip)[1]}.items():
    program = program.replace("@"+k+"@", v)
Path(sys.argv[1]).write_text(program)
PY
"${CBMC:-cbmc}" "$work/desktop.c" --unsigned-overflow-check
"${CBMC:-cbmc}" "$work/desktop.c" -DCOVER --cover cover
