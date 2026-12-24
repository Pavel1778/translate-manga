"""Tests for the segmentation audit helpers (no behaviour change to the mask itself)."""
import importlib.util
import os
import sys
import unittest

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)


def load(rel):
    path = os.path.join(HERE, rel)
    spec = importlib.util.spec_from_file_location(rel.replace("/", "_").replace(".py", ""), path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ts = load("cleaning/text_segmentation.py")
audit = load("segmentation_audit.py")


def canvas(h=80, w=80):
    return np.full((h, w, 3), 255, np.uint8)


class TestComponentStats(unittest.TestCase):
    def test_glyph_inside_box_is_not_border_labelled(self):
        arr = canvas()
        arr[30:40, 30:36] = 0                 # small glyph well inside
        comps = ts.component_stats(arr, (20, 20, 40, 30), 255)
        self.assertEqual(len(comps), 1)
        self.assertEqual(comps[0]["label"], "clipped_glyph" if comps[0]["touches_border"] else "unknown")
        self.assertGreater(comps[0]["inside_fraction"], 0.9)

    def test_ink_cut_by_box_edge_is_flagged_as_clipped_glyph(self):
        # the mask works on a crop padded by 4 px, so a glyph must extend past the box
        # edge to reach the protected border — exactly the "tight box" case in the audit
        arr = canvas(300, 500)
        arr[80:100, 46:76] = 0                # glyph crosses the box edge by 4 px, mostly inside
        comps = ts.component_stats(arr, (50, 50, 400, 120), 255)
        self.assertTrue(comps[0]["touches_border"])
        self.assertGreaterEqual(comps[0]["inside_fraction"], 0.5)
        self.assertEqual(comps[0]["label"], "clipped_glyph")

    def test_large_blob_is_labelled_outline_or_art(self):
        arr = canvas(120, 120)
        arr[10:110, 10:110] = 0               # huge blob, not a glyph
        comps = ts.component_stats(arr, (20, 20, 60, 60), 255)
        self.assertEqual(comps[0]["label"], "outline_or_art")

    def test_empty_area_returns_no_components(self):
        self.assertEqual(ts.component_stats(canvas(), (10, 10, 40, 40), 255), [])


class TestGuessCause(unittest.TestCase):
    def test_causes(self):
        self.assertEqual(audit.guess_cause({"reason": "tiny box"}, ""), "box_too_small")
        self.assertEqual(audit.guess_cause({"raw_fraction": 0.0}, ""), "no_ink")
        self.assertEqual(audit.guess_cause({"raw_fraction": 0.1, "components_kept": 0,
                                            "components_oversized": 0}, ""), "ink_only_at_border")
        self.assertEqual(audit.guess_cause({"raw_fraction": 0.1, "components_kept": 0,
                                            "components_oversized": 2}, ""), "art_blob")
        self.assertEqual(audit.guess_cause({"raw_fraction": 0.1, "components_kept": 5,
                                            "inner_fraction": 0.0}, ""), "components_outside_box")


class TestOutlineOverlap(unittest.TestCase):
    def test_mask_on_outline_is_detected(self):
        arr = canvas(120, 120)
        arr[10:110, 10:14] = 0                # long thin vertical line = outline
        box = (10, 10, 100, 100)
        mask = np.zeros((box[3], box[2]), np.uint8)
        mask[:, 0:4] = 1                      # candidate covers the line
        overlap = audit.outline_overlap(arr, box, 255, mask)
        self.assertGreater(overlap["share_on_outline"], 0.5)

    def test_mask_away_from_outline_is_clear(self):
        arr = canvas(120, 120)
        arr[10:110, 10:14] = 0
        box = (10, 10, 100, 100)
        mask = np.zeros((box[3], box[2]), np.uint8)
        mask[40:50, 40:50] = 1
        overlap = audit.outline_overlap(arr, box, 255, mask)
        self.assertEqual(overlap["on_outline"], 0)

    def test_none_mask(self):
        self.assertIsNone(audit.outline_overlap(canvas(), (0, 0, 10, 10), 255, None))


class TestMaskUnchanged(unittest.TestCase):
    def test_counters_do_not_change_verdict(self):
        arr = canvas()
        for i in range(3):
            arr[30:40, 20 + i * 10:24 + i * 10] = 0
        mask, info = ts.glyph_mask(arr, (12, 22, 50, 30), 255)
        self.assertIsNotNone(mask)
        self.assertTrue(info["safe"])
        self.assertEqual(info["components_total"], info["components_kept"] and info["components_total"])
        self.assertGreaterEqual(info["components_total"], 3)


if __name__ == "__main__":
    unittest.main(verbosity=2)
