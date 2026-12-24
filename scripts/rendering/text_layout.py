"""Russian text layout: fit text into a region with wrap, min readable size, vertical support."""
from PIL import ImageDraw, ImageFont

FONT = None

def set_font(path):
    global FONT
    FONT = path

def wrap(text, font, maxw):
    words, lines, cur = text.split(), [], ""
    for w in words:
        t = (cur + " " + w).strip()
        if font.getlength(t) <= maxw or not cur:
            cur = t
        else:
            lines.append(cur); cur = w
    if cur:
        lines.append(cur)
    return lines

def draw(img, box, text, color, min_size=9):
    """Return True if drawn readably; False if it cannot fit (caller marks needs_review)."""
    x, y, w, h = box
    if w < 8 or h < 8 or FONT is None:
        return False
    vertical = h >= 2 * w and len(text.replace(" ", "")) <= 6
    if vertical:
        # draw chars stacked vertically, centered
        size = max(min_size, min(w - 4, h // max(1, len(text))))
        f = ImageFont.truetype(FONT, size)
        asc, desc = f.getmetrics(); lh = asc + desc
        d = ImageDraw.Draw(img)
        yy = y + max(0, (h - lh * len(text)) // 2)
        for ch in text:
            d.text((x + (w - f.getlength(ch)) / 2, yy), ch, font=f, fill=color)
            yy += lh
        return True
    size = int(min(h * 0.8, w * 0.9))
    for _ in range(60):
        if size < min_size:
            return False
        f = ImageFont.truetype(FONT, size)
        ls = wrap(text, f, max(24, w - 6))
        asc, desc = f.getmetrics()
        if (asc + desc) * len(ls) <= h - 4:
            break
        size -= 1
    if size < min_size:
        return False
    f = ImageFont.truetype(FONT, size)
    ls = wrap(text, f, max(24, w - 6))
    asc, desc = f.getmetrics(); lh = asc + desc
    yy = y + (h - lh * len(ls)) // 2
    d = ImageDraw.Draw(img)
    for ln in ls:
        d.text((x + (w - f.getlength(ln)) / 2, yy), ln, font=f, fill=color)
        yy += lh
    return True
