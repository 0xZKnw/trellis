#!/bin/sh
# Extract the scalar control flow of the desktop batch path. This models
# authorization decisions and ordered visits, not the effects of any tool.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/trellis-agent-batch.XXXXXXXX")
trap 'rm -r "$work"' EXIT
python3 -IB - "$work" <<'PY'
from pathlib import Path
import re
import sys

app = Path("desktop/app")
driver = (app / "engine/driver.blood").read_text()
results = (app / "engine/agent_results.blood").read_text()
agent = (app / "agent/agent.blood").read_text()
workspace = (app / "agent/task_workspace.blood").read_text()
if agent.count("const AGENT_PROTO_CALLS_MAX: u64 = 8u64\n") != 1:
    raise ValueError("review the batch bound")


def compact(text):
    text = re.sub(r"(?m)^\s*//.*$", "", text)
    text = re.sub(r'(?<=text: )"[^"]*"', "message", text)
    text = re.sub(r'tr\(s, "[^"]*", "[^"]*"\)', "reason", text)
    return " ".join(text.split())


def body(source, name):
    marker = "fn " + name + "("
    if source.count(marker) != 1:
        raise ValueError(f"review definition of {name}")
    return compact(source.split(marker)[1].split("\n}", 1)[0].split("{\n", 1)[1])


def extract(source, name, template, until=None):
    # Match the entire body. An extra return or result push requires review.
    pattern = re.sub(r"@(\w+)@", r"(?P<\1>[^{};]+?)", re.escape(compact(template)))
    code = body(source, name)
    if until is not None:
        code = code.partition(until)[0].strip()
    match = re.fullmatch(pattern, code)
    if not match:
        raise ValueError(f"review Blood translation of {name}")
    return match.groupdict()


fields = extract(driver, "approval_current", """
    if @inactive@ { return false }
    let ix = s.active.to_u64()
    if @wrong_task@ { return false }
    let n = s.tasks[ix].turns.len()
    @same_answer@
""")
fields.update(extract(driver, "approval_matches", """
    if @not_current@ { return false }
    @project@
"""))
fields.update(extract(workspace, "agent_workspace_valid", """
    if @wrong_owner@ { return false }
    let root = task_workspace(s)
    if @bad_root@ { return false }
    if @explicit@ {
        if @unknown@ { return false }
    } else {
        let dir = agent_task_directory(s)
        if @unsafe_dir@ { return false }
    }
    @canonical@
"""))
fields.update(extract(agent, "agent_tools_enabled", """
    let rounds = if @unset@ { @default@ } else { @configured@ }
    @enabled@
"""))
extract(results, "driver_record_result", """
    turn_tool_result(mut s, !result.is_error, result.issue)
    results.push(move result)
""")

# Other branches of approve_call (HTML preview, single reviewed edit and
# single MCP call) do not enter this loop.
extract(driver, "approval_valid", "approval_matches(s, s.pending_call)")
fields.update(extract(driver, "approve_call", """
    if @absent@ { return }
    if @revoked@ { finish_turn(mut s, reason) return }
    let answer = s.pending_call.clone()
    let edit = agent_is_edit(answer.clone())
    let .Some(calls) = agent_parse_answer(answer.clone()) else { finish_turn(mut s, reason) return }
    if @disabled@ { finish_turn(mut s, reason) return }
    let verr = driver_validate_calls(s, calls.clone())
    if @unavailable@ { finish_turn(mut s, verr) return }
    if @malformed@ { finish_turn(mut s, reason) return }
    if @oversized@ { finish_turn(mut s, reason) return }
""", until="let mcp_names = mcp_all_tool_names(s)"))
approval = body(driver, "approve_call")
_, special, after = approval.partition("let results: Vec<AgentToolOutcome> = []")
if not special or approval.count("driver_continue_batch(") != 1:
    raise ValueError("review initial approval and empty result vector")
