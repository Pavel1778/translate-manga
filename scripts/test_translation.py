"""Tests for the translation client: every failure mode keeps its own name."""
import json
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import translation as T


def payload(text, finish="STOP"):
    return 200, {"candidates": [{"content": {"parts": [{"text": text}]}, "finishReason": finish}]}


def recorder(responses):
    """Fake transport returning queued responses and remembering the calls."""
    calls = []

    def transport(prompt, temperature):
        calls.append((prompt, temperature))
        return responses[min(len(calls) - 1, len(responses) - 1)]

    transport.calls = calls
    return transport


class TestClassification(unittest.TestCase):
    def test_status_codes(self):
        self.assertEqual(T.classify_status(429)[0], T.QUOTA)
        self.assertTrue(T.classify_status(429)[2])
        self.assertEqual(T.classify_status(503)[0], T.SERVER)
        self.assertFalse(T.classify_status(403)[2])
        self.assertEqual(T.classify_status(400), (T.HTTP_ERROR, "http_400", False))

    def test_payload_modes(self):
        self.assertEqual(T.classify_payload({"promptFeedback": {"blockReason": "SAFETY"}})[1], T.BLOCKED)
        self.assertEqual(T.classify_payload({"candidates": []})[1], T.EMPTY_CANDIDATE)
        self.assertEqual(T.classify_payload(payload("", finish="SAFETY")[1])[1], T.BLOCKED)
        self.assertEqual(T.classify_payload(payload("   ")[1])[1], T.EMPTY_TEXT)
        self.assertEqual(T.classify_payload(payload("Привет")[1])[1], T.OK)
        self.assertEqual(T.classify_payload("not a dict")[1], T.UNPARSABLE)

    def test_parsers(self):
        self.assertEqual(T.parse_batch('{"translations": ["a", "b"]}', 2), ["a", "b"])
        self.assertIsNone(T.parse_batch('{"translations": ["a"]}', 2))
        self.assertIsNone(T.parse_batch("nope", 2))
        self.assertEqual(T.parse_numbered("1. один\n2) два", 2), ["один", "два"])
        self.assertIsNone(T.parse_numbered("одна строка", 2))

    def test_validator(self):
        self.assertEqual(T.validate("你好", "")[1], "empty_answer")
        self.assertEqual(T.validate("你好", "你好")[1], "identical_to_source")
        self.assertEqual(T.validate("你好", "你好翻译")[1], "cjk_left")
        self.assertEqual(T.validate("你好", "Привет")[0], T.OK)
        self.assertEqual(T.validate("你", "а" * 200)[1], "implausibly_long")

    def test_translatable(self):
        self.assertTrue(T.is_translatable("你好"))
        self.assertTrue(T.is_translatable("こんにちは"))
        self.assertFalse(T.is_translatable("www.site.com"))


class TestProviders(unittest.TestCase):
    def test_normalise_chat_completion(self):
        payload = {"choices": [{"message": {"content": "Привет"}, "finish_reason": "stop"}]}
        out = T.normalise_chat_completion(payload)
        self.assertEqual(out["candidates"][0]["content"]["parts"][0]["text"], "Привет")
        self.assertEqual(T.classify_payload(out)[0], "Привет")

    def test_length_finish_maps_to_max_tokens(self):
        out = T.normalise_chat_completion({"choices": [{"message": {"content": "x"}, "finish_reason": "length"}]})
        self.assertEqual(out["candidates"][0]["finishReason"], "MAX_TOKENS")

    def test_content_parts_and_missing_choices(self):
        parts = {"choices": [{"message": {"content": [{"text": "а"}, {"text": "б"}]}, "finish_reason": "stop"}]}
        self.assertEqual(T.normalise_chat_completion(parts)["candidates"][0]["content"]["parts"][0]["text"], "аб")
        self.assertEqual(T.normalise_chat_completion({"choices": []})["candidates"], [])

    def test_provider_switch(self):
        gemini = T.Translator(api_key="k")
        self.assertEqual(gemini.provider, "gemini")
        orouter = T.Translator(api_key="k", provider="openrouter")
        self.assertEqual(orouter.provider, "openrouter")
        self.assertIn("qwen", orouter.model)
        self.assertIsInstance(orouter._transport, T.OpenRouterTransport)


