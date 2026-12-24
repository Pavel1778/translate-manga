#!/usr/bin/env python3
"""Python translation pipeline for the translate-manga branch (no Rust binaries).

Reads immutable originals/ and writes everything under workspace/:
  merged/        order.json (page order = part-1 then part-2)
  ocr/           chapter-XXX.json (line regions from tesseract chi_sim)
  translations/  chapter-XXX.json (text -> ru via Gemini free tier)
  cleaning/      chapter-XXX/ (optional masks)
  rendered/      chapter-XXX/NNN.png (CJK erased + RU drawn)
  pdf/           chapter-XXX.pdf
  audits/        CJK_ZERO_REPORT.json (residual CJK on rendered pages)
  checkpoints/   CHAPTER_STATUS.json

Honest statuses: ready | needs_manual_review | incomplete | deferred_model | failed.
No paid API: Gemini free tier only. Run with /usr/bin/python3 (PIL). Tesseract required.
"""
import argparse, glob, json, os, re, subprocess, sys, time, urllib.request
import numpy as np
from PIL import Image, ImageDraw, ImageFont, ImageOps

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
ORIG = os.path.join(ROOT, "originals")
WS = os.path.join(ROOT, "workspace")
FONT = os.path.join(ROOT, "src-tauri", "assets", "fonts", "BalsamiqSans-Regular.ttf")
CJK = re.compile(r"[\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff\u3040-\u30ff\uac00-\ud7af]")
STATUS = os.path.join(WS, "checkpoints", "CHAPTER_STATUS.json")
GEMINI_KEY = os.environ.get("GEMINI_API_KEY", "")
GEMINI_MODEL = "gemini-flash-lite-latest"
sys.path.insert(0, os.path.dirname(__file__))
from cleaning import bubble_detector, text_segmentation, restoration, quality_gate, special_text
from rendering import text_layout
text_layout.set_font(FONT)


def load_status():
    return json.load(open(STATUS)) if os.path.isfile(STATUS) else {}


def save_status(s):
    os.makedirs(os.path.dirname(STATUS), exist_ok=True)
    json.dump(s, open(STATUS, "w"), ensure_ascii=False, indent=1, sort_keys=True)


def chapter_pages(n):
    d = os.path.join(ORIG, f"chapter-{n:03d}")
    pages = []
    for part in ("part-1", "part-2"):
        for f in sorted(glob.glob(os.path.join(d, part, "*"))):
            if os.path.splitext(f)[1].lower() in (".webp", ".jpg", ".jpeg", ".png"):
                pages.append(f)
    return pages


def _iou(a, b):
    ax, ay, aw, ah = a; bx, by, bw, bh = b
    x0 = max(ax, bx); y0 = max(ay, by); x1 = min(ax+aw, bx+bw); y1 = min(ay+ah, by+bh)
    if x1 <= x0 or y1 <= y0: return 0.0
    inter = (x1-x0)*(y1-y0)
    return inter / float(aw*ah + bw*bh - inter + 1e-6)


def _ocr_from_img(img, tag):
    tmp = f"/tmp/ocr_{tag}_{os.getpid()}.png"
    img.save(tmp)
    try:
        return ocr_page(tmp)
    finally:
        try: os.remove(tmp)
        except OSError: pass


def ocr_page_multi(path):
    """Multi-pass OCR: original + inverted (white-on-dark) + 2x upscale; reconcile by IoU."""
    img = Image.open(path).convert("RGB")
    regs = _ocr_from_img(img, "o")
    regs += _ocr_from_img(ImageOps.invert(img), "i")          # white on dark -> dark on light
    up = img.resize((img.width * 2, img.height * 2))
    upr = _ocr_from_img(up, "u")
    for r in upr:                                            # map coords back
        r["x"] //= 2; r["y"] //= 2; r["w"] = max(1, r["w"] // 2); r["h"] = max(1, r["h"] // 2)
    regs += upr
    merged = []
    for r in sorted(regs, key=lambda x: -x.get("conf", 0)):
        if not CJK.search(r.get("text", "")):
            continue
        dup = False
        for m in merged:
            if _iou((r["x"], r["y"], r["w"], r["h"]), (m["x"], m["y"], m["w"], m["h"])) > 0.3:
                dup = True; break
        if not dup:
            merged.append(r)
    return merged