initial = re.search(
    r"let \.Some\(clean_root\) = agent_clean_root\(task_workspace\(s\)\) else \{ "
    r"finish_turn\(mut s, reason\) return \} if has_mut \{ let _ = driver_checkpoint\([^}]+\$\{calls\.len\(\)\}[^}]+\} "
    r"driver_continue_batch\(mut s, mut t, answer, clean_root, mut results, (\d+u64), has_mut, agent_output_budget\(s\)\) return \}",
    after,
)
if not initial:
    raise ValueError("review initial call to driver_continue_batch")
fields["initial"] = initial[1]

batch = """
    let granted = if @first@ { @pending@ } else { @resume@ }
    if !s.bash_proc.active { s.bash_proc = AgentBashProc {} }
    let .Some(calls) = agent_parse_answer(answer.clone()) else { finish_turn(mut s, reason) return }
    if @denied@ { finish_turn(mut s, reason) return }
    s.pending_call = ""
    let err = driver_validate_calls(s, calls.clone())
    if @invalid@ { finish_turn(mut s, err); return }
    let mcp_names = mcp_all_tool_names(s)
    for i in @lower@..@upper@ {
        let call = calls[i]
        if i > 0u64 { turn_tool_begin(mut s, call, "") }
        let cname = call.name.clone()
        if cname == AGENT_TOOL_BASH {
            let .Some(parsed) = driver_parse_bash(call.args.clone()) else { finish_turn(mut s, reason) return }
            match agent_bash_spawn(clean_root.clone(), parsed.0.clone(), parsed.1) {
                .Ok(proc) => {
                    proc.answer = answer.clone()
                    proc.task_id = s.tasks[s.active.to_u64()].id.clone()
                    proc.request_id = s.request_id.clone()
                    proc.pre_results = results.clone()
                    proc.next_call_idx = @next@
                    proc.has_mut = has_mut proc.budget = budget s.bash_proc = proc
                    s.edit_review = .None s.status = reason s.dirty = true return
                }
                .Err(err) => {
                    driver_record_result(mut s, mut results, AgentToolOutcome { text: err, is_error: true, issue: "start" })
                    continue
                }
            }
        }
        let result = if cname == "list_skills" || cname == "read_skill" {
            let resource = skill_tool_result(s, call)
            AgentToolOutcome {
                text: (resource ?? "Skill resource unavailable or outside the selected skill.").clone()
                is_error: resource.is_none() issue: "unavailable"
            }
        } else if agent_tool_is_readonly(cname.clone()) {
            agent_readonly_result(call, clean_root)
        } else if driver_call_is_edit(call) {
            let request = driver_single_xml(call)
            if agent_review(request, clean_root) is .Some(rv) { driver_apply_edit(rv) }
            else { AgentToolOutcome {
                text: message
                is_error: true, issue: "edit"
            } }
        } else if mcp_names.contains(cname.clone()) {
            let mr = manager_call(mut s.mcp_runtime, cname, agent_call_arguments(call), false)
            AgentToolOutcome { text: mr.text.clone(), is_error: mr.is_error, issue: "remote" }
        } else { finish_turn(mut s, reason) return }
        driver_record_result(mut s, mut results, move result)
    }
    driver_finalize_tool_batch(mut s, mut t, answer, calls, results, has_mut)
"""
fields.update(extract(driver, "driver_pump_bash", """
    if @idle@ { return }
    let same_turn = @same_turn@
    if @revoke@ {
        agent_bash_kill(mut s.bash_proc) s.bash_proc = AgentBashProc {}
        if same_turn { finish_turn(mut s, reason) }
        return
    }
    let polled = agent_bash_poll(mut s.bash_proc)
    if !polled.live_delta.is_empty() && has_task(s) {
        let ix = s.active.to_u64() let n = s.tasks[ix].turns.len()
        if n > 0u64 { s.tasks[ix].turns[n - 1].reasoning.push(polled.live_delta.clone()) }
        s.dirty = true
    }
    if @wait@ { return }
    let answer = s.bash_proc.answer.clone()
    let clean_root = s.bash_proc.clean_root.clone()
    let results = s.bash_proc.pre_results.clone()
    let next_idx = @restore@ let has_mut = s.bash_proc.has_mut
    let budget = s.bash_proc.budget
    let raw = std.bytes.of_str(polled.exit_text)
    let digest = std.hash.xxh64(raw.view_of(), 0u64)
    let formatted = agent_bash_format_output(polled.exit_text, budget)
    driver_record_result(mut s, mut results, AgentToolOutcome {
        text: formatted, raw_digest: .Some(digest), is_error: @failed@,
        issue: if polled.timed_out { "timeout" } else { "exit" }
    })
    driver_continue_batch(mut s, mut t, answer, clean_root, mut results, @restart@, has_mut, budget)
"""))

