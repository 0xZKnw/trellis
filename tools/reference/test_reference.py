"""Check the frozen CPU fixture without rebuilding it or launching a decoder."""

import json
import unittest

import reference as ref


class ReferenceTests(unittest.TestCase):
    def test_rounding_follows_input_order(self):
        big = float(2**53)
        self.assertEqual(ref._ordered_sum((big, 1.0, -big)), 0.0)
        self.assertEqual(ref._ordered_sum((big, -big, 1.0)), 1.0)

    def test_every_fixture_logit_and_generated_token_is_exact(self):
        expected = json.loads((ref.FIXTURES / "reference.json").read_text(encoding="utf-8"))
        _, weights = ref.parse_safetensors((ref.FIXTURES / "tiny.safetensors").read_bytes())
        logits, tokens, _ = ref.compute_reference(weights)
        self.assertEqual(ref.PROMPT, expected["prompt"])
        self.assertEqual(tokens, expected["generated"])
        self.assertEqual(logits, expected["logits"])


if __name__ == "__main__":
    unittest.main()
