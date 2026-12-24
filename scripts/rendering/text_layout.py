"""Russian text layout: fit text into a region with wrap, min readable size, vertical support."""
from PIL import ImageDraw, ImageFont

FONT = None

def set_font(path):
    global FONT
    FONT = path

def wrap(text, font, maxw):
    """Greedy word wrap; a word wider than the line is split so nothing leaves the box."""
    words, lines, cur = text.split(), [], ""
    for w in words:
        if font.getlength(w) > maxw:
            if cur:
                lines.append(cur); cur = ""
            piece = ""
            for ch in w:
                if font.getlength(piece + ch) <= maxw or not piece:
                    piece += ch
                else:
                    lines.append(piece); piece = ch
            cur = piece
            continue
        t = (cur + " " + w).strip()
        if font.getlength(t) <= maxw or not cur:
            cur = t
        else:
            lines.append(cur); cur = w
    if cur:
        lines.append(cur)
    return lines

def draw(img, box, text, color, min_size=9, stroke_width=0, stroke_fill=None):
    """Draw into the box; return {"ok", "size", "lines"}. ok=False means it cannot fit."""
    x, y, w, h = box
    if w < 8 or h < 8 or FONT is None or not text.strip():
        return {"ok": False, "size": 0, "lines": 0}
    ink = {"fill": color, "stroke_width": stroke_width, "stroke_fill": stroke_fill or color}
    vertical = h >= 2 * w and len(text.replace(" ", "")) <= 6
    if vertical:
        size = max(min_size, min(w - 4, h // max(1, len(text))))
        f = ImageFont.truetype(FONT, size)
        asc, desc = f.getmetrics(); lh = asc + desc
        if lh * len(text) > h or any(f.getlength(ch) > w for ch in text):
            return {"ok": False, "size": size, "lines": len(text)}
        d = ImageDraw.Draw(img)
        yy = y + max(0, (h - lh * len(text)) // 2)
        for ch in text:
            d.text((x + (w - f.getlength(ch)) / 2, yy), ch, font=f, **ink)
            yy += lh
        return {"ok": True, "size": size, "lines": len(text)}
    # shrink until the layout fits; a bounded loop must not fall through to drawing
    size = int(min(h * 0.8, w * 0.9))
    while size >= min_size:
        f = ImageFont.truetype(FONT, size)
        ls = wrap(text, f, max(24, w - 6))
        asc, desc = f.getmetrics()
        if (asc + desc) * len(ls) <= h - 4 and all(f.getlength(ln) <= w for ln in ls):
            break
        size -= 1
    else:
        return {"ok": False, "size": min_size, "lines": 0}
    f = ImageFont.truetype(FONT, size)
    ls = wrap(text, f, max(24, w - 6))
    asc, desc = f.getmetrics(); lh = asc + desc
    yy = y + (h - lh * len(ls)) // 2
    d = ImageDraw.Draw(img)
    for ln in ls:
        d.text((x + (w - f.getlength(ln)) / 2, yy), ln, font=f, **ink)
        yy += lh
    return {"ok": True, "size": size, "lines": len(ls)}
