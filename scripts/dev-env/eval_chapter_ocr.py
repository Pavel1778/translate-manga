#!/usr/bin/env python3
"""Detection / recognition metrics for a chapter run against a manifest.

The manifest is a *partial* annotation: unmatched detections are reported as
"unmatched", not as proven false positives. Recall against the annotated
bubbles is the meaningful number.

Usage:
  python3 eval_chapter_ocr.py --source DIR --run DIR --manifest manifest.json \
      --out DIR [--page-base 0|1|auto]
"""

import argparse
import json
import os
import re
import sys


def natural_key(name):
    return [int(part) if part.isdigit() else part.lower() for part in re.split(r"(\d+)", name)]


def page_heights(source):
    from PIL import Image

    names = sorted(
        [n for n in os.listdir(source) if n.lower().endswith((".png", ".jpg", ".jpeg", ".webp"))],
        key=natural_key,
    )
    heights = []
    for name in names:
        with Image.open(os.path.join(source, name)) as image:
            heights.append(image.height)
    return names, heights


def offsets_for(heights, base):
    offsets = [0]
    for height in heights:
        offsets.append(offsets[-1] + height)
    return offsets


def iou(a, b):
    x0, y0 = max(a[0], b[0]), max(a[1], b[1])
    x1 = min(a[0] + a[2], b[0] + b[2])
    y1 = min(a[1] + a[3], b[1] + b[3])
    if x1 <= x0 or y1 <= y0:
        return 0.0
    inter = (x1 - x0) * (y1 - y0)
    union = a[2] * a[3] + b[2] * b[3] - inter
    return inter / union if union > 0 else 0.0


def match(gt, det, threshold):
    """Greedy one-to-one matching by descending IoU."""
    pairs = []
    for gi, g in enumerate(gt):
        for di, d in enumerate(det):
            score = iou(g["rect"], d["rect"])
            if score >= threshold:
                pairs.append((score, gi, di))
    pairs.sort(reverse=True)
    used_gt, used_det, matched = set(), set(), []
    for score, gi, di in pairs:
        if gi in used_gt or di in used_det:
            continue
        used_gt.add(gi)
        used_det.add(di)
        matched.append((gi, di, score))
    return matched, used_gt, used_det


def levenshtein(a, b):
    previous = list(range(len(b) + 1))
    for i, ca in enumerate(a, 1):
        current = [i]
        for j, cb in enumerate(b, 1):
            current.append(
                min(previous[j] + 1, current[j - 1] + 1, previous[j - 1] + (ca != cb))
            )
        previous = current
    return previous[-1]


def normalize(text):
    return [ch.upper() for ch in text if not ch.isspace()]


def load_blocks(path):
    with open(path, encoding="utf-8") as handle:
        data = json.load(handle)
    blocks = data["blocks"] if isinstance(data, dict) else data
    return [
        {
            "rect": (b["x"], b["y"], b["w"], b["h"]),
            "textRect": tuple(b["textBox"]) if b.get("textBox") else None,
            "page": b["page"],
            "text": b.get("text", ""),
            "confidence": b.get("confidence", 0.0),
        }
        for b in blocks
    ]


