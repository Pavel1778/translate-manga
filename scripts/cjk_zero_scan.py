#!/usr/bin/env python3
"""Independent CJK-Zero scan of RENDERED pages in workspace/rendered/.

Re-OCRs final PNGs (tesseract chi_sim) and reports residual Chinese per chapter with
coordinates, writing workspace/audits/CJK_ZERO_REPORT.json. Each detected glyph is also
checked against the original page: `leftover` means the Chinese ink is still visible,
`noise` means chi_sim read the Russian lettering as Chinese. Run with /usr/bin/python3.
Usage: cjk_zero_scan.py [--chapters all|69,70] [--max-pages N]
"""
import argparse, glob, json, os, re, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import audit_cjk

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
WS = os.path.join(ROOT, "workspace")


def originals_for(n, count):
    path = os.path.join(WS, "merged", f"chapter-{n:03d}", "order.json")
    if not os.path.isfile(path):
        return [None] * count
    pages = [os.path.join(ROOT, p["path"]) for p in json.load(open(path))["pages"]]
    return (pages + [None] * count)[:count]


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
        summary = audit_cjk.analyze_chapter(n, pages, originals_for(n, len(pages)))
        summary["dirty_pages"] = summary.pop("leftover_pages")
        report["chapters"][str(n)] = summary
        print(f"chapter {n}: pages={summary['pages']} residual={summary['residual']} "
              f"leftover={summary['leftover']} noise={summary['noise']}", flush=True)
    os.makedirs(os.path.join(WS, "audits"), exist_ok=True)
    out = os.path.join(WS, "audits", "CJK_ZERO_REPORT.json")
    with open(out, "w", encoding="utf-8") as fh:
        json.dump(report, fh, ensure_ascii=False, indent=1)
    clean = [int(k) for k, v in report["chapters"].items() if v["leftover"] == 0]
    dirty = [int(k) for k, v in report["chapters"].items() if v["leftover"] > 0]
    print(f"\nCJK-Zero: clean={clean} dirty={dirty} -> {out}")


if __name__ == "__main__":
    main()
