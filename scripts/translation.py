"""Gemini translation with an explicit outcome for every request.

The previous client returned "" for any failure, so a quota wall, a blocked prompt,
an empty candidate and an unparsable batch all looked like "no_translation". Here each
case has a name, retry policy and diagnostic, and nothing is silently dropped.

Outcome kinds:
  ok                 translation received
  quota_exhausted    429 from the API
  server_error       5xx, network error
  http_error         auth/model/other 4xx (not retried)
  blocked            safety/recitation finish or promptFeedback
  empty_candidate    no candidates in the payload
  empty_text         candidate present but text is blank
  unparsable         batch answer does not match the requested count
  untranslatable     source has no CJK letters (url/brand), nothing to translate
  rejected           answer failed the validator (see detail)

Retried with backoff: quota_exhausted, server_error, empty_candidate, empty_text, unparsable.
"""
import json
import os
import random
import re
import time
import urllib.error
import urllib.request
from dataclasses import dataclass

CJK = re.compile(r"[\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff\u3040-\u30ff\uac00-\ud7af]")
DEFAULT_MODEL = "gemini-flash-lite-latest"
ENDPOINT = "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"
OPENROUTER_ENDPOINT = "https://openrouter.ai/api/v1/chat/completions"

OK = "ok"
QUOTA = "quota_exhausted"
SERVER = "server_error"
HTTP_ERROR = "http_error"
BLOCKED = "blocked"
EMPTY_CANDIDATE = "empty_candidate"
EMPTY_TEXT = "empty_text"
UNPARSABLE = "unparsable"
UNTRANSLATABLE = "untranslatable"
REJECTED = "rejected"

RETRYABLE = {QUOTA, SERVER, EMPTY_CANDIDATE, EMPTY_TEXT, UNPARSABLE}
BLOCK_FINISH = {"SAFETY", "RECITATION", "PROHIBITED_CONTENT", "BLOCKLIST", "SPII"}

BATCH_INSTRUCTION = (
    "Переведи реплики манги с китайского на русский, по порядку и без пояснений. "
    "Передавай смысл, а не иероглифы; не добавляй нумерацию, кавычки и комментарии. "
    "Если фрагмент — водяной знак, ссылка или название сайта, переведи его по смыслу. "
    "Ответ строго JSON-объектом {{\"translations\": [...]}} с {n} строками."
)
SINGLE_INSTRUCTION = "Переведи на русский, ответь только переводом: "


@dataclass
class Outcome:
    text: str = ""
    kind: str = UNPARSABLE
    detail: str = ""
    attempts: int = 0
    waited: float = 0.0

    @property
    def ok(self):
        return self.kind == OK and bool(self.text.strip())

    def as_dict(self):
        return {"text": self.text, "kind": self.kind, "detail": self.detail,
                "attempts": self.attempts, "waited": self.waited}


def parse_retry_after(value):
    """Seconds from a Retry-After header, or None when absent/unusable."""
    if value is None:
        return None
    try:
        seconds = float(str(value).strip())
    except (TypeError, ValueError):
        return None
    return max(0.0, seconds)


def classify_status(code):
    """(kind, detail, retryable) for a non-200 HTTP status."""
    if code == 429:
        return QUOTA, "http_429", True
    if code in (500, 502, 503, 504):
        return SERVER, f"http_{code}", True
    if code in (401, 403):
        return HTTP_ERROR, f"auth_{code}", False
    if code == 404:
        return HTTP_ERROR, "model_not_found", False
    return HTTP_ERROR, f"http_{code}", False


def classify_payload(payload):
    """(text, kind, detail) for a 200 response body."""
    if not isinstance(payload, dict):
        return "", UNPARSABLE, "non_object_payload"
    feedback = payload.get("promptFeedback") or {}
    if feedback.get("blockReason"):
        return "", BLOCKED, f"prompt_blocked:{feedback['blockReason']}"
    candidates = payload.get("candidates") or []
    if not candidates:
        return "", EMPTY_CANDIDATE, "no_candidates"
    first = candidates[0]
    finish = first.get("finishReason")
    if finish in BLOCK_FINISH:
        return "", BLOCKED, f"finish:{finish}"
    parts = ((first.get("content") or {}).get("parts")) or []
    text = "".join(p.get("text", "") for p in parts).strip()
    if not text:
        return "", EMPTY_TEXT, f"blank_candidate:{finish}"
    return text, OK, ""


def parse_batch(text, expected):
    """Parse a JSON batch answer; None when it does not hold exactly `expected` items."""
    try:
        data = json.loads(text)
    except (ValueError, TypeError):
        return None
    if isinstance(data, dict):
        data = data.get("translations")
    if not isinstance(data, list) or len(data) != expected:
        return None
    return [str(x) for x in data]


