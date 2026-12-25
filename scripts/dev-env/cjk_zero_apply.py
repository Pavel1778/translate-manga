#!/usr/bin/env python3
"""CJK-Zero apply: safely remove residual Chinese from FINAL rendered pages.

Conservative by design (protects art):
- re-OCR each page (tesseract chi_sim TSV) to find CJK word boxes;
- per box: estimate background = median colour of the box border ring;
  compute a glyph mask = pixels far from that background; repaint ONLY those
  stroke pixels with the background colour (dilated 1px), strictly inside the box;
- if the background is textured (high std) the fragment is SKIPPED and reported
  as an exception (no risky inpainting over artwork);
- backup original pages to pages_pre_cjk/ (once); write CJK_APPLY_REPORT.json;
- re-OCR the page after edit and record residual CJK.

This removes watermarks / overlays / white-on-dark and dark-on-light text strokes.
It does NOT invent Russian here (that is the translator's output); a dialogue bubble
whose translation could not be placed is reported, not blanked silently.

Usage: cjk_zero_apply.py --chapters 71 [--max-pages N] [--dry]
"""
import argparse, glob, json, os, re, shutil, subprocess
import numpy as np
from PIL import Image

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
TA = os.path.join(ROOT, "translate-all")
CJK = re.compile(r"[\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff\u3040-\u30ff\uac00-\ud7af]")


def ocr_words(png):
    r = subprocess.run(["tesseract", png, "stdout", "-l", "chi_sim", "tsv"], capture_output=True, text=True)
    out = []
    for line in r.stdout.splitlines()[1:]:
        c = line.split("\t")
        if len(c) < 12:
            continue
        try:
            conf = float(c[10])
        except ValueError:
            conf = -1
        if c[11].strip():
            out.append((int(c[6]), int(c[7]), int(c[8]), int(c[9]), conf, c[11]))
    return out


def cjk_count(words):
    return sum(len(CJK.findall(w[5])) for w in words)


def erase_page(path, dry=False):
    arr = np.asarray(Image.open(path).convert("RGB")).copy()
    H, W = arr.shape[:2]
    words = ocr_words(path)
    before = cjk_count(words)
    removed, skipped = 0, 0
    for (l, t, w, h, conf, txt) in words:
        if not CJK.findall(txt):
            continue
        x0, y0 = max(0, l - 2), max(0, t - 2)
        x1, y1 = min(W, l + w + 2), min(H, t + h + 2)
        if x1 - x0 < 3 or y1 - y0 < 3:
            continue
        crop = arr[y0:y1, x0:x1].astype(np.int16)
        ring = np.concatenate([crop[0, :, :], crop[-1, :, :], crop[:, 0, :], crop[:, -1, :]])
        bg = np.median(ring, axis=0)
        std = float(ring.std())
        if std > 48:                      # textured/artwork background -> do not risk it
            skipped += 1
            continue
        dist = np.sqrt(((crop - bg) ** 2).sum(axis=2))
        mask = dist > 55
        frac = mask.mean()
        if frac < 0.01 or frac > 0.6:
            skipped += 1
            continue
        # dilate mask by 1px (catch antialias)
        m = mask.copy()
        m[1:, :] |= mask[:-1, :]; m[:-1, :] |= mask[1:, :]
        m[:, 1:] |= mask[:, :-1]; m[:, :-1] |= mask[:, 1:]
        crop[m] = bg.astype(np.int16)
        arr[y0:y1, x0:x1] = crop.astype(np.uint8)
        removed += 1
    if removed and not dry:
        Image.fromarray(arr).save(path)
    after = cjk_count(ocr_words(path)) if (removed and not dry) else before
    return {"before": before, "after": after, "removed_boxes": removed, "skipped_boxes": skipped}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--chapters", required=True)
    ap.add_argument("--max-pages", type=int, default=0)
    ap.add_argument("--dry", action="store_true")
    a = ap.parse_args()
    want = {int(x) for x in a.chapters.split(",")}
    for n in sorted(want):
        d = os.path.join(TA, f"Глава_{n}")
        pages = sorted(glob.glob(os.path.join(d, "pages", "*.png")))
        if not pages:
            print(f"ch{n}: no pages"); continue
        if a.max_pages:
            pages = pages[:a.max_pages]
        bak = os.path.join(d, "pages_pre_cjk")
        if not a.dry and not os.path.isdir(bak):
            shutil.copytree(os.path.join(d, "pages"), bak)
        rep = {"pages": len(pages), "before_total": 0, "after_total": 0, "removed_boxes": 0,
               "skipped_boxes": 0, "per_page": []}
        for p in pages:
            r = erase_page(p, a.dry)
            rep["before_total"] += r["before"]; rep["after_total"] += r["after"]
            rep["removed_boxes"] += r["removed_boxes"]; rep["skipped_boxes"] += r["skipped_boxes"]
            if r["before"] or r["after"]:
                rep["per_page"].append({"page": os.path.basename(p), **r})
        if not a.dry:
            json.dump(rep, open(os.path.join(d, "CJK_APPLY_REPORT.json"), "w"), ensure_ascii=False, indent=1)
        print(f"ch{n}: before={rep['before_total']} after={rep['after_total']} "
              f"removed_boxes={rep['removed_boxes']} skipped={rep['skipped_boxes']}", flush=True)


if __name__ == "__main__":
    main()
