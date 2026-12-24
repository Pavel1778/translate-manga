#!/usr/bin/env python3
"""Segmentation audit: evidence for every region the cleaning engine refused.

Nothing here changes a rule. For each refused region it replays the pipeline up to that
point (so the crop is exactly what the engine saw), saves the original crop, the state,
both mask attempts, an OCR probe of the crop, and a guessed cause. The JSON leaves
`manual_cause` and `decision` empty for the human round.

Usage:
  /usr/bin/python3 scripts/segmentation_audit.py --chapter 69 \
      [--reasons "no inner strokes,no strokes,only border/art components,tiny box"]
"""
import argparse
import glob
import json
import os
import subprocess
import sys
from collections import Counter

import cv2
import numpy as np
from PIL import Image, ImageDraw, ImageFont

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cleaning import bubble_detector, quality_gate, restoration, special_text, text_segmentation
from rendering import contrast, text_layout
import pipeline

ROOT = pipeline.ROOT
WS = pipeline.WS
CJK = pipeline.CJK
PAD_CROP = 12
ZOOM = 3
DEFAULT_REASONS = ("no inner strokes", "no strokes", "only border/art components", "tiny box")


def otsu_threshold(crop):
    """Threshold for the same 'distance from background' test, chosen by Otsu."""
    luma = crop.mean(axis=2).astype(np.uint8)
    value, _ = cv2.threshold(luma, 0, 255, cv2.THRESH_BINARY + cv2.THRESH_OTSU)
    return float(max(25, min(90, value)))


def guess_cause(info, ocr_text):
    """A first hypothesis for the human round; never used to change behaviour."""
    if info.get("reason") == "tiny box":
        return "box_too_small"
    if info.get("raw_fraction", 0) < 0.004:
        return "no_ink"
    if info.get("components_kept", 0) == 0:
        if info.get("components_oversized"):
            return "art_blob"
        return "ink_only_at_border"
    if info.get("inner_fraction", 0) < 0.004:
        return "components_outside_box"
    return "other"


def crop_with_padding(arr, box, pad=PAD_CROP):
    x, y, w, h = box
    height, width = arr.shape[:2]
    x0, y0 = max(0, x - pad), max(0, y - pad)
    x1, y1 = min(width, x + w + pad), min(height, y + h + pad)
    return arr[y0:y1, x0:x1], (x0, y0)


def mask_overlay(crop_arr, mask, origin, box, color):
    out = crop_arr.copy()
    if mask is None:
        return out
    x, y, w, h = box
    ox, oy = origin
    m = mask.astype(bool)
    if m.shape != (h, w):
        m = cv2.resize(m.astype(np.uint8), (w, h), interpolation=cv2.INTER_NEAREST).astype(bool)
    sub = out[y - oy:y - oy + h, x - ox:x - ox + w]
    sub[m] = (0.35 * sub[m] + 0.65 * np.array(color)).astype(np.uint8)
    out[y - oy:y - oy + h, x - ox:x - ox + w] = sub
    return out


def outline_overlap(arr, box, bg_luma, candidate_mask):
    """How much of a candidate mask falls on components labelled outline/art (page pixels)."""
    if candidate_mask is None:
        return None
    frame = text_segmentation._raw_mask(arr, box, bg_luma, 55, 4)
    count, labels, cc, _ = cv2.connectedComponentsWithStats(frame["raw"], 8)
    x0, y0, x1, y1 = frame["bounds"]
    px0, py0 = frame["pad_origin"]
    box_w, box_h = x1 - x0, y1 - y0
    outline = np.zeros(frame["raw"].shape, bool)
    for index in range(1, count):
        left, top, width, height, area = (int(v) for v in cc[index])
        elongated = (max(width, height) > 0.7 * max(box_w, box_h) and min(width, height) > 2
                     and max(width, height) / max(1, min(width, height)) > 6)
        if area > 0.25 * frame["raw"].size or (width > 0.8 * box_w and height > 0.8 * box_h) or elongated:
            outline[labels == index] = True
    placed = np.zeros_like(outline)
    placed[y0 - py0:y1 - py0, x0 - px0:x1 - px0] = candidate_mask.astype(bool)
    total = int(placed.sum())
    return {"mask_pixels": total, "on_outline": int((placed & outline).sum()),
            "share_on_outline": round(float((placed & outline).sum()) / total, 3) if total else 0.0}