# Strings and policy calls are predicates. Reject unsupported scalar syntax.
atoms = {
    "approval_valid(s)": "matches(g)", "verr.is_empty()": "g.validated",
    "agent_transcript_decode(s.transcript).is_none()": "!g.history",
    "driver_history_call(answer, calls).is_empty()": "!g.fits",
    "s.busy": "g.busy", "s.submitted": "g.submitted", "s.stopping": "g.stop",
    "s.readonly": "g.readonly", "answer.is_empty()": "!g.answer",
    "task_workspace(s).is_empty()": "!g.project", "s.project.is_empty()": "!g.explicit_folder", "has_task(s)": "g.task",
    "s.tasks[ix].project != s.project": "!g.task_project",
    "s.tasks[ix].turns.is_empty()": "!g.turn",
    "s.tasks[ix].turns[n - 1].content == answer": "g.content",
    's.tasks[ix].turns[n - 1].role == "assistant"': "g.assistant",
    "s.bash_proc.active": "g.active",
    "approval_current(s, answer)": "current(g)",
    "approval_current(s, s.bash_proc.answer)": "current(g)",
    "agent_workspace_valid(s, false)": "workspace_ok(g)",
    "s.tasks[s.active.to_u64()].project != s.project": "!g.task_project",
    "s.projects.contains(root)": "g.registered", "root.is_empty()": "!g.project",
    'root == "/"': "g.root", '(std.path.resolve(root) ?? "") == root': "g.resolved",
    "agent_clean_root(root).is_some()": "g.safe",
    "agent_private_dir(agent_store_parent(dir), create)": "g.parent_ok",
    "agent_private_dir(dir, create)": "g.dir_ok",
    "agent_private_dir(root, create)": "g.files_ok",
    "s.prefs.tool_rounds": "g.limit", "s.tool_round": "g.round",
    "agent_planning(s)": "g.planning", "s.repeat_tripped": "g.repeated",
    "s.pending_call == answer": "(g.pending == 1)", "s.pending_call.is_empty()": "(g.pending == 0)",
    "s.bash_proc.answer == answer": "g.shell_answer",
    "s.bash_proc.next_call_idx": "g.next",
    "s.bash_proc.clean_root == clean_root": "g.shell_root",
    "s.bash_proc.clean_root != s.project": "!g.clean",
    "s.bash_proc.request_id == s.request_id": "g.request",
    "s.bash_proc.task_id == s.tasks[s.active.to_u64()].id": "g.owner",
    "results.len()": "length", "calls.len()": "count", "clean_root != task_workspace(s)": "!g.clean",
    "approval_matches(s, answer)": "matches(g)", "agent_tools_enabled(s)": "enabled(g)",
    "err.is_empty()": "g.validated", "agent_allowed_tool(s, AGENT_TOOL_BASH)": "g.bash",
    "polled.done": "done", "polled.timed_out": "timeout", "polled.failed": "failed",
}
for ident in ("rounds", "start_idx", "granted", "same_turn", "next_idx", "i"):
    atoms[ident] = ident
token = re.compile("|".join(map(re.escape, sorted(atoms, key=len, reverse=True))) + r"|\d+u64|&&|\|\||==|!=|[!+<>() ]")


def scalar(source):
    parts = token.findall(source)
    if "".join(parts) != source:
        raise ValueError(f"untranslated scalar: {source}")
    return "".join(atoms.get(t, t.replace("u64", "ULL")) for t in parts)


