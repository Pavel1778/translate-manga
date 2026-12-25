#!/usr/bin/env python3
"""Retry only the translation failures that are worth retrying, and keep the history.

The pipeline records one outcome per source (`chapter-XXX.diagnostics.json`). Quota walls,
blank candidates and unparsable batches are transient; a validator rejection needs a
different prompt; watermarks and non-CJK fragments are not translation gaps at all.
This tool re-asks only the transient ones and merges the answers back.

Usage: /usr/bin/python3 scripts/retry_translations.py --chapter 69 [--max 40] [--dry-run]
"""
import argparse
import json
import os
import sys
from collections import Counter

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import translation

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
WS = os.path.join(ROOT, "workspace")
RETRY_KINDS = {translation.QUOTA, translation.SERVER, translation.EMPTY_CANDIDATE,
               translation.EMPTY_TEXT, translation.UNPARSABLE}


def paths(chapter):
    base = os.path.join(WS, "translations", f"chapter-{chapter:03d}")
    return f"{base}.json", f"{base}.diagnostics.json"


def _read(path, default):
    if not os.path.isfile(path):
        return default
    with open(path, encoding="utf-8") as fh:
        return json.load(fh)


def load(chapter):
    tr_path, diag_path = paths(chapter)
    return (_read(tr_path, {}),
            _read(diag_path, {"chapter": chapter, "outcomes": []}))


def select_sources(diag, kinds=None, limit=0):
    """Sources whose outcome is transient (or explicitly requested) and still empty."""
    wanted = set(kinds) if kinds else RETRY_KINDS
    picked = [o["source"] for o in diag.get("outcomes", [])
              if o.get("kind") in wanted and translation.is_translatable(o["source"])]
    return picked[:limit] if limit else picked


def save(chapter, tr, diag):
    tr_path, diag_path = paths(chapter)
    for path, payload in ((tr_path, tr), (diag_path, diag)):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as fh:
            json.dump(payload, fh, ensure_ascii=False, indent=1)


def retry(chapter, kinds=None, limit=0, translator=None, dry_run=False):
    tr, diag = load(chapter)
    sources = select_sources(diag, kinds, limit)
    if not sources:
        return {"chapter": chapter, "requested": 0, "recovered": 0, "still_failing": {}, "dry_run": dry_run}
    if dry_run:
        return {"chapter": chapter, "requested": len(sources), "would_retry": sources, "dry_run": True}
    translator = translator or translation.Translator()
    by_source = {o["source"]: o for o in diag["outcomes"]}
    recovered = 0
    failing = Counter()
    for start in range(0, len(sources), translator.chunk):
        part = sources[start:start + translator.chunk]
        for src, out in zip(part, translator.translate_batch(part)):
            status, detail = translation.validate(src, out.text)
            kind, note = (translation.OK, "") if out.kind == translation.OK and status == translation.OK else \
                         (out.kind if out.kind != translation.OK else translation.REJECTED,
                          out.detail if out.kind != translation.OK else detail)
            if kind == translation.OK:
                tr[src] = out.text
                recovered += 1
            else:
                failing[kind] += 1
            by_source[src] = {"source": src, "kind": kind, "detail": note,
                              "attempts": out.attempts, "waited": out.waited}
        diag["outcomes"] = list(by_source.values())
        diag["summary"] = dict(Counter(o["kind"] for o in diag["outcomes"]))
        save(chapter, tr, diag)      # progress survives an interruption
    return {"chapter": chapter, "requested": len(sources), "recovered": recovered,
            "still_failing": dict(failing), "summary": diag["summary"], "dry_run": False}


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--chapter", type=int, required=True)
    ap.add_argument("--kinds", default="", help="comma list, default: transient failures")
    ap.add_argument("--max", type=int, default=0)
    ap.add_argument("--dry-run", action="store_true")
    args = ap.parse_args()
    kinds = [k.strip() for k in args.kinds.split(",") if k.strip()] or None
    result = retry(args.chapter, kinds, args.max, dry_run=args.dry_run)
    print(json.dumps(result, ensure_ascii=False, indent=1))
