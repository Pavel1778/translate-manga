#!/usr/bin/env python3
"""Bounded experiment: PP-OCR proposes box geometry, our glyph_mask decides pixels.

Rules imposed on this experiment (from the review of `010d1f3`):
  * PP-OCR only proposes geometry. It never edits pixels by itself: its box is passed
    to `text_segmentation.glyph_mask()` and the result must pass the same
    `restoration` outside-mask gate as the main pipeline.
  * Nothing in the pipeline changes. The baseline is the `b851cd0` render.
  * Watermark geometry can be erased today (policy `erase`, no translation needed).
    Dialogue geometry cannot: our atomicity rule forbids erasing without a translation,
    so those boxes are measured and only reported; the leftover metric is additionally
    computed on an explicitly labelled simulation.
  * Existing translations and our own restored regions are never touched.

Outputs (chapter-069):
  pages_proposed/   baseline + safe watermark erasures (a page we could ship today)
  pages_simulated/  baseline + all safe erasures (metric only, no Russian text added)
  qa_*/             page-QA artifacts for both sets
  summary.json      counts, acceptance checks, before/after leftover

Usage:
  PYTHONPATH=/tmp/libs /usr/local/bin/python3 scripts/experiments/ppocr_boxes_experiment.py --chapter 69
"""
import argparse
import json
import os
import sys

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPTS = os.path.abspath(os.path.join(HERE, ".."))
sys.path.insert(0, SCRIPTS)

import audit_cjk
import pipeline
from cleaning import bubble_detector, quality_gate, restoration, special_text, text_segmentation
from qa import page_qa
from segmentation_audit import outline_overlap
from experiments.watermark_mask_probe import light_watermark_mask

ROOT = pipeline.ROOT
WS = pipeline.WS
CJK = pipeline.CJK


def load_inputs(chapter):
    tag = f"chapter-{chapter:03d}"
    order = json.load(open(os.path.join(WS, "merged", tag, "order.json")))["pages"]
    ours = json.load(open(os.path.join(WS, "ocr", f"{tag}.json")))["pages"]
    decisions = json.load(open(os.path.join(WS, "cleaning", f"{tag}.json")))["decisions"]
    external = json.load(open(os.path.join(WS, "audits", "external_ocr", f"{tag}.json")))["pages"]
    watermarks = special_text.chapter_watermarks(ours)
    return order, ours, decisions, external, watermarks


def overlaps(a, b):
    ax, ay, aw, ah = a
    bx, by, bw, bh = b
    return min(ax + aw, bx + bw) > max(ax, bx) and min(ay + ah, by + bh) > max(ay, by)


def ring_std(arr, box):
    """Noise of the box border: paper is quiet, artwork is not (ink is excluded)."""
    x, y, w, h = box
    height, width = arr.shape[:2]
    x0, y0 = max(0, x), max(0, y)
    x1, y1 = min(width, x + w), min(height, y + h)
    crop = arr[y0:y1, x0:x1].mean(axis=2)
    if crop.size == 0:
        return 0.0
    ring = np.concatenate([crop[0], crop[-1], crop[:, 0], crop[:, -1]])
    return float(ring.std())


def analyse_candidate(page_arr, box, bg_luma, bg_kind, text, watermarks, allow_light_watermark=True):
    """Run the existing mask and restoration on a PP-OCR box; return a decision.

    For watermark text only, a refused standard mask may be retried with the
    dedicated low-contrast path (`light_watermark_mask`). That path is never used
    for dialogue, and it still has to pass the outline and outside-mask gates.
    """
    kind = special_text.classify(text, watermarks)
    record = {"box": list(box), "text": text[:40], "kind": kind}
    seg, info = text_segmentation.glyph_mask(page_arr, box, bg_luma)
    record["mask_path"] = "standard"
    if seg is None and kind == "watermark" and allow_light_watermark:
        seg, info = light_watermark_mask(page_arr, box)
        record["mask_path"] = "light_watermark"
    if seg is None:
        record.update(status="mask_failed", reason=info.get("reason"))
        return record, None
    if kind == "watermark":
        # a watermark sits on paper: a large mask or a busy box means we are looking
        # at artwork that happens to carry a watermark-like string
        fraction = float(seg.mean())
        noise = ring_std(page_arr, box)
        record["watermark_guard"] = {"mask_fraction": round(fraction, 3), "ring_std": round(noise, 1)}
        if fraction > 0.15 or noise > 25:
            record.update(status="unsafe_watermark_context",
                          reason=f"mask={fraction:.2f} ring_std={noise:.0f}")
            return record, None
    overlap = outline_overlap(page_arr, box, bg_luma, seg)
    if overlap and overlap.get("share_on_outline", 0) > 0:
        record.update(status="unsafe_outline", reason=f"share_on_outline={overlap['share_on_outline']}")
        return record, None
    erased, rinfo = restoration.restore(page_arr, seg, box, bg_kind)
    if quality_gate.gate(info, rinfo) != "restored":
        record.update(status="restore_rejected", reason=rinfo.get("reason"))
        return record, None
    record.update(status="accepted", mask_fraction=info.get("mask_fraction"), outline_share=0.0)
    return record, (erased, seg)


