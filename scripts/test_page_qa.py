"""Tests for page-level QA: artifacts exist and outside-mask changes are caught."""
import json
import os
import sys
import tempfile
import unittest

import numpy as np
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from qa import page_qa


def write_page(path, size=(80, 60), color=255):
    Image.fromarray(np.full((size[1], size[0], 3), color, np.uint8)).save(path)


class TestPageQA(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.orig = os.path.join(self.tmp.name, "orig.png")
        self.final = os.path.join(self.tmp.name, "final.png")
        self.out = os.path.join(self.tmp.name, "page-001")
        write_page(self.orig)

    def tearDown(self):
        self.tmp.cleanup()

    def make_final(self, patch, restore_patch=None):
        write_page(self.final)
        img = np.asarray(Image.open(self.final).convert("RGB")).copy()
        x, y, w, h = patch
        img[y:y + h, x:x + w] = 0
        if restore_patch:                        # undo a part: keeps the diff inside the box
            rx, ry, rw, rh = restore_patch
            img[ry:ry + rh, rx:rx + rw] = 255
        Image.fromarray(img).save(self.final)

    def decisions(self, box, status="restored"):
        return [{"id": "p1-1", "box": box, "status": status, "reason": None}]

    def test_change_inside_allowed_box_is_clean(self):
        box = (10, 10, 30, 20)
        self.make_final(box)
        report = page_qa.analyze(1, self.orig, self.final, self.decisions(box), [], self.out)
        self.assertEqual(report["verdict"], "clean")
        self.assertEqual(report["changed_outside_allowed"], 0)
        self.assertGreater(report["changed_pixels"], 0)

    def test_change_outside_allowed_box_is_flagged(self):
        box = (10, 10, 20, 15)
        self.make_final(box, restore_patch=(10, 10, 20, 15))
        img = np.asarray(Image.open(self.final).convert("RGB")).copy()
        img[50:55, 60:70] = 0                    # damage far from every detected region
        Image.fromarray(img).save(self.final)
        report = page_qa.analyze(1, self.orig, self.final, self.decisions(box), [], self.out)
        self.assertEqual(report["verdict"], "unexplained_changes")
        self.assertGreater(report["changed_outside_allowed"], 0)

    def test_rejected_region_changes_nothing_but_is_listed(self):
        self.make_final((10, 10, 5, 5))
        decisions = [{"id": "p1-2", "box": (40, 30, 20, 20), "status": "rejected", "reason": "textured background"}]
        report = page_qa.analyze(1, self.orig, self.final, decisions, [], self.out)
        self.assertEqual(report["rejected"], 1)
        self.assertEqual(report["rejected_regions"][0]["reason"], "textured background")
        self.assertEqual(report["changed_outside_allowed"], 5 * 5)

    def test_artifacts_written(self):
        box = (10, 10, 30, 20)
        self.make_final(box)
        mask = np.zeros((20, 30), np.uint8)
        mask[5:10, 5:10] = 1
        page_qa.analyze(1, self.orig, self.final, self.decisions(box), [(box, mask)], self.out)
        for name in ("original.png", "final.png", "overlay.png", "mask.png", "change.png", "page.json"):
            self.assertTrue(os.path.isfile(os.path.join(self.out, name)), name)
        page = json.load(open(os.path.join(self.out, "page.json")))
        self.assertEqual(page["regions"], 1)

    def test_size_change_is_an_error(self):
        write_page(self.final, size=(40, 60))
        with self.assertRaises(ValueError):
            page_qa.analyze(1, self.orig, self.final, [], [], self.out)

    def test_summary_aggregates(self):
        box = (10, 10, 30, 20)
        self.make_final(box)
        clean = page_qa.analyze(1, self.orig, self.final, self.decisions(box), [], self.out)
        bad = dict(clean, page=2, verdict="unexplained_changes", changed_outside_allowed=7)
        summary = page_qa.summarize(69, [clean, bad])
        self.assertEqual(summary["verdict"], "unexplained_changes")
        self.assertEqual(summary["pages_with_unexplained_changes"], [2])
        self.assertEqual(summary["changed_outside_allowed"], 7)


if __name__ == "__main__":
    unittest.main(verbosity=2)