def ocr_page(path):
    r = subprocess.run(["tesseract", path, "stdout", "-l", "chi_sim", "--psm", "6", "tsv"],
                       capture_output=True, text=True)
    lines = {}
    for row in r.stdout.splitlines()[1:]:
        c = row.split("\t")
        if len(c) < 12 or c[0] != "5":
            continue
        try:
            l, t, w, h = int(c[6]), int(c[7]), int(c[8]), int(c[9]); conf = float(c[10])
        except ValueError:
            continue
        txt = c[11]
        if not txt.strip():
            continue
        key = (c[2], c[3], c[4])  # block, par, line
        e = lines.setdefault(key, {"x0": l, "y0": t, "x1": l + w, "y1": t + h, "words": [], "conf": []})
        e["x0"] = min(e["x0"], l); e["y0"] = min(e["y0"], t)
        e["x1"] = max(e["x1"], l + w); e["y1"] = max(e["y1"], t + h)
        e["words"].append(txt); e["conf"].append(conf)
    regions = []
    for k, e in lines.items():
        text = "".join(e["words"]) if any(CJK.search(w) for w in e["words"]) else " ".join(e["words"])
        regions.append({"x": e["x0"], "y": e["y0"], "w": e["x1"] - e["x0"], "h": e["y1"] - e["y0"],
                        "text": text, "conf": round(sum(e["conf"]) / len(e["conf"]), 1)})
    return regions


def _gemini(prompt):
    body = json.dumps({"contents": [{"parts": [{"text": prompt}]}]}).encode()
    url = f"https://generativelanguage.googleapis.com/v1beta/models/{GEMINI_MODEL}:generateContent?key={GEMINI_KEY}"
    try:
        req = urllib.request.Request(url, data=body, headers={"Content-Type": "application/json"})
        with urllib.request.urlopen(req, timeout=60) as r:
            j = json.loads(r.read())
        return j["candidates"][0]["content"]["parts"][0]["text"].strip()
    except Exception:
        return ""


def gemini_translate(texts):
    """texts -> list[ru]. Batch first; per-line fallback if counts mismatch."""
    if not texts or not GEMINI_KEY:
        return []
    prompt = ("Переведи реплики манги (китайский→русский) по порядку, литературно и кратко. "
              "Верни только переводы, по одному на строку, без нумерации.\n" + "\n".join(texts))
    out = [x.strip() for x in _gemini(prompt).splitlines() if x.strip()]
    if len(out) != len(texts):
        out = []
        for t in texts:
            o = _gemini("Переведи на русский, ответь только переводом: " + t).strip().replace("\n", " ")
            out.append(o)
            time.sleep(0.2)
    return out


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


def draw_fit(img, box, text, color):
    x, y, w, h = box
    if w < 6 or h < 6:
        return
    size = max(8, int(min(h * 0.7, w * 0.9)))
    for _ in range(40):
        f = ImageFont.truetype(FONT, size)
        ls = wrap(text, f, max(24, w - 6))
        asc, desc = f.getmetrics()
        if (asc + desc) * len(ls) <= h - 4 and size <= 8:
            break
        if (asc + desc) * len(ls) <= h - 4:
            break
        size -= 1
        if size < 8:
            size = 8
            break
    f = ImageFont.truetype(FONT, max(8, size))
    ls = wrap(text, f, max(24, w - 6))
    asc, desc = f.getmetrics(); lh = asc + desc
    yy = y + (h - lh * len(ls)) // 2
    d = ImageDraw.Draw(img)
    for ln in ls:
        lw = f.getlength(ln)
        d.text((x + (w - lw) / 2, yy), ln, font=f, fill=color)
        yy += lh


