#!/usr/bin/env python3
"""Batch inventory and resumable processing over every chapter that has originals.

The point is a single source of truth about where each chapter stands, with named
reasons instead of a vague "needs_manual_review":

  originals   pages on disk
  ocr         regions recognised
  translation ok / quota_exhausted / rejected / watermark / missing
  render      pages rendered, PDF present
  leftover    hidden here: two-engine measurement lives in the per-chapter audit

Modes:
  --inventory   offline: read what exists, write workspace/audits/CHAPTER_INVENTORY.json
  --translate   needs the API; refuses to start if a single probe returns 429
  --render      re-render chapters that have translations
  --audit       two-engine CJK audit on rendered pages

Nothing is written outside workspace/, originals are read-only, and no chapter is
deleted or skipped silently: every chapter gets a status with a reason.

Usage:
  PYTHONPATH=/tmp/libs /usr/local/bin/python3 scripts/experiments/chapter_batch.py --inventory
  PYTHONPATH=/tmp/libs /usr/local/bin/python3 scripts/experiments/chapter_batch.py --translate 69-90
"""
import argparse
import glob
import json
import os
import re
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPTS = os.path.abspath(os.path.join(HERE, ".."))
sys.path.insert(0, SCRIPTS)

import audit_cjk
import pipeline
import translation

ROOT = pipeline.ROOT
WS = pipeline.WS
ORIG = pipeline.ORIG

KINDS = ("ok", "quota exhauste", "quota_exhausted", "rejected", "watermark", "untranslatable")


def chapters():
    found = []
    for path in glob.glob(os.path.join(ORIG, "chapter-*")):
        match = re.search(r"chapter-(\d+)$", path)
        if match:
            found.append(int(match.group(1)))
    return sorted(found)


def parse_range(text):
    wanted = []
    for part in (text or "").split(","):
        part = part.strip()
        if not part:
            continue
        if "-" in part:
            start, end = part.split("-")
            wanted.extend(range(int(start), int(end) + 1))
        else:
            wanted.append(int(part))
    return set(wanted)


def chapter_state(n):
    tag = f"chapter-{n:03d}"
    pages = pipeline.chapter_pages(n)
    state = {"chapter": n, "pages": len(pages), "ocr": 0, "translation": {}, "rendered": 0,
             "pdf": os.path.isfile(os.path.join(WS, "pdf", f"{tag}.pdf"))}
    ocr_path = os.path.join(WS, "ocr", f"{tag}.json")
    if os.path.isfile(ocr_path):
        with open(ocr_path, encoding="utf-8") as fh:
            state["ocr"] = sum(1 for p in json.load(fh)["pages"] for r in p["regions"]
                               if pipeline.CJK.search(r.get("text", "")))
    diag_path = os.path.join(WS, "translations", f"{tag}.diagnostics.json")
    if os.path.isfile(diag_path):
        with open(diag_path, encoding="utf-8") as fh:
            outcomes = json.load(fh).get("outcomes", [])
        counts = {}
        for item in outcomes:
            counts[item.get("kind")] = counts.get(item.get("kind"), 0) + 1
        state["translation"] = counts
    else:
        tr_path = os.path.join(WS, "translations", f"{tag}.json")
        if os.path.isfile(tr_path):
            with open(tr_path, encoding="utf-8") as fh:
                data = json.load(fh)
            state["translation"] = {"ok": sum(1 for v in data.values() if str(v).strip()),
                                    "legacy_cache": len(data)}
    state["rendered"] = len(glob.glob(os.path.join(WS, "rendered", tag, "*.png")))
    state["status"], state["reason"] = _status(state)
    return state


def _status(state):
    if not state["pages"]:
        return "incomplete", "no pages"
    if state["rendered"] == 0:
        return "not_rendered", "no rendered pages"
    if state["rendered"] != state["pages"]:
        return "incomplete", f"rendered {state['rendered']} of {state['pages']}"
    if not state["pdf"]:
        return "incomplete", "no pdf"
    pending = state["translation"].get("quota_exhausted", 0) + state["translation"].get("rejected", 0)
    if pending:
        return "needs_translation", f"{pending} lines need a retry"
    if state["translation"].get("ok") == 0 and state["translation"]:
        return "needs_translation", "no translations"
    return "rendered", "complete render"


def inventory():
    states = [chapter_state(n) for n in chapters()]
    summary = {
        "generated": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "chapters": len(states),
        "pages": sum(s["pages"] for s in states),
        "by_status": _count(states, "status"),
        "translation_totals": _totals(states),
        "rows": states,
    }
    out = os.path.join(WS, "audits", "CHAPTER_INVENTORY.json")
    os.makedirs(os.path.dirname(out), exist_ok=True)
    with open(out, "w", encoding="utf-8") as fh:
        json.dump(summary, fh, ensure_ascii=False, indent=1)
    return summary


