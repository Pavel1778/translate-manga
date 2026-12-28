#!/usr/bin/env python3
"""Visual acceptance sheets for the PP-OCR experiment: original | baseline | proposed.

The reviewer's rule: machine checks cannot see "the translation covers a face" or
"the erasure ate the drawing". This builds zoomed before/after sheets so the human
(or the agent) can actually look, and records per-region numbers next to the images.

Usage:
  PYTHONPATH=/tmp/libs /usr/local/bin/python3 scripts/experiments/visual_acceptance.py --chapter 69
"""
import argparse
import json
import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPTS = os.path.abspath(os.path.join(HERE, ".."))
sys.path.insert(0, SCRIPTS)

import pipeline

ROOT = pipeline.ROOT
WS = pipeline.WS
PAD = 18
ZOOM = 3
TILE_H = 190


def _crop(page, box, pad=PAD):
    x, y, w, h = box
    height, width = page.shape[:2]
    x0, y0 = max(0, x - pad), max(0, y - pad)
    x1, y1 = min(width, x + w + pad), min(height, y + h + pad)
    return page[y0:y1, x0:x1]


def _fit(image, tile_h=TILE_H):
    scale = tile_h / image.height
    return image.resize((max(1, int(image.width * scale)), tile_h), Image.LANCZOS)


def _label(font, text, fill=(235, 235, 235)):
    def draw(pen, x, y):
        pen.text((x, y), text, fill=fill, font=font)
    return draw


def build(chapter, out_dir):
    summary = json.load(open(os.path.join(WS, "exp", "ppocr_boxes", f"chapter-{chapter:03d}", "summary.json")))
    order = json.load(open(os.path.join(WS, "merged", f"chapter-{chapter:03d}", "order.json")))["pages"]
    records = [r for r in summary["records"] if r.get("kind") == "watermark" or r["status"] == "accepted"]
    os.makedirs(out_dir, exist_ok=True)
    try:
        font = ImageFont.truetype(pipeline.FONT, 16)
        small = ImageFont.truetype(pipeline.FONT, 13)
    except OSError:
        font = small = ImageFont.load_default()

    rows, manifest = [], []
    for record in records:
        page_no = record["page"]
        box = record["box"]
        original = np.asarray(Image.open(os.path.join(ROOT, order[page_no - 1]["path"])).convert("RGB"))
        baseline = np.asarray(Image.open(os.path.join(WS, "rendered", f"chapter-{chapter:03d}",
                                                      f"{page_no:03d}.png")).convert("RGB"))
        proposed_path = os.path.join(WS, "exp", "ppocr_boxes", f"chapter-{chapter:03d}",
                                     "pages_proposed", f"{page_no:03d}.png")
        proposed = np.asarray(Image.open(proposed_path).convert("RGB"))

        tiles = [_fit(Image.fromarray(_crop(arr, box))) for arr in (original, baseline, proposed)]
        diff = np.abs(proposed.astype(np.int16) - baseline.astype(np.int16)).max(axis=2)
        x, y, w, h = box
        changed = int((diff[y:y + h, x:x + w] > 12).sum())
        area = max(1, w * h)
        sheet = Image.new("RGB", (sum(t.width for t in tiles) + 40, TILE_H + 46), (26, 26, 26))
        pen = ImageDraw.Draw(sheet)
        offset = 0
        for tile, title in zip(tiles, ("original", "baseline", "proposed")):
            sheet.paste(tile, (offset, 24))
            pen.text((offset + 4, 4), title, fill=(200, 200, 200), font=small)
            offset += tile.width + 8
        pen.text((4, TILE_H + 28),
                 f"p{page_no} {record['text']} | {record['status']}/{record.get('kind')} | "
                 f"changed {changed}px ({100 * changed / area:.1f}% of box)", fill=(180, 220, 180), font=font)
        name = f"p{page_no:03d}-{record['status']}.png"
        sheet.save(os.path.join(out_dir, name))
        rows.append(sheet)
        manifest.append({"page": page_no, "text": record["text"], "status": record["status"],
                         "kind": record.get("kind"), "box": box, "changed_pixels": changed,
                         "changed_share_of_box": round(changed / area, 4), "sheet": name})
        # keep a high-zoom crop of the region itself for the watermark cases
        if record.get("kind") == "watermark":
            zoom = Image.fromarray(_crop(original, box)).resize(
                (max(1, _crop(original, box).shape[1] * 5), max(1, _crop(original, box).shape[0] * 5)), Image.LANCZOS)
            zoom.save(os.path.join(out_dir, f"zoom-original-p{page_no:03d}.png"))
            after = Image.fromarray(_crop(proposed, box)).resize(zoom.size, Image.LANCZOS)
            after.save(os.path.join(out_dir, f"zoom-proposed-p{page_no:03d}.png"))

    if rows:
        width = max(r.width for r in rows)
        sheet = Image.new("RGB", (width, sum(r.height + 6 for r in rows)), (18, 18, 18))
        top = 0
        for row in rows:
            sheet.paste(row, (0, top))
            top += row.height + 6
        sheet.save(os.path.join(out_dir, "contact-sheet.png"))
    with open(os.path.join(out_dir, "manifest.json"), "w", encoding="utf-8") as fh:
        json.dump({"chapter": chapter, "regions": manifest}, fh, ensure_ascii=False, indent=1)
    return manifest


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--chapter", type=int, required=True)
    args = ap.parse_args()
    out = os.path.join(WS, "exp", "ppocr_boxes", f"chapter-{args.chapter:03d}", "visual")
    manifest = build(args.chapter, out)
    print(json.dumps({"regions": len(manifest), "dir": os.path.relpath(out, ROOT),
                      "watermarks": [m for m in manifest if m.get("kind") == "watermark"]},
                     ensure_ascii=False, indent=1))