def parse_numbered(text, expected):
    """Fallback: one translation per line, optional `1.` numbering."""
    items = []
    for line in text.splitlines():
        line = line.strip()
        if not line:
            continue
        m = re.match(r"^\d+\s*[.)]\s*(.+)$", line)
        items.append((m.group(1) if m else line).strip())
    return items if len(items) == expected else None


def is_translatable(source):
    return bool(CJK.search(source or ""))


def validate(source, ru):
    """(status, detail) — status is ok|rejected, detail names the rule that failed."""
    t = (ru or "").strip()
    if not t:
        return REJECTED, "empty_answer"
    if t == (source or "").strip():
        return REJECTED, "identical_to_source"
    if CJK.search(t):
        return REJECTED, "cjk_left"
    if len(t) > max(60, 8 * len(source) + 20):
        return REJECTED, "implausibly_long"
    return OK, ""


def normalise_chat_completion(payload):
    """OpenAI/OpenRouter chat payload -> the Gemini-shaped payload the classifier expects."""
    if not isinstance(payload, dict):
        return payload
    choices = payload.get("choices") or []
    if not choices:
        return {"candidates": []}
    choice = choices[0]
    message = choice.get("message") or {}
    text = message.get("content")
    if isinstance(text, list):                      # some providers return content parts
        text = "".join(part.get("text", "") for part in text if isinstance(part, dict))
    finish = (choice.get("finish_reason") or "").upper()
    reason = {"STOP": "STOP", "LENGTH": "MAX_TOKENS", "CONTENT_FILTER": "SAFETY"}.get(finish, finish or "STOP")
    return {"candidates": [{"content": {"parts": [{"text": text or ""}]}, "finishReason": reason}]}


class OpenRouterTransport:
    """Callable transport for OpenRouter (OpenAI-compatible chat completions)."""

    def __init__(self, api_key, model, timeout=90, max_tokens=2048):
        self.api_key = api_key
        self.model = model
        self.timeout = timeout
        self.max_tokens = max_tokens

    def __call__(self, prompt, temperature):
        body = json.dumps({
            "model": self.model,
            "temperature": temperature,
            "max_tokens": self.max_tokens,
            "messages": [{"role": "user", "content": prompt}],
        }).encode()
        request = urllib.request.Request(
            OPENROUTER_ENDPOINT, data=body,
            headers={"Authorization": f"Bearer {self.api_key}", "Content-Type": "application/json"})
        try:
            with urllib.request.urlopen(request, timeout=self.timeout) as response:
                return response.status, normalise_chat_completion(json.loads(response.read())), dict(response.headers or {})
        except urllib.error.HTTPError as exc:
            return exc.code, exc.read().decode("utf-8", "replace")[:400], dict(exc.headers or {})
        except (urllib.error.URLError, TimeoutError, OSError) as exc:
            return 0, f"{type(exc).__name__}: {exc}", {}


