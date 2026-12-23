#!/usr/bin/env python3
"""Probe: are detected boxes bubble-sized while the manifest annotates text?

For every detection, shrink the box to the dark-ink bounding box inside an
inset area (the bubble outline sits on the border, so the inset removes it) and
compare recall against the manifest at IoU 0.3 / 0.5 / 0.75.

Usage:
  python3 detection_geometry_probe.py --source DIR --run DIR \
      --manifest manifest.json --out DIR
"""

import argparse
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from eval_chapter_ocr import (  # noqa: E402
    iou,
    load_blocks,
    match,
    natural_key,
    offsets_for,
    page_heights,
)


def ink_box(image, rect, inset_ratio=0.10, threshold=110):
    x, y, w, h = rect
    ix, iy = int(w * inset_ratio), int(h * inset_ratio)
    x0, y0 = max(0, int(x) + ix), max(0, int(y) + iy)
    x1, y1 = min(image.width, int(x + w) - ix), min(image.height, int(y + h) - iy)
    if x1 <= x0 or y1 <= y0:
        return None
    crop = image.convert("L").crop((x0, y0, x1, y1))
    mask = crop.point(lambda p: 255 if p < threshold else 0)
    box = mask.getbbox()
    if not box:
        return None
    bx0, by0, bx1, by1 = box
    # grow back by the inset so the text keeps its natural margin
    nx0 = max(0, x0 + bx0 - ix)
    ny0 = max(0, y0 + by0 - iy)
    nx1 = min(image.width, x0 + bx1 + ix)
    ny1 = min(image.height, y0 + by1 + iy)
    return (nx0, ny0, nx1 - nx0, ny1 - ny0)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--source", required=True)
    parser.add_argument("--run", required=True)
    parser.add_argument("--manifest", required=True)
    parser.add_argument("--out", required=True)
    args = parser.parse_args()

    from PIL import Image

    names, heights = page_heights(args.source)
    offsets = offsets_for(heights, 1)
    manifest = json.load(open(args.manifest, encoding="utf-8"))
    gt = [
        {
            "id": item.get("id", ""),
            "page": item["page"] - 1,
            "rect": (item["x"], item["y"] - offsets[item["page"] - 1], item["w"], item["h"]),
        }
        for item in manifest
    ]
    detections = load_blocks(os.path.join(args.run, "detect_blocks.json"))

    images = {}
    refined = []
    shrunk = 0
    for det in detections:
        page = det["page"]
        if page not in images:
            images[page] = Image.open(os.path.join(args.source, names[page]))
        box = ink_box(images[page], det["rect"])
        if box is None:
            refined.append(det)
            continue
        shrunk += 1
        refined.append({"page": page, "rect": box, "text": det.get("text", "")})

    result = {
        "detections": len(detections),
        "refined": shrunk,
        "groundTruth": len(gt),
    }
    for label, dets in (("bubbleBoxes", detections), ("inkBoxes", refined)):
        by_page, det_by_page = {}, {}
        for g in gt:
            by_page.setdefault(g["page"], []).append(g)
        for d in dets:
            det_by_page.setdefault(d["page"], []).append(d)
        for threshold in (0.3, 0.5, 0.75):
            tp = fn = fp = 0
            for page, items in by_page.items():
                matched, used_gt, used_det = match(items, det_by_page.get(page, []), threshold)
                tp += len(matched)
                fn += len(items) - len(used_gt)
                fp += len(det_by_page.get(page, [])) - len(used_det)
            recall = tp / (tp + fn) if tp + fn else 0.0
            result[f"{label}@{threshold}"] = {
                "tp": tp,
                "fn": fn,
                "unmatchedDetections": fp,
                "recall": recall,
            }

    os.makedirs(args.out, exist_ok=True)
    with open(os.path.join(args.out, "geometry_probe.json"), "w", encoding="utf-8") as handle:
        json.dump(result, handle, ensure_ascii=False, indent=2)
    for label in ("bubbleBoxes", "inkBoxes"):
        print(
            label,
            " ".join(
                f"r@{t}={result[f'{label}@{t}']['recall']:.3f}" for t in (0.3, 0.5, 0.75)
            ),
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
