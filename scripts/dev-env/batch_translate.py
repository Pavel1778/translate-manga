#!/usr/bin/env python3
"""Full-queue chapter orchestrator for twmanga -> translate-all.

For every AVAILABLE chapter (from DISCOVERED_CHAPTERS.json, which already excludes
the 200/201/233 gaps) this runs: fetch BOTH parts (0_{N+1}.html + 0_{N+1}_2.html),
concatenate in order, build a SHA256 manifest, run the existing pipeline
(OCR chi_sim -> Gemini free tier -> clean -> typeset -> QA -> export), and compute an
HONEST per-chapter status: ready | needs_manual_review | incomplete | failed | deferred_model.

Design rules (per owner):
- cover ALL available chapters, not a range; recover 69 and 72-75 by force-rebuild;
- both parts, ordered, no duplicates; page-count sanity;
- resume: skip chapters already complete in CHAPTER_STATUS.json;
- checkpoint after every chapter (CHAPTER_STATUS.json + BATCH_QUEUE.log);
- one bad chapter does not stop the queue;
- transient/rate-limit errors -> retry, then defer (deferred_model) and continue;
- NO paid API / model / fallback: only CH69_KIND=gemini with CH69_MODEL gemini-flash-lite-latest;
- never fake `ready`.

Usage:
  batch_translate.py [--chapters 1-68,76-199,202-271|all] [--max N] [--force 69,72,73,74,75] [--dry]
"""
import argparse, glob, json, os, re, shutil, subprocess, sys, time

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
TA = os.path.join(ROOT, "translate-all")
SLUG = "shaoshuaimeitianduzaichicu-bianyuewenhua"
TM = os.environ.get("TMANGA_BIN", "/tmp/target/debug/tmanga")
PIPE = os.environ.get("PIPELINE_BIN", "/tmp/target/debug/examples/chapter69_pipeline")
BASE = f"https://www.twmanga.com/comic/chapter/{SLUG}"
STATUS_JSON = os.path.join(TA, "CHAPTER_STATUS.json")
QUEUE_LOG = os.path.join(TA, "BATCH_QUEUE.log")
FORCE_DEFAULT = {69, 72, 73, 74, 75}  # broken/half -> must rebuild


def log(msg):
    line = f"{time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())} {msg}"
    print(line, flush=True)
    with open(QUEUE_LOG, "a") as f:
        f.write(line + "\n")


def load_status():
    if os.path.isfile(STATUS_JSON):
        try:
            return json.load(open(STATUS_JSON))
        except Exception:
            pass
    return {}


def save_status(st):
    json.dump(st, open(STATUS_JSON, "w"), ensure_ascii=False, indent=1, sort_keys=True)


def present_chapters():
    d = json.load(open(os.path.join(TA, "DISCOVERED_CHAPTERS.json")))
    return d["present"]


def expected_part2(n):
    """True if the source has a part 2 (0_{n+1}_2.html) titled 第n話 ... (2/2)."""
    import urllib.request
    url = f"{BASE}/0_{n + 1}_2.html"
    try:
        req = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0 Chrome/120",
                                                   "Range": "bytes=0-4096"})
        html = urllib.request.urlopen(req, timeout=20).read(4096).decode("utf-8", "replace")
    except Exception:
        return False
    m = re.search(r"第\s*(\d+)\s*[話话]", html)
    return bool(m and int(m.group(1)) == n)


def parse_selector(sel, present):
    if sel == "all":
        return present
    want = set()
    for part in sel.split(","):
        part = part.strip()
        if "-" in part:
            a, b = part.split("-", 1)
            want.update(range(int(a), int(b) + 1))
        elif part:
            want.add(int(part))
    return sorted(n for n in present if n in want)


def tmanga(url, out, profile):
    env = dict(os.environ, CHROME="/usr/bin/chromium")
    r = subprocess.run([TM, "parse", "--url", url, "--out", out, "--profile", profile,
                        "--headless", "--json"], capture_output=True, text=True, env=env)
    saved = 0
    m = re.search(r'"saved":\s*(\d+)', r.stdout)
    if m:
        saved = int(m.group(1))
    return saved, (r.stdout + r.stderr)


def collect_part(url, work, tag):
    out = os.path.join(work, tag)
    prof = os.path.join(ROOT, ".twmanga-profile", f"q{tag}")
    saved, txt = tmanga(url, out, prof)
    files = sorted(glob.glob(os.path.join(out, "**", "*.webp"), recursive=True),
                   key=lambda p: int(re.match(r"(\d+)", os.path.basename(p)).group(1) or 0))
    return files, saved, txt


