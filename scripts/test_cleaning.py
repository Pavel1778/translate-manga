"""Unit tests for the cleaning engine on synthetic arrays (run /usr/bin/python3)."""
import importlib.util, os, unittest
import numpy as np
HERE = os.path.dirname(os.path.abspath(__file__))
def load(mod):
    path = os.path.join(HERE, mod)
    spec = importlib.util.spec_from_file_location(mod.replace('/', '_').replace('.py', ''), path)
    m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m); return m
bd = load("cleaning/bubble_detector.py")
ts = load("cleaning/text_segmentation.py")
rs = load("cleaning/restoration.py")
qg = load("cleaning/quality_gate.py")
st = load("cleaning/special_text.py")

def white_img(h=60, w=60):
    return np.full((h, w, 3), 255, np.uint8)

def draw_glyph(arr, x, y, w=6, h=10):
    arr[y:y+h, x:x+w] = 0
    return arr

class TestBubble(unittest.TestCase):
    def test_light(self):
        self.assertEqual(bd.analyze(white_img(), (0, 0, 50, 50))["kind"], "light")
    def test_dark(self):
        a = np.zeros((60, 60, 3), np.uint8)
        self.assertEqual(bd.analyze(a, (0, 0, 50, 50))["kind"], "dark")
    def test_textured(self):
        rng = np.random.default_rng(0)
        a = rng.integers(0, 255, (60, 60, 3), dtype=np.uint8)
        self.assertEqual(bd.analyze(a, (0, 0, 50, 50))["kind"], "textured")

class TestSegmentation(unittest.TestCase):
    def test_dark_on_light_mask(self):
        a = white_img(80, 80)
        for i in range(3):
            draw_glyph(a, 20 + i*10, 25)
        m, info = ts.glyph_mask(a, (12, 18, 55, 30), 255)
        self.assertIsNotNone(m); self.assertTrue(info["safe"])
    def test_textured_refused(self):
        rng = np.random.default_rng(1)
        a = rng.integers(0, 255, (80, 80, 3), dtype=np.uint8)
        m, info = ts.glyph_mask(a, (10, 10, 60, 60), 128)
        # either unsafe or huge -> should not be a clean safe mask of art
        self.assertTrue(m is None or not info.get("safe") or info.get("mask_fraction", 1) < 0.45)

class TestRestoration(unittest.TestCase):
    def test_uniform_safe(self):
        a = white_img(80, 80)
        for i in range(3):
            draw_glyph(a, 20 + i*10, 25)
        m, _ = ts.glyph_mask(a, (12, 18, 55, 30), 255)
        out, info = rs.restore(a, m, (12, 18, 55, 30), "light")
        self.assertEqual(info["status"], "safe")
        # restored area should be near-white again
        self.assertTrue(out[30, 25].mean() > 200)
    def test_textured_rejected(self):
        a = np.zeros((80, 80, 3), np.uint8)
        out, info = rs.restore(a, np.ones((60, 60), np.uint8), (10, 10, 60, 60), "textured")
        self.assertEqual(info["status"], "rejected")

class TestSpecialText(unittest.TestCase):
    def test_watermark(self):
        self.assertEqual(st.classify("包子漫畫"), "watermark")
        self.assertEqual(st.classify("變月文化"), "watermark")
    def test_dialogue(self):
        self.assertEqual(st.classify("你好吗，今天怎么样？"), "dialogue")

    def test_watermark_variants_seen_in_ch69(self):
        # 包子漫书 / 包子漫書 appear on ch69 pages but were not in the token list,
        # so one of them was treated as a dialogue line by the PP-OCR experiment
        self.assertEqual(st.classify("包子漫书"), "watermark")
        self.assertEqual(st.classify("包子漫書"), "watermark")
        self.assertEqual(st.classify("最新免费漫画"), "watermark")

    def test_dialogue_with_man_is_not_a_watermark(self):
        self.assertEqual(st.classify("他慢慢说，别急。"), "dialogue")

class TestGate(unittest.TestCase):
    def test_gate(self):
        self.assertEqual(qg.gate({"safe": False}, {"status": "safe"}), "needs_review")
        self.assertEqual(qg.gate({"safe": True}, {"status": "rejected"}), "rejected")
        self.assertEqual(qg.gate({"safe": True}, {"status": "safe"}), "restored")

if __name__ == "__main__":
    unittest.main(verbosity=2)