class TestReliability(unittest.TestCase):
    def test_parse_retry_after(self):
        self.assertIsNone(T.parse_retry_after(None))
        self.assertIsNone(T.parse_retry_after("not a number"))
        self.assertEqual(T.parse_retry_after("7"), 7.0)
        self.assertEqual(T.parse_retry_after(" 1.5 "), 1.5)
        self.assertEqual(T.parse_retry_after("-3"), 0.0)

    def test_retry_after_is_honoured(self):
        delays, calls = [], []
        responses = [(429, "quota", {"Retry-After": "7"}), payload("Привет")]

        def transport(prompt, temperature):
            calls.append(1)
            return responses[min(len(calls) - 1, 1)]

        tr = T.Translator(api_key="k", transport=transport, sleeper=delays.append,
                          attempts=3, jitter=0.0)
        out = tr.translate_one("你好")
        self.assertEqual(out.kind, T.OK)
        self.assertEqual(delays, [7.0])
        self.assertEqual(out.waited, 7.0)

    def test_retry_after_is_capped(self):
        delays = []
        tr = T.Translator(api_key="k", attempts=2, jitter=0.0, max_wait=30.0, sleeper=delays.append,
                          transport=lambda p, t: (429, "quota", {"Retry-After": "3600"}))
        tr.translate_one("你好")
        self.assertEqual(delays, [30.0])

    def test_backoff_without_retry_after_uses_exponent(self):
        delays = []
        tr = T.Translator(api_key="k", attempts=3, backoff=2.0, jitter=0.0, sleeper=delays.append,
                          transport=lambda p, t: (503, "down"))
        tr.translate_one("你好")
        self.assertEqual(delays, [2.0, 4.0])

    def test_two_tuple_transport_is_still_supported(self):
        tr = T.Translator(api_key="k", transport=lambda p, t: payload("Ок"), jitter=0.0)
        self.assertEqual(tr.translate_one("你好").text, "Ок")

    def test_concurrency_above_one_is_refused(self):
        with self.assertRaises(ValueError):
            T.Translator(api_key="k", concurrency=2)


class TestTranslator(unittest.TestCase):
    def make(self, responses, delays=None, **kw):
        delays = delays if delays is not None else []
        tr = T.Translator(api_key="k", transport=recorder(responses), sleeper=delays.append, **kw)
        return tr, delays

    def test_quota_is_retried_then_succeeds(self):
        tr, delays = self.make([(429, "quota"), payload("Привет")])
        out = tr.translate_one("你好")
        self.assertEqual((out.kind, out.text, out.attempts), (T.OK, "Привет", 2))
        self.assertEqual(len(delays), 1)

    def test_quota_gives_up_after_attempts(self):
        tr, delays = self.make([(429, "quota")], attempts=3)
        out = tr.translate_one("你好")
        self.assertEqual(out.kind, T.QUOTA)
        self.assertEqual(out.attempts, 3)
        self.assertEqual(len(delays), 2)

    def test_blocked_is_not_retried(self):
        tr, delays = self.make([(200, {"promptFeedback": {"blockReason": "OTHER"}})])
        out = tr.translate_one("你好")
        self.assertEqual(out.kind, T.BLOCKED)
        self.assertEqual(len(tr._transport.calls), 1)
        self.assertEqual(delays, [])

    def test_transport_exception_is_retried_as_server_error(self):
        tr, _ = self.make([(0, "TimeoutError: boom"), payload("Ок")])
        out = tr.translate_one("你好")
        self.assertEqual((out.kind, out.text, out.attempts), (T.OK, "Ок", 2))

    def test_batch_json(self):
        tr, _ = self.make([payload(json.dumps({"translations": ["один", "два"]}))])
        out = tr.translate_batch(["你好", "再见"])
        self.assertEqual([o.text for o in out], ["один", "два"])
        self.assertEqual(len(tr._transport.calls), 1)

    def test_batch_unparsable_falls_back_to_single_lines(self):
        tr, _ = self.make([payload("не json"), payload("один"), payload("два")])
        out = tr.translate_batch(["你好", "再见"])
        self.assertEqual([o.text for o in out], ["один", "два"])
        self.assertEqual(len(tr._transport.calls), 3)

    def test_translate_texts_keeps_untranslatable_separate(self):
        tr, _ = self.make([payload(json.dumps({"translations": ["Привет"]}))])
        mapping, diag = tr.translate_texts(["你好", "www.site.com"])
        self.assertEqual(mapping["你好"], "Привет")
        self.assertEqual(mapping["www.site.com"], "")
        kinds = {d["source"]: d["kind"] for d in diag}
        self.assertEqual(kinds["www.site.com"], T.UNTRANSLATABLE)
        self.assertEqual(kinds["你好"], T.OK)

    def test_rejected_translation_is_named(self):
        tr, _ = self.make([payload(json.dumps({"translations": ["你好"]}))])
        mapping, diag = tr.translate_texts(["你好"])
        self.assertEqual(mapping["你好"], "")
        self.assertEqual(diag[0]["kind"], T.REJECTED)
        self.assertEqual(diag[0]["detail"], "identical_to_source")


if __name__ == "__main__":
    unittest.main(verbosity=2)
