"""Tests for the targeted retry tool: only transient failures are re-asked."""
import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import retry_translations as R
import translation as T


def diag(outcomes):
    return {"chapter": 69, "outcomes": outcomes}


class TestSelection(unittest.TestCase):
    def test_transient_kinds_only(self):
        d = diag([
            {"source": "你好", "kind": T.QUOTA},
            {"source": "再见", "kind": T.BLOCKED},
            {"source": "第三", "kind": T.REJECTED},
            {"source": "水印", "kind": "watermark"},
            {"source": "www.site.com", "kind": T.UNTRANSLATABLE},
            {"source": "第四", "kind": T.OK},
        ])
        self.assertEqual(R.select_sources(d), ["你好"])

    def test_explicit_kinds(self):
        d = diag([{"source": "你好", "kind": T.QUOTA}, {"source": "再见", "kind": T.REJECTED}])
        self.assertEqual(R.select_sources(d, kinds=[T.REJECTED]), ["再见"])

    def test_limit(self):
        d = diag([{"source": s, "kind": T.QUOTA} for s in ("一", "二", "三")])
        self.assertEqual(len(R.select_sources(d, limit=2)), 2)


class TestRetry(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self._old_ws = R.WS
        R.WS = self.tmp.name
        os.makedirs(os.path.join(R.WS, "translations"))
        R.save(69, {"失败": ""}, diag([
            {"source": "失败", "kind": T.QUOTA, "detail": "http_429", "attempts": 3},
            {"source": "已译", "kind": T.OK, "detail": "", "attempts": 1},
        ]))
        R.save(69, {"失败": "", "已译": "Готово"}, diag([
            {"source": "失败", "kind": T.QUOTA, "detail": "http_429", "attempts": 3},
            {"source": "已译", "kind": T.OK, "detail": "", "attempts": 1},
        ]))

    def tearDown(self):
        R.WS = self._old_ws
        self.tmp.cleanup()

    def test_recovered_translation_is_merged(self):
        tr, _ = R.load(69)
        tr["失败"] = ""
        R.save(69, tr, diag([
            {"source": "失败", "kind": T.QUOTA, "detail": "http_429", "attempts": 3},
            {"source": "已译", "kind": T.OK, "detail": "", "attempts": 1},
        ]))
        translator = T.Translator(api_key="k", transport=lambda p, t: (
            200, {"candidates": [{"content": {"parts": [{"text": '{"translations": ["Успех"]}'}]},
                                  "finishReason": "STOP"}]}))
        result = R.retry(69, translator=translator)
        self.assertEqual((result["requested"], result["recovered"]), (1, 1))
        tr, diag_after = R.load(69)
        self.assertEqual(tr["失败"], "Успех")
        self.assertEqual(diag_after["summary"][T.OK], 2)

    def test_failure_stays_named(self):
        translator = T.Translator(api_key="k", attempts=1,
                                  transport=lambda p, t: (429, "quota"), sleeper=lambda s: None)
        result = R.retry(69, translator=translator)
        self.assertEqual(result["recovered"], 0)
        self.assertEqual(result["still_failing"], {T.QUOTA: 1})

    def test_progress_is_saved_per_chunk(self):
        # chunk=1: the first answer must survive even though the second call fails
        R.save(69, {"失败": "", "失败2": ""}, diag([
            {"source": "失败", "kind": T.QUOTA, "detail": "http_429", "attempts": 3},
            {"source": "失败2", "kind": T.QUOTA, "detail": "http_429", "attempts": 3},
        ]))
        calls = []

        def transport(prompt, temperature):
            calls.append(prompt)
            if len(calls) == 1:
                return 200, {"candidates": [{"content": {"parts": [{"text": '{"translations": ["Первый"]}'}]},
                                             "finishReason": "STOP"}]}
            return 429, "quota"

        translator = T.Translator(api_key="k", transport=transport, chunk=1, attempts=1,
                                  jitter=0.0, sleeper=lambda s: None)
        result = R.retry(69, translator=translator)
        tr, after = R.load(69)
        self.assertEqual(result["recovered"], 1)
        self.assertEqual(tr["失败"], "Первый")
        kinds = {o["source"]: o["kind"] for o in after["outcomes"]}
        self.assertEqual(kinds["失败"], T.OK)
        self.assertEqual(kinds["失败2"], T.QUOTA)
        # a second run must not re-ask the successful line (idempotence)
        again = R.retry(69, translator=translator)
        self.assertEqual(again["requested"], 1)

    def test_dry_run_writes_nothing(self):
        before = open(os.path.join(R.WS, "translations", "chapter-069.json")).read()
        result = R.retry(69, dry_run=True)
        self.assertEqual(result["requested"], 1)
        after = open(os.path.join(R.WS, "translations", "chapter-069.json")).read()
        self.assertEqual(before, after)


if __name__ == "__main__":
    unittest.main(verbosity=2)