def erase_strokes(arr, box):
    x, y, w, h = box
    H, W = arr.shape[:2]
    x0, y0, x1, y1 = max(0, x), max(0, y), min(W, x + w), min(H, y + h)
    if x1 - x0 < 3 or y1 - y0 < 3:
        return arr, False
    crop = arr[y0:y1, x0:x1].astype(np.int16)
    ring = np.concatenate([crop[0], crop[-1], crop[:, 0], crop[:, -1]])
    bg = np.median(ring, axis=0); std = float(ring.std())
    if std > 45:
        return arr, False
    luma = 0.299 * bg[0] + 0.587 * bg[1] + 0.114 * bg[2]
    cl = crop.mean(axis=2)
    mask = np.abs(cl - luma) > 55
    if mask.mean() < 0.005 or mask.mean() > 0.5:
        return arr, False
    m = mask.copy()
    m[1:, :] |= mask[:-1, :]; m[:-1, :] |= mask[1:, :]; m[:, 1:] |= mask[:, :-1]; m[:, :-1] |= mask[:, 1:]
    crop[m] = bg.astype(np.int16)
    arr[y0:y1, x0:x1] = crop.astype(np.uint8)
    return arr, True


def process(n, dry=False, force=False, multi=True):
    st = load_status(); key = str(n)
    prev = st.get(key, {})
    pdf0 = os.path.join(WS, "pdf", f"chapter-{n:03d}.pdf")
    if not force and not dry and prev.get("status") in ("ready", "needs_manual_review") and os.path.isfile(pdf0):
        print(f"ch{n}: skip ({prev.get('status')})", flush=True); return
    pages = chapter_pages(n)
    if not pages:
        st[key] = {"status": "incomplete", "reason": "no originals"}; save_status(st)
        print(f"ch{n}: incomplete (no originals)"); return
    os.makedirs(os.path.join(WS, "ocr"), exist_ok=True)
    os.makedirs(os.path.join(WS, "translations"), exist_ok=True)
    os.makedirs(os.path.join(WS, "rendered", f"chapter-{n:03d}"), exist_ok=True)
    os.makedirs(os.path.join(WS, "pdf"), exist_ok=True)
    os.makedirs(os.path.join(WS, "audits"), exist_ok=True)
    # merge order
    order = [{"page": i + 1, "path": os.path.relpath(p, ROOT)} for i, p in enumerate(pages)]
    os.makedirs(os.path.join(WS, "merged", f"chapter-{n:03d}"), exist_ok=True)
    json.dump({"chapter": n, "pages": order},
              open(os.path.join(WS, "merged", f"chapter-{n:03d}", "order.json"), "w"), ensure_ascii=False, indent=1)
    # OCR
    ocr_pages = []
    for i, p in enumerate(pages):
        regs = ocr_page_multi(p) if multi else ocr_page(p)
        for j, rg in enumerate(regs):
            rg["id"] = f"p{i+1}-{j+1}"
        ocr_pages.append({"page": i + 1, "regions": regs})
    json.dump({"chapter": n, "pages": ocr_pages},
              open(os.path.join(WS, "ocr", f"chapter-{n:03d}.json"), "w"), ensure_ascii=False, indent=1)
    # translate all CJK regions (batch 8)
    texts = [r["text"] for pg in ocr_pages for r in pg["regions"] if CJK.search(r["text"])]
    uniq = list(dict.fromkeys(texts))
    tr = {}
    for k in range(0, len(uniq), 8):
        chunk = uniq[k:k + 8]
        out = gemini_translate(chunk)
        for src, dst in zip(chunk, out):
            tr[src] = dst
        time.sleep(0.5)
    json.dump(tr, open(os.path.join(WS, "translations", f"chapter-{n:03d}.json"), "w"), ensure_ascii=False, indent=1)
    # render
    rendered = []
    decisions = []
    os.makedirs(os.path.join(WS, "cleaning"), exist_ok=True)
    for i, p in enumerate(pages):
        img = Image.open(p).convert("RGB"); arr = np.asarray(img).copy()
        regs = ocr_pages[i]["regions"]
        for r in regs:
            if not CJK.search(r.get("text", "")):
                continue
            box = (int(r["x"]), int(r["y"]), int(r["w"]), int(r["h"]))
            kl = special_text.classify(r["text"])
            bgan = bubble_detector.analyze(arr, box)
            seg, sinfo = text_segmentation.glyph_mask(arr, box, bgan["luma"])
            rec = {"page": i + 1, "id": r.get("id"), "text": r["text"][:40], "bg": bgan["kind"],
                   "type": kl, "box": box}
            if seg is None:
                rec.update(status="needs_review", reason=sinfo.get("reason")); decisions.append(rec); continue
            arr2, rinfo = restoration.restore(arr, seg, box, bgan["kind"])
            dec = quality_gate.gate(sinfo, rinfo)
            if dec != "restored":
                rec.update(status=dec, reason=rinfo.get("reason")); decisions.append(rec); continue
            arr = arr2
            pol = special_text.policy(kl)
            ru = tr.get(r["text"], "")
            if pol == "erase":
                rec.update(status="restored", action="erase_watermark"); decisions.append(rec); continue
            if not ru.strip():
                rec.update(status="needs_review", reason="no_translation"); decisions.append(rec); continue
            color = (255, 255, 255) if bgan["kind"] == "dark" else (20, 20, 20)
            img2 = Image.fromarray(arr)
            ok = text_layout.draw(img2, box, ru, color, min_size=9)
            if not ok:
                rec.update(status="needs_review", reason="no_fit"); decisions.append(rec); continue
            arr = np.asarray(img2).copy()
            rec.update(status="restored", action="ru"); decisions.append(rec)
        out = os.path.join(WS, "rendered", f"chapter-{n:03d}", f"{i+1:03d}.png")
        Image.fromarray(arr).save(out); rendered.append(out)
    json.dump({"chapter": n, "decisions": decisions},
              open(os.path.join(WS, "cleaning", f"chapter-{n:03d}.json"), "w"), ensure_ascii=False, indent=1)
    # PDF
    imgs = [Image.open(p).convert("RGB") for p in rendered]
    pdf = os.path.join(WS, "pdf", f"chapter-{n:03d}.pdf")
    if imgs:
        imgs[0].save(pdf, save_all=True, append_images=imgs[1:])
    # CJK audit on rendered pages
    residual = 0
    for p in rendered:
        r = subprocess.run(["tesseract", p, "stdout", "-l", "chi_sim"], capture_output=True, text=True)
        residual += len(CJK.findall(r.stdout))
    audit_path = os.path.join(WS, "audits", "CJK_ZERO_REPORT.json")
    audit = json.load(open(audit_path)) if os.path.isfile(audit_path) else {"chapters": {}}
    audit["chapters"][str(n)] = {"pages": len(rendered), "residual_cjk": residual}
    json.dump(audit, open(audit_path, "w"), ensure_ascii=False, indent=1)
    nr = sum(1 for d in decisions if d.get("status") in ("needs_review", "rejected"))
    restored = sum(1 for d in decisions if d.get("status") == "restored")
    status = "ready" if residual == 0 and len(rendered) == len(pages) and nr == 0 else "needs_manual_review"
    st[key] = {"status": status, "pages": len(rendered), "residual_cjk": residual,
               "translated": len(tr), "bubbles": len(uniq), "restored": restored, "needs_review": nr}
    save_status(st)
    print(f"ch{n}: {status} pages={len(rendered)} translated={len(tr)}/{len(uniq)} residual_cjk={residual}", flush=True)


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--chapters", required=True)
    ap.add_argument("--force", action="store_true")
    ap.add_argument("--no-multi", action="store_true")
    a = ap.parse_args()
    nums = []
    for part in a.chapters.split(","):
        if "-" in part:
            x, y = part.split("-"); nums += list(range(int(x), int(y) + 1))
        else:
            nums.append(int(part))
    import builtins
    for n in nums:
        try:
            process(n, force=a.force, multi=not a.no_multi)
        except Exception as e:
            st = load_status(); st[str(n)] = {"status": "failed", "reason": f"{type(e).__name__}: {e}"}
            save_status(st); print(f"ch{n}: EXC {e}", flush=True)