def run(chapter):
    order, ours, decisions, external, watermarks = load_inputs(chapter)
    tag = f"chapter-{chapter:03d}"
    out = os.path.join(WS, "exp", "ppocr_boxes", tag)
    for name in ("pages_proposed", "pages_simulated", "samples"):
        os.makedirs(os.path.join(out, name), exist_ok=True)

    our_restored = {}
    for d in decisions:
        if d.get("status") == "restored":
            our_restored.setdefault(d["page"], []).append(d["box"])

    records, proposed_paths, simulated_paths, originals = [], [], [], []
    for index, page in enumerate(order):
        page_no = index + 1
        base_path = os.path.join(WS, "rendered", tag, f"{page_no:03d}.png")
        original_path = os.path.join(ROOT, page["path"])
        originals.append(original_path)
        baseline = np.asarray(Image.open(base_path).convert("RGB"))
        proposed, simulated = baseline.copy(), baseline.copy()

        for item in external[index]["ppocr_only"]:
            if not CJK.search(item["text"]):
                continue
            box = tuple(int(v) for v in item["box"])
            if any(overlaps(box, (r["x"], r["y"], r["w"], r["h"])) for r in ours[index]["regions"]
                   if CJK.search(r.get("text", ""))):
                records.append({"page": page_no, "text": item["text"][:40], "box": list(box),
                                "status": "skip_duplicate_of_our_region"})
                continue
            bg = bubble_detector.analyze(baseline, box)
            record, result = analyse_candidate(baseline, box, bg["luma"], bg["kind"], item["text"], watermarks)
            record.update(page=page_no, score=item.get("score"))
            records.append(record)
            if result is None:
                continue
            erased, _seg = result
            simulated = erased
            if record["kind"] == "watermark":      # erasing a watermark needs no translation
                proposed = erased
            Image.fromarray(simulated).save(os.path.join(out, "samples", f"{page_no:03d}-{len(records):03d}.png"))

        proposed_path = os.path.join(out, "pages_proposed", f"{page_no:03d}.png")
        simulated_path = os.path.join(out, "pages_simulated", f"{page_no:03d}.png")
        Image.fromarray(proposed).save(proposed_path)
        Image.fromarray(simulated).save(simulated_path)
        proposed_paths.append(proposed_path)
        simulated_paths.append(simulated_path)

    proposed_qa = _qa(chapter, order, proposed_paths, decisions, records, "watermark", out, "qa_proposed")
    simulated_qa = _qa(chapter, order, simulated_paths, decisions, records, "all", out, "qa_simulated")
    proposed_audit = audit_cjk.analyze_chapter(chapter, proposed_paths, originals)
    simulated_audit = audit_cjk.analyze_chapter(chapter, simulated_paths, originals)
    untouched = _untouched_ppocr_lines(proposed_paths, simulated_paths, originals, external, ours)
    translations_intact = _translations_intact(chapter, simulated_paths, proposed_paths, order, our_restored)

    base_file = os.path.join(os.path.dirname(out), "baseline-ch69.json")
    baseline = json.load(open(base_file)) if os.path.isfile(base_file) else {}
    summary = {
        "chapter": chapter,
        "candidates": sum(1 for r in records if r.get("status") != "skip_duplicate_of_our_region"),
        "by_status": _count(records, "status"),
        "mask_failed_by_reason": _count([r for r in records if r["status"] == "mask_failed"], "reason"),
        "accepted": sum(1 for r in records if r["status"] == "accepted"),
        "accepted_watermark": sum(1 for r in records if r["status"] == "accepted" and r.get("kind") == "watermark"),
        "accepted_dialogue_blocked_by_translation": sum(
            1 for r in records if r["status"] == "accepted" and r.get("kind") != "watermark"),
        "unsafe_outline": sum(1 for r in records if r["status"] == "unsafe_outline"),
        "unsafe_watermark_context": sum(1 for r in records if r["status"] == "unsafe_watermark_context"),
        "accepted_via_light_watermark_mask": sum(1 for r in records if r["status"] == "accepted"
                                                 and r.get("mask_path") == "light_watermark"),
        "leftover": {
            "baseline_tesseract": baseline.get("tesseract", {}).get("leftover"),
            "proposed_tesseract": proposed_audit["leftover"],
            "simulated_tesseract": simulated_audit["leftover"],
            "proposed_ppocr_untouched_glyphs": untouched["proposed_glyphs"],
            "simulated_ppocr_untouched_glyphs": untouched["simulated_glyphs"],
            "baseline_two_engine": baseline.get("two_engine_leftover"),
            "proposed_two_engine": proposed_audit["leftover"] + untouched["proposed_glyphs"],
            "simulated_two_engine": simulated_audit["leftover"] + untouched["simulated_glyphs"],
        },
        "qa": {"proposed": _qa_digest(proposed_qa), "simulated": _qa_digest(simulated_qa)},
        "translations_intact": translations_intact,
        "records": records,
    }
    summary["acceptance"] = _acceptance(summary)
    with open(os.path.join(out, "summary.json"), "w", encoding="utf-8") as fh:
        json.dump(summary, fh, ensure_ascii=False, indent=1)
    return summary


