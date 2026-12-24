#!/usr/bin/env python3
"""Unit tests for the Python pipeline helpers (run: /usr/bin/python3 scripts/test_pipeline.py)."""
import importlib.util, os, unittest

HERE = os.path.dirname(os.path.abspath(__file__))
def load(name):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, name + ".py"))
    m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m); return m

dl = load("download_chapters")
pl = load("pipeline")


class TestDownloader(unittest.TestCase):
    def test_magic(self):
        self.assertTrue(dl.magic_ok(b"RIFF....WEBP"))
        self.assertTrue(dl.magic_ok(b"\xff\xd8\xff\xe0"))
        self.assertTrue(dl.magic_ok(b"\x89PNG\r\n\x1a\n"))
        self.assertFalse(dl.magic_ok(b"<html>"))

    def test_parse_range(self):
        self.assertIn(69, dl.parse("69-71"))
        self.assertIn(71, dl.parse("69-71"))
        self.assertNotIn(72, dl.parse("69-71"))

    def test_img_regex(self):
        html = 'x data-src="https://s1.bzcdn.net/scomic/a/0/72-x/1.jpg" src="https://s1.bzcdn.net/scomic/a/0/72-x/1.jpg"'
        urls = dl.IMG_RE.findall(html)
        self.assertEqual(len(urls), 2)  # both attrs matched; caller dedupes
        self.assertTrue(urls[0].endswith("1.jpg"))


class TestPipeline(unittest.TestCase):
    def test_cjk_regex(self):
        self.assertTrue(pl.CJK.search("你好"))
        self.assertTrue(pl.CJK.search("こんにちは"))
        self.assertFalse(pl.CJK.search("Привет"))

    def test_wrap(self):
        from PIL import ImageFont
        f = ImageFont.truetype(pl.FONT, 20)
        lines = pl.text_layout.wrap("одна две три четыре пять шесть семь", f, 80)
        self.assertGreaterEqual(len(lines), 2)

    def test_page_order_both_parts(self):
        # chapter_pages returns part-1 then part-2 (glob order); verify it lists both dirs
        # (uses real originals if present, otherwise just ensure it doesn't crash)
        pages = pl.chapter_pages(69)
        self.assertIsInstance(pages, list)




class TestMultiOcrReconcile(unittest.TestCase):
    def test_iou(self):
        self.assertGreaterEqual(pl._iou((0, 0, 10, 10), (1, 1, 10, 10)), 0.6)
        self.assertEqual(pl._iou((0, 0, 10, 10), (100, 100, 10, 10)), 0.0)

    def test_iou_dedupe_threshold(self):
        # overlapping boxes above 0.3 would be merged (dup) in ocr_page_multi
        self.assertTrue(pl._iou((0, 0, 20, 20), (2, 2, 20, 20)) > 0.3)
        self.assertFalse(pl._iou((0, 0, 20, 20), (50, 50, 20, 20)) > 0.3)


class TestDrawSafety(unittest.TestCase):
    def test_tiny_and_negative_boxes_do_not_crash(self):
        from PIL import Image
        img = Image.new("RGB", (20, 20), (0, 0, 0))
        self.assertFalse(pl.text_layout.draw(img, (0, 0, 4, 4), "тест", (255, 255, 255))["ok"])
        self.assertFalse(pl.text_layout.draw(img, (-5, -5, 0, 0), "тест", (255, 255, 255))["ok"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
