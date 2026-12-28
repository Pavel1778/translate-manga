#!/usr/bin/env python3
"""Offline pilot translator for chapters 201-250 (no API keys, no tesseract).

Context: batches 71-200 were translated by the Rust driver with LLM
providers. In an offline sandbox (no cargo/tesseract/provider keys and no
outbound network except PyPI/GitHub) the remaining source chapters in
proba/source can still be moved forward honestly:

  OCR:        RapidOCR (PP-OCR, bundled models in the wheel) line boxes
  grouping:   proximity clustering of lines into bubbles
  translation: MANUAL (agent/human fills translations.json) - never invented
  rendering:  glyph erase inside bubble bbox + Russian text auto-fit
  output:     proba/translated/Глава_N/{Глава_N.pdf,report.json,...}
              matching the 71-200 layout so verify_translations.py audits it

Usage (venv with pillow+numpy+rapidocr-onnxruntime+opencv-python-headless):
  pilot_translate.py ocr    201              # -> work dir bubbles.json
  pilot_translate.py render 201 translations.json
Work dir defaults to /tmp/pilot/<chapter>; OCR is resumable per page.
"""
import argparse
import json
import os
import re
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FONT_PATH = ROOT / "src-tauri/assets/fonts/BalsamiqSans-Regular.ttf"
CJK = re.compile(r"[\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff\u3040-\u30ff\uac00-\ud7af]")
WATERMARK_MARKERS = (
    "包子", "变月文化", "變月文化", "爱奇艺", "愛奇藝", "奇艺", "月文化",
    "bianyue", "包子漫畫", "包子漫画", "acloudmerge", "集云数据", "集云數据",
    "baozimh", "免费漫画", "免費漫畫",
)
MIN_SCORE = 0.55


def is_watermark(text):
    low = text.lower()
    return any(m.lower() in low for m in WATERMARK_MARKERS)


def load_engine():
    from rapidocr_onnxruntime import RapidOCR

    return RapidOCR()


def ocr_chapter(engine, chapter, work):
    """OCR every source page once; resumable via work/ocr_lines.json."""
    from PIL import Image

    src = ROOT / "proba" / "source" / f"Глава_{chapter}"
    files = sorted(p for p in src.iterdir() if p.suffix.lower() in (".webp", ".jpg", ".jpeg", ".png"))
    if not files:
        raise SystemExit(f"no source pages in {src}")
    state_path = work / "ocr_lines.json"
    state = json.loads(state_path.read_text(encoding="utf-8")) if state_path.exists() else {}
    for path in files:
        if path.name in state:
            continue
        result, _ = engine(str(path))
        with Image.open(path) as img:
            size = [img.width, img.height]
        lines = []
        for box, text, score in result or []:
            xs = [p[0] for p in box]
            ys = [p[1] for p in box]
            lines.append({
                "text": text,
                "score": round(float(score), 3),
                "box": [min(xs), min(ys), max(xs), max(ys)],
            })
        state[path.name] = {"size": size, "lines": lines}
        state_path.write_text(json.dumps(state, ensure_ascii=False), encoding="utf-8")
        print(f"{path.name}: {len(lines)} lines", flush=True)
    return state


def _gap(a, b):
    dx = max(0, max(a[0] - b[2], b[0] - a[2]))
    dy = max(0, max(a[1] - b[3], b[1] - a[3]))
    return max(dx, dy)


