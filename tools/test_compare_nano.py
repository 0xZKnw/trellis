import hashlib
import unittest

from compare_nano import compare


def fixture(kernel: str = "b", source: str = "c") -> list[str]:
    out = ["query-v2", f"nano-k2-start-v1 {kernel * 64} {source * 64}"]
    for prefix in (0, 1, 16, 17, 64, 128):
        for step in range(4) if prefix else range(1, 129):
            pos = prefix + step
            token = 1 if pos == 1 else 123 + (pos - 1) * 317
            size = 31653888 + pos * 16384
            logits = hashlib.sha256(f"logits {pos}".encode()).hexdigest()
            cache = hashlib.sha256(f"cache {pos}".encode()).hexdigest()
            out.append(
                f"nano-k2-v1 {prefix} {step} {pos} {token} {123 + pos * 317} {size} {logits} {cache}"
            )
    out.append("nano-k2-end-v1 148")
    return out


class TestNano(unittest.TestCase):
    def setUp(self) -> None:
        self.ref = "\n".join(fixture("a"))

    def test_all_rows(self) -> None:
        self.assertIn("rows=148 fp32=38797312", compare(self.ref, "\n".join(fixture())))

    def test_missing_duplicate_reordered_and_same_source(self) -> None:
        lines = fixture()
        for candidate in (
            [],
            lines[:-1],
            lines[1:-2],
            lines + lines[2:3],
            lines[:3] + [lines[4], lines[3]] + lines[5:],
            fixture("a"),
            fixture(source="d"),
        ):
            with self.assertRaises(ValueError):
                compare(self.ref, "\n".join(candidate))

    def test_every_field_in_first_and_last_ar_and_prefill_and_each_continuation(
        self,
    ) -> None:
        for index in (2, 129, 130, 131, 147, 148, 149):
            for field in range(1, 9):
                lines = fixture()
                words = lines[index].split()
                words[field] = "f" * 64 if field >= 7 else str(int(words[field]) + 1)
                lines[index] = " ".join(words)
                with self.assertRaises(ValueError):
                    compare(self.ref, "\n".join(lines))


if __name__ == "__main__":
    unittest.main()
