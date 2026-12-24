"""Per-page visual QA: keep the evidence and prove nothing changed outside allowed boxes.

For every page the pipeline can keep:
  original.png   source page
  final.png      page after cleaning + Russian text
  overlay.png    detected regions coloured by decision (restored / needs_review / rejected)
  mask.png       union of the glyph masks that were actually erased
  change.png     pixel diff, magenta where the change is *outside* the allowed regions
  page.json      counts, rejected list, minimal text contrast, verdict

A page is `clean` only when every changed pixel lies inside a region the engine was
allowed to touch. Anything else is reported as an unexplained change instead of being
silent.
"""
import json
import os

import cv2
import numpy as np
from PIL import Image, ImageDraw

COLORS = {
    "restored": (0, 190, 0),
    "needs_review": (255, 170, 0),
    "rejected": (220, 0, 0),
}
SUCCESS_STATUSES = ("restored",)


def _allowed(shape, boxes, pad=3):
    allowed = np.zeros(shape[:2], bool)
    height, width = shape[:2]
    for x, y, w, h in boxes:
        x0, y0 = max(0, x - pad), max(0, y - pad)
        x1, y1 = min(width, x + w + pad), min(height, y + h + pad)
        allowed[y0:y1, x0:x1] = True
    return allowed


def analyze(page_no, original_path, final_path, decisions, masks, out_dir, threshold=12):
    """Write the artifacts for one page and return its report."""
    os.makedirs(out_dir, exist_ok=True)
    original = np.asarray(Image.open(original_path).convert("RGB"))
    final = np.asarray(Image.open(final_path).convert("RGB"))
    if original.shape != final.shape:
        raise ValueError(f"page {page_no}: size changed {original.shape} -> {final.shape}")

    diff = np.abs(final.astype(np.int16) - original.astype(np.int16)).max(axis=2) > threshold
    allowed = _allowed(original.shape, [d["box"] for d in decisions if d.get("status") in SUCCESS_STATUSES])
    outside = diff & ~allowed

    Image.fromarray(original).save(os.path.join(out_dir, "original.png"))
    Image.fromarray(final).save(os.path.join(out_dir, "final.png"))

    overlay = Image.fromarray(final.copy())
    pen = ImageDraw.Draw(overlay)
    for d in decisions:
        x, y, w, h = d["box"]
        pen.rectangle([x, y, x + w, y + h], outline=COLORS.get(d.get("status"), (128, 128, 128)), width=2)
    overlay.save(os.path.join(out_dir, "overlay.png"))

    mask_img = np.zeros(original.shape[:2], np.uint8)
    for box, seg in masks:
        x, y, w, h = box
        m = seg if seg.shape == (h, w) else cv2.resize(seg.astype(np.uint8), (w, h), interpolation=cv2.INTER_NEAREST)
        mask_img[y:y + h, x:x + w] = np.maximum(mask_img[y:y + h, x:x + w], (m > 0).astype(np.uint8) * 255)
    Image.fromarray(mask_img).save(os.path.join(out_dir, "mask.png"))

    change = np.repeat((diff * 90).astype(np.uint8)[:, :, None], 3, axis=2)
    change[outside] = (255, 0, 255)
    Image.fromarray(change).save(os.path.join(out_dir, "change.png"))

    ratios = [d["contrast"]["ratio"] for d in decisions if isinstance(d.get("contrast"), dict)]
    outside_px = int(outside.sum())
    report = {
        "page": page_no,
        "regions": len(decisions),
        "restored": sum(1 for d in decisions if d.get("status") == "restored"),
        "needs_review": sum(1 for d in decisions if d.get("status") == "needs_review"),
        "rejected": sum(1 for d in decisions if d.get("status") == "rejected"),
        "changed_pixels": int(diff.sum()),
        "changed_outside_allowed": outside_px,
        "contrast_min": round(min(ratios), 2) if ratios else None,
        "text_below_aa": sum(1 for d in decisions
                             if isinstance(d.get("contrast"), dict) and d["contrast"]["ratio"] < 4.5),
        "rejected_regions": [{"id": d.get("id"), "box": d["box"], "reason": d.get("reason")}
                             for d in decisions if d.get("status") == "rejected"],
        "verdict": "clean" if outside_px == 0 else "unexplained_changes",
    }
    with open(os.path.join(out_dir, "page.json"), "w", encoding="utf-8") as fh:
        json.dump(report, fh, ensure_ascii=False, indent=1)
    return report


def summarize(chapter, reports):
    totals = {
        "chapter": chapter,
        "pages": len(reports),
        "regions": sum(r["regions"] for r in reports),
        "restored": sum(r["restored"] for r in reports),
        "needs_review": sum(r["needs_review"] for r in reports),
        "rejected": sum(r["rejected"] for r in reports),
        "changed_outside_allowed": sum(r["changed_outside_allowed"] for r in reports),
        "pages_with_unexplained_changes": [r["page"] for r in reports if r["verdict"] != "clean"],
        "text_below_aa": sum(r["text_below_aa"] for r in reports),
        "contrast_min": min([r["contrast_min"] for r in reports if r["contrast_min"] is not None], default=None),
    }
    totals["verdict"] = "clean" if not totals["pages_with_unexplained_changes"] else "unexplained_changes"
    return totals
