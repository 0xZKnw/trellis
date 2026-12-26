#!/usr/bin/env python3
"""LFM3 chat integration checker.

Usage: chat_lfm3.py <binary> <model_dir> <gpu_lock_file>
Runs <binary> <model_dir> --prompt <question> --generate 32 under an exclusive
flock on <gpu_lock_file>, with a 120 s timeout and 8 GiB RSS cap.
Requires the `tokenizers` package.
"""

import fcntl, os, resource, signal, subprocess, sys, tempfile, time
from contextlib import suppress

try:
    from tokenizers import Tokenizer
except ImportError as exc:
    raise SystemExit("chat_lfm3.py requires the Python 'tokenizers' package") from exc

TIMEOUT, GENERATE = 120, 32
RSS_LIMIT = 8 * 1024 ** 3
QUESTIONS = (
    ("Réponds en français en une phrase : quelle est la capitale du Portugal ?", "Lisbonne"),
    ("Réponds en un mot : quelle est la capitale de la France ?", "Paris"),
)
# chat_template.jinja with add_generation_prompt=True and enable_thinking=False.
TEMPLATE = "<|startoftext|><|im_start|>user\n{question}<|im_end|>\n<|im_start|>assistant\n<think></think>"

class CheckError(Exception):
    def __init__(self, message, stdout=None, stderr=None):
        super().__init__(message); self.stdout, self.stderr = stdout, stderr

def _limit_rss_child():
    if sys.platform == "darwin" and hasattr(resource, "RLIMIT_RSS"):
        with suppress(OSError, ValueError):
            resource.setrlimit(resource.RLIMIT_RSS, (RSS_LIMIT, RSS_LIMIT))

def _rss_bytes(pid):
    try:
        out = subprocess.check_output(["ps", "-o", "rss=", "-p", str(pid)], stderr=subprocess.DEVNULL, text=True, timeout=2)
    except (OSError, subprocess.SubprocessError):
        return None
    values = [int(x) for x in out.split() if x.isdigit()]
    return values[0] * 1024 if values else None  # macOS ps reports KiB.

def _kill(proc):
    if proc.poll() is not None: return
    with suppress(OSError): os.killpg(proc.pid, signal.SIGKILL)
    with suppress(OSError): proc.kill()
    with suppress(subprocess.TimeoutExpired, OSError): proc.wait(timeout=5)

def _run_model(cmd):
    with tempfile.TemporaryFile() as out_f, tempfile.TemporaryFile() as err_f:
        proc = subprocess.Popen(cmd, stdout=out_f, stderr=err_f,
                                start_new_session=True, preexec_fn=_limit_rss_child)
        timed_out = rss_bad = False
        peak, deadline = 0, time.monotonic() + TIMEOUT
        try:
            while proc.poll() is None:
                rss = _rss_bytes(proc.pid)
                if rss is not None:
                    peak = max(peak, rss)
                    if rss > RSS_LIMIT: rss_bad = True; break
                if time.monotonic() >= deadline: timed_out = True; break
                time.sleep(0.05)
        finally:
            if proc.poll() is None: _kill(proc)
        rc = proc.wait()
        out_f.seek(0); err_f.seek(0)
        stdout = out_f.read().decode("utf-8", "replace")
        stderr = err_f.read().decode("utf-8", "replace")
        if timed_out: raise CheckError(f"timed out after {TIMEOUT}s", stdout, stderr)
        if rss_bad: raise CheckError(f"exceeded 8 GiB RSS limit (peak {peak / 1024**3:.2f} GiB)", stdout, stderr)
        if rc: raise CheckError(f"exited with status {rc}", stdout, stderr)
        return stdout, stderr

