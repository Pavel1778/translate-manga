"""Pick a readable colour for the Russian text from the surface that is really under it.

The previous code chose the colour from the *original* background kind. That kind is
often "dark" because the Chinese ink fills the box, so after restoration (light bubble)
the pipeline drew white text on white. Here the colour is measured on the
post-restoration pixels, with a stroke fallback when the contrast is only marginal.
"""
import numpy as np

DARK_TEXT = (16, 16, 16)
LIGHT_TEXT = (255, 255, 255)
MIN_RATIO = 4.5  # WCAG AA for normal text


def _linear(channel):
    c = channel / 255.0
    return c / 12.92 if c <= 0.03928 else ((c + 0.055) / 1.055) ** 2.4


def luma(rgb):
    r, g, b = (float(v) for v in rgb[:3])
    return 0.2126 * _linear(r) + 0.7152 * _linear(g) + 0.0722 * _linear(b)


def contrast_ratio(a, b):
    la, lb = luma(a), luma(b)
    hi, lo = max(la, lb), min(la, lb)
    return (hi + 0.05) / (lo + 0.05)


def background(arr, box):
    """Median colour inside the box (text already erased) — the surface text lands on."""
    x, y, w, h = box
    height, width = arr.shape[:2]
    x0, y0, x1, y1 = max(0, x), max(0, y), min(width, x + w), min(height, y + h)
    if x1 - x0 < 4 or y1 - y0 < 4:
        return np.array([255.0, 255.0, 255.0])
    return np.median(arr[y0:y1, x0:x1].reshape(-1, 3), axis=0)


def choose(arr, box):
    """Colour plan for a region: fill colour, WCAG ratio and whether a stroke is required."""
    bg = background(arr, box)
    gray = (0.299 * arr[:, :, 0] + 0.587 * arr[:, :, 1] + 0.114 * arr[:, :, 2])
    x, y, w, h = box
    height, width = arr.shape[:2]
    x0, y0, x1, y1 = max(0, x), max(0, y), min(width, x + w), min(height, y + h)
    spread = float(gray[y0:y1, x0:x1].std()) if x1 > x0 and y1 > y0 else 0.0
    if contrast_ratio(DARK_TEXT, bg) >= contrast_ratio(LIGHT_TEXT, bg):
        color, opposite = DARK_TEXT, LIGHT_TEXT
    else:
        color, opposite = LIGHT_TEXT, DARK_TEXT
    ratio = contrast_ratio(color, bg)
    # a uniform bubble only needs the fill colour; a mixed surface keeps dark and light
    # patches under the text, so an outline is what keeps it readable there
    stroke = ratio < MIN_RATIO or spread > 40
    return {
        "bg": tuple(int(v) for v in bg),
        "color": color,
        "ratio": round(float(ratio), 2),
        "spread": round(spread, 1),
        "stroke": stroke,
        "stroke_color": opposite,
        "stroke_width": 2 if stroke else 0,
    }