def _qa(chapter, order, pages, decisions, records, mode, out, name):
    by_page = {}
    for d in decisions:
        by_page.setdefault(d["page"], []).append(d)
    for r in records:
        if r["status"] != "accepted":
            continue
        if mode == "watermark" and r.get("kind") != "watermark":
            continue
        by_page.setdefault(r["page"], []).append(
            {"id": f"ppocr-{r['page']}-{r['box'][0]}-{r['box'][1]}", "box": r["box"],
             "status": "restored", "source": "ppocr"})
    reports = []
    for index in range(len(pages)):
        page_no = index + 1
        reports.append(page_qa.analyze(page_no, order[index]["path"], pages[index],
                                       by_page.get(page_no, []), [],
                                       os.path.join(out, name, f"page-{page_no:03d}")))
    return page_qa.summarize(chapter, reports)


def _qa_digest(summary):
    return {"verdict": summary["verdict"], "changed_outside_allowed": summary["changed_outside_allowed"],
            "pages_with_unexplained_changes": summary["pages_with_unexplained_changes"]}


def _untouched_ppocr_lines(proposed_paths, simulated_paths, originals, external, ours):
    """CJK glyphs in PP-OCR-only boxes still pixel-identical to the original, per page set."""
    counts = {"proposed_glyphs": 0, "simulated_glyphs": 0}
    for index in range(len(originals)):
        original = np.asarray(Image.open(originals[index]).convert("RGB")).astype(np.int16)
        boxes = []
        for item in external[index]["ppocr_only"]:
            if not CJK.search(item["text"]):
                continue
            if any(overlaps(item["box"], (r["x"], r["y"], r["w"], r["h"])) for r in ours[index]["regions"]
                   if CJK.search(r.get("text", ""))):
                continue
            boxes.append((tuple(int(v) for v in item["box"]), len(CJK.findall(item["text"]))))
        for key, path in (("proposed_glyphs", proposed_paths[index]),
                          ("simulated_glyphs", simulated_paths[index])):
            page = np.asarray(Image.open(path).convert("RGB")).astype(np.int16)
            if page.shape != original.shape:
                continue
            for (x, y, w, h), glyphs in boxes:
                if int(np.abs(page[y:y + h, x:x + w] - original[y:y + h, x:x + w]).max()) == 0:
                    counts[key] += glyphs
    return counts


def _translations_intact(chapter, simulated_paths, proposed_paths, order, our_restored):
    """Our restored regions must stay identical to the baseline inside their boxes."""
    worst = 0
    for index, page in enumerate(order):
        page_no = index + 1
        boxes = our_restored.get(page_no, [])
        if not boxes:
            continue
        base_file = os.path.join(WS, "rendered", f"chapter-{chapter:03d}", f"{page_no:03d}.png")
        baseline = np.asarray(Image.open(base_file).convert("RGB")).astype(np.int16)
        for path in (proposed_paths[index], simulated_paths[index]):
            current = np.asarray(Image.open(path).convert("RGB")).astype(np.int16)
            if current.shape != baseline.shape:
                return {"intact": False, "reason": "page size changed"}
            for x, y, w, h in boxes:
                diff = int((np.abs(current[y:y + h, x:x + w] - baseline[y:y + h, x:x + w]).max(axis=2) > 12).sum())
                worst = max(worst, diff)
    return {"intact": worst == 0, "max_changed_pixels_in_own_regions": worst}


def _acceptance(summary):
    leftover, qa = summary["leftover"], summary["qa"]
    return {
        "changed_outside_allowed_zero": qa["proposed"]["changed_outside_allowed"] == 0,
        "two_engine_leftover_below_baseline": (leftover["proposed_two_engine"] is not None
                                              and leftover["baseline_two_engine"] is not None
                                              and leftover["proposed_two_engine"] < leftover["baseline_two_engine"]),
        "translations_intact": summary["translations_intact"].get("intact", False),
        "qa_no_regression": qa["proposed"]["verdict"] == "clean",
        "candidates_accounted_for": (summary["candidates"]
                                     == summary["accepted"] + summary["by_status"].get("mask_failed", 0)
                                     + summary["by_status"].get("unsafe_outline", 0)
                                     + summary["by_status"].get("restore_rejected", 0)
                                     + summary["by_status"].get("unsafe_watermark_context", 0)),
    }


def _count(items, key):
    counts = {}
    for item in items:
        value = item.get(key)
        counts[value] = counts.get(value, 0) + 1
    return counts


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--chapter", type=int, required=True)
    args = ap.parse_args()
    result = run(args.chapter)
    print(json.dumps({k: v for k, v in result.items() if k != "records"}, ensure_ascii=False, indent=1))
