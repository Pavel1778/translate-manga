#!/usr/bin/env python3
"""Compare an external Chinese OCR engine (PP-OCR via RapidOCR) with our Tesseract regions.

The question is narrow and testable: does PP-OCR find Chinese text that our pipeline
missed, and where? Both engines run on the same original pages, then the boxes are
matched (PP-OCR box centre inside one of our regions, or IoU >= 0.2).

RapidOCR is an ONNX wrapper around PP-OCR models; it is not the BallonsTranslator
pipeline, only its OCR component. Install it outside the repo:
  /usr/local/bin/pip3 install --target /tmp/libs rapidocr-onnxruntime
  PYTHONPATH=/tmp/libs /usr/local/bin/python3 scripts/bench_external_ocr.py --chapter 69

Writes workspace/audits/external_ocr/chapter-XXX.json and prints a summary.
"""
import argparse
import glob
import json
import os
import sys
import time

import numpy as np
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pipeline

ROOT = pipeline.ROOT
WS = pipeline.WS
CJK = pipeline.CJK


def load_engine():
    try:
        from rapidocr_onnxruntime import RapidOCR
    except ModuleNotFoundError as exc:  # keep the repo dependency-free
        raise SystemExit("rapidocr-onnxruntime is not installed (see the docstring)") from exc
    return RapidOCR()


def boxes_of(engine, image):
    result, _ = engine(image)
    items = []
    for entry in result or []:
        quad, text, score = entry[0], entry[1], float(entry[2])
        xs = [int(p[0]) for p in quad]
        ys = [int(p[1]) for p in quad]
        items.append({"box": [min(xs), min(ys), max(xs) - min(xs), max(ys) - min(ys)],
                      "text": text, "score": round(score, 3)})
    return items


def iou(a, b):
    ax, ay, aw, ah = a
    bx, by, bw, bh = b
    x0, y0 = max(ax, bx), max(ay, by)
    x1, y1 = min(ax + aw, bx + bw), min(ay + ah, by + bh)
    if x1 <= x0 or y1 <= y0:
        return 0.0
    inter = (x1 - x0) * (y1 - y0)
    return inter / float(aw * ah + bw * bh - inter + 1e-6)


def centre_inside(box, region, pad=4):
    x, y, w, h = box
    rx, ry, rw, rh = region
    cx, cy = x + w / 2, y + h / 2
    return rx - pad <= cx <= rx + rw + pad and ry - pad <= cy <= ry + rh + pad


def compare(page_boxes, our_regions):
    """Match PP-OCR CJK boxes to our CJK regions both ways."""
    external = [b for b in page_boxes if CJK.search(b["text"])]
    ours = [r for r in our_regions if CJK.search(r.get("text", ""))]
    matched, pp_only = [], []
    for box in external:
        hit = [r for r in ours if centre_inside(box["box"], (r["x"], r["y"], r["w"], r["h"]))
               or iou(box["box"], (r["x"], r["y"], r["w"], r["h"])) >= 0.2]
        (matched if hit else pp_only).append(box)
    ours_only = [r for r in ours
                 if not any(centre_inside(b["box"], (r["x"], r["y"], r["w"], r["h"]))
                            or iou(b["box"], (r["x"], r["y"], r["w"], r["h"])) >= 0.2 for b in external)]
    return {"matched": matched, "ppocr_only": pp_only, "ours_only": ours_only}


def run(chapter, engine=None, limit=0):
    order = json.load(open(os.path.join(WS, "merged", f"chapter-{chapter:03d}", "order.json")))["pages"]
    our_ocr = json.load(open(os.path.join(WS, "ocr", f"chapter-{chapter:03d}.json")))["pages"]
    engine = engine or load_engine()
    pages = []
    elapsed = 0.0
    for index, page in enumerate(order):
        if limit and index >= limit:
            break
        path = os.path.join(ROOT, page["path"])
        image = np.asarray(Image.open(path).convert("RGB"))
        started = time.time()
        boxes = boxes_of(engine, image)
        elapsed += time.time() - started
        diff = compare(boxes, our_ocr[index]["regions"])
        pages.append({
            "page": index + 1,
            "external_boxes": len(boxes),
            "external_cjk_boxes": sum(1 for b in boxes if CJK.search(b["text"])),
            "ours_cjk_regions": sum(1 for r in our_ocr[index]["regions"] if CJK.search(r.get("text", ""))),
            "matched": len(diff["matched"]),
            "ppocr_only": [{"text": b["text"][:40], "score": b["score"], "box": b["box"]} for b in diff["ppocr_only"]],
            "ours_only": [{"text": r["text"][:40], "conf": r.get("conf"), "box": [r["x"], r["y"], r["w"], r["h"]]}
                          for r in diff["ours_only"]],
        })
    summary = {
        "chapter": chapter,
        "pages": len(pages),
        "seconds": round(elapsed, 2),
        "seconds_per_page": round(elapsed / len(pages), 3) if pages else None,
        "external_cjk_boxes": sum(p["external_cjk_boxes"] for p in pages),
        "ours_cjk_regions": sum(p["ours_cjk_regions"] for p in pages),
        "matched": sum(p["matched"] for p in pages),
        "ppocr_only": sum(len(p["ppocr_only"]) for p in pages),
        "ours_only": sum(len(p["ours_only"]) for p in pages),
        "pages_with_external_only": [p["page"] for p in pages if p["ppocr_only"]],
    }
    out_dir = os.path.join(WS, "audits", "external_ocr")
    os.makedirs(out_dir, exist_ok=True)
    payload = {"summary": summary, "pages": pages}
    with open(os.path.join(out_dir, f"chapter-{chapter:03d}.json"), "w", encoding="utf-8") as fh:
        json.dump(payload, fh, ensure_ascii=False, indent=1)
    return payload


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--chapter", type=int, required=True)
    ap.add_argument("--limit", type=int, default=0)
    args = ap.parse_args()
    result = run(args.chapter, limit=args.limit)
    print(json.dumps(result["summary"], ensure_ascii=False, indent=1))
