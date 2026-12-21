"""In-memory Qwen4 tokenizer and Wire doubles for Rust regression tests."""

from types import SimpleNamespace

from scripts import q4_packed_bridge as driver

# Fixed ordered-token fingerprints from little-endian uint32 test vectors.
OUTPUTS = {
    "Paris": ([7], "6d3572669b2cde42"),
    "word": ([1, 2, 3, 4], "84c39a079fc08121"),
    "city": ([5, 6, 7, 8], "21ae45a89d6cb129"),
}


class Tokenizer:
    @staticmethod
    def from_file(path):
        return Tokenizer()

    def encode(self, text, *, add_special_tokens):
        assert not add_special_tokens
        ids = OUTPUTS[text][0] if text in OUTPUTS else [0] * len(text.split())
        return SimpleNamespace(ids=ids)

    def token_to_id(self, text):
        return {"Ġ": 9, "a": 10, "b": 11, "ab": 12}.get(text)


def completion(text, target):
    ids, fingerprint = OUTPUTS[text]
    return {
        "type": "complete",
        "token_hash": fingerprint,
        "context_full": False,
        "stop_reason": "eos" if text == "Paris" else "max_tokens",
        "stats": {
            "prompt_tokens": target,
            "evaluated_prompt_tokens": target,
            "cached_prompt_tokens": 0,
            "generated_tokens": len(ids),
            "decode_tokens": len(ids) - 1,
            **dict.fromkeys(
                ("prefill_seconds", "ttft_seconds", "prefill_tps", "decode_seconds", "decode_tps"),
                1,
            ),
        },
    }


class MemoryBridge(driver.Wire):
    """Replace pipe I/O while exercising the driver's requests, pairing and report writer."""

    def __init__(self, process, raw):
        self.p, self.raw, self.buffer = process, raw, bytearray()
        self.events = [{"type": "ready", "model": "fixture"}]
        self.add_memory(self.events[0], "ready")

    def add_memory(self, event, stage):
        memory = {
            "mlx_active_bytes": 1000,
            "process_footprint_bytes": 2000,
            "process_lifetime_peak_bytes": 2500,
        }
        fault = self.p.fault
        if self.p.head == "1" and isinstance(fault, tuple) and fault[0] == stage:
            _, field, value = fault
            if field is None:
                return
            if value is None:
                del memory[field]
            else:
                memory[field] = value
        event["memory"] = memory

    def read(self, deadline):
        if not self.events:
            if self.p.fault == "crash":
                raise EOFError("fixture ended mid-request")
            raise TimeoutError("fixture sent no completion")
        event = self.events.pop(0)
        self.record("response", event)
        return event

    def send(self, payload, deadline):
        self.record("request", payload)
        rid = payload["request_id"]
        _, _, kind, target, _ = rid.split("-")
        count = int(target)
        text = "Paris" if kind == "smoke" else "word"
        if kind == "smoke" and self.p.fault == "wrong-city":
            text = "city"
        if self.p.fault == "late" and rid.endswith("-4") and self.p.p1 == "1":
            text = "city"
        if kind == "timed" and self.p.fault == "diverge" and self.p.reference == "0":
            text = "city"
        mode = dict.fromkeys(
            ("mtp_requested", "mtp_active", "dflash_requested", "dflash_active"), False
        )
        self.events = [
            {"type": "generation_mode", **mode},
            {"type": "context_usage", "used_tokens": count},
            {"type": "delta", "text": text, "phase": "answer"},
            completion(text, count),
        ]
        if self.p.p0 == self.p.p1 == "1" and kind != "smoke" and payload["max_tokens"] in (8, 128):
            budget = payload["max_tokens"]
            done = self.events[-1]
            stats = done["stats"]
            stats.update(
                generated_tokens=budget,
                decode_tokens=budget - 1,
                decode_seconds=2.0,
                decode_tps=(budget - 1) / 2.0,
                prefill_tps=count,
                elapsed_seconds=3.1,
            )
            # The visible text deliberately cannot reconstruct this token sequence.
            done["token_hash"] = "340ffa90bceb8815"
            if kind == "timed":
                self.add_memory(stats, "timed")
                if self.p.fault == "long-hash":
                    done["token_hash"] = ""
                elif self.p.fault == "empty-sequence":
                    done["token_hash"] = "cbf29ce484222325"
                elif self.p.fault == "hash-only" and self.p.decode == "1":
                    done["token_hash"] = "af547bc26865931a"
                elif self.p.fault == "long-text" and self.p.decode == "1":
                    self.events[2]["text"] = "city"
                elif self.p.fault == "empty-answer":
                    self.events[2]["text"] = " "
                elif self.p.fault == "rate":
                    stats["decode_tps"] *= 2
                elif self.p.fault == "short":
                    stats["generated_tokens"] = budget - 1
                elif self.p.fault == "early-eos":
                    done["stop_reason"] = "eos"
                elif self.p.fault == "duration":
                    stats["elapsed_seconds"] = 1.0
        for event in self.events:
            event["request_id"] = rid
        if self.p.fault in ("silent", "crash"):
            self.events.pop()
        elif self.p.fault == "trailing":
            self.buffer.extend(b"unsolicited event\n")
        elif self.p.fault == "wrong-id":
            self.events[-1]["request_id"] = "stale"
        elif self.p.fault == "bad-hash":
            self.events[-1]["token_hash"] = "0" * 16
