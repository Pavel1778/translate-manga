"""Tests for the bounded PP-OCR geometry experiment (no PP-OCR run needed)."""
import os
import sys
import unittest

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")))
from experiments import ppocr_boxes_experiment as E


def page(h=200, w=400, value=255):
    return np.full((h, w, 3), value, np.uint8)


class TestOverlaps(unittest.TestCase):
    def test_overlap_and_gap(self):
        self.assertTrue(E.overlaps((10, 10, 20, 20), (25, 25, 20, 20)))
        self.assertFalse(E.overlaps((10, 10, 5, 5), (100, 100, 5, 5)))
        self.assertFalse(E.overlaps((10, 10, 10, 10), (20, 10, 10, 10)))  # touching edges


class TestAnalyseCandidate(unittest.TestCase):
    def test_glyph_on_light_background_is_accepted(self):
        arr = page()
        for i in range(3):
            arr[80:100, 120 + i * 30:126 + i * 30] = 0
        record, result = E.analyse_candidate(arr, (110, 70, 120, 40), 255, "light", "你好吗，今天怎么样？", set())
        self.assertEqual(record["status"], "accepted")
        self.assertIsNotNone(result)
        self.assertEqual(record["kind"], "dialogue")

    def test_watermark_text_is_classified(self):
        arr = page()
        arr[80:90, 130:160] = 0
        record, _ = E.analyse_candidate(arr, (110, 70, 120, 40), 255, "light", "包子漫画", set())
        self.assertEqual(record.get("kind"), "watermark")

    def test_empty_area_fails_without_touching_pixels(self):
        arr = page()
        record, result = E.analyse_candidate(arr, (110, 70, 120, 40), 255, "light", "你好", set())
        self.assertEqual(record["status"], "mask_failed")
        self.assertIsNone(result)

    def test_drawing_blob_is_not_accepted(self):
        arr = page()
        arr[40:180, 100:300] = 0            # large art block, not text
        record, result = E.analyse_candidate(arr, (110, 70, 120, 40), 255, "light", "你好", set())
        self.assertIn(record["status"], ("mask_failed", "unsafe_outline", "restore_rejected"))
        self.assertIsNone(result)


class TestAcceptance(unittest.TestCase):
    def base(self, **over):
        summary = {
            "candidates": 3, "accepted": 2, "unsafe_outline": 1,
            "by_status": {"accepted": 2, "unsafe_outline": 1},
            "leftover": {"baseline_two_engine": 311, "proposed_two_engine": 305,
                         "simulated_two_engine": 240},
            "qa": {"proposed": {"verdict": "clean", "changed_outside_allowed": 0}},
            "translations_intact": {"intact": True},
        }
        summary.update(over)
        return summary

    def test_all_criteria_pass(self):
        verdict = E._acceptance(self.base())
        self.assertTrue(all(verdict.values()), verdict)

    def test_outside_changes_fail(self):
        verdict = E._acceptance(self.base(qa={"proposed": {"verdict": "unexplained_changes",
                                                           "changed_outside_allowed": 12}}))
        self.assertFalse(verdict["changed_outside_allowed_zero"])
        self.assertFalse(verdict["qa_no_regression"])

    def test_leftover_not_below_baseline_fails(self):
        self.assertFalse(E._acceptance(self.base(
            leftover={"baseline_two_engine": 311, "proposed_two_engine": 311}))["two_engine_leftover_below_baseline"])

    def test_unaccounted_candidates_fail(self):
        verdict = E._acceptance(self.base(candidates=9))
        self.assertFalse(verdict["candidates_accounted_for"])

    def test_lost_translations_fail(self):
        self.assertFalse(E._acceptance(self.base(translations_intact={"intact": False}))["translations_intact"])


class TestCount(unittest.TestCase):
    def test_count(self):
        self.assertEqual(E._count([{"a": 1}, {"a": 1}, {"a": 2}], "a"), {1: 2, 2: 1})


if __name__ == "__main__":
    unittest.main(verbosity=2)