def run_pipeline(chapter_dir):
    env = dict(os.environ,
               CH69_CHAPTER=os.path.join(chapter_dir, "original"),
               CH69_OUT=chapter_dir, CH69_STAGE="all", CH69_LANG="chi_sim",
               CH69_KIND="gemini", CH69_MODEL="gemini-flash-lite-latest",
               CH69_API_KEY=os.environ.get("GEMINI_API_KEY", ""), CH69_BATCH="6")
    logf = os.path.join("/tmp", f"q_pipe_{os.path.basename(chapter_dir)}.log")
    try:
        with open(logf, "w") as f:
            r = subprocess.run([PIPE], stdout=f, stderr=subprocess.STDOUT, env=env, timeout=1500)
        return r.returncode, logf
    except subprocess.TimeoutExpired:
        # one hung chapter must not stall the whole queue
        return 124, logf


def compute_status(n, chapter_dir, expect_pages):
    rep = {}
    try:
        rep = json.load(open(os.path.join(chapter_dir, "report.json")))
    except Exception:
        return {"status": "failed", "reason": "no report.json"}
    imp = rep.get("import", {})
    pages = imp.get("pages") or 0
    t = rep.get("translation", {})
    tf = rep.get("textFit", {})
    vq = rep.get("visualQa", {})
    cl = rep.get("cleaning", {})
    lay = rep.get("layout", {})
    pdf = os.path.join(chapter_dir, f"Глава_{n}.pdf")
    pdf_pages = 0
    try:
        pdf_pages = int(re.search(r"Pages:\s+(\d+)",
                       subprocess.run(["pdfinfo", pdf], capture_output=True, text=True).stdout).group(1))
    except Exception:
        pass
    meta = {
        "pages": pages, "expect_pages": expect_pages, "pdf_pages": pdf_pages,
        "bubbles": t.get("bubbles"), "translated": t.get("translated"),
        "errors": len(t.get("errors", [])), "fit": f"{tf.get('fits')}/{tf.get('checked')}",
        "misses": tf.get("misses"), "missingGlyphs": tf.get("missingGlyphs"),
        "clean": f"{cl.get('applied')}/{cl.get('bubbles')}",
        "damage": vq.get("damagePages"), "erasedInk": vq.get("erasedInk"),
        "untranslatedCjk": lay.get("untranslatedCjk"),
    }
    errblob = " ".join(t.get("errors", [])).lower()
    if any(k in errblob for k in ("quota", "429", "rate limit", "rate_limit", "resource_exhausted")):
        return {"status": "deferred_model", "reason": "rate/quota", **meta}
    complete = pages > 0 and pdf_pages == pages and pages >= (expect_pages - 5)
    all_tr = (t.get("translated") or 0) == (t.get("bubbles") or 0) and (t.get("bubbles") or 0) > 0
    fit_ok = (tf.get("misses") or 0) == 0 and (tf.get("fits") or 0) == (tf.get("checked") or 0)
    clean_ok = (cl.get("applied") or 0) == (cl.get("bubbles") or 0)
    damage_ok = (vq.get("damagePages") or 0) == 0 and (vq.get("erasedInk") or 0) == 0
    glyph_ok = (tf.get("missingGlyphs") or 0) == 0 and (tf.get("missingFont") or 0) == 0
    cjk_ok = (lay.get("untranslatedCjk") or 0) == 0
    if complete and all_tr and fit_ok and clean_ok and damage_ok and glyph_ok and cjk_ok:
        return {"status": "ready", **meta}
    if complete and all_tr and damage_ok:
        return {"status": "needs_manual_review", **meta}
    return {"status": "incomplete", **meta}


