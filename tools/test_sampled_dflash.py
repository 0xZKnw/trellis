import unittest

from check_dflash import CheckError, check_seeded_runs


class SampledDFlash(unittest.TestCase):
    def test_seeded_text_and_token_parity(self):
        control = ("été", 3, (0, 0, 0))
        sample = ("été", 3, (1, 2, 1))
        check_seeded_runs([control, sample, sample])
        for bad in [
            [control, sample],
            [sample, sample, sample],
            [control, sample, control],
            [control, sample, ("été", 2, (1, 2, 1))],
            [control, sample, ("ete", 3, (1, 2, 1))],
            [control, ("été", 3, (2, 1, 1)), sample],
            [control, sample, ("été", 3, (1, 1, 2))],
            [("", 0, (0, 0, 0)), sample, sample],
        ]:
            with self.subTest(bad=bad), self.assertRaises(CheckError):
                check_seeded_runs(bad)
