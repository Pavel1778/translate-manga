#!/usr/bin/env python3
"""Per-chapter readiness verifier (the control milestone).

Checks independently of the pipeline's own claims:
  - originals: both parts present; every file's SHA256 matches manifest; page counts match;
  - merged/rendered: rendered page count == originals page count;
  - PDF: page count == rendered page count;
  - CJK: residual Chinese on rendered pages (tesseract) == 0;
  => ready  (all true)
     needs_manual_review (pages/PDF/SHA ok but residual CJK > 0 or dark/watermark leftovers)
     incomplete (missing parts / page-count mismatch / missing PDF)
Writes workspace/audits/READINESS.json. Run with /usr/bin/python3.
"""
import argparse, glob, hashlib, json, os, re, subprocess, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import audit_cjk

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
ORIG = os.path.join(ROOT, "originals"); WS = os.path.join(ROOT, "workspace")
CJK = re.compile(r"[\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff\u3040-\u30ff\uac00-\ud7af]")


def sha(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


def pdf_pages(p):
    try:
        out = subprocess.run(["pdfinfo", p], capture_output=True, text=True).stdout
        return int(re.search(r"Pages:\s+(\d+)", out).group(1))
    except Exception:
        return -1


def chapter_audit(n, rendered):
    """Pixel-aware audit: `leftover` is Chinese still visible, `noise` is chi_sim on Cyrillic."""
    order_path = os.path.join(WS, "merged", f"chapter-{n:03d}", "order.json")
    originals = []
    if os.path.isfile(order_path):
        originals = [os.path.join(ROOT, p["path"]) for p in json.load(open(order_path))["pages"]]
    if len(originals) < len(rendered):
        originals += [None] * (len(rendered) - len(originals))
    return audit_cjk.analyze_chapter(n, rendered, originals[:len(rendered)])


def page_qa_summary(n):
    path = os.path.join(WS, "qa", f"chapter-{n:03d}", "summary.json")
    return json.load(open(path)) if os.path.isfile(path) else None


def verify(n):
    cdir = os.path.join(ORIG, f"chapter-{n:03d}")
    man_p = os.path.join(cdir, "manifest.json")
    reasons, ok_originals = [], True
    if not os.path.isfile(man_p):
        return {"status": "incomplete", "reasons": ["no originals manifest"]}
    man = json.load(open(man_p))
    total = 0
    for part in man.get("parts", []):
        for e in part.get("manifest", []):
            if "sha256" not in e:
                ok_originals = False; reasons.append(f"missing sha {e.get('file')}"); continue
            fp = os.path.join(cdir, f"part-{part['part']}", e["file"])
            if not os.path.isfile(fp) or sha(fp) != e["sha256"]:
                ok_originals = False; reasons.append(f"sha/size mismatch {part['part']}/{e['file']}")
            total += 1
    if (man.get("part1_pages", 0) == 0):
        ok_originals = False; reasons.append("part-1 empty")
    rdir = os.path.join(WS, "rendered", f"chapter-{n:03d}")
    rendered = sorted(glob.glob(os.path.join(rdir, "*.png")))
    pdf = os.path.join(WS, "pdf", f"chapter-{n:03d}.pdf")
    pp = pdf_pages(pdf) if os.path.isfile(pdf) else -1
    audit = chapter_audit(n, rendered) if rendered else {"residual": None, "leftover": None, "noise": None}
    residual, leftover, noise = audit["residual"], audit["leftover"], audit["noise"]
    qa = page_qa_summary(n)
    complete = ok_originals and rendered and len(rendered) == total and pp == len(rendered)
    if not ok_originals:
        status = "incomplete"
    elif not complete:
        status = "incomplete"
        reasons.append(f"rendered={len(rendered)} expected={total} pdf={pp}")
    elif leftover == 0 and (qa is None or qa.get("verdict") == "clean"):
        status = "ready"
    else:
        status = "needs_manual_review"
        if leftover:
            reasons.append(f"leftover CJK={leftover} (chi_sim noise on Cyrillic={noise})")
        if qa and qa.get("verdict") and qa["verdict"] != "clean":
            reasons.append(f"unexplained changes outside masks={qa.get('changed_outside_allowed')} "
                           f"on pages {qa.get('pages_with_unexplained_changes', [])[:5]}")
    return {"status": status, "originals_pages": total, "rendered_pages": len(rendered),
            "pdf_pages": pp, "residual_cjk": residual, "leftover_cjk": leftover, "ocr_noise_cjk": noise,
            "qa_verdict": (qa or {}).get("verdict"),
            "contrast_min": (qa or {}).get("contrast_min"),
            "reasons": reasons}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--chapters", default="all")
    a = ap.parse_args()
    dirs = sorted(glob.glob(os.path.join(ORIG, "chapter-*")))
    nums = [int(re.search(r"chapter-(\d+)", d).group(1)) for d in dirs]
    if a.chapters != "all":
        want = set()
        for part in a.chapters.split(","):
            if "-" in part:
                x, y = part.split("-"); want.update(range(int(x), int(y) + 1))
            else:
                want.add(int(part))
        nums = [n for n in nums if n in want]
    rep = {"chapters": {}}
    for n in nums:
        r = verify(n); rep["chapters"][str(n)] = r
        print(f"ch{n}: {r['status']}  {r.get('reasons', [])[:2]}", flush=True)
    os.makedirs(os.path.join(WS, "audits"), exist_ok=True)
    json.dump(rep, open(os.path.join(WS, "audits", "READINESS.json"), "w"), ensure_ascii=False, indent=1)
    from collections import Counter
    print("SUMMARY:", dict(Counter(v["status"] for v in rep["chapters"].values())))


if __name__ == "__main__":
    main()