class Translator:
    """Batch/per-item Gemini client. `transport(prompt, temperature) -> (status, payload)`."""

    def __init__(self, api_key=None, model=None, transport=None, sleeper=None,
                 attempts=3, backoff=1.5, chunk=8, jitter=0.2, max_wait=60.0,
                 concurrency=1, provider=None, mt=None):
        self.provider = (provider or os.environ.get("ZPS_TRANSLATOR", "gemini")).lower()
        self.mt = mt
        if self.provider == "argos" and self.mt is None:
            from offline_mt import OfflineMT
            self.mt = OfflineMT()
        if self.provider == "argos":
            self.api_key = ""
            self.model = model or "argos-zh-en-ru"
            default_transport = None
        elif self.provider == "openrouter":
            self.api_key = api_key if api_key is not None else os.environ.get("OPENROUTER_API_KEY", "")
            self.model = model or os.environ.get("OPENROUTER_MODEL", "qwen/qwen3-32b")
            default_transport = OpenRouterTransport(self.api_key, self.model)
        else:
            self.api_key = api_key if api_key is not None else os.environ.get("GEMINI_API_KEY", "")
            self.model = model or os.environ.get("GEMINI_MODEL", DEFAULT_MODEL)
            default_transport = self._http
        self._transport = transport or default_transport
        self.quality = "draft" if self.provider == "argos" else "llm"
        self._sleep = sleeper or time.sleep
        self.attempts = max(1, int(attempts))
        self.backoff = backoff
        self.chunk = max(1, int(chunk))
        self.jitter = max(0.0, float(jitter))
        self.max_wait = float(max_wait)
        if int(concurrency) != 1:
            # the API is rate limited: a documented cap of one request at a time is the
            # honest limit until a real queue exists, not a silent thread pool
            raise ValueError("concurrency > 1 is not supported by this client")
        self.concurrency = 1
        self.diagnostics = {}

    def _http(self, prompt, temperature):
        body = json.dumps({
            "contents": [{"parts": [{"text": prompt}]}],
            "generationConfig": {"temperature": temperature, "responseMimeType": "application/json"},
        }).encode()
        url = ENDPOINT.format(model=self.model) + f"?key={self.api_key}"
        req = urllib.request.Request(url, data=body, headers={"Content-Type": "application/json"})
        try:
            with urllib.request.urlopen(req, timeout=90) as resp:
                return resp.status, json.loads(resp.read()), dict(resp.headers or {})
        except urllib.error.HTTPError as exc:
            return exc.code, exc.read().decode("utf-8", "replace")[:400], dict(exc.headers or {})
        except (urllib.error.URLError, TimeoutError, OSError) as exc:
            return 0, f"{type(exc).__name__}: {exc}", {}

    def _delay(self, attempt, headers=None):
        """Exponential backoff with jitter, raised to Retry-After when the server says so."""
        base = self.backoff ** attempt
        if self.jitter:
            base *= 1.0 + self.jitter * (2 * random.random() - 1)
        retry_after = parse_retry_after((headers or {}).get("Retry-After"))
        if retry_after is not None:
            base = max(base, retry_after)
        return min(base, self.max_wait)

    def _ask(self, prompt, temperature=0.3):
        out = Outcome()
        for attempt in range(1, self.attempts + 1):
            out.attempts = attempt
            headers = {}
            try:
                result = self._transport(prompt, temperature)
                status, payload = result[0], result[1]
                if len(result) > 2 and isinstance(result[2], dict):
                    headers = result[2]
            except Exception as exc:  # transport is allowed to raise
                status, payload = 0, f"{type(exc).__name__}: {exc}"
            if status != 200:
                kind, detail, retryable = classify_status(status) if status else (SERVER, "transport_exception", True)
                out.kind, out.detail = kind, detail
                if retryable and attempt < self.attempts:
                    delay = self._delay(attempt, headers)
                    out.waited = round(out.waited + delay, 3)
                    self._sleep(delay)
                    temperature = min(0.9, temperature + 0.2)
                    continue
                return out
            text, kind, detail = classify_payload(payload)
            out.text, out.kind, out.detail = text, kind, detail
            if kind == OK:
                return out
            if kind in RETRYABLE and attempt < self.attempts:
                delay = self._delay(attempt, headers)
                out.waited = round(out.waited + delay, 3)
                self._sleep(delay)
                temperature = min(0.9, temperature + 0.2)
                continue
            return out
        return out

    def translate_one(self, source):
        if self.mt is not None:
            text = (self.mt.translate(source) or "").strip()
            kind = OK if text else EMPTY_TEXT
            return Outcome(text=text, kind=kind, detail=f"{self.provider}:{self.quality}",
                           attempts=1)
        out = self._ask(SINGLE_INSTRUCTION + source, temperature=0.2)
        if out.ok:
            out.text = out.text.replace("\n", " ").strip().strip('"').strip()
        return out

    def translate_batch(self, sources):
        """list[str] -> list[Outcome], same length, same order, never None."""
        if self.mt is not None:
            return [self.translate_one(source) for source in sources]
        results = []
        for start in range(0, len(sources), self.chunk):
            part = list(enumerate(sources[start:start + self.chunk], start=1))
            listed = "\n".join(f"{i}) {s}" for i, s in part)
            prompt = BATCH_INSTRUCTION.format(n=len(part)) + "\n" + listed
            out = self._ask(prompt, temperature=0.3)
            parsed = None
            if out.ok:
                parsed = parse_batch(out.text, len(part)) or parse_numbered(out.text, len(part))
            if parsed is None:
                for _, src in part:
                    results.append(self.translate_one(src))
            else:
                for (_, src), text in zip(part, parsed):
                    results.append(Outcome(text=text, kind=OK, detail="", attempts=out.attempts))
        return results

    def translate_texts(self, sources):
        """Deduplicated sources -> (map source->translation, diagnostics list)."""
        unique = list(dict.fromkeys(s for s in sources if s))
        todo = [s for s in unique if is_translatable(s)]
        outcomes = dict(zip(todo, self.translate_batch(todo))) if todo else {}
        mapping, diag = {}, []
        for src in unique:
            if not is_translatable(src):
                mapping[src] = ""
                diag.append({"source": src, "kind": UNTRANSLATABLE, "detail": "no_cjk", "attempts": 0})
                self.diagnostics[src] = {"text": "", "kind": UNTRANSLATABLE, "detail": "no_cjk", "attempts": 0}
                continue
            out = outcomes.get(src) or Outcome(kind=UNPARSABLE, detail="missing")
            status, detail = validate(src, out.text)
            kind, note = out.kind, out.detail
            if out.kind == OK and status != OK:
                kind, note = REJECTED, detail
                out.text = ""
            mapping[src] = out.text
            rec = {"source": src, "kind": kind, "detail": note, "attempts": out.attempts}
            diag.append(rec)
            self.diagnostics[src] = {"text": out.text, "kind": kind, "detail": note, "attempts": out.attempts}
        return mapping, diag