def ocr_probe(crop_arr, path):
    Image.fromarray(crop_arr).save(path)
    out = subprocess.run(["tesseract", path, "stdout", "-l", "chi_sim", "--psm", "6"],
                         capture_output=True, text=True).stdout
    return " ".join(out.split())


def replay(chapter, targets, out_dir):
    """Walk the pipeline exactly as it runs, capturing the state at each target region."""
    order = json.load(open(os.path.join(WS, "merged", f"chapter-{chapter:03d}", "order.json")))["pages"]
    ocr_pages = json.load(open(os.path.join(WS, "ocr", f"chapter-{chapter:03d}.json")))["pages"]
    tr = json.load(open(os.path.join(WS, "translations", f"chapter-{chapter:03d}.json")))
    watermarks = special_text.chapter_watermarks(ocr_pages)
    cases = []
    for index, page in enumerate(order):
        page_path = os.path.join(ROOT, page["path"])
        arr = np.asarray(Image.open(page_path).convert("RGB")).copy()
        source = arr.copy()
        for region in ocr_pages[index]["regions"]:
            if not CJK.search(region.get("text", "")):
                continue
            box = (int(region["x"]), int(region["y"]), int(region["w"]), int(region["h"]))
            key = (index + 1, region.get("id"))
            bg = bubble_detector.analyze(arr, box)
            seg, info = text_segmentation.glyph_mask(arr, box, bg["luma"])
            if seg is None and key in targets:
                cases.append(_capture(key, region, box, arr, source, bg, info, out_dir))
            if seg is None:
                continue
            kind = special_text.classify(region["text"], watermarks)
            ru = "" if special_text.policy(kind) == "erase" else tr.get(region["text"], "")
            if not ru.strip():
                continue
            erased, rinfo = restoration.restore(arr, seg, box, bg["kind"])
            if quality_gate.gate(info, rinfo) != "restored":
                continue
            if special_text.policy(kind) == "erase":
                arr = erased
                continue
            plan = contrast.choose(erased, box)
            image = Image.fromarray(erased)
            if text_layout.draw(image, box, ru, plan["color"], min_size=9,
                                stroke_width=plan["stroke_width"], stroke_fill=plan["stroke_color"])["ok"]:
                arr = np.asarray(image).copy()
    return cases


def _capture(key, region, box, arr, source, bg, info, out_dir):
    page_no, region_id = key
    case_dir = os.path.join(out_dir, f"p{page_no:03d}-{region_id}")
    os.makedirs(case_dir, exist_ok=True)
    crop, origin = crop_with_padding(arr, box)
    orig_crop, _ = crop_with_padding(source, box)
    Image.fromarray(crop).save(os.path.join(case_dir, "state.png"))
    Image.fromarray(orig_crop).save(os.path.join(case_dir, "page_original.png"))

    thr = otsu_threshold(crop)
    relaxed, relaxed_info = text_segmentation.glyph_mask(arr, box, bg["luma"], thr=thr, pad=2)
    strict_mask = None
    Image.fromarray(mask_overlay(crop, None, origin, box, (255, 0, 0))).save(os.path.join(case_dir, "state_only.png"))
    strict_vis = crop.copy()
    x, y, w, h = box
    cv2.rectangle(strict_vis, (x - origin[0], y - origin[1]), (x - origin[0] + w, y - origin[1] + h), (0, 200, 0), 1)
    Image.fromarray(mask_overlay(strict_vis, strict_mask, origin, box, (255, 0, 0))).save(
        os.path.join(case_dir, "box.png"))
    if relaxed is not None:
        Image.fromarray(mask_overlay(strict_vis, relaxed, origin, box, (0, 120, 255))).save(
            os.path.join(case_dir, "mask_relaxed.png"))
        relaxed_ok = relaxed_info.get("safe", False)
    else:
        relaxed_ok = False

    zoom = Image.fromarray(crop).resize((crop.shape[1] * ZOOM, crop.shape[0] * ZOOM), Image.LANCZOS)
    zoom.save(os.path.join(case_dir, "zoom.png"))
    text = ocr_probe(crop, os.path.join(case_dir, "ocr_input.png"))
    with open(os.path.join(case_dir, "ocr.txt"), "w", encoding="utf-8") as fh:
        fh.write(text + "\n")

    components = text_segmentation.component_stats(arr, box, bg["luma"])
    counts = Counter(c["label"] for c in components)
    overlap = outline_overlap(arr, box, bg["luma"], relaxed)
    cause = guess_cause(info, text)
    case = {
        "page": page_no, "id": region_id, "box": list(box), "text": region.get("text", "")[:40],
        "bg": bg["kind"], "reason": info.get("reason"), "cause": cause,
        "raw_fraction": info.get("raw_fraction"), "inner_fraction": info.get("inner_fraction"),
        "components_total": info.get("components_total"), "components_border": info.get("components_border"),
        "components_oversized": info.get("components_oversized"), "kept_area": info.get("kept_area"),
        "relaxed_otsu_safe": relaxed_ok, "relaxed_otsu_fraction": relaxed_info.get("mask_fraction"),
        "components": counts, "component_detail": components[:12],
        "relaxed_outline_overlap": overlap,
        "ocr_probe_cjk": bool(CJK.search(text)), "ocr_probe": text[:120],
        "manual_cause": "", "decision": "", "evidence": os.path.relpath(case_dir, ROOT),
    }
    return case


