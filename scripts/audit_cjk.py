"""Residual-CJK audit that separates real leftovers from OCR noise on Cyrillic.

`tesseract -l chi_sim` reads some Russian glyphs as Chinese ones, so a raw character
count overstates what is left on the page. For every detected glyph box we look at the
pixels: if the area is byte-identical to the original page, the Chinese ink is still
there (leftover); if it changed, the engine drew over it and the hit is OCR noise.

Readiness is decided by `leftover`, not by the raw count.
"""
import json
import re
import subprocess

import numpy as np
from PIL import Image

CJK = re.compile(r"[\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff\u3040-\u30ff\uac00-\ud7af]")
DIFF_THRESHOLD = 12


def tsv_boxes(rendered_path):
    """CJK tokens found on a rendered page: [(text, x, y, w, h)]."""
    result = subprocess.run(["tesseract", rendered_path, "stdout", "-l", "chi_sim", "--psm", "6", "tsv"],
                            capture_output=True, text=True)
    tokens = []
    for row in result.stdout.splitlines()[1:]:
        cols = row.split("\t")
        if len(cols) < 12 or cols[0] != "5":
            continue
        text = cols[11]
        if text.strip() and CJK.search(text):
            tokens.append((text, int(cols[6]), int(cols[7]), int(cols[8]), int(cols[9])))
    return tokens


def classify_glyph(rendered, original, bbox, threshold=DIFF_THRESHOLD):
    """'leftover' when the pixels under the glyph are untouched, otherwise 'noise'."""
    x, y, w, h = bbox
    height, width = rendered.shape[:2]
    if original is None or original.shape[:2] != (height, width):
        return "leftover"
    x1, y1 = min(width, x + max(1, w)), min(height, y + max(1, h))
    if x1 <= x or y1 <= y:
        return "leftover"
    delta = np.abs(rendered[y:y1, x:x1].astype(np.int16) - original[y:y1, x:x1].astype(np.int16)).max(axis=2)
    return "noise" if int((delta > threshold).sum()) else "leftover"


def analyze_page(rendered_path, original_path=None):
    rendered = np.asarray(Image.open(rendered_path).convert("RGB"))
    try:
        original = np.asarray(Image.open(original_path).convert("RGB")) if original_path else None
    except (OSError, ValueError):
        original = None
    report = {"page": rendered_path, "residual": 0, "leftover": 0, "noise": 0,
              "classified": original is not None, "leftover_items": [], "noise_items": []}
    for text, x, y, w, h in tsv_boxes(rendered_path):
        chars = len(CJK.findall(text))
        report["residual"] += chars
        kind = classify_glyph(rendered, original, (x, y, w, h))
        report[kind] += chars
        item = {"text": text, "box": [x, y, w, h]}
        report[f"{kind}_items"].append(item)
    return report


def analyze_chapter(chapter, rendered_pages, originals):
    """rendered_pages: list of paths; originals: list of paths, same order."""
    summary = {"chapter": chapter, "pages": len(rendered_pages), "residual": 0, "leftover": 0,
               "noise": 0, "leftover_pages": [], "unclassified_pages": 0}
    for rendered, original in zip(rendered_pages, originals):
        page = analyze_page(rendered, original)
        summary["residual"] += page["residual"]
        summary["leftover"] += page["leftover"]
        summary["noise"] += page["noise"]
        if not page["classified"]:
            summary["unclassified_pages"] += 1
        if page["leftover"]:
            summary["leftover_pages"].append({"page": page["page"], "cjk": page["leftover"],
                                              "items": page["leftover_items"][:12]})
    return summary


if __name__ == "__main__":
    import argparse
    import glob
    import os

    root = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
    ws = os.path.join(root, "workspace")
    ap = argparse.ArgumentParser()
    ap.add_argument("--chapter", type=int, required=True)
    args = ap.parse_args()
    order = json.load(open(os.path.join(ws, "merged", f"chapter-{args.chapter:03d}", "order.json")))
    originals = [os.path.join(root, p["path"]) for p in order["pages"]]
    rendered = sorted(glob.glob(os.path.join(ws, "rendered", f"chapter-{args.chapter:03d}", "*.png")))
    print(json.dumps(analyze_chapter(args.chapter, rendered, originals), ensure_ascii=False, indent=1))
