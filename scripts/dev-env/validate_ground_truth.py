#!/usr/bin/env python3
"""Validate the manual ground-truth annotations.

Checks structure, bounds, duplicate ids, text-region containment inside its
bubble, unreadable markers and overlapping text regions. Writes
`validation_report.json` and exits 1 if any error is found.

Usage:
  python3 scripts/dev-env/validate_ground_truth.py proba/validation/ground_truth
"""

import glob
import json
import os
import sys

KINDS = {
    "speech",
    "thought",
    "narration",
    "message",
    "sign",
    "sfx",
    "decoration",
    "watermark",
    "unknown",
}
LANGUAGES = {"zh", "ja", "ko", "en", "unknown"}


def inside(inner, outer, tolerance=2):
    x, y, w, h = inner
    ox, oy, ow, oh = outer
    return (
        x >= ox - tolerance
        and y >= oy - tolerance
        and x + w <= ox + ow + tolerance
        and y + h <= oy + oh + tolerance
    )


def iou(a, b):
    x0, y0 = max(a[0], b[0]), max(a[1], b[1])
    x1 = min(a[0] + a[2], b[0] + b[2])
    y1 = min(a[1] + a[3], b[1] + b[3])
    if x1 <= x0 or y1 <= y0:
        return 0.0
    inter = (x1 - x0) * (y1 - y0)
    union = a[2] * a[3] + b[2] * b[3] - inter
    return inter / union if union > 0 else 0.0


def validate_page(path, data):
    errors, warnings = [], []
    name = os.path.basename(path)

    for key in ("page_id", "image", "image_width", "image_height", "reading_direction", "bubbles"):
        if key not in data:
            errors.append(f"{name}: missing {key}")
    if errors:
        return errors, warnings

    width, height = data["image_width"], data["image_height"]
    if data["reading_direction"] not in ("ltr", "rtl"):
        errors.append(f"{name}: reading_direction must be ltr or rtl")
    scope = data.get("annotation_scope", "bubble_and_text")
    if scope not in ("bubble_and_text", "text_only"):
        errors.append(f"{name}: annotation_scope must be bubble_and_text or text_only")
    if scope == "text_only":
        for bubble in data["bubbles"]:
            if bubble.get("bubble_bbox_confirmed") is not False:
                errors.append(
                    f"{name}/{bubble.get('id','?')}: text_only annotations must set "
                    'bubble_bbox_confirmed=false (the bubble contour was not drawn)'
                )

    seen = set()
    for bubble in data["bubbles"]:
        bid = bubble.get("id", "")
        if not bid:
            errors.append(f"{name}: bubble without id")
            continue
        if bid in seen:
            errors.append(f"{name}: duplicate id {bid}")
        seen.add(bid)
        bbox = bubble.get("bbox")
        if not (isinstance(bbox, list) and len(bbox) == 4):
            errors.append(f"{name}/{bid}: bbox must be [x,y,w,h]")
            continue
        if bbox[2] <= 0 or bbox[3] <= 0:
            errors.append(f"{name}/{bid}: bbox has no area")
        if not inside(bbox, [0, 0, width, height], tolerance=0):
            errors.append(f"{name}/{bid}: bbox outside image {width}x{height}")
        if bubble.get("kind") not in KINDS:
            errors.append(f"{name}/{bid}: unknown kind {bubble.get('kind')!r}")

        regions = bubble.get("text_regions", [])
        boxes = []
        for region in regions:
            rid = region.get("id", "")
            if not rid:
                errors.append(f"{name}/{bid}: text region without id")
                continue
            if rid in seen:
                errors.append(f"{name}: duplicate id {rid}")
            seen.add(rid)
            rbox = region.get("bbox")
            if not (isinstance(rbox, list) and len(rbox) == 4):
                errors.append(f"{name}/{rid}: bbox must be [x,y,w,h]")
                continue
            if rbox[2] <= 0 or rbox[3] <= 0:
                errors.append(f"{name}/{rid}: bbox has no area")
            if not inside(rbox, bbox, tolerance=4):
                errors.append(f"{name}/{rid}: text bbox not inside bubble {bid}")
            if not inside(rbox, [0, 0, width, height], tolerance=0):
                errors.append(f"{name}/{rid}: text bbox outside image")
            if region.get("language") not in LANGUAGES:
                errors.append(f"{name}/{rid}: language {region.get('language')!r}")
            has_text = bool((region.get("transcript") or "").strip())
            unreadable = region.get("unreadable") is True
            if not has_text and not unreadable:
                errors.append(f"{name}/{rid}: needs transcript or unreadable=true")
            if has_text and unreadable:
                warnings.append(f"{name}/{rid}: has transcript and unreadable=true")
            boxes.append((rid, rbox))
        for i in range(len(boxes)):
            for j in range(i + 1, len(boxes)):
                score = iou(boxes[i][1], boxes[j][1])
                if score > 0.3:
                    warnings.append(
                        f"{name}: text regions {boxes[i][0]} and {boxes[j][0]} overlap (IoU {score:.2f})"
                    )
    return errors, warnings


def main():
    root = sys.argv[1] if len(sys.argv) > 1 else "proba/validation/ground_truth"
    files = sorted(glob.glob(os.path.join(root, "annotations", "*.json")))
    errors, warnings, pages, bubbles, regions, unreadable = [], [], 0, 0, 0, 0
    for path in files:
        try:
            with open(path, encoding="utf-8") as handle:
                data = json.load(handle)
        except json.JSONDecodeError as error:
            errors.append(f"{os.path.basename(path)}: invalid JSON: {error}")
            continue
        page_errors, page_warnings = validate_page(path, data)
        errors.extend(page_errors)
        warnings.extend(page_warnings)
        pages += 1
        bubbles += len(data.get("bubbles", []))
        for bubble in data.get("bubbles", []):
            for region in bubble.get("text_regions", []):
                regions += 1
                if region.get("unreadable") is True:
                    unreadable += 1

    report = {
        "annotationFiles": len(files),
        "pages": pages,
        "bubbles": bubbles,
        "textRegions": regions,
        "unreadableRegions": unreadable,
        "errors": errors,
        "warnings": warnings,
        "status": (
            "empty" if pages == 0
            else "invalid" if errors
            else "pending" if bubbles == 0
            else "ok"
        ),
    }
    with open(os.path.join(root, "validation_report.json"), "w", encoding="utf-8") as handle:
        json.dump(report, handle, ensure_ascii=False, indent=2)
    print(
        f"pages {pages} | bubbles {bubbles} | regions {regions} | "
        f"errors {len(errors)} | warnings {len(warnings)} | {report['status']}"
    )
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
