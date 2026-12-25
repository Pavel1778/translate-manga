"""Restore background under a glyph mask; verify change is confined to the mask.

Method by surface: uniform light/dark/colored -> Telea inpaint (radius 3) which reconstructs
the flat fill; textured -> refuse (rejected). Quality gate: pixels changed OUTSIDE the mask
(in 1px dilated ring) must be ~0, else rejected.
"""
import cv2
import numpy as np

def restore(arr, mask, box, kind, method="telea"):
    if kind == "textured":
        return arr, {"status": "rejected", "reason": "textured background"}
    x, y, w, h = box
    H, W = arr.shape[:2]
    x0, y0, x1, y1 = max(0, x), max(0, y), min(W, x + w), min(H, y + h)
    region = arr[y0:y1, x0:x1].copy()
    m = mask.copy()
    if m.shape != region.shape[:2]:
        return arr, {"status": "rejected", "reason": "mask/shape mismatch"}
    flag = cv2.INPAINT_TELEA if method == "telea" else cv2.INPAINT_NS
    restored = cv2.inpaint(region, (m * 255).astype(np.uint8), 3, flag)
    # change confined to mask (1px dilation)
    dil = cv2.dilate(m, np.ones((3, 3), np.uint8))
    changed = (np.abs(restored.astype(int) - region.astype(int)).sum(axis=2) > 10)
    outside = changed & (dil == 0)
    out_frac = float(outside.mean())
    if out_frac > 0.002:
        return arr, {"status": "rejected", "reason": f"changes outside mask {out_frac:.4f}", "method": method}
    out = arr.copy(); out[y0:y1, x0:x1] = restored
    return out, {"status": "safe", "method": method, "changed": int(changed.sum()), "outside": 0}
