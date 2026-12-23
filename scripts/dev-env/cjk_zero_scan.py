#!/usr/bin/env python3
"""CJK Zero audit: re-OCR the FINAL rendered pages and count residual Chinese.

`untranslatedCjk=0` in report.json only counts pipeline items, not pixels. This tool
OCRs every final page with Tesseract (chi_sim) and reports, per chapter, pages that still
contain CJK characters, with coordinates of the residual fragments (for the CJK-Zero pass).

Usage: cjk_zero_scan.py [--chapters 71,72|all] [--max-pages N] [--out path]
Output: translate-all/CJK_AUDIT.json  (+ console summary)
"""
import argparse, glob, json, os, re, subprocess, sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
TA = os.path.join(ROOT, "translate-all")
CJK = re.compile(r"[\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff\u3040-\u30ff\uac00-\ud7af]")


def ocr_tsv(png):
    """Return list of (left,top,w,h,conf,text) words via tesseract TSV."""
    r = subprocess.run(["tesseract", png, "stdout", "-l", "chi_sim", "tsv"],
                       capture_output=True, text=True)
    out = []
    for line in r.stdout.splitlines()[1:]:
        c = line.split("\t")
        if len(c) < 12:
            continue
        try:
            conf = float(c[10])
        except ValueError:
            conf = -1
        text = c[11]
        if text.strip():
            out.append((int(c[6]), int(c[7]), int(c[8]), int(c[9]), conf, text))
    return out


def scan_chapter(d, max_pages=0):
    pages = sorted(glob.glob(os.path.join(d, "pages", "*.png")))
    if max_pages:
        pages = pages[:max_pages]
    cjk_pages, total_chars, boxes = [], 0, []
    for p in pages:
        words = ocr_tsv(p)
        ch = 0
        page_boxes = []
        for (l, t, w, h, conf, txt) in words:
            n = len(CJK.findall(txt))
            if n:
                ch += n
                # keep fragment coordinates (cap 50 per page to bound size)
                if len(page_boxes) < 50:
                    page_boxes.append({"left": l, "top": t, "w": w, "h": h,
                                       "conf": round(conf, 1), "text": txt})
        if ch:
            cjk_pages.append({"page": os.path.basename(p), "cjk_chars": ch, "boxes": page_boxes})
            total_chars += ch
    return {"pages": len(pages), "cjk_pages": len(cjk_pages), "cjk_chars": total_chars,
            "fragments": cjk_pages}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--chapters", default="all")
    ap.add_argument("--max-pages", type=int, default=0)
    ap.add_argument("--out", default=os.path.join(TA, "CJK_AUDIT.json"))
    a = ap.parse_args()
    dirs = sorted(glob.glob(os.path.join(TA, "Глава_*")),
                  key=lambda p: int(re.search(r"Глава_(\d+)", p).group(1)))
    if a.chapters != "all":
        want = {int(x) for x in a.chapters.split(",")}
        dirs = [d for d in dirs if int(re.search(r"Глава_(\d+)", d).group(1)) in want]
    audit = {"generated": "cjk_zero_scan", "chapters": {}}
    for d in dirs:
        n = int(re.search(r"Глава_(\d+)", d).group(1))
        if not glob.glob(os.path.join(d, "pages", "*.png")):
            continue
        res = scan_chapter(d, a.max_pages)
        audit["chapters"][str(n)] = res
        print(f"ch{n}: pages={res['pages']} cjk_pages={res['cjk_pages']} cjk_chars={res['cjk_chars']}", flush=True)
    tot = sum(v["cjk_chars"] for v in audit["chapters"].values())
    audit["total_cjk_chars"] = tot
    audit["clean_chapters"] = [int(k) for k, v in audit["chapters"].items() if v["cjk_chars"] == 0]
    audit["dirty_chapters"] = [int(k) for k, v in audit["chapters"].items() if v["cjk_chars"] > 0]
    json.dump(audit, open(a.out, "w"), ensure_ascii=False, indent=1)
    print(f"\nTOTAL residual CJK chars={tot} clean={audit['clean_chapters']} dirty={audit['dirty_chapters']} -> {a.out}")


if __name__ == "__main__":
    main()