def best_text(det_block, blocks):
    candidates = [b for b in blocks if b["page"] == det_block["page"]]
    if not candidates:
        return ""
    return max(candidates, key=lambda b: iou(det_block["rect"], b["rect"]))["text"]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--source", required=True)
    parser.add_argument("--run", required=True, help="directory with detect_blocks.json, ocr_blocks*.json")
    parser.add_argument("--manifest", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--page-base", default="auto", choices=["auto", "0", "1"])
    parser.add_argument("--use-text-box", action="store_true",
                        help="compare text-tight OCR boxes (textBox) instead of bubble boxes")
    args = parser.parse_args()

    names, heights = page_heights(args.source)
    if not heights:
        print("no source pages", file=sys.stderr)
        return 2
    with open(args.manifest, encoding="utf-8") as handle:
        manifest = json.load(handle)

    if args.use_text_box:
        # Text-domain evaluation: the OCR blocks carry textBox (union of lines).
        kept_blocks = load_blocks(os.path.join(args.run, "ocr_blocks.json"))
        # Page-pass regions have no textBox (only per-block OCR sets it); the
        # block rect is already a Tesseract line/word union, so it is used then.
        detections = [
            {**d, "rect": d.get("textRect") or d["rect"]}
            for d in kept_blocks
        ]
    else:
        detections = load_blocks(os.path.join(args.run, "detect_blocks.json"))
    raw = load_blocks(os.path.join(args.run, "ocr_blocks_raw.json"))
    kept = load_blocks(os.path.join(args.run, "ocr_blocks.json"))

    def gt_for(base):
        offsets = offsets_for(heights, base)
        rows = []
        for item in manifest:
            page = item["page"] - (1 if base == 1 else 0)
            if page < 0 or page >= len(heights):
                continue
            rows.append(
                {
                    "id": item.get("id", ""),
                    "page": page,
                    "rect": (
                        item["x"],
                        item["y"] - offsets[page],
                        item["w"],
                        item["h"],
                    ),
                    "text": item.get("text", ""),
                }
            )
        return rows

    if args.page_base == "auto":
        best_base, best_hits = 0, -1
        for base in (0, 1):
            gt = gt_for(base)
            hits = sum(
                1
                for g in gt
                if any(d["page"] == g["page"] and iou(g["rect"], d["rect"]) >= 0.3 for d in detections)
            )
            if hits > best_hits:
                best_base, best_hits = base, hits
        page_base = best_base
    else:
        page_base = int(args.page_base)

    gt = gt_for(page_base)
    result = {
        "source": args.source,
        "run": args.run,
        "pages": len(heights),
        "pageBase": page_base,
        "groundTruthBubbles": len(gt),
        "annotationNote": "manifest is a partial annotation; unmatched detections are not proven false positives",
        "detections": len(detections),
        "recognition": {},
    }

    by_page = {}
    for g in gt:
        by_page.setdefault(g["page"], []).append(g)
    det_by_page = {}
    for d in detections:
        det_by_page.setdefault(d["page"], []).append(d)

    for threshold in (0.3, 0.5, 0.75):
        tp = fp = fn = 0
        matched_pairs = []
        for page, items in by_page.items():
            dets = det_by_page.get(page, [])
            matched, used_gt, used_det = match(items, dets, threshold)
            tp += len(matched)
            fn += len(items) - len(used_gt)
            fp += len(dets) - len(used_det)
            matched_pairs.extend((items[gi], dets[di], score) for gi, di, score in matched)
        precision = tp / (tp + fp) if tp + fp else 0.0
        recall = tp / (tp + fn) if tp + fn else 0.0
        f1 = 2 * precision * recall / (precision + recall) if precision + recall else 0.0
        entry = {
            "iou": threshold,
            "tp": tp,
            "fn": fn,
            "unmatchedDetections": fp,
            "precisionAgainstPartialAnnotation": precision,
            "recall": recall,
            "f1AgainstPartialAnnotation": f1,
        }
        if threshold == 0.5:
            cer_sum = 0.0
            exact = 0
            empty = 0
            kept_hits = 0
            confidences = []
            rows = []
            for g, d, score in matched_pairs:
                text = best_text(d, kept) if kept else ""
                if not text:
                    text_raw = best_text(d, raw)
                    empty += 1 if not text_raw.strip() else 0
                    text = text_raw
                truth = normalize(g["text"])
                read = normalize(text)
                cer = levenshtein(truth, read) / max(len(truth), 1)
                cer_sum += cer
                exact += 1 if truth == read else 0
                confidences.append(d.get("confidence", 0.0) or 0.0)
                if any(iou(d["rect"], k["rect"]) >= 0.9 and k["page"] == d["page"] for k in kept):
                    kept_hits += 1
                rows.append(
                    {
                        "id": g["id"],
                        "page": g["page"] + 1,
                        "truth": g["text"],
                        "ocr": text,
                        "cer": cer,
                        "iou": score,
                    }
                )
            entry["recognition"] = {
                "matched": len(matched_pairs),
                "cer": cer_sum / len(matched_pairs) if matched_pairs else None,
                "exactMatch": exact,
                "emptyAfterFiltering": empty,
                "keptByFilter": kept_hits,
                "meanConfidence": sum(confidences) / len(confidences) if confidences else None,
                "rows": rows,
            }
            result["recognition"] = entry["recognition"]
        result[f"detection@{threshold}"] = entry

    os.makedirs(args.out, exist_ok=True)
    with open(os.path.join(args.out, "metrics.json"), "w", encoding="utf-8") as handle:
        json.dump(result, handle, ensure_ascii=False, indent=2)
    print(
        "GT {} | det {} | recall@0.3 {:.3f} @0.5 {:.3f} @0.75 {:.3f} | CER {:.3f}".format(
            result["groundTruthBubbles"],
            result["detections"],
            result["detection@0.3"]["recall"],
            result["detection@0.5"]["recall"],
            result["detection@0.75"]["recall"],
            result["recognition"]["cer"] if result["recognition"]["cer"] is not None else -1,
        )
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
