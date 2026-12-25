"""Tests for the external-OCR comparison helpers (no RapidOCR needed)."""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bench_external_ocr as B


def box(text, x, y, w, h):
    return {"text": text, "box": [x, y, w, h], "score": 0.9}


class TestGeometry(unittest.TestCase):
    def test_iou(self):
        self.assertAlmostEqual(B.iou((0, 0, 10, 10), (0, 0, 10, 10)), 1.0, places=3)
        self.assertEqual(B.iou((0, 0, 10, 10), (50, 50, 10, 10)), 0.0)
        self.assertGreater(B.iou((0, 0, 10, 10), (5, 0, 10, 10)), 0.3)

    def test_centre_inside(self):
        self.assertTrue(B.centre_inside((10, 10, 4, 4), (0, 0, 40, 40)))
        self.assertFalse(B.centre_inside((100, 100, 4, 4), (0, 0, 40, 40)))


class TestCompare(unittest.TestCase):
    def regions(self, *items):
        return [{"text": t, "x": x, "y": y, "w": w, "h": h} for t, x, y, w, h in items]

    def test_matched_and_missed(self):
        pages = [box("你好", 10, 10, 30, 20), box("再见", 200, 200, 30, 20)]
        ours = self.regions(("你好", 10, 10, 32, 22))
        result = B.compare(pages, ours)
        self.assertEqual(len(result["matched"]), 1)
        self.assertEqual([b["text"] for b in result["ppocr_only"]], ["再见"])

    def test_non_cjk_external_boxes_are_ignored(self):
        result = B.compare([box("HELLO", 10, 10, 30, 20)], self.regions())
        self.assertEqual(result["ppocr_only"], [])

    def test_ours_only_lists_regions_without_external_match(self):
        ours = self.regions(("你好", 10, 10, 30, 20), ("垃圾", 300, 300, 20, 20))
        result = B.compare([box("你好", 10, 10, 30, 20)], ours)
        self.assertEqual([r["text"] for r in result["ours_only"]], ["垃圾"])

    def test_empty_inputs(self):
        result = B.compare([], self.regions())
        self.assertEqual((result["ppocr_only"], result["ours_only"]), ([], []))


if __name__ == "__main__":
    unittest.main(verbosity=2)