model = r"""
#include <stdint.h>
#include <stdbool.h>
#include <assert.h>
extern uint64_t nondet_u64(void);
extern _Bool nondet_bool(void);
extern void __CPROVER_havoc_object(void *);
extern void __CPROVER_assert(_Bool, const char *);

typedef struct {
    bool busy, submitted, stop, readonly, answer, project, task, task_project, turn, content, assistant;
    bool active, registered, resolved, root, planning, repeated, shell_answer, shell_root;
    bool request, owner, clean, parsed, validated, bash, history, fits;
    bool explicit_folder, safe, parent_ok, dir_ok, files_ok;
    uint8_t pending; // 0 empty, 1 same nonempty answer, other values unrelated
    uint64_t round, limit, next;
} State;

static bool current(State g) {
    if (@inactive@) return false;
    if (@wrong_task@) return false;
    return @same_answer@;
}
static bool workspace_ok(State g) {
    if (@wrong_owner@) return false;
    if (@bad_root@) return false;
    if (@explicit@) {
        if (@unknown@) return false;
    } else {
        if (@unsafe_dir@) return false;
    }
    return @canonical@;
}
static bool matches(State g) {
    if (@not_current@) return false;
    return @project@;
}
static bool enabled(State g) {
    uint64_t rounds = (@unset@) ? @default@ : @configured@;
    return @enabled@;
}
static bool approve(State g) {
    if ((@absent@) || (@revoked@) || !g.parsed || (@disabled@)) return false;
    if ((@unavailable@) || (@malformed@) || (@oversized@)) return false;
    return true;
}
static bool enter(State g, uint64_t start_idx, uint64_t length, uint64_t count) {
    bool granted = (@first@) ? (@pending@) : (@resume@);
    if (!g.parsed || (@denied@)) return false;
    if (@invalid@) return false;
    return true;
}
enum Phase { IDLE, KILL, WAIT, READY };
static enum Phase poll(State g, bool done) {
    if (@idle@) return IDLE;
    bool same_turn = @same_turn@;
    if (@revoke@) return KILL;
    if (@wait@) return WAIT;
    return READY;
}

static void check_guards(uint64_t count) {
    State g;
    __CPROVER_havoc_object(&g);
    uint64_t start = nondet_u64(), length = nondet_u64();
    bool done = nondet_bool();
    bool live = g.task && g.task_project && g.turn && g.content && g.assistant &&
        g.busy && !g.stop && !g.submitted && !g.readonly && g.answer && g.project &&
        !g.planning && !g.repeated && g.round < (g.limit ? g.limit : 8);
    bool same = g.request && g.owner && !g.pending;
    bool grant = start ? same && g.next == start && g.shell_answer && g.shell_root : g.pending == 1;
    bool allowed = g.explicit_folder ? g.registered : g.parent_ok && g.dir_ok && g.files_ok;
    bool base = live && g.parsed && allowed && g.safe && g.resolved && !g.root && !g.active;
    bool valid = base && grant && g.validated && g.clean && length == start && start <= count;
    assert(approve(g) == (base && g.pending && g.validated && g.history && g.fits));
    bool accepted = enter(g, start, length, count);
    assert(accepted == valid);
    enum Phase phase = poll(g, done);
    bool may_poll = live && same && g.clean && g.bash;
    assert(phase == (!g.active ? IDLE : !may_poll ? KILL : done ? READY : WAIT));
#ifdef WITNESS
    __CPROVER_cover(accepted && !start);
    __CPROVER_cover(accepted && g.explicit_folder && !g.parent_ok);
    __CPROVER_cover(accepted && !g.explicit_folder && !g.registered);
    __CPROVER_cover(accepted && start == count);
    bool ready = base && grant && g.validated && g.clean;
    __CPROVER_cover(ready && !accepted && start == count && length == start - 1);
    __CPROVER_cover(ready && !accepted && start == UINT64_MAX && start == length);
    __CPROVER_cover(base && grant && g.clean && !g.validated && !accepted && start == length && start == 0);
    __CPROVER_cover(ready && g.pending == 1 && g.history && !g.fits && !approve(g));
    __CPROVER_cover(ready && g.pending == 1 && !g.history && g.fits && !approve(g));
    __CPROVER_cover(!accepted && g.stop && phase == KILL);
    __CPROVER_cover(live && g.clean && g.bash && !g.pending && g.owner && !g.request && phase == KILL);
    __CPROVER_cover(live && g.clean && g.bash && !g.pending && g.request && !g.owner && phase == KILL);
    __CPROVER_cover(live && g.clean && same && !g.bash && phase == KILL);
    __CPROVER_cover(phase == WAIT);
    __CPROVER_cover(phase == READY);
#endif
}

// Flatten the synchronous range and its completed shell resumptions. A
// not-done poll returns without touching the saved prefix. For progress
// only, assume every shell eventually completes while authority stays valid.
int main(void) {
    uint64_t count = nondet_u64();
    __CPROVER_assume(count >= 1 && count <= 8);
    check_guards(count);
    State g = {
        .busy=true, .answer=true, .project=true, .task=true, .task_project=true,
        .turn=true, .content=true, .assistant=true, .registered=true, .resolved=true,
        .explicit_folder=true, .safe=true,
        .clean=true, .parsed=true, .validated=true, .bash=true, .history=true, .fits=true, .pending=1
    };
    uint64_t start_idx = @initial@, length = 0, visits = 0;
    uint64_t errors = 0, shells = 0, starts_failed = 0, expired = 0;
    assert(approve(g) && enter(g, start_idx, length, count));
    g.pending = 0;
    uint64_t i = @lower@;
    while (i < (@upper@)) {
        assert(i < count && i == visits && i == length);
        visits++;
        bool bash = nondet_bool(), spawned = nondet_bool();
        if (bash && spawned) {
            uint64_t prefix = length;
            g.owner = g.request = g.shell_root = g.shell_answer = true;
            g.next = @next@;
            g.active = true;
            assert(poll(g, false) == WAIT);
            State stopped = g;
            stopped.stop = true;
            assert(poll(stopped, true) == KILL);
            assert(poll(g, true) == READY);
            g.active = false;
            uint64_t next_idx = @restore@;
            bool timeout = nondet_bool(), failed = nondet_bool();
            errors += (@failed@);
            expired += timeout;
            shells++;
            length = prefix + 1;
            start_idx = @restart@;
            __CPROVER_assert(start_idx == length, "shell resumes after recorded result");
            assert(enter(g, start_idx, length, count));
            i = @lower@;
        } else {
            // Spawn failure and the common synchronous outcome each append
            // exactly one result, irrespective of its error flag.
            starts_failed += bash;
            errors += bash || nondet_bool();
            length++;
            i++;
        }
        assert(i == visits && length == visits && visits <= count);
    }
    assert(visits == count && length == count);
    assert(errors <= count && shells + starts_failed <= count && expired <= errors);
#ifdef WITNESS
@witnesses@
    __CPROVER_cover(count == 8 && starts_failed == 2 && shells == 3 && errors == 5 && expired);
    __CPROVER_cover(count == 8 && expired == 8);
    __CPROVER_cover(count == 8 && !errors && !shells);
#endif
}
"""

witnesses = "\n".join(
    f"    __CPROVER_cover(count == {n} && visits == {n} && {mode});"
    for n in range(1, 9)
    for mode in ("shells == count", "errors == count && !shells && !starts_failed")
)


def emit(path, source):
    decisions = fields | extract(source, "driver_continue_batch", batch)
    c = re.sub(r"@(\w+)@", lambda m: scalar(decisions[m[1]]), model.replace("@witnesses@", witnesses))
    Path(sys.argv[1], path).write_text(c)


emit("batch.c", driver)
emit("replay.c", driver.replace("proc.next_call_idx = i + 1u64", "proc.next_call_idx = i"))
PY
proof() {
    "${CBMC:-cbmc}" "$1" --unwind 9 --unwinding-assertions --unsigned-overflow-check
}
proof "$work/batch.c"
"${CBMC:-cbmc}" "$work/batch.c" -DWITNESS --unwind 9 --cover cover
# Only a counterexample to the mutated resume cursor counts as a rejection.
if proof "$work/replay.c" > "$work/mutant"; then
    echo "resume mutation survived" >&2
    exit 1
else
    test "$?" = 10
    grep -q 'shell resumes after recorded result: FAILURE' "$work/mutant"
    echo "resume mutation rejected"
fi
