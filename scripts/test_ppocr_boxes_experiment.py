"""Tests for the bounded PP-OCR geometry experiment (no PP-OCR run needed)."""
import os
import sys
import unittest

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")))
from experiments import ppocr_boxes_experiment as E

NO_OCR = lambda page, box, text: False          # tests never load the OCR model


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


class TestLightWatermarkPath(unittest.TestCase):
    def test_low_contrast_watermark_is_rescued_only_for_watermark_text(self):
        arr = page()
        for i in range(3):                       # faint grey glyphs, diff 50 < standard 55
            arr[80:96, 130 + i * 20:136 + i * 20] = 205
        watermark, w_result = E.analyse_candidate(arr, (110, 70, 120, 40), 255, "light", "包子漫画", set(),
                                                  verify=NO_OCR)
        self.assertEqual(watermark["mask_path"], "light_watermark")
        self.assertEqual(watermark["status"], "accepted")
        self.assertIsNotNone(w_result)

    def test_same_pixels_as_dialogue_are_not_rescued(self):
        arr = page()
        for i in range(3):
            arr[80:96, 130 + i * 20:136 + i * 20] = 205
        record, result = E.analyse_candidate(arr, (110, 70, 120, 40), 255, "light", "你好吗，今天怎么样？", set())
        self.assertEqual(record["mask_path"], "standard")
        self.assertEqual(record["status"], "mask_failed")
        self.assertIsNone(result)


class TestWatermarkGuard(unittest.TestCase):
    def test_large_mask_on_paper_is_refused(self):
        # p59 in ch69: OCR read 包子漫书 over artwork, the mask covered 29% of the box
        arr = page()
        arr[78:98, 130:190] = 0                  # ~25% of the box: not a watermark
        record, result = E.analyse_candidate(arr, (110, 70, 120, 40), 255, "light", "包子漫书", set(),
                                             verify=NO_OCR)
        self.assertEqual(record["status"], "unsafe_watermark_context")
        self.assertIsNone(result)
        self.assertGreater(record["watermark_guard"]["mask_fraction"], 0.15)

    def test_small_caption_watermark_passes(self):
        arr = page()
        arr[80:90, 130:170] = 0                  # ~8% of the box, like the real watermarks
        record, result = E.analyse_candidate(arr, (110, 70, 120, 40), 255, "light", "包子漫画", set(),
                                             verify=NO_OCR)
        self.assertEqual(record["status"], "accepted")
        self.assertIsNotNone(result)

    def test_ring_std_separates_paper_from_art(self):
        flat = page()
        self.assertLess(E.ring_std(flat, (110, 70, 120, 40)), 5)
        busy = page()
        rng = np.random.default_rng(0)
        busy[70:110, 110:230] = rng.integers(0, 255, (40, 120, 3), dtype=np.uint8)
        self.assertGreater(E.ring_std(busy, (110, 70, 120, 40)), 25)


class TestDrawRussian(unittest.TestCase):
    def test_text_is_drawn_inside_the_box(self):
        arr = np.full((200, 400, 3), 255, np.uint8)
        out, info = E.draw_russian(arr, (110, 70, 160, 50), "Привет, мир")
        self.assertTrue(info["ok"])
        self.assertGreaterEqual(info["size"], 9)
        ink = np.argwhere(out.min(axis=2) < 128)
        self.assertGreater(len(ink), 0)
        self.assertGreaterEqual(ink[:, 0].min(), 70)
        self.assertLessEqual(ink[:, 0].max(), 120)

    def test_empty_translation_is_refused(self):
        arr = np.full((100, 200, 3), 255, np.uint8)
        _, info = E.draw_russian(arr, (10, 10, 100, 40), "   ")
        self.assertFalse(info["ok"])
        self.assertEqual(info["reason"], "empty")

    def test_drawn_text_gets_contrast_colour(self):
        arr = np.zeros((200, 400, 3), np.uint8)          # dark bubble
        _, info = E.draw_russian(arr, (110, 70, 160, 50), "Привет")
        self.assertTrue(info["ok"])
        self.assertEqual(info["contrast"]["color"], (255, 255, 255))


class TestEraseEffectiveness(unittest.TestCase):
    def test_smear_that_still_reads_is_reported(self):
        # ch69 p12/p32: the fill changed pixels but PP-OCR kept reading the watermark
        arr = page()
        arr[80:90, 130:170] = 0
        record, result = E.analyse_candidate(arr, (110, 70, 120, 40), 255, "light", "最新免费漫画", set(),
                                             verify=lambda p, b, t: True)
        self.assertEqual(record["status"], "erase_ineffective")
        self.assertIsNone(result)
        self.assertTrue(record["still_readable"])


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
