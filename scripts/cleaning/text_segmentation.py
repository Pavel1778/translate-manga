"""Glyph/stroke segmentation inside a region. Returns a pixel mask + safety verdict.

Text strokes are thin, compact components that do NOT touch the box border and are not
huge blobs (that would be drawing/outline). Components touching the border or oversized are
dropped (protected), which keeps bubble outlines and art safe.
"""
import cv2
import numpy as np

def glyph_mask(arr, box, bg_luma, thr=55, pad=4):
    x, y, w, h = box
    H, W = arr.shape[:2]
    x0, y0, x1, y1 = max(0, x), max(0, y), min(W, x + w), min(H, y + h)
    if x1 - x0 < 6 or y1 - y0 < 6:
        return None, {"safe": False, "reason": "tiny box"}
    # extract with padding so glyphs don't touch the working border (border = background)
    px0, py0 = max(0, x0 - pad), max(0, y0 - pad)
    px1, py1 = min(W, x1 + pad), min(H, y1 + pad)
    crop = arr[py0:py1, px0:px1].astype(np.int16)
    cl = crop.mean(axis=2)
    raw = (np.abs(cl - bg_luma) > thr).astype(np.uint8)
    if raw.mean() < 0.004:
        return None, {"safe": False, "reason": "no strokes"}
    n, labels, stats, _ = cv2.connectedComponentsWithStats(raw, 8)
    keep = np.zeros_like(raw)
    kept = 0
    border = np.zeros_like(raw); border[0, :] = 1; border[-1, :] = 1; border[:, 0] = 1; border[:, -1] = 1
    for i in range(1, n):
        _, _, _, _, area = stats[i]
        comp = (labels == i)
        if (comp & (border == 1)).any():      # touches (padded) edge -> outline/art -> protect
            continue
        if area > 0.25 * raw.size:            # huge blob -> not glyph
            continue
        keep |= comp.astype(np.uint8)
        kept += area
    if kept == 0:
        return None, {"safe": False, "reason": "only border/art components"}
    # crop kept mask back to inner region (drop padding)
    ix0, iy0 = x0 - px0, y0 - py0
    inner = keep[iy0:iy0 + (y1 - y0), ix0:ix0 + (x1 - x0)]
    if inner.size == 0 or inner.mean() < 0.004:
        return None, {"safe": False, "reason": "no inner strokes"}
    if inner.mean() > 0.45:
        return None, {"safe": False, "reason": f"mask too large {inner.mean():.2f}"}
    return inner, {"safe": True, "mask_fraction": round(float(inner.mean()), 4), "components_kept": int(kept)}
