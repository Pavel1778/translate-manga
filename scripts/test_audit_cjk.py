"""Tests for the pixel-aware CJK audit: leftover ink vs chi_sim noise on Cyrillic."""
import os
import sys
import unittest

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import audit_cjk


def page(value=255, h=40, w=60):
    return np.full((h, w, 3), value, np.uint8)


class TestGlyphClassification(unittest.TestCase):
    def test_untouched_area_is_a_leftover(self):
        original = page()
        original[10:20, 10:30] = 0            # Chinese ink on the source page
        rendered = original.copy()            # nothing was erased there
        self.assertEqual(audit_cjk.classify_glyph(rendered, original, (10, 10, 20, 10)), "leftover")

    def test_erased_area_is_noise(self):
        original = page()
        original[10:20, 10:30] = 0
        rendered = original.copy()
        rendered[10:20, 10:30] = 255          # glyph removed, Russian drawn elsewhere
        self.assertEqual(audit_cjk.classify_glyph(rendered, original, (10, 10, 20, 10)), "noise")

    def test_drawn_text_over_old_ink_is_noise(self):
        original = page()
        original[10:20, 10:30] = 0
        rendered = original.copy()
        rendered[10:20, 10:30] = 40           # different ink: text was replaced
        self.assertEqual(audit_cjk.classify_glyph(rendered, original, (10, 10, 20, 10)), "noise")

    def test_missing_original_is_conservative(self):
        self.assertEqual(audit_cjk.classify_glyph(page(), None, (0, 0, 10, 10)), "leftover")

    def test_size_mismatch_is_conservative(self):
        self.assertEqual(audit_cjk.classify_glyph(page(h=40), page(h=30), (0, 0, 10, 10)), "leftover")

    def test_box_clipped_to_page(self):
        original = page()
        rendered = original.copy()
        self.assertEqual(audit_cjk.classify_glyph(rendered, original, (55, 35, 20, 20)), "leftover")

    def test_threshold_ignores_jpeg_scale_noise(self):
        original = page()
        rendered = original.copy()
        rendered[10:20, 10:30] = 250          # small codec-level drift, not a real edit
        self.assertEqual(audit_cjk.classify_glyph(rendered, original, (10, 10, 20, 10)), "leftover")


class TestChapterSummary(unittest.TestCase):
    def test_counts_add_up(self):
        summary = audit_cjk.analyze_chapter(69, [], [])
        self.assertEqual(summary["chapter"], 69)
        self.assertEqual((summary["residual"], summary["leftover"], summary["noise"]), (0, 0, 0))
        self.assertEqual(summary["leftover_pages"], [])


if __name__ == "__main__":
    unittest.main(verbosity=2)
