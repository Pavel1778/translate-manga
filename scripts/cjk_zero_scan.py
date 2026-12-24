#!/usr/bin/env python3
"""Independent CJK-Zero scan of RENDERED pages in workspace/rendered/.

Re-OCRs final PNGs (tesseract chi_sim) and reports residual Chinese per chapter with
coordinates, writing workspace/audits/CJK_ZERO_REPORT.json. Run with /usr/bin/python3.
Usage: cjk_zero_scan.py [--chapters all|69,70] [--max-pages N]
"""
import argparse, glob, json, os, re, subprocess

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
WS = os.path.join(ROOT, "workspace")
CJK = re.compile(r"[\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff\u3040-\u30ff\uac00-\ud7af]")


def scan_page(p):
    r = subprocess.run(["tesseract", p, "stdout", "-l", "chi_sim", "--psm", "6", "tsv"],
                       capture_output=True, text=True)
    chars, boxes = 0, []
    for row in r.stdout.splitlines()[1:]:
        c = row.split("\t")
        if len(c) < 12 or c[0] != "5":
            continue
        n = len(CJK.findall(c[11]))
        if n:
            chars += n
            if len(boxes) < 40:
                boxes.append({"left": int(c[6]), "top": int(c[7]), "w": int(c[8]), "h": int(c[9]), "text": c[11]})
    return chars, boxes


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--chapters", default="all")
    ap.add_argument("--max-pages", type=int, default=0)
    a = ap.parse_args()
    dirs = sorted(glob.glob(os.path.join(WS, "rendered", "chapter-*")))
    if a.chapters != "all":
        want = {int(x) for x in a.chapters.split(",")}
        dirs = [d for d in dirs if int(re.search(r"chapter-(\d+)", d).group(1)) in want]
    report = {"chapters": {}}
    for d in dirs:
        n = int(re.search(r"chapter-(\d+)", d).group(1))
        pages = sorted(glob.glob(os.path.join(d, "*.png")))
        if a.max_pages:
            pages = pages[:a.max_pages]
        total, dirty = 0, []
        for p in pages:
            ch, boxes = scan_page(p)
            if ch:
                total += ch
                dirty.append({"page": os.path.basename(p), "cjk": ch, "boxes": boxes})
        report["chapters"][str(n)] = {"pages": len(pages), "residual_cjk": total, "dirty_pages": dirty}
        print(f"chapter {n}: pages={len(pages)} residual_cjk={total}", flush=True)
    os.makedirs(os.path.join(WS, "audits"), exist_ok=True)
    out = os.path.join(WS, "audits", "CJK_ZERO_REPORT.json")
    json.dump(report, open(out, "w"), ensure_ascii=False, indent=1)
    dirty = [int(k) for k, v in report["chapters"].items() if v["residual_cjk"] > 0]
    print(f"\nCJK-Zero: clean={[int(k) for k,v in report['chapters'].items() if v['residual_cjk']==0]} dirty={dirty} -> {out}")


if __name__ == "__main__":
    main()