def process_chapter(n, status, force):
    d = os.path.join(TA, f"Глава_{n}")
    prev = status.get(str(n), {})
    if n not in force and prev.get("status") in ("ready", "needs_manual_review") \
       and os.path.isfile(os.path.join(d, f"Глава_{n}.pdf")):
        return prev  # already good, resume
    log(f"ch{n}: start")
    work = f"/tmp/q{n}"
    shutil.rmtree(work, ignore_errors=True)
    os.makedirs(work)
    p1, s1, _ = collect_part(f"{BASE}/0_{n + 1}.html", work, f"{n}_p1")
    p2, s2, _ = collect_part(f"{BASE}/0_{n + 1}_2.html", work, f"{n}_p2")
    if s2 == 0 and expected_part2(n):
        p2, s2, _ = collect_part(f"{BASE}/0_{n + 1}_2.html", work, f"{n}_p2r")  # retry once
        if s2 == 0:
            st = {"status": "incomplete", "reason": "part2 expected but download failed",
                  "parts": {"p1": s1, "p2": 0}}
            status[str(n)] = st; save_status(status); log(f"ch{n}: incomplete (part2 failed, p1={s1})")
            return st
    if s1 == 0:
        st = {"status": "failed", "reason": "part1 download failed"}
        status[str(n)] = st; save_status(status); log(f"ch{n}: {st['status']} ({st['reason']})"); return st
    # rebuild originals in order: part1 then part2, renumbered
    orig = os.path.join(d, "original")
    shutil.rmtree(d, ignore_errors=True)
    os.makedirs(orig)
    idx = 1
    manifest = []
    import hashlib
    for files in (p1, p2):
        for p in files:
            dst = os.path.join(orig, f"{idx:03d}.webp")
            shutil.copy2(p, dst)
            h = hashlib.sha256(open(dst, "rb").read()).hexdigest()
            manifest.append({"file": f"{idx:03d}.webp", "sha256": h})
            idx += 1
    pages = idx - 1
    json.dump({"chapter": n, "slug": SLUG, "parts": [f"0_{n+1}.html", f"0_{n+1}_2.html"],
               "part1_pages": s1, "part2_pages": s2, "pages": pages, "manifest": manifest},
              open(os.path.join(orig, "manifest.json"), "w"), ensure_ascii=False, indent=1)
    log(f"ch{n}: downloaded parts p1={s1} p2={s2} -> {pages} pages")
    rc, logf = run_pipeline(d)
    # normalize hardcoded output names
    for src, dst in [(os.path.join(d, "pdf", "Глава_70.pdf"), os.path.join(d, "pdf", f"Глава_{n}.pdf")),
                     (os.path.join(d, "Глава_70_длинный.png"), os.path.join(d, f"Глава_{n}_длинный.png"))]:
        if os.path.isfile(src):
            shutil.move(src, dst)
    pdf = os.path.join(d, "pdf", f"Глава_{n}.pdf")
    if os.path.isfile(pdf):
        shutil.copy2(pdf, os.path.join(d, f"Глава_{n}.pdf"))
    shutil.rmtree(glob.glob(os.path.join(d, "*.zpproj"))[0], ignore_errors=True) if glob.glob(os.path.join(d, "*.zpproj")) else None
    st = compute_status(n, d, pages)
    st["parts"] = {"p1": s1, "p2": s2}
    status[str(n)] = st; save_status(status)
    log(f"ch{n}: {st.get('status')} pages={st.get('pages')}/{pages} fit={st.get('fit')} clean={st.get('clean')} damage={st.get('damage')} cjk={st.get('untranslatedCjk')}")
    shutil.rmtree(work, ignore_errors=True)
    return st


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--chapters", default="all")
    ap.add_argument("--max", type=int, default=0)
    ap.add_argument("--force", default=",".join(map(str, sorted(FORCE_DEFAULT))))
    ap.add_argument("--dry", action="store_true")
    a = ap.parse_args()
    present = present_chapters()
    scope = parse_selector(a.chapters, present)
    force = {int(x) for x in a.force.split(",") if x.strip()} if a.force else set()
    if not (os.path.isfile(TM) and os.path.isfile(PIPE)):
        log(f"FATAL: binaries missing (TM={TM} PIPE={PIPE}); rebuild before running. Aborting without touching status.")
        return
    status = load_status()
    log(f"QUEUE start scope={len(scope)} chapters force={sorted(force)} pipeline=chapter69_pipeline gemini:gemini-flash-lite-latest (no paid)")
    if a.dry:
        print("scope:", scope); return
    done = 0
    for n in scope:
        try:
            process_chapter(n, status, force)
        except Exception as e:
            status[str(n)] = {"status": "failed", "reason": f"{type(e).__name__}: {e}"}
            save_status(status); log(f"ch{n}: EXC {e}")
        done += 1
        if a.max and done >= a.max:
            log(f"QUEUE stop after max={a.max}")
            break
    # summary
    from collections import Counter
    c = Counter(v.get("status") for v in status.values())
    log(f"QUEUE summary: {dict(c)}")
    json.dump({"generated": time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime()),
               "summary": dict(c)}, open(os.path.join(TA, "BATCH_SUMMARY.json"), "w"), indent=1)


if __name__ == "__main__":
    main()
