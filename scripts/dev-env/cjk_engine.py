#!/usr/bin/env python3
"""Engine-level CJK-Zero for DARK bubbles (white-on-dark), tesseract-free.

Tesseract cannot read white-on-dark glyphs, so the OCR-based erase misses them. This
uses the pipeline's own bubble boxes (ocr.json) + translations.json:
  for each translated bubble whose page region is DARK and fully on the page:
    1. estimate bubble background = median of the box border ring;
    2. glyph mask = pixels much LIGHTER than the background (white Chinese strokes);
    3. repaint those stroke pixels (dilated 1px) with the background colour (erase CJK);
    4. draw the Russian translation in a contrasting colour (white) fitted to the box,
       using the bundled Balsamiq Sans (full Cyrillic).
Backup: pages_pre_engine/. Report: CJK_ENGINE_REPORT.json. Cross-page or textured boxes
are reported as skipped (not risked).

Run with /usr/bin/python3 (has PIL).  Usage: cjk_engine.py --chapters 71 [--dry]
"""
import argparse, glob, json, os, re, shutil
import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
TA = os.path.join(ROOT, "translate-all")
FONT = os.path.join(ROOT, "src-tauri", "assets", "fonts", "BalsamiqSans-Regular.ttf")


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


def fit_text(draw, text, box_w, box_h, color):
    size = max(10, int(min(box_h * 0.6, box_w * 0.9)))
    for _ in range(40):
        font = ImageFont.truetype(FONT, size)
        lines = wrap(text, font, box_w - 8)
        asc, desc = font.getmetrics()
        lh = asc + desc
        if lh * len(lines) <= box_h - 6 and size >= 10:
            break
        size -= 1
    font = ImageFont.truetype(FONT, max(10, size))
    lines = wrap(text, font, box_w - 8)
    asc, desc = font.getmetrics(); lh = asc + desc
    total = lh * len(lines)
    y = (box_h - total) // 2
    for ln in lines:
        w = font.getlength(ln)
        draw.text(((box_w - w) / 2, y), ln, font=font, fill=color)
        y += lh


def process_chapter(n, dry=False):
    d = os.path.join(TA, f"Глава_{n}")
    rep = json.load(open(os.path.join(d, "report.json")))
    pages_info = rep["import"]["pagesInfo"]
    bubbles = json.load(open(os.path.join(d, "ocr.json"))).get("bubbles", [])
    tr = json.load(open(os.path.join(d, "translations.json")))
    pages_dir = os.path.join(d, "pages")
    bak = os.path.join(d, "pages_pre_engine")
    if not dry and not os.path.isdir(bak):
        shutil.copytree(pages_dir, bak)
    report = {"processed": [], "skipped": []}
    cache = {}
    for b in bubbles:
        bid = b.get("id"); text = tr.get(bid, "")
        if not text.strip():
            continue
        pg = b.get("page", 1)  # 1-based page number in ocr.json
        idx = pg - 1
        if idx < 0 or idx >= len(pages_info):
            report["skipped"].append({"id": bid, "reason": "page out of range"}); continue
        pi = pages_info[idx]
        f = os.path.join(pages_dir, f"{pg:03d}.png")
        if not os.path.isfile(f):
            report["skipped"].append({"id": bid, "reason": "no page file"}); continue
        img = cache.get(f)
        if img is None:
            img = Image.open(f).convert("RGB"); cache[f] = img
        W, H = img.size
        bx, by = int(b["x"]), int(b["y"] - pi["y"]); bw, bh = int(b["w"]), int(b["h"])
        # only fully-on-page boxes (cross-page handled separately / skipped)
        if by < 0 or by + bh > H or bx < 0 or bx + bw > W:
            report["skipped"].append({"id": bid, "reason": "cross-page/edge"}); continue
        arr = np.asarray(img).copy()
        crop = arr[by:by+bh, bx:bx+bw].astype(np.int16)
        ring = np.concatenate([crop[0, :, :], crop[-1, :, :], crop[:, 0, :], crop[:, -1, :]])
        bg = np.median(ring, axis=0)
        luma = 0.299*bg[0] + 0.587*bg[1] + 0.114*bg[2]
        std = float(ring.std())
        if luma > 90:                    # light bubble: pipeline already handled it
            continue
        if std > 40:                     # textured/art background: never risk painting over art
            report["skipped"].append({"id": bid, "reason": f"textured std={std:.0f}"}); continue
        # white-on-dark glyphs: much lighter than bg
        cl = crop.mean(axis=2)
        bl = 0.299*bg[0] + 0.587*bg[1] + 0.114*bg[2]
        mask = cl > bl + 60
        if mask.mean() < 0.008 or mask.mean() > 0.30:
            report["skipped"].append({"id": bid, "reason": "mask-fraction"}); continue
        m = mask.copy()
        m[1:, :] |= mask[:-1, :]; m[:-1, :] |= mask[1:, :]; m[:, 1:] |= mask[:, :-1]; m[:, :-1] |= mask[:, 1:]
        crop[m] = bg.astype(np.int16)
        if not dry:
            cimg = Image.fromarray(crop.astype(np.uint8))
            draw = ImageDraw.Draw(cimg)
            fit_text(draw, text, bw, bh, (255, 255, 255))   # drawn in crop-local coords
            arr[by:by+bh, bx:bx+bw] = np.asarray(cimg)
            img = Image.fromarray(arr); cache[f] = img
        report["processed"].append({"id": bid, "page": pg, "box": [bx, by, bw, bh],
                                     "bg_luma": round(float(luma), 1), "std": round(std, 1)})
    if not dry:
        for f, img in cache.items():
            img.save(f)
        json.dump(report, open(os.path.join(d, "CJK_ENGINE_REPORT.json"), "w"), ensure_ascii=False, indent=1)
    print(f"ch{n}: processed={len(report['processed'])} skipped={len(report['skipped'])}", flush=True)


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--chapters", required=True)
    ap.add_argument("--dry", action="store_true")
    a = ap.parse_args()
    for n in sorted({int(x) for x in a.chapters.split(",")}):
        process_chapter(n, a.dry)