def _count(items, key):
    counts = {}
    for item in items:
        counts[item.get(key)] = counts.get(item.get(key), 0) + 1
    return counts


def _totals(states):
    totals = {}
    for state in states:
        for kind, value in state["translation"].items():
            totals[kind] = totals.get(kind, 0) + value
    return totals


def probe_quota():
    """One request. Returns (ok, detail) and never loops."""
    client = translation.Translator()
    out = client._ask(translation.SINGLE_INSTRUCTION + "你好", temperature=0.0)
    return out.kind == translation.OK, {"kind": out.kind, "detail": out.detail, "attempts": out.attempts}


def translate(chapters_wanted):
    ok, probe = probe_quota()
    if not ok:
        return {"translated": 0, "blocked": True, "probe": probe}
    import retry_translations
    results = []
    for n in chapters_wanted:
        results.append(retry_translations.retry(n))
    return {"translated": sum(r.get("recovered", 0) for r in results), "blocked": False,
            "probe": probe, "chapters": results}


def render(chapters_wanted):
    done = []
    for n in chapters_wanted:
        state = chapter_state(n)
        if state["pages"] and state["translation"].get("ok"):
            pipeline.process(n, force=True, reuse_ocr=True, reuse_translations=True)
            done.append(n)
    return {"rendered": done}


def ocr(chapters_wanted):
    """Recognise pages for chapters that have no OCR yet. No API, no translation."""
    done, skipped = [], []
    for n in chapters_wanted:
        path = os.path.join(WS, "ocr", f"chapter-{n:03d}.json")
        if os.path.isfile(path):
            skipped.append(n)
            continue
        pages = pipeline.chapter_pages(n)
        if not pages:
            skipped.append(n)
            continue
        ocr_pages = []
        for index, page in enumerate(pages):
            found = pipeline.ocr_page_multi(page)
            for position, region in enumerate(found):
                region["id"] = f"p{index + 1}-{position + 1}"
            ocr_pages.append({"page": index + 1, "regions": found})
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as fh:
            json.dump({"chapter": n, "pages": ocr_pages}, fh, ensure_ascii=False, indent=1)
        done.append({"chapter": n, "pages": len(pages),
                     "regions": sum(len(p["regions"]) for p in ocr_pages)})
        print(f"ocr ch{n}: {len(pages)} pages, {done[-1]['regions']} regions", flush=True)
    return {"ocr_done": done, "skipped": len(skipped)}


def audit(chapters_wanted):
    results = {}
    for n in chapters_wanted:
        tag = f"chapter-{n:03d}"
        order_path = os.path.join(WS, "merged", tag, "order.json")
        rendered = sorted(glob.glob(os.path.join(WS, "rendered", tag, "*.png")))
        if not rendered:
            continue
        originals = []
        if os.path.isfile(order_path):
            with open(order_path, encoding="utf-8") as fh:
                originals = [os.path.join(ROOT, p["path"]) for p in json.load(fh)["pages"]]
        summary = audit_cjk.analyze_chapter(n, rendered, originals[:len(rendered)])
        results[str(n)] = {"leftover": summary["leftover"], "noise": summary["noise"],
                           "residual": summary["residual"]}
    return results


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--inventory", action="store_true")
    ap.add_argument("--translate", nargs="?", const="all", default=None)
    ap.add_argument("--render", nargs="?", const="all", default=None)
    ap.add_argument("--audit", nargs="?", const="all", default=None)
    ap.add_argument("--ocr", nargs="?", const="all", default=None)
    args = ap.parse_args()

    known = chapters()
    pick = lambda value: [n for n in known if not value or value == "all" or n in parse_range(value)]

    if args.inventory or not any([args.translate, args.render, args.audit, args.ocr]):
        print(json.dumps({k: v for k, v in inventory().items() if k != "rows"}, ensure_ascii=False, indent=1))
    if args.translate is not None:
        print(json.dumps(translate(pick(args.translate)), ensure_ascii=False, indent=1)[:2000])
    if args.render is not None:
        print(json.dumps(render(pick(args.render)), ensure_ascii=False, indent=1)[:2000])
    if args.audit is not None:
        print(json.dumps(audit(pick(args.audit)), ensure_ascii=False, indent=1)[:2000])
    if args.ocr is not None:
        print(json.dumps(ocr(pick(args.ocr)), ensure_ascii=False, indent=1)[:2000])
