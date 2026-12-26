"""Time independent LFM3 CLI invocations on macOS, with a fixed token budget."""
import argparse
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import time

from chat_lfm3 import TEMPLATE, Tokenizer, _parse_ids, _rss_bytes


def power(source):
    battery = subprocess.check_output(["pmset", "-g", "batt"], text=True)
    modes = subprocess.check_output(["pmset", "-g", "custom"], text=True)
    section = modes.split(f"{source} Power:")[-1].split("Power:")[0]
    if f"{source} Power" not in battery.splitlines()[0] or not re.search(
        r"lowpowermode\s+0", section
    ):
        raise RuntimeError(f"{source} power with low power mode off required")


def gpu():
    data = subprocess.check_output(["ioreg", "-r", "-c", "AGXAccelerator", "-d", "1"], text=True)
    def value(key):
        return int(re.search(f'"{re.escape(key)}"=(\\d+)', data)[1])
    return value("Device Utilization %"), value("In use system memory") // 2**20


def make_prompt(tok, n):
    task = "Écris un article sur la photosynthèse et le rôle des forêts dans le cycle du carbone."
    article = (
        "Les plantes absorbent le dioxyde de carbone de l’atmosphère et utilisent la lumière "
        "du soleil pour fabriquer des sucres. Les racines, les feuilles et le bois stockent "
        "une partie du carbone. Les micro-organismes du sol décomposent la matière organique. "
        "La respiration des êtres vivants et les incendies libèrent du carbone dans l’air. "
        "Une forêt en croissance peut donc capter davantage de carbone chaque année.\n\n"
    )
    text = article * ((n - 32) // 96) + task
    ids = tok.encode(TEMPLATE.format(question=text), add_special_tokens=False).ids
    if len(ids) != n:
        raise ValueError(f"wanted {n} tokens; got {len(ids)}")
    return text, ids


def observe(args, case, warmup, binary, draft=None):
    text, ids = case
    power(args.power)
    before, base = gpu()
    if before > 10 and not args.desktop:
        raise RuntimeError(f"GPU busy ({before}%), refusing isolated benchmark")
    cmd = [str(binary.resolve()), str(args.model), "--prompt", text, "--generate", "65", "--timings"]
    if draft:
        cmd += ["--dflash2", str(draft), "--draft-width", str(args.draft_width)]
    t0 = time.perf_counter_ns()
    p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    peak = driver = 0
    try:
        while True:
            try:
                out, err = p.communicate(timeout=0.1)
                break
            except subprocess.TimeoutExpired:
                peak = max(peak, _rss_bytes(p.pid) or 0)
                driver = max(driver, gpu()[1] - base)
                if peak > 8 * 2**30 or driver > 8192 or time.perf_counter_ns() - t0 > 120e9:
                    raise RuntimeError("memory or time limit exceeded")
    finally:
        if p.poll() is None:
            p.terminate()
            p.wait(timeout=10)
    wall = time.perf_counter_ns() - t0
    power(args.power)
    if p.returncode:
        raise RuntimeError(err)
    timing = next(s for s in err.splitlines() if s.startswith("TIMING "))
    row = {key: int(v) for key, v in re.findall(r"(\w+)=(\d+)", timing)}
    if draft:
        counters = next(s for s in err.splitlines() if s.startswith("DFLASH "))
        row.update({key: int(v) for key, v in re.findall(r"(\w+)=(\d+)", counters)})
        if not (0 < row["blocks"] <= row["proposed"] and 0 <= row["accepted"] <= row["proposed"]):
            raise RuntimeError("no draft blocks or invalid acceptance statistics")
        row["draft_width"] = args.draft_width
    gen = _parse_ids(out, "GENERATED")
    if _parse_ids(out, "PROMPT") != ids or row["prompt"] != len(ids):
        raise RuntimeError("prompt tokenization changed")
    if len(gen) != 65 or row["generated"] != 65 or row["decoded"] != 64:
        raise RuntimeError("expected 65 generated tokens including 64 timed decode steps")
    if len(set(gen)) <= 10 or 124900 in gen[:-1]:
        raise RuntimeError("degenerate generation or premature EOS")
    if not (0 < row["prefill_ns"] <= row["first_ns"] <= row["ttft_ns"] < row["total_ns"] <= wall
            and 0 < row["decode_ns"] < row["total_ns"] and peak > 0):
        raise RuntimeError("missing RSS measurement or inconsistent timings")
    row.update(label=f"chat{len(ids)}", warmup=warmup, wall_ns=wall,
               peak_mib=round(peak / 2**20, 1), driver_delta_mib=driver,
               gpu_before=before, gpu_after=gpu()[0], desktop=args.desktop,
               hash=hashlib.sha256(str(gen).encode()).hexdigest())
    return row, out


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("binary", "model", "lock", "output"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--desktop", action="store_true", help="observe a busy desktop; exclude from isolated comparisons")
    parser.add_argument("--baseline", type=Path, help="require the same generated token hashes as this earlier ledger")
    parser.add_argument("--compare", type=Path, help="interleave a reference build in alternating order")
    parser.add_argument("--dflash2", type=Path, help="enable the draft on the candidate only")
    parser.add_argument("--include-target", action="store_true",
                        help="also measure the same candidate without its draft")
    parser.add_argument("--draft-width", type=int, choices=range(1, 7), default=3)
    parser.add_argument("--power", choices=("AC", "Battery"), default="AC")
    parser.add_argument("--runs", type=int, default=6, help="measured runs per length and binary, after one warm-up")
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("--runs must be positive")
    if args.include_target and not args.dflash2:
        parser.error("--include-target requires --dflash2")
    for key in ("MTL_DEBUG_LAYER", "MTL_CAPTURE_ENABLED"):
        if os.environ.get(key) == "1":
            raise RuntimeError(f"disable {key} for timings")
    cases = {}
    tok = Tokenizer.from_file(str(args.model / "tokenizer.json"))
    dest = args.output
    (dest / "configs").mkdir(parents=True, exist_ok=True)
    for n in (32, 128, 512):
        cases[n] = make_prompt(tok, n)
    del tok
    hashes = {}
    if args.baseline:
        for line in args.baseline.read_text(encoding="utf-8").splitlines():
            record = json.loads(line)
            size = record["prompt"]
            if size in cases and hashes.setdefault(size, record["hash"]) != record["hash"]:
                raise ValueError(f"inconsistent baseline for {size} tokens")
        if hashes.keys() != cases.keys():
            raise ValueError("baseline must contain all prompt sizes")
    builds = [("candidate", args.binary)]
    if args.include_target:
        builds.append(("target", args.binary))
    if args.compare:
        builds.append(("reference", args.compare))
    digests = {key: hashlib.sha256(binary.read_bytes()).hexdigest() for key, binary in builds}
    with args.lock.open("a") as lock, (dest / "ledger.jsonl").open("x") as log:
        fcntl.flock(lock, fcntl.LOCK_EX)
        lengths = [32, 128, 512]
        for i in range(args.runs + 1):
            for n in lengths:
                config = dict(prompt=cases[n][0], generate=65, desktop=args.desktop, warmup=i == 0)
                (dest / "configs" / f"{i}-{n}.json").write_text(json.dumps(config))
                for key, binary in builds:
                    draft = args.dflash2 if key == "candidate" else None
                    row, output = observe(args, cases[n], i == 0, binary, draft)
                    row.update(binary_sha256=digests[key], power=args.power, build=key)
                    if len(builds) > 1:
                        row["label"] += "-" + key
                    if row["hash"] != hashes.setdefault(n, row["hash"]):
                        raise RuntimeError(f"{key}: changed generated IDs for {n} tokens")
                    print(json.dumps(row), file=log, flush=True)
                    if i == 0:
                        prefix = "" if key == "candidate" else key + "-"
                        (dest / f"{prefix}response-{n}.txt").write_text(output)
                    print(f"{i} {key} n={n} prefill={n*1e9/row['prefill_ns']:.1f} decode={64e9/row['decode_ns']:.1f} TTFT={row['ttft_ns']/1e6:.0f} ms", flush=True)
            builds.reverse()
            lengths = lengths[1:] + lengths[:1]


if __name__ == "__main__":
    main()
