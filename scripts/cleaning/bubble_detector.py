"""Classify the local background of a text region (light/dark/colored/textured)."""
import numpy as np

def analyze(arr, box):
    x, y, w, h = box
    H, W = arr.shape[:2]
    x0, y0, x1, y1 = max(0, x), max(0, y), min(W, x + w), min(H, y + h)
    if x1 - x0 < 4 or y1 - y0 < 4:
        return {"kind": "invalid", "bg": (255, 255, 255), "luma": 255, "std": 99}
    crop = arr[y0:y1, x0:x1].astype(np.float32)
    ring = np.concatenate([crop[0], crop[-1], crop[:, 0], crop[:, -1]])
    bg = np.median(ring, axis=0)
    luma = float(0.299 * bg[0] + 0.587 * bg[1] + 0.114 * bg[2])
    std = float(ring.std())
    # colour spread across R,G,B channels of the ring
    spread = float(np.mean(np.abs(ring - bg).sum(axis=1)))
    if std > 62 or spread > 130:
        kind = "textured"
    elif luma < 90:
        kind = "dark"
    elif luma > 180:
        kind = "light"
    else:
        kind = "colored"
    return {"kind": kind, "bg": tuple(int(v) for v in bg), "luma": luma, "std": std}
