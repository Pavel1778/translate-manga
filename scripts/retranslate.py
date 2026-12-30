#!/usr/bin/env python3
"""Re-translate manga pages: RapidOCR (zh) -> translate -> erase -> typeset RU.

    python tools/retranslate.py page.webp out.jpg [--debug]
    python tools/retranslate.py --chapter <src_dir> <out_dir>
"""
import json
import os
import re
import sys
import urllib.parse
import urllib.request

import numpy as np
from PIL import Image, ImageDraw, ImageFont
from rapidocr_onnxruntime import RapidOCR

FONTS = ["/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
         "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"]
SCALE = 2
MAX_FONT = 26
CJK = re.compile(r"[\u4e00-\u9fff]")
WATERMARK = re.compile(r"(baozimh|包子|漫畫|漫书|漫畫|acola|ACloud|com$|\.com|http)", re.I)

_ocr = None


def ocr_boxes(path):
    """Return [(x0, y0, x1, y1, text)] in original coordinates."""
    global _ocr
    if _ocr is None:
        _ocr = RapidOCR()
    img = Image.open(path).convert("RGB")
    big = img.resize((img.width * SCALE, img.height * SCALE), Image.LANCZOS)
    res, _ = _ocr(np.array(big))
    out = []
    for box, text, score in (res or []):
        text = (text or "").strip()
        if not text or not CJK.search(text) or WATERMARK.search(text):
            continue
        xs = [p[0] / SCALE for p in box]
        ys = [p[1] / SCALE for p in box]
        out.append((min(xs), min(ys), max(xs), max(ys), text))
    return out


def group_lines(boxes):
    """Merge OCR boxes that belong to one speech bubble / paragraph."""
    items = sorted(boxes, key=lambda b: (b[1], b[0]))
    groups = []
    for b in items:
        x0, y0, x1, y1, text = b
        placed = False
        for g in groups:
            gx0, gy0, gx1, gy1, gtexts = g
            overlap = min(gx1, x1) - max(gx0, x0)
            minw = min(gx1 - gx0, x1 - x0)
            gap = y0 - gy1
            if overlap > 0.5 * minw and -5 <= gap <= 18:
                g[0] = min(gx0, x0); g[1] = min(gy0, y0)
                g[2] = max(gx1, x1); g[3] = max(gy1, y1)
                gtexts.append(text)
                placed = True
                break
        if not placed:
            groups.append([x0, y0, x1, y1, [text]])
    return [(g[0], g[1], g[2], g[3], "".join(g[4])) for g in groups]


def translate(text, sl="zh-CN", tl="ru"):
    q = urllib.parse.urlencode({"client": "gtx", "sl": sl, "tl": tl, "dt": "t", "q": text})
    req = urllib.request.Request("https://translate.googleapis.com/translate_a/single?" + q,
                                 headers={"User-Agent": "Mozilla/5.0"})
    with urllib.request.urlopen(req, timeout=30) as resp:
        data = json.load(resp)
    return "".join(p[0] for p in data[0] if p[0])


def fit(draw, text, box, font_path):
    x0, y0, x1, y1 = box
    max_w, max_h = max(10, x1 - x0), max(10, y1 - y0)
    for size in range(max(9, min(int(max_h * 0.85), MAX_FONT)), 7, -1):
        font = ImageFont.truetype(font_path, size)
        rows, cur = [], ""
        for word in text.split():
            probe = (cur + " " + word).strip()
            if draw.textlength(probe, font=font) <= max_w:
                cur = probe
            else:
                if cur:
                    rows.append(cur)
                cur = word
        if cur:
            rows.append(cur)
        lh = size * 1.12
        if rows and len(rows) * lh <= max_h and all(draw.textlength(r, font=font) <= max_w for r in rows):
            return font, rows, lh
    return ImageFont.truetype(font_path, 9), [text], 10


def draw_text(draw, text, box, font_path):
    font, rows, lh = fit(draw, text, box, font_path)
    total = len(rows) * lh
    y = box[1] + max(0, ((box[3] - box[1]) - total) / 2)
    for row in rows:
        tw = draw.textlength(row, font=font)
        draw.text((box[0] + ((box[2] - box[0]) - tw) / 2, y), row, font=font, fill=(10, 10, 10))
        y += lh


def erase_text(pil, box):
    """Whiten dark glyph pixels inside box: removes Chinese, keeps artwork colours."""
    arr = np.array(pil)
    x0, y0, x1, y1 = [int(v) for v in box]
    region = arr[y0:y1 + 1, x0:x1 + 1]
    if region.size == 0:
        return pil
    gray = (0.299 * region[:, :, 0] + 0.587 * region[:, :, 1] + 0.114 * region[:, :, 2])
    region[gray < 225] = (252, 252, 252)
    return Image.fromarray(arr)


def process_page(src, dst, debug=False):
    pil = Image.open(src).convert("RGB")
    font_path = next((f for f in FONTS if os.path.exists(f)), None)
    if not font_path:
        raise SystemExit("no Cyrillic font")

    groups = group_lines(ocr_boxes(src))
    done = 0
    for x0, y0, x1, y1, zh in groups:
        try:
            ru = translate(zh).strip()
        except Exception:
            continue
        if not ru:
            continue
        pad = 3
        erase_box = (max(0, x0 - pad), max(0, y0 - pad),
                     min(pil.width - 1, x1 + pad), min(pil.height - 1, y1 + pad))
        pil = erase_text(pil, erase_box)
        draw = ImageDraw.Draw(pil)
        draw_text(draw, ru, (x0, y0, x1, y1), font_path)
        done += 1
        if debug:
            print(f"   {zh[:22]!r} -> {ru[:44]!r}")

    pil.save(dst, quality=92)
    if debug:
        print(f"{os.path.basename(src)}: groups={len(groups)} translated={done}")
    return done


def run_chapter(src_dir, out_dir, debug=False):
    os.makedirs(out_dir, exist_ok=True)
    pages = sorted(f for f in os.listdir(src_dir) if f.lower().endswith((".webp", ".jpg", ".png")))
    total = 0
    for i, name in enumerate(pages, 1):
        dst = os.path.join(out_dir, os.path.splitext(name)[0] + ".jpg")
        try:
            total += process_page(os.path.join(src_dir, name), dst)
        except Exception as exc:
            print(f"  {name}: ERROR {exc}")
        if i % 10 == 0:
            print(f"  {i}/{len(pages)} pages, lines translated={total}", flush=True)
    print(f"done: {len(pages)} pages, {total} lines -> {out_dir}")


if __name__ == "__main__":
    if sys.argv[1] == "--chapter":
        run_chapter(sys.argv[2], sys.argv[3], debug="--debug" in sys.argv)
    else:
        print("translated lines:", process_page(sys.argv[1], sys.argv[2], debug="--debug" in sys.argv))
