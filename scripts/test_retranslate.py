#!/usr/bin/env python3
"""Unit tests for scripts/retranslate.py pure helpers.

Run: /tmp/venv/bin/python scripts/test_retranslate.py
Needs numpy + Pillow only (RapidOCR and the network are not touched).
"""
import importlib.util
import os
import unittest

import numpy as np
from PIL import ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


rt = load("retranslate")


def white(h=400, w=600):
    return np.full((h, w, 3), 255, np.uint8)


class TestGrouping(unittest.TestCase):
    def test_stacked_lines_merge_on_white(self):
        arr = white()
        a = (60, 60, 300, 90, "你好")
        b = (60, 95, 300, 125, "世界")
        self.assertTrue(rt._same_bubble(a[:4], b[:4], arr))
        groups = rt.group_lines([a, b], arr)
        self.assertEqual(len(groups), 1)
        self.assertEqual(groups[0][4], "你好世界")

    def test_side_by_side_columns_merge(self):
        arr = white()
        a = (100, 50, 140, 260, "第一列")
        b = (150, 50, 190, 260, "第二列")
        groups = rt.group_lines([a, b], arr)
        self.assertEqual(len(groups), 1)

    def test_distant_boxes_stay_separate(self):
        arr = white(600, 600)
        a = (40, 40, 200, 80, "上")
        b = (40, 400, 200, 440, "下")
        self.assertFalse(rt._same_bubble(a[:4], b[:4], arr))
        self.assertEqual(len(rt.group_lines([a, b], arr)), 2)


class TestBackground(unittest.TestCase):
    def test_white_box_is_bubble(self):
        self.assertEqual(rt.background_kind(white(), (50, 50, 200, 120)), "bubble")

    def test_dark_box_is_skipped(self):
        arr = np.zeros((300, 300, 3), np.uint8)
        self.assertEqual(rt.background_kind(arr, (40, 40, 200, 120)), "skip")


class TestHull(unittest.TestCase):
    def test_square_hull_has_four_corners(self):
        pts = [(10, 10), (100, 12), (98, 90), (12, 88), (50, 50)]
        hull = rt._hull(pts)
        self.assertEqual(len(hull), 4)


class TestLayout(unittest.TestCase):
    def setUp(self):
        self.font_path = next((f for f in rt.FONTS if os.path.exists(f)), None)
        if not self.font_path:
            self.skipTest("no font available")

    def test_short_text_fits(self):
        font = ImageFont.truetype(self.font_path, 20)
        canvas = ImageDraw.Draw(rt.Image.new("RGB", (400, 200)))
        rows = rt.wrap(canvas, "Привет мир", font, 380)
        self.assertEqual(rows, ["Привет мир"])

    def test_no_midword_break_without_permission(self):
        font = ImageFont.truetype(self.font_path, 20)
        canvas = ImageDraw.Draw(rt.Image.new("RGB", (400, 200)))
        rows = rt.wrap(canvas, "невероятнопреогромноеслово", font, 30)
        self.assertEqual(rows, ["невероятнопреогромноеслово"])

    def test_fit_shrinks_and_reports(self):
        canvas = ImageDraw.Draw(rt.Image.new("RGB", (400, 300)))
        font, rows, lh, fits = rt.fit(canvas, "короткий текст", (0, 0, 300, 120),
                                      self.font_path)
        self.assertTrue(fits)
        self.assertGreaterEqual(font.size, rt.MIN_FONT)


if __name__ == "__main__":
    unittest.main()