def _parse_ids(stdout, label):
    starts = (label + " ", label + "\t", label + ",")
    payloads = [line.strip()[len(label):].strip() for line in stdout.splitlines()
                if line.strip() == label or line.strip().startswith(starts)]
    if len(payloads) != 1:
        raise CheckError(f"expected one {label} line in stdout, got {len(payloads)}")
    text = payloads[0]
    items = [part.strip() for part in text.split(",")] if "," in text else text.split()
    if "," not in text and len(items) > 1 and items[0].isdigit() and int(items[0]) == len(items) - 1:
        items = items[1:]
    if not text or not all(item.isascii() and item.isdigit() for item in items):
        raise CheckError(f"malformed {label} token ids: {text!r}")
    return [int(item) for item in items]

def _verify_case(tokenizer, stdout, question, keyword):
    expected = tokenizer.encode(TEMPLATE.format(question=question), add_special_tokens=False).ids
    prompt, generated = _parse_ids(stdout, "PROMPT"), _parse_ids(stdout, "GENERATED")
    vocab = tokenizer.get_vocab_size(with_added_tokens=True)
    for label, ids in (("PROMPT", prompt), ("GENERATED", generated)):
        if any(i < 0 or i >= vocab for i in ids):
            raise CheckError(f"{label} token id outside [0, {vocab})")
    if len(generated) > GENERATE:
        raise CheckError(f"GENERATED returned {len(generated)} > {GENERATE} tokens")
    if prompt != expected:
        raise CheckError(f"PROMPT ids mismatch: got={prompt}, expected={expected}")
    response = tokenizer.decode(generated, skip_special_tokens=True).strip()
    if not response: raise CheckError("empty decoded GENERATED response")
    norm = lambda text: " ".join(text.split())
    if response not in stdout and norm(response) not in norm(stdout):
        raise CheckError(f"decoded response {response!r} does not appear in stdout")
    if keyword.casefold() not in response.casefold():
        raise CheckError(f"decoded response {response!r} lacks {keyword!r}")
    return len(prompt), len(generated), response

def _print_output(stdout, stderr):
    for label, text in (("stdout", stdout), ("stderr", stderr)):
        print(f"--- executable {label} ---", file=sys.stderr)
        print(text.rstrip("\n") if text else "<empty>", file=sys.stderr)

def main(argv):
    if len(argv) != 4:
        print("usage: chat_lfm3.py <binary> <model_dir> <gpu_lock_file>", file=sys.stderr)
        return 2
    binary, model_dir, lock_file = os.path.abspath(argv[1]), argv[2], argv[3]
    lock_fd = None
    try:
        tokenizer_json = os.path.join(model_dir, "tokenizer.json")
        if not os.path.isfile(tokenizer_json):
            raise CheckError(f"missing tokenizer.json in model folder {model_dir!r}")
        tokenizer = Tokenizer.from_file(tokenizer_json)
        lock_fd = os.open(lock_file, os.O_CREAT | os.O_RDWR, 0o644)
        fcntl.flock(lock_fd, fcntl.LOCK_EX)
        for question, keyword in QUESTIONS:
            cmd = [binary, model_dir, "--prompt", question, "--generate", str(GENERATE)]
            stdout = stderr = ""
            try:
                stdout, stderr = _run_model(cmd)
                prompt_count, generated_count, response = _verify_case(tokenizer, stdout, question, keyword)
            except Exception as exc:
                out = getattr(exc, "stdout", None); err = getattr(exc, "stderr", None)
                print(f"FAIL {question!r}: {exc}", file=sys.stderr)
                print(f"command: {cmd!r}", file=sys.stderr)
                _print_output(stdout if out is None else out, stderr if err is None else err)
                return 1
            print(f"PASS {question!r}: prompt={prompt_count} tokens, generated={generated_count} tokens, response={response!r}")
        print("PASS: LFM3 chat integration checks passed")
        return 0
    except Exception as exc:
        print(f"FAIL: {exc}", file=sys.stderr)
        return 1
    finally:
        if lock_fd is not None:
            with suppress(OSError): fcntl.flock(lock_fd, fcntl.LOCK_UN)
            with suppress(OSError): os.close(lock_fd)

if __name__ == "__main__":
    sys.exit(main(sys.argv))