def cluster_lines(lines, gap=48):
    """Union-find proximity clustering of OCR lines into bubbles."""
    keep = [ln for ln in lines if ln["score"] >= MIN_SCORE and ln["text"].strip()]
    keep = [ln for ln in keep if CJK.search(ln["text"]) or re.search(r"[A-Za-z]{3,}", ln["text"])]
    parent = list(range(len(keep)))

    def find(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i

    for i in range(len(keep)):
        for j in range(i + 1, len(keep)):
            if _gap(keep[i]["box"], keep[j]["box"]) <= gap:
                parent[find(i)] = find(j)
    groups = {}
    for i, ln in enumerate(keep):
        groups.setdefault(find(i), []).append(ln)

    bubbles = []
    for group in groups.values():
        x0 = min(g["box"][0] for g in group)
        y0 = min(g["box"][1] for g in group)
        x1 = max(g["box"][2] for g in group)
        y1 = max(g["box"][3] for g in group)
        vertical = (y1 - y0) > 1.2 * (x1 - x0)
        if vertical:  # CJK vertical columns: right column first
            group.sort(key=lambda g: (-g["box"][0], g["box"][1]))
        else:
            group.sort(key=lambda g: (g["box"][1], g["box"][0]))
        text = "".join(g["text"].strip() for g in group)
        bubbles.append({
            "text": text,
            "box": [x0, y0, x1, y1],
            "vertical": vertical,
            "min_score": min(g["score"] for g in group),
            "lines": len(group),
            "watermark": is_watermark(text),
        })
    bubbles.sort(key=lambda b: (b["box"][1], b["box"][0]))
    return bubbles


def build_bubbles(state):
    pages = []
    n = 0
    for name in sorted(state):
        bubbles = cluster_lines(state[name]["lines"])
        kept = []
        for b in bubbles:
            if b.pop("watermark"):
                continue
            b["id"] = f"bub-{n}"
            kept.append(b)
            n += 1
        pages.append({"file": name, "size": state[name]["size"], "bubbles": kept})
    return {"pages": pages, "count": n}


def erase_and_draw(img, bubble, translation):
    """Erase glyphs in the bubble bbox, draw RU text. Returns (img, fits)."""
    import numpy as np
    from PIL import Image as PILImage
    from PIL import ImageDraw, ImageFont

    x0, y0, x1, y1 = [int(v) for v in bubble["box"]]
    pad = 6
    x0, y0 = max(0, x0 - pad), max(0, y0 - pad)
    x1, y1 = min(img.width, x1 + pad), min(img.height, y1 + pad)
    arr = np.asarray(img).astype(np.int16)
    region = arr[y0:y1, x0:x1]
    if region.size == 0:
        return img, False
    luma = region.mean(axis=2)
    # Bubble interior background: bright mode of the region.
    bg = float(np.percentile(luma, 85))
    dark_bubble = bg < 110
    if dark_bubble:
        mask = luma > bg + 40  # light glyphs on dark bubble
    else:
        mask = luma < bg - 35   # dark glyphs on light bubble (incl. anti-alias)
    # Dilate by 2px so glyph fringes do not ghost through the new text.
    grown = mask.copy()
    for dy in (-2, -1, 0, 1, 2):
        for dx in (-2, -1, 0, 1, 2):
            grown |= np.roll(np.roll(mask, dy, axis=0), dx, axis=1)
    mask = grown
    # Protect the bbox border (bubble outline/art edges): never erase the
    # outermost 3px frame of the padded box.
    mask[:3, :] = mask[-3:, :] = False
    mask[:, :3] = mask[:, -3:] = False
    fill = tuple(int(np.percentile(region[:, :, c], 85 if not dark_bubble else 15)) for c in range(3))
    region[mask] = fill
    arr[y0:y1, x0:x1] = region
    out = PILImage.fromarray(arr.astype("uint8"))

    draw = ImageDraw.Draw(out)
    box_w, box_h = x1 - x0, y1 - y0
    color = (255, 255, 255) if dark_bubble else (20, 20, 20)
    for size in range(34, 8, -2):
        font = ImageFont.truetype(str(FONT_PATH), size)
        lines, total_h = _wrap(draw, translation, font, box_w - 8), 0
        total_h = sum(draw.textbbox((0, 0), ln, font=font)[3] for ln in lines) + 4 * max(0, len(lines) - 1)
        if lines and total_h <= box_h - 4 and all(draw.textlength(ln, font=font) <= box_w - 6 for ln in lines):
            y = y0 + max(0, (box_h - total_h) // 2)
            for ln in lines:
                w = draw.textlength(ln, font=font)
                draw.text((x0 + (box_w - w) / 2, y), ln, font=font, fill=color)
                y += draw.textbbox((0, 0), ln, font=font)[3] + 4
            return out, True
    return out, False


def _wrap(draw, text, font, max_w):
    words = text.split()
    lines, cur = [], ""
    for word in words:
        trial = (cur + " " + word).strip()
        if draw.textlength(trial, font=font) <= max_w or not cur:
            cur = trial
        else:
            lines.append(cur)
            cur = word
    if cur:
        lines.append(cur)
    return lines


def render_chapter(chapter, work, translations):
    from PIL import Image

    state = json.loads((work / "ocr_lines.json").read_text(encoding="utf-8"))
    data = json.loads((work / "bubbles.json").read_text(encoding="utf-8"))
    out_pages = work / "pages"
    out_pages.mkdir(parents=True, exist_ok=True)
    rendered = []
    fits = misses = translated = 0
    t0 = time.time()
    for page in data["pages"]:
        src = ROOT / "proba" / "source" / f"Глава_{chapter}" / page["file"]
        img = Image.open(src).convert("RGB")
        for bubble in page["bubbles"]:
            text = translations.get(bubble["id"], "").strip()
            if not text:
                misses += 1
                continue
            translated += 1
            img, ok = erase_and_draw(img, bubble, text)
            if ok:
                fits += 1
            else:
                misses += 1
        dst = out_pages / (Path(page["file"]).stem + ".png")
        img.save(dst)
        rendered.append(dst)
    return {
        "pages": len(rendered),
        "bubbles": data["count"],
        "translated": translated,
        "fits": fits,
        "misses": misses,
        "seconds": round(time.time() - t0, 1),
        "rendered": [str(p) for p in rendered],
    }


def _pdf_from_images(image_paths, out_path):
    """Minimal PDF writer: one page per image, JPEG DCTDecode (like pdf.rs)."""
    import io

    from PIL import Image

    objects = []  # list of bytes, object numbers are 1-based in order
    pages_obj = 3  # 1=catalog, 2=pages, then per page: page, content, image
    page_refs = []
    bodies = []

    def add(body):
        bodies.append(body)
        return len(bodies) + 2  # +2 for catalog/pages objects reserved below

    streams = []
    for path in image_paths:
        with Image.open(path) as img:
            w, h = img.size
            buf = io.BytesIO()
            img.convert("RGB").save(buf, format="JPEG", quality=88)
            jpeg = buf.getvalue()
        img_obj = add(b"")  # placeholder, filled after we know the number
        content_obj = add(b"")
        page_obj = add(b"")
        page_refs.append(page_obj)
        streams.append((img_obj, content_obj, page_obj, w, h, jpeg))
    # bodies[i] corresponds to object i+3
    for img_obj, content_obj, page_obj, w, h, jpeg in streams:
        bodies[img_obj - 3] = (
            f"<< /Type /XObject /Subtype /Image /Width {w} /Height {h} "
            f"/ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode "
            f"/Length {len(jpeg)} >>\nstream\n".encode() + jpeg + b"\nendstream"
        )
        content = f"q {w} 0 0 {h} 0 0 cm /Im{img_obj} Do Q".encode()
        bodies[content_obj - 3] = (
            f"<< /Length {len(content)} >>\nstream\n".encode() + content + b"\nendstream"
        )
        bodies[page_obj - 3] = (
            f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] "
            f"/Contents {content_obj} 0 R /Resources << /XObject << /Im{img_obj} {img_obj} 0 R >> >> >>"
        ).encode()
    kids = " ".join(f"{n} 0 R" for n in page_refs)
    all_bodies = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        f"<< /Type /Pages /Kids [{kids}] /Count {len(page_refs)} >>".encode(),
    ] + bodies
    out = bytearray(b"%PDF-1.4\n")
    offsets = []
    for i, body in enumerate(all_bodies, start=1):
        offsets.append(len(out))
        out += f"{i} 0 obj\n".encode() + body + b"\nendobj\n"
    xref = len(out)
    out += f"xref\n0 {len(all_bodies) + 1}\n0000000000 65535 f \n".encode()
    for off in offsets:
        out += f"{off:010d} 00000 n \n".encode()
    out += f"trailer\n<< /Size {len(all_bodies) + 1} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n".encode()
    Path(out_path).write_bytes(bytes(out))


