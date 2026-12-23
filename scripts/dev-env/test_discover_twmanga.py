"""Unit tests for twmanga discovery helpers (numbering + title parsing)."""
import importlib.util
import os
import unittest

_here = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("disc", os.path.join(_here, "discover_twmanga.py"))
disc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(disc)


class TestNumbering(unittest.TestCase):
    def test_file_to_chapter(self):
        # verified live: 0_70=>第69話, 0_71=>第70話, 0_72=>第71話
        self.assertEqual(disc.number_for_file(70), 69)
        self.assertEqual(disc.number_for_file(71), 70)
        self.assertEqual(disc.number_for_file(72), 71)
        self.assertEqual(disc.number_for_file(2), 1)

    def test_url_scheme(self):
        self.assertTrue(disc.chapter_url("s", 72).endswith("/0_72.html"))


class TestTitle(unittest.TestCase):
    def test_traditional(self):
        self.assertEqual(disc.parse_chapter_title("<title>第71話 流言蜚語(1/2) - X - Y</title>"),
                         (71, "流言蜚語(1/2) - X - Y"))

    def test_simplified(self):
        self.assertEqual(disc.parse_chapter_title("<title>第 5 话 标题</title>"), (5, "标题"))

    def test_not_a_chapter(self):
        self.assertIsNone(disc.parse_chapter_title("<title>少帥每天都在吃醋</title>"))
        self.assertIsNone(disc.parse_chapter_title(""))

    def test_mismatch_is_detectable(self):
        # a page titled 第70話 must NOT validate as chapter 71
        parsed = disc.parse_chapter_title("<title>第70話 x</title>")
        self.assertEqual(parsed[0], 70)


if __name__ == "__main__":
    unittest.main()
