"""Tests for scripts/verify_translations.py (stdlib only, synthetic fixtures)."""

import json
import sys
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import verify_translations as vt  # noqa: E402


def make_chapter(root, n, *, translated=2, entries=None, with_pdf=True):
    d = root / f"Глава_{n}"
    d.mkdir(parents=True)
    report = {
        "import": {"pages": 2},
        "chapterMap": {"pages": 2},
        "ocr": {"bubbles": translated},
        "translation": {"bubbles": translated, "translated": translated,
                        "provider": "openai", "model": "m1"},
        "textFit": {"fits": translated, "misses": 0, "missingGlyphs": 0},
        "layout": {"missingGlyphs": 0, "untranslatedCjk": 0, "truncated": 0,
                   "fragment": 0, "overflow": []},
        "visualQa": {"damagePages": 0, "erasedInk": 0},
        "quality": {"flags": {}, "needsReview": []},
    }
    (d / "report.json").write_text(json.dumps(report), encoding="utf-8")
    if entries is None:
        entries = {f"bub-{i}": "перевод" for i in range(1, translated + 1)}
    (d / "translations.json").write_text(json.dumps(entries, ensure_ascii=False), encoding="utf-8")
    (d / "source_chapter.json").write_text(
        json.dumps({"chapter": n, "index": n + 1}), encoding="utf-8")
    if with_pdf:
        (d / f"Глава_{n}.pdf").write_bytes(b"%PDF-1.4 fake /Count 2 pages")
    return d


class VerifyTranslationsTest(unittest.TestCase):
    def test_clean_chapters_pass(self):
        with TemporaryDirectory() as td:
            root = Path(td)
            make_chapter(root, 71)
            make_chapter(root, 72)
            result = vt.audit(root)
            self.assertEqual(result["chapters_audited"], 2)
            self.assertEqual(result["chapters_with_errors"], 0)
            self.assertEqual(result["totals"]["translated"], 4)
            self.assertEqual(result["totals"]["fit_rate"], 100.0)

    def test_empty_translation_is_an_error(self):
        with TemporaryDirectory() as td:
            root = Path(td)
            make_chapter(root, 71, entries={"bub-1": "ok", "bub-2": "  "})
            result = vt.audit(root)
            self.assertEqual(result["chapters_with_errors"], 1)
            self.assertIn("empty translations", result["errors"][0]["errors"][0])

    def test_missing_pdf_is_an_error(self):
        with TemporaryDirectory() as td:
            root = Path(td)
            make_chapter(root, 71, with_pdf=False)
            result = vt.audit(root)
            self.assertEqual(result["chapters_with_errors"], 1)

    def test_wrong_source_chapter_field_is_an_error(self):
        with TemporaryDirectory() as td:
            root = Path(td)
            d = make_chapter(root, 71)
            (d / "source_chapter.json").write_text(
                json.dumps({"chapter": 999}), encoding="utf-8")
            result = vt.audit(root)
            self.assertTrue(any("source_chapter" in e for e in result["errors"][0]["errors"]))

    def test_parse_range(self):
        self.assertEqual(vt.parse_range("71-73,75", [71, 72, 73, 74, 75]), [71, 72, 73, 75])
        self.assertEqual(vt.parse_range(None, [1, 2]), [1, 2])


if __name__ == "__main__":
    unittest.main()