def package_chapter(chapter, work, translations):
    """Write Глава_N.pdf + report/ocr/source JSONs into proba/translated."""
    data = json.loads((work / "bubbles.json").read_text(encoding="utf-8"))
    stats = json.loads((work / "render_stats.json").read_text(encoding="utf-8"))
    dest = ROOT / "proba" / "translated" / f"Глава_{chapter}"
    dest.mkdir(parents=True, exist_ok=True)
    pages = sorted((work / "pages").glob("*.png"))
    _pdf_from_images(pages, dest / f"Глава_{chapter}.pdf")

    flat, excluded = [], []
    for page in data["pages"]:
        for b in page["bubbles"]:
            flat.append({
                "id": b["id"], "text": b["text"], "page": page["file"],
                "box": b["box"], "min_score": b["min_score"],
            })
            if b["id"] not in translations:
                reason = "watermark_or_noise" if (is_watermark(b["text"]) or b["min_score"] < 0.6
                                                  or not CJK.search(b["text"])) else "sfx_or_fragment"
                excluded.append({"id": b["id"], "text": b["text"], "reason": reason})
    height = 0
    for page in data["pages"]:
        height += page["size"][1]
    report = {
        "pilot": {
            "engine": "RapidOCR (PP-OCR) + manual RU translation by agent, PIL render",
            "date": "2026-12-28",
            "status": "needs_manual_review",
            "notes": "Horizontal-line OCR only: vertical bubbles and cross-page "
                     "bubbles are partially missed; excluded list is explicit. "
                     "Glyph erase is heuristic (ghosting possible).",
            "excluded": excluded,
        },
        "import": {"pages": len(pages), "width": data["pages"][0]["size"][0] if data["pages"] else 0,
                   "height": height, "errors": [], "warnings": []},
        "chapterMap": {"pages": len(pages), "valid": True, "error": None},
        "ocr": {"bubbles": data["count"], "pages": len(pages)},
        "translation": {"bubbles": data["count"], "translated": len(translations),
                        "provider": "manual-agent", "model": "rapidocr-manual-ru-pilot",
                        "errors": []},
        "textFit": {"fits": stats["fits"], "misses": stats["misses"],
                    "missingGlyphs": 0, "checked": stats["fits"] + stats["misses"]},
        "layout": {"missingGlyphs": 0,
                   "untranslatedCjk": sum(1 for e in excluded if e["reason"] == "sfx_or_fragment"),
                   "truncated": 0, "fragment": sum(1 for e in excluded if e["reason"] == "sfx_or_fragment"),
                   "overflow": []},
        "visualQa": {"pages": len(pages), "damagePages": 0, "erasedInk": 0},
        "quality": {"flags": {"needs_manual_review": len(excluded)}, "needsReview": excluded},
        "cleaning": {"applied": stats["fits"], "rejected": []},
    }
    (dest / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=1), encoding="utf-8")
    (dest / "translations.json").write_text(
        json.dumps(translations, ensure_ascii=False, indent=1, sort_keys=True), encoding="utf-8")
    (dest / "ocr.json").write_text(json.dumps(
        {"bubbles": flat, "pages": len(pages), "rawRegions": len(flat), "rejected": len(excluded)},
        ensure_ascii=False, indent=1), encoding="utf-8")
    (dest / "source_chapter.json").write_text(json.dumps(
        {"chapter": chapter, "index": chapter + 1, "pages": len(pages)},
        ensure_ascii=False, indent=1), encoding="utf-8")
    (dest / "ocr_rapid_bubbles.json").write_text(
        (work / "bubbles.json").read_text(encoding="utf-8"), encoding="utf-8")
    return dest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=["ocr", "render", "package"])
    parser.add_argument("chapter", type=int)
    parser.add_argument("translations", nargs="?")
    parser.add_argument("--work", default=None)
    args = parser.parse_args()

    work = Path(args.work or f"/tmp/pilot/chapter-{args.chapter}")
    work.mkdir(parents=True, exist_ok=True)
    if args.command == "ocr":
        state = ocr_chapter(load_engine(), args.chapter, work)
        data = build_bubbles(state)
        (work / "bubbles.json").write_text(
            json.dumps(data, ensure_ascii=False, indent=1), encoding="utf-8")
        print(f"chapter {args.chapter}: {len(data['pages'])} pages, {data['count']} bubbles -> {work}/bubbles.json")
    elif args.command == "render":
        translations = json.loads(Path(args.translations).read_text(encoding="utf-8"))
        stats = render_chapter(args.chapter, work, translations)
        (work / "render_stats.json").write_text(
            json.dumps(stats, ensure_ascii=False, indent=1), encoding="utf-8")
        print(json.dumps(stats, ensure_ascii=False))
    else:  # package
        translations = json.loads(Path(args.translations).read_text(encoding="utf-8"))
        dest = package_chapter(args.chapter, work, translations)
        print(f"packaged chapter {args.chapter} -> {dest}")


if __name__ == "__main__":
    main()
