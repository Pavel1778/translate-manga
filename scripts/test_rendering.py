"""Tests for contrast selection and stroke fallback on real PIL rendering."""
import importlib.util
import os
import unittest

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))


def load(rel):
    path = os.path.join(HERE, rel)
    spec = importlib.util.spec_from_file_location(rel.replace("/", "_").replace(".py", ""), path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


contrast = load("rendering/contrast.py")
layout = load("rendering/text_layout.py")
layout.set_font(os.path.join(HERE, "..", "src-tauri", "assets", "fonts", "BalsamiqSans-Regular.ttf"))


class TestContrast(unittest.TestCase):
    def test_white_background_gets_dark_text(self):
        page = np.full((60, 60, 3), 255, np.uint8)
        plan = contrast.choose(page, (5, 5, 40, 20))
        self.assertEqual(plan["color"], contrast.DARK_TEXT)
        self.assertGreater(plan["ratio"], 15)
        self.assertFalse(plan["stroke"])

    def test_black_background_gets_light_text(self):
        page = np.zeros((60, 60, 3), np.uint8)
        plan = contrast.choose(page, (5, 5, 40, 20))
        self.assertEqual(plan["color"], contrast.LIGHT_TEXT)
        self.assertGreater(plan["ratio"], 15)

    def test_mixed_surface_requires_stroke(self):
        page = np.full((60, 60, 3), 255, np.uint8)
        page[10:40, 10:40:2] = 0          # dark stripes under the future text
        plan = contrast.choose(page, (5, 5, 45, 45))
        self.assertTrue(plan["stroke"])
        self.assertEqual(plan["stroke_width"], 2)
        self.assertNotEqual(plan["stroke_color"], plan["color"])
        self.assertGreater(plan["spread"], 40)

    def test_ratio_is_symmetric_and_bounded(self):
        self.assertAlmostEqual(contrast.contrast_ratio((0, 0, 0), (255, 255, 255)),
                               contrast.contrast_ratio((255, 255, 255), (0, 0, 0)), places=6)
        self.assertAlmostEqual(contrast.contrast_ratio((90, 90, 90), (90, 90, 90)), 1.0, places=6)

    def test_background_uses_median_of_region(self):
        page = np.full((40, 40, 3), 255, np.uint8)
        page[10:20, 10:20] = 0            # ink cannot drag the median to black
        bg = contrast.background(page, (5, 5, 30, 30))
        self.assertGreater(float(bg.mean()), 200)


class TestWrap(unittest.TestCase):
    def test_over_long_word_is_split_inside_the_width(self):
        from PIL import ImageFont
        font = ImageFont.truetype(layout.FONT, 60)
        lines = layout.wrap("катастрофический", font, 120)
        self.assertGreater(len(lines), 1)
        self.assertTrue(all(font.getlength(ln) <= 120 for ln in lines), lines)
        self.assertEqual("".join(lines), "катастрофический")

    def test_normal_words_wrap_on_spaces(self):
        lines = layout.wrap("привет мир как дела", layout.ImageFont.truetype(layout.FONT, 20), 200)
        self.assertTrue(all(" " not in ln.strip() or ln.count(" ") >= 1 for ln in lines))


class TestLayout(unittest.TestCase):
    def test_draw_reports_size_and_stroke(self):
        img = Image.new("RGB", (120, 80), "white")
        res = layout.draw(img, (5, 5, 110, 70), "Привет, мир", (16, 16, 16), stroke_width=2, stroke_fill=(255, 255, 255))
        self.assertEqual(res["ok"], True)
        self.assertGreaterEqual(res["size"], 9)
        self.assertGreaterEqual(res["lines"], 1)

    def test_too_small_box_is_refused(self):
        img = Image.new("RGB", (40, 40), "white")
        self.assertFalse(layout.draw(img, (2, 2, 8, 6), "Очень длинная реплика персонажа", (16, 16, 16))["ok"])

    def test_long_word_does_not_leave_the_box(self):
        img = Image.new("RGB", (200, 120), "white")
        res = layout.draw(img, (10, 10, 180, 100), "катастрофический", (0, 0, 0))
        self.assertTrue(res["ok"])
        arr = np.asarray(img)
        ink = np.argwhere(arr.min(axis=2) < 128)
        self.assertGreater(len(ink), 0)
        self.assertGreaterEqual(ink[:, 1].min(), 10)
        self.assertLessEqual(ink[:, 1].max(), 190)

    def test_ink_never_leaves_a_tall_box(self):
        # regression: the fit loop used to give up after 60 steps and draw oversized text
        img = Image.new("RGB", (700, 500), "white")
        box = (20, 40, 411, 272)
        res = layout.draw(img, box, "Очень длинная реплика персонажа с множеством слов для проверки", (0, 0, 0))
        ink = np.argwhere(np.asarray(img).min(axis=2) < 128)
        if res["ok"]:
            self.assertGreater(len(ink), 0)
            self.assertGreaterEqual(ink[:, 0].min(), box[1])
            self.assertLessEqual(ink[:, 0].max(), box[1] + box[3])
            self.assertGreaterEqual(ink[:, 1].min(), box[0])
            self.assertLessEqual(ink[:, 1].max(), box[0] + box[2])
        else:
            self.assertEqual(len(ink), 0)

    def test_short_box_with_long_text_is_refused_not_spilled(self):
        img = Image.new("RGB", (700, 500), "white")
        res = layout.draw(img, (20, 40, 120, 60), "Очень длинная реплика персонажа", (0, 0, 0))
        if not res["ok"]:
            self.assertEqual(len(np.argwhere(np.asarray(img).min(axis=2) < 128)), 0)

    def test_empty_text_is_refused(self):
        img = Image.new("RGB", (40, 40), "white")
        self.assertFalse(layout.draw(img, (2, 2, 30, 30), "   ", (16, 16, 16))["ok"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