def contact_sheet(cases, out_path, columns=6, tile=230):
    if not cases:
        return None
    rows = (len(cases) + columns - 1) // columns
    label_h = 30
    sheet = Image.new("RGB", (columns * tile, rows * (tile + label_h)), (24, 24, 24))
    pen = ImageDraw.Draw(sheet)
    try:
        font = ImageFont.truetype(pipeline.FONT, 12)
    except OSError:
        font = ImageFont.load_default()
    for i, case in enumerate(cases):
        path = os.path.join(ROOT, case["evidence"], "zoom.png")
        if not os.path.isfile(path):
            continue
        img = Image.open(path).convert("RGB")
        img.thumbnail((tile, tile))
        cx, cy = (i % columns) * tile, (i // columns) * (tile + label_h)
        sheet.paste(img, (cx + (tile - img.width) // 2, cy + (tile - img.height) // 2))
        pen.text((cx + 4, cy + tile + 2), f"p{case['page']} {case['id']}", fill=(230, 230, 230), font=font)
        pen.text((cx + 4, cy + tile + 15), f"{case['cause']} | {case['text'][:8]}", fill=(160, 200, 160), font=font)
    sheet.save(out_path)
    return out_path


def audit(chapter, reasons=DEFAULT_REASONS, out_dir=None):
    decisions = json.load(open(os.path.join(WS, "cleaning", f"chapter-{chapter:03d}.json")))["decisions"]
    targets = {(d["page"], d["id"]) for d in decisions
               if d.get("reason") in reasons or (d.get("reason") or "").startswith(tuple(reasons))}
    out_dir = out_dir or os.path.join(WS, "audits", "segmentation", f"chapter-{chapter:03d}")
    os.makedirs(out_dir, exist_ok=True)
    cases = replay(chapter, targets, out_dir)
    sheet = contact_sheet(cases, os.path.join(out_dir, "contact_sheet.png"))
    summary = {
        "chapter": chapter,
        "reasons": list(reasons),
        "cases": len(cases),
        "by_reason": dict(Counter(c["reason"] for c in cases)),
        "by_cause": dict(Counter(c["cause"] for c in cases)),
        "relaxed_otsu_would_pass": sum(1 for c in cases if c["relaxed_otsu_safe"]),
        "cases_with_clipped_glyph": sum(1 for c in cases if c["components"].get("clipped_glyph")),
        "relaxed_safe_candidates": sum(1 for c in cases if c["relaxed_otsu_safe"]
                                       and (c["relaxed_outline_overlap"] or {}).get("share_on_outline", 1) == 0),
        "cases_with_outline_only": sum(1 for c in cases if c["components"].get("outline_or_art")
                                       and not c["components"].get("clipped_glyph")),
        "cjk_in_crop": sum(1 for c in cases if c["ocr_probe_cjk"]),
        "contact_sheet": os.path.relpath(sheet, ROOT) if sheet else None,
        "manual_cause_open": sum(1 for c in cases if not c["manual_cause"]),
    }
    payload = {"summary": summary, "cases": cases}
    with open(os.path.join(out_dir, "audit.json"), "w", encoding="utf-8") as fh:
        json.dump(payload, fh, ensure_ascii=False, indent=1)
    return payload


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--chapter", type=int, required=True)
    ap.add_argument("--reasons", default=",".join(DEFAULT_REASONS))
    args = ap.parse_args()
    reasons = tuple(r.strip() for r in args.reasons.split(",") if r.strip())
    result = audit(args.chapter, reasons)
    print(json.dumps(result["summary"], ensure_ascii=False, indent=1))
