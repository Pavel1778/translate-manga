"""Glyph/stroke segmentation inside a region. Returns a pixel mask + safety verdict.

Text strokes are thin, compact components that do NOT touch the box border and are not
huge blobs (that would be drawing/outline). Components touching the border or oversized are
dropped (protected), which keeps bubble outlines and art safe.
"""
import cv2
import numpy as np

def _raw_mask(arr, box, bg_luma, thr=55, pad=4):
    """Padded crop, threshold mask and the coordinate frames shared by mask and audit."""
    x, y, w, h = box
    H, W = arr.shape[:2]
    x0, y0, x1, y1 = max(0, x), max(0, y), min(W, x + w), min(H, y + h)
    px0, py0 = max(0, x0 - pad), max(0, y0 - pad)
    px1, py1 = min(W, x1 + pad), min(H, y1 + pad)
    crop = arr[py0:py1, px0:px1].astype(np.int16)
    raw = (np.abs(crop.mean(axis=2) - bg_luma) > thr).astype(np.uint8)
    return {"crop": crop, "raw": raw, "pad_origin": (px0, py0),
            "bounds": (x0, y0, x1, y1), "box": (x, y, w, h)}


def component_stats(arr, box, bg_luma, thr=55, pad=4):
    """Per-component evidence for the audit: is the ink a clipped glyph or an outline?

    No decision is taken here; the labels are hypotheses for the human round.
    """
    frame = _raw_mask(arr, box, bg_luma, thr, pad)
    raw = frame["raw"]
    x0, y0, x1, y1 = frame["bounds"]
    px0, py0 = frame["pad_origin"]
    if raw.size == 0:
        return []
    count, labels, cc, _ = cv2.connectedComponentsWithStats(raw, 8)
    border = np.zeros_like(raw); border[0, :] = 1; border[-1, :] = 1; border[:, 0] = 1; border[:, -1] = 1
    report = []
    for index in range(1, count):
        left, top, width, height, area = (int(v) for v in cc[index])
        comp = labels == index
        touches = bool((comp & (border == 1)).any())
        inside = comp[y0 - py0:y1 - py0, x0 - px0:x1 - px0]
        inside_fraction = round(float(inside.sum()) / max(1, area), 3)
        box_w, box_h = x1 - x0, y1 - y0
        elongated = (max(width, height) > 0.7 * max(box_w, box_h)
                     and min(width, height) > 2
                     and max(width, height) / max(1, min(width, height)) > 6)
        if area > 0.25 * raw.size or (width > 0.8 * box_w and height > 0.8 * box_h) or elongated:
            label = "outline_or_art"
        elif touches and inside_fraction >= 0.5 and area < 0.02 * raw.size:
            label = "clipped_glyph"
        else:
            label = "unknown"
        report.append({"x": left + px0, "y": top + py0, "w": width, "h": height, "area": area,
                       "touches_border": touches, "inside_fraction": inside_fraction, "label": label})
    return report


def glyph_mask(arr, box, bg_luma, thr=55, pad=4):
    x, y, w, h = box
    H, W = arr.shape[:2]
    x0, y0, x1, y1 = max(0, x), max(0, y), min(W, x + w), min(H, y + h)
    if x1 - x0 < 6 or y1 - y0 < 6:
        return None, {"safe": False, "reason": "tiny box", "components_total": 0,
                      "components_border": 0, "components_oversized": 0, "raw_fraction": 0.0,
                      "kept_area": 0, "inner_fraction": 0.0}
    # extract with padding so glyphs don't touch the working border (border = background)
    frame = _raw_mask(arr, box, bg_luma, thr, pad)
    raw = frame["raw"]
    px0, py0 = frame["pad_origin"]
    stats = {"components_total": 0, "components_border": 0, "components_oversized": 0,
             "raw_fraction": round(float(raw.mean()), 4), "kept_area": 0, "inner_fraction": 0.0}
    if raw.mean() < 0.004:
        return None, {"safe": False, "reason": "no strokes", **stats}
    n, labels, stats_cc, _ = cv2.connectedComponentsWithStats(raw, 8)
    keep = np.zeros_like(raw)
    kept = 0
    border = np.zeros_like(raw); border[0, :] = 1; border[-1, :] = 1; border[:, 0] = 1; border[:, -1] = 1
    for i in range(1, n):
        _, _, _, _, area = stats_cc[i]
        comp = (labels == i)
        stats["components_total"] += 1
        if (comp & (border == 1)).any():      # touches (padded) edge -> outline/art -> protect
            stats["components_border"] += 1
            continue
        if area > 0.25 * raw.size:            # huge blob -> not glyph
            stats["components_oversized"] += 1
            continue
        keep |= comp.astype(np.uint8)
        kept += area
    if kept == 0:
        return None, {"safe": False, "reason": "only border/art components", **stats}
    # crop kept mask back to inner region (drop padding)
    ix0, iy0 = x0 - px0, y0 - py0
    inner = keep[iy0:iy0 + (y1 - y0), ix0:ix0 + (x1 - x0)]
    if inner.size == 0 or inner.mean() < 0.004:
        return None, {"safe": False, "reason": "no inner strokes", **{**stats, "kept_area": int(kept)}}
    inner_fraction = round(float(inner.mean()), 4)
    if inner.mean() > 0.45:
        return None, {"safe": False, "reason": f"mask too large {inner.mean():.2f}",
                      **{**stats, "kept_area": int(kept), "inner_fraction": inner_fraction}}
    return inner, {"safe": True, "mask_fraction": inner_fraction, "components_kept": int(kept),
                   **{**stats, "kept_area": int(kept), "inner_fraction": inner_fraction}}
