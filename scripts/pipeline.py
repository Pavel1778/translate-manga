#!/usr/bin/env python3
"""Python translation pipeline for the translate-manga branch (no Rust binaries).

Reads immutable source pages and writes everything under workspace/.
Canonical source corpus is proba/source/Глава_N/*.webp (300 chapters,
71-373); legacy local layout originals/chapter-NNN/part-1|part-2/ is a
fallback only (committed originals/ held only manifests, so the python
pipeline previously saw zero chapters):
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
import argparse, glob, json, os, re, subprocess, sys, time
from collections import Counter
import numpy as np
from PIL import Image, ImageDraw, ImageFont, ImageOps

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
ORIG = os.path.join(ROOT, "originals")  # legacy local layout (fallback)
SOURCE = os.path.join(ROOT, "proba", "source")  # canonical committed corpus
WS = os.path.join(ROOT, "workspace")
FONT = os.path.join(ROOT, "src-tauri", "assets", "fonts", "BalsamiqSans-Regular.ttf")
CJK = re.compile(r"[\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff\u3040-\u30ff\uac00-\ud7af]")
STATUS = os.path.join(WS, "checkpoints", "CHAPTER_STATUS.json")
GEMINI_KEY = os.environ.get("GEMINI_API_KEY", "")
sys.path.insert(0, os.path.dirname(__file__))
from cleaning import bubble_detector, text_segmentation, restoration, quality_gate, special_text
from rendering import text_layout, contrast
from qa import page_qa
import translation
import audit_cjk
text_layout.set_font(FONT)


def load_status():
    return json.load(open(STATUS)) if os.path.isfile(STATUS) else {}


def save_status(s):
    os.makedirs(os.path.dirname(STATUS), exist_ok=True)
    json.dump(s, open(STATUS, "w"), ensure_ascii=False, indent=1, sort_keys=True)


IMG_EXTS = (".webp", ".jpg", ".jpeg", ".png")


def _image_files(directory):
    return [f for f in sorted(glob.glob(os.path.join(directory, "*")))
            if os.path.splitext(f)[1].lower() in IMG_EXTS]


def chapter_pages(n):
    """Source pages of chapter n, in reading order.

    Primary: proba/source/Глава_N/ (zero-padded page files; gaps where the
    downloader filtered <450px strips are preserved, order is by filename).
    Fallback: legacy originals/chapter-NNN/part-1 + part-2 layout.
    """
    canonical = _image_files(os.path.join(SOURCE, f"Глава_{n}"))
    if canonical:
        return canonical
    d = os.path.join(ORIG, f"chapter-{n:03d}")
    pages = []
    for part in ("part-1", "part-2"):
        pages.extend(_image_files(os.path.join(d, part)))
    return pages


def available_chapters():
    """Chapter numbers that have source pages in either layout."""
    found = set()
    for path in glob.glob(os.path.join(SOURCE, "Глава_*")):
        m = re.search(r"Глава_(\d+)$", path)
        if m:
            found.add(int(m.group(1)))
    for path in glob.glob(os.path.join(ORIG, "chapter-*")):
        m = re.search(r"chapter-(\d+)$", path)
        if m:
            found.add(int(m.group(1)))
    return sorted(found)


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


def process(n, dry=False, force=False, multi=True, reuse_ocr=False, reuse_translations=False):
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
    ocr_path = os.path.join(WS, "ocr", f"chapter-{n:03d}.json")
    if reuse_ocr and os.path.isfile(ocr_path):
        ocr_pages = json.load(open(ocr_path))["pages"]
        print(f"ch{n}: reusing OCR ({len(ocr_pages)} pages)", flush=True)
    else:
        ocr_pages = []
        for i, p in enumerate(pages):
            regs = ocr_page_multi(p) if multi else ocr_page(p)
            for j, rg in enumerate(regs):
                rg["id"] = f"p{i+1}-{j+1}"
            ocr_pages.append({"page": i + 1, "regions": regs})
    json.dump({"chapter": n, "pages": ocr_pages},
              open(os.path.join(WS, "ocr", f"chapter-{n:03d}.json"), "w"), ensure_ascii=False, indent=1)
    # translate every CJK region, keeping one named outcome per source
    wm = special_text.chapter_watermarks(ocr_pages)
    sources = list(dict.fromkeys(r["text"] for pg in ocr_pages for r in pg["regions"] if CJK.search(r["text"])))
    kinds = {s: special_text.classify(s, wm) for s in sources}
    translator = translation.Translator(GEMINI_KEY)
    tr_file = os.path.join(WS, "translations", f"chapter-{n:03d}.json")
    diag_file = os.path.join(WS, "translations", f"chapter-{n:03d}.diagnostics.json")
    if reuse_translations and os.path.isfile(tr_file):
        tr = json.load(open(tr_file))
        saved = json.load(open(diag_file))["outcomes"] if os.path.isfile(diag_file) else []
        if not saved:   # legacy cache: no diagnostics were recorded with these translations
            saved = [{"source": src, "kind": translation.OK if (tr.get(src) or "").strip() else "unknown",
                      "detail": "legacy_cache", "attempts": 0} for src in sources]
        diag = saved
        translator.diagnostics = {d["source"]: {"text": tr.get(d["source"], ""), "kind": d["kind"],
                                               "detail": d["detail"], "attempts": d.get("attempts", 0)}
                                  for d in saved}
        print(f"ch{n}: reusing {sum(1 for v in tr.values() if v.strip())} translations", flush=True)
    else:
        tr, diag = translator.translate_texts([s for s in sources if kinds[s] != "watermark"])
    if not (reuse_translations and os.path.isfile(tr_file)):
        diag += [{"source": s, "kind": "watermark", "detail": "policy:erase", "attempts": 0}
                 for s in sources if kinds[s] == "watermark"]
    for s in sources:
        if kinds[s] == "watermark":
            tr.setdefault(s, "")
    tr_summary = dict(Counter(d["kind"] for d in diag))
    json.dump(tr, open(os.path.join(WS, "translations", f"chapter-{n:03d}.json"), "w"), ensure_ascii=False, indent=1)
    json.dump({"chapter": n, "model": translator.model, "sources": len(sources),
               "summary": tr_summary, "outcomes": diag},
              open(os.path.join(WS, "translations", f"chapter-{n:03d}.diagnostics.json"), "w"),
              ensure_ascii=False, indent=1)
    # render
    rendered = []
    decisions = []
    qa_reports = []
    qa_dir = os.path.join(WS, "qa", f"chapter-{n:03d}")
    os.makedirs(os.path.join(WS, "cleaning"), exist_ok=True)
    for i, p in enumerate(pages):
        img = Image.open(p).convert("RGB"); arr = np.asarray(img).copy()
        regs = ocr_pages[i]["regions"]
        page_dec, page_masks = [], []
        for r in regs:
            if not CJK.search(r.get("text", "")):
                continue
            box = (int(r["x"]), int(r["y"]), int(r["w"]), int(r["h"]))
            kl = kinds.get(r["text"], special_text.classify(r["text"], wm))
            bgan = bubble_detector.analyze(arr, box)
            seg, sinfo = text_segmentation.glyph_mask(arr, box, bgan["luma"])
            rec = {"page": i + 1, "id": r.get("id"), "text": r["text"][:40], "bg": bgan["kind"],
                   "type": kl, "box": box}
            if seg is None:
                rec.update(status="needs_review", reason=sinfo.get("reason")); page_dec.append(rec); continue
            ru = "" if special_text.policy(kl) == "erase" else tr.get(r["text"], "")
            if not ru.strip() and special_text.policy(kl) != "erase":
                info = translator.diagnostics.get(r["text"], {})
                kind = info.get("kind", translation.UNPARSABLE)
                if kind == translation.UNTRANSLATABLE:
                    rec.update(status="skipped", reason="untranslatable")
                else:
                    rec.update(status="needs_review",
                               reason=f"no_translation:{kind}" + (f":{info['detail']}" if info.get("detail") else ""))
                page_dec.append(rec); continue
            # erasure is only committed together with the Russian text: a failed draw must
            # leave the original line in place, never an empty bubble
            erased, rinfo = restoration.restore(arr, seg, box, bgan["kind"])
            dec = quality_gate.gate(sinfo, rinfo)
            if dec != "restored":
                rec.update(status=dec, reason=rinfo.get("reason")); page_dec.append(rec); continue
            if special_text.policy(kl) == "erase":
                arr = erased
                page_masks.append((box, seg))
                rec.update(status="restored", action="erase_watermark"); page_dec.append(rec); continue
            plan = contrast.choose(erased, box)       # colour from the erased surface, not the original ink
            img2 = Image.fromarray(erased)
            res = text_layout.draw(img2, box, ru, plan["color"], min_size=9,
                                   stroke_width=plan["stroke_width"], stroke_fill=plan["stroke_color"])
            if not res["ok"]:
                rec.update(status="needs_review", reason="no_fit"); page_dec.append(rec); continue
            arr = np.asarray(img2).copy()
            page_masks.append((box, seg))
            rec.update(status="restored", action="ru", contrast=plan, size=res["size"], lines=res["lines"])
            page_dec.append(rec)
        out = os.path.join(WS, "rendered", f"chapter-{n:03d}", f"{i+1:03d}.png")
        Image.fromarray(arr).save(out); rendered.append(out)
        qa_reports.append(page_qa.analyze(i + 1, p, out, page_dec, page_masks,
                                          os.path.join(qa_dir, f"page-{i+1:03d}")))
        decisions.extend(page_dec)
    json.dump({"chapter": n, "decisions": decisions},
              open(os.path.join(WS, "cleaning", f"chapter-{n:03d}.json"), "w"), ensure_ascii=False, indent=1)
    qa_summary = page_qa.summarize(n, qa_reports)
    json.dump(qa_summary, open(os.path.join(qa_dir, "summary.json"), "w"), ensure_ascii=False, indent=1)
    # PDF
    imgs = [Image.open(p).convert("RGB") for p in rendered]
    pdf = os.path.join(WS, "pdf", f"chapter-{n:03d}.pdf")
    if imgs:
        imgs[0].save(pdf, save_all=True, append_images=imgs[1:])
    # CJK audit: leftovers (untouched pixels) vs chi_sim noise on Cyrillic
    audit = audit_cjk.analyze_chapter(n, rendered, pages)
    residual, leftover = audit["residual"], audit["leftover"]
    audit_path = os.path.join(WS, "audits", "CJK_ZERO_REPORT.json")
    audit_all = json.load(open(audit_path)) if os.path.isfile(audit_path) else {"chapters": {}}
    audit_all["chapters"][str(n)] = {"pages": len(rendered), "residual_cjk": residual,
                                     "leftover_cjk": leftover, "ocr_noise_cjk": audit["noise"],
                                     "leftover_pages": audit["leftover_pages"]}
    audit = audit_all
    json.dump(audit, open(audit_path, "w"), ensure_ascii=False, indent=1)
    nr = sum(1 for d in decisions if d.get("status") in ("needs_review", "rejected"))
    restored = sum(1 for d in decisions if d.get("status") == "restored")
    unidentified = sum(1 for d in decisions if d.get("status") == "skipped")
    status = ("ready" if leftover == 0 and len(rendered) == len(pages) and nr == 0
              and qa_summary["verdict"] == "clean" and unidentified == 0 else "needs_manual_review")
    st[key] = {"status": status, "pages": len(rendered), "residual_cjk": residual,
               "leftover_cjk": leftover, "ocr_noise_cjk": audit_all["chapters"][str(n)]["ocr_noise_cjk"],
               "translated": sum(1 for v in tr.values() if v.strip()), "bubbles": len(sources),
               "restored": restored, "needs_review": nr, "skipped": unidentified,
               "translation": tr_summary, "qa": {"verdict": qa_summary["verdict"],
                                                 "outside_allowed": qa_summary["changed_outside_allowed"],
                                                 "contrast_min": qa_summary["contrast_min"]}}
    save_status(st)
    print(f"ch{n}: {status} pages={len(rendered)} translated={st[key]['translated']}/{len(sources)} "
          f"residual_cjk={residual} (leftover={leftover}, noise={audit_all['chapters'][str(n)]['ocr_noise_cjk']}) "
          f"restored={restored} needs_review={nr} "
          f"qa={qa_summary['verdict']} translation={tr_summary}", flush=True)


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--chapters", required=True)
    ap.add_argument("--force", action="store_true")
    ap.add_argument("--no-multi", action="store_true")
    ap.add_argument("--reuse-ocr", action="store_true", help="reuse workspace/ocr instead of re-running tesseract")
    ap.add_argument("--reuse-translations", action="store_true", help="reuse saved translations (no API calls)")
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
            process(n, force=a.force, multi=not a.no_multi,
                    reuse_ocr=a.reuse_ocr, reuse_translations=a.reuse_translations)
        except Exception as e:
            st = load_status(); st[str(n)] = {"status": "failed", "reason": f"{type(e).__name__}: {e}"}
            save_status(st); print(f"ch{n}: EXC {e}", flush=True)
