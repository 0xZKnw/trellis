"""Deterministic CPU capture double used by Rust integration tests."""

from contextlib import contextmanager
from types import SimpleNamespace


class FakeModel:
    def __init__(self):
        self.config = SimpleNamespace(vocab_size=4)
        self.device = "cpu"
        self.implementation = "grouped_mm"
        self.calls = []
        self.failure = None

    def get_experts_implementation(self):
        return {"": self.implementation}

    @contextmanager
    def _optimize_model_for_decode(self):
        before = self.implementation
        self.implementation = "batched_mm"
        try:
            yield
        finally:
            self.implementation = before

    def __call__(self, *, input_ids, past_key_values, use_cache, logits_to_keep):
        import torch

        assert logits_to_keep == 0
        self.calls.append((input_ids.tolist(), past_key_values is None, use_cache))
        logits = torch.arange(4, dtype=torch.bfloat16)[None, None].expand(1, input_ids.shape[1], 4)
        cache = past_key_values or SimpleNamespace(count=0)
        cache.count += input_ids.shape[1]
        cache.get_seq_length = lambda: cache.count
        if self.failure == "nan":
            logits = logits.float() * float("nan")
        elif self.failure == "short":
            logits = logits[..., :3]
        elif self.failure == "nocache":
            cache = None
        elif self.failure == "stale":
            cache.get_seq_length = lambda: 0
        elif self.failure == "crash":
            raise RuntimeError("fixture interrupted")
        return SimpleNamespace(logits=logits, past_key_values=cache if use_cache else None)
