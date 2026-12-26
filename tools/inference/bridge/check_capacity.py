#!/usr/bin/env python3
"""Check maximum bridge admission and cancellation without a full 256K prefill."""
import argparse
import os
import signal
from pathlib import Path

import check_bridge as cb
from check_context import (
    TokenizerHelper, find_tokenizer_python, wait_ready, wait_cancel_usage,
    wait_cancelled, expect_preinference_error, collect_generation,
)

LIMIT = 262144


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("binary", "model", "lock"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    model = args.model.resolve()
    helper = TokenizerHelper(find_tokenizer_python(), model / "tokenizer.json")
    try:
        # A leading space followed by "a" is one token in this checkpoint.
        n = 64 + LIMIT - 1 - helper.count_prompt(" a" * 64)
        fits = " a" * n
        full = fits + " a"
        if (helper.count_prompt(fits), helper.count_prompt(full)) != (LIMIT - 1, LIMIT):
            raise cb.CheckError("unexpected boundary tokenization")
        question = cb.ISOLATED
        tiny = helper.count_prompt(question)
    finally:
        helper.close()

    def request(rid, text):
        return cb.generate_request(rid, rid, [("user", text)], max_tokens=4)

    cb.RSS_LIMIT = 12 * 1024**3
    lock = cb.acquire_lock(args.lock)
    try:
        bridge = cb.Bridge([str(args.binary.resolve()), "bridge", str(model)], os.environ.copy())
        try:
            wait_ready(bridge, model.name, LIMIT, 60)
            bridge.send_json(request("full", full))
            error, _ = expect_preinference_error(bridge, "full", 30, "no output room")
            if "prompt fills" not in error["message"]:
                raise cb.CheckError(f"unexpected boundary error: {error['message']}")
            bridge.send_json(request("fits", fits))
            wait_cancel_usage(bridge, "fits", LIMIT - 1, LIMIT, 30, "admit")
            bridge.proc.send_signal(signal.SIGUSR1)
            wait_cancelled(bridge, "fits", 30, "cancel")
            bridge.send_json(request("resume", question))
            answer, _, stats = collect_generation(bridge, "resume", tiny, LIMIT, 4, 60, "resume")
            if stats["cached_prompt_tokens"] or answer.strip() != "4":
                raise cb.CheckError("unexpected cold recovery")
            print(f"PASS: admitted {LIMIT-1}, rejected {LIMIT}, cancelled prefill, cold recovery")
        finally:
            bridge.close()
    finally:
        os.close(lock)


if __name__ == "__main__":
    main()
