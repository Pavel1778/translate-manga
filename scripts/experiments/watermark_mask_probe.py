#!/usr/bin/env python3
"""Probe: a mask path for light watermarks, kept out of the cleaning rules.

Existing `glyph_mask` uses a fixed contrast threshold measured against the box ring.
Semi-transparent site watermarks (`最新免费漫画`) are grey-on-grey: ring 233, ink 177,
so `|luma - ring| > 55` finds 0.02% of the box and the region is refused as `no strokes`.

This module only *measures* an alternative: a threshold derived from the ring noise
(`max(10, k * ring_std)`), restricted to small components that do not touch the box
border, then the same `restoration` gate and the same outline-overlap check as the main
pipeline. Nothing is wired into the pipeline; the probe prints numbers so the decision
can be made on evidence.

Usage:
  PYTHONPATH=/tmp/libs /usr/local/bin/python3 scripts/experiments/watermark_mask_probe.py --chapter 69
"""
import argparse
import json
import os
import sys

import cv2
import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPTS = os.path.abspath(os.path.join(HERE, ".."))
sys.path.insert(0, SCRIPTS)

import pipeline
from cleaning import bubble_detector, quality_gate, restoration, text_segmentation
from segmentation_audit import outline_overlap

ROOT = pipeline.ROOT
WS = pipeline.WS
CJK = pipeline.CJK


def light_watermark_mask(arr, box, k=2.0, max_ring_std=25.0, min_frac=0.002, max_frac=0.25):
    """Mask for low-contrast watermark ink. Returns (mask|None, info)."""
    x, y, w, h = box
    height, width = arr.shape[:2]
    x0, y0, x1, y1 = max(0, x), max(0, y), min(width, x + w), min(height, y + h)
    if x1 - x0 < 8 or y1 - y0 < 8:
        return None, {"safe": False, "reason": "tiny box"}
    crop = arr[y0:y1, x0:x1].astype(np.float32)
    luma = crop.mean(axis=2)
    ring = np.concatenate([luma[0], luma[-1], luma[:, 0], luma[:, -1]])
    median, spread = float(np.median(ring)), float(ring.std())
    info = {"ring_median": round(median, 1), "ring_std": round(spread, 1)}
    if spread > max_ring_std:
        return None, {**info, "safe": False, "reason": f"ring too noisy ({spread:.0f})"}
    threshold = max(10.0, k * spread)
    raw = (np.abs(luma - median) > threshold).astype(np.uint8)
    info["threshold"] = round(threshold, 1)
    info["raw_fraction"] = round(float(raw.mean()), 4)
    if raw.mean() < min_frac:
        return None, {**info, "safe": False, "reason": "no ink above threshold"}
    count, labels, stats, _ = cv2.connectedComponentsWithStats(raw, 8)
    mask = np.zeros_like(raw)
    kept = 0
    for index in range(1, count):
        left, top, width_c, height_c, area = (int(v) for v in stats[index])
        touches = left == 0 or top == 0 or left + width_c >= raw.shape[1] or top + height_c >= raw.shape[0]
        if touches:                       # ink cut by the box edge: geometry, not watermark glyphs
            continue
        if area > 0.02 * raw.size or height_c > 0.8 * raw.shape[0]:
            continue
        mask[labels == index] = 1
        kept += area
    info["kept_fraction"] = round(float(mask.mean()), 4)
    if mask.mean() < min_frac:
        return None, {**info, "safe": False, "reason": "no inner components"}
    if mask.mean() > max_frac:
        return None, {**info, "safe": False, "reason": f"mask too large {mask.mean():.2f}"}
    return mask, {**info, "safe": True, "reason": "ok"}


def evaluate(arr, box, text):
    """Compare the current path with the probe: mask, gate, contour overlap."""
    x, y, w, h = box
    bg = bubble_detector.analyze(arr, box)
    row = {"text": text[:16], "box": list(box), "bg": bg["kind"]}
    current, current_info = text_segmentation.glyph_mask(arr, box, bg["luma"])
    row["current"] = {"mask": current is not None, "reason": current_info.get("reason")}
    probe, probe_info = light_watermark_mask(arr, box)
    row["probe"] = {"mask": probe is not None, "reason": probe_info.get("reason"),
                    "kept_fraction": probe_info.get("kept_fraction"),
                    "ring_std": probe_info.get("ring_std")}
    if probe is not None:
        overlap = outline_overlap(arr, box, bg["luma"], probe)
        row["probe"]["outline_share"] = (overlap or {}).get("share_on_outline")
        erased, rinfo = restoration.restore(arr, probe, box, "light")
        row["probe"]["restore"] = quality_gate.gate(probe_info | {"safe": True}, rinfo)
        row["probe"]["restore_reason"] = rinfo.get("reason")
    return row


def run(chapter):
    order = json.load(open(os.path.join(WS, "merged", f"chapter-{chapter:03d}", "order.json")))["pages"]
    external = json.load(open(os.path.join(WS, "audits", "external_ocr", f"chapter-{chapter:03d}.json")))["pages"]
    rows = []
    for index, page in enumerate(external):
        arr = np.asarray(Image.open(os.path.join(ROOT, order[index]["path"])).convert("RGB"))
        for item in page["ppocr_only"]:
            if CJK.search(item["text"]):
                rows.append({"page": index + 1, **evaluate(arr, tuple(int(v) for v in item["box"]), item["text"])})
    summary = {
        "chapter": chapter,
        "candidates": len(rows),
        "probe_masks": sum(1 for r in rows if r["probe"]["mask"]),
        "probe_safe": sum(1 for r in rows if r["probe"].get("restore") == "restored"),
        "probe_touching_outline": sum(1 for r in rows if (r["probe"].get("outline_share") or 0) > 0),
        "rows": rows,
    }
    out = os.path.join(WS, "exp", "watermark_mask", f"chapter-{chapter:03d}.json")
    os.makedirs(os.path.dirname(out), exist_ok=True)
    with open(out, "w", encoding="utf-8") as fh:
        json.dump(summary, fh, ensure_ascii=False, indent=1)
    return summary


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--chapter", type=int, required=True)
    args = ap.parse_args()
    result = run(args.chapter)
    print(json.dumps({k: v for k, v in result.items() if k != "rows"}, ensure_ascii=False, indent=1))
    for row in result["rows"]:
        current = row["current"]["reason"] or "built"
        probe = row["probe"]["reason"] or "built"
        print(f"  p{row['page']:>2} {row['text']:<14} current={current:<20} probe={probe:<26} "
              f"restored={row['probe'].get('restore')} outline={row['probe'].get('outline_share')}")
