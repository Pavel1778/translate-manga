#!/usr/bin/env python3
"""Download chapter originals (both parts) from twmanga.com into originals/.

Pure Python (urllib) so it survives sandbox resets (no Rust binaries, no /tmp target).
Structure: originals/chapter-XXX/part-1/001.webp ... part-2/... + manifest.json
Resume-safe: existing valid files are skipped; manifest has SHA256 + sizes + counts.
Chapter N is served as 0_{N+1}.html (part 1) and 0_{N+1}_2.html (part 2).

Usage:
  download_chapters.py --chapters 69-271        # explicit range
  download_chapters.py --chapters all           # all present (from DISCOVERED_CHAPTERS.json)
  download_chapters.py --chapters 69-75 --force  # re-fetch
"""
import argparse, hashlib, json, os, re, sys, time, urllib.request, urllib.error

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
ORIG = os.path.join(ROOT, "originals")
SLUG = "shaoshuaimeitianduzaichicu-bianyuewenhua"
BASE = f"https://www.twmanga.com/comic/chapter/{SLUG}"
UA = "Mozilla/5.0 (X11; Linux x86_64) Chrome/120"
IMG_RE = re.compile(r'(?:data-src|src|data-original|data-lazy-src)="(https?://[^"]+/scomic/[^"]+\.(?:jpg|jpeg|png|webp))"', re.I)


def http_get(url, referer=None, retries=3, timeout=30):
    last = None
    for a in range(retries):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": UA,
                  **({"Referer": referer} if referer else {})})
            with urllib.request.urlopen(req, timeout=timeout) as r:
                return r.status, r.read()
        except urllib.error.HTTPError as e:
            last = e; time.sleep(1.5 * (a + 1))
        except Exception as e:
            last = e; time.sleep(1.5 * (a + 1))
    raise last


def page_urls(url):
    _, body = http_get(url, referer="https://www.twmanga.com/")
    html = body.decode("utf-8", "replace")
    seen, out = set(), []
    for m in IMG_RE.finditer(html):
        u = m.group(1)
        if u not in seen:
            seen.add(u); out.append(u)
    return out


def magic_ok(b):
    return b[:4] == b"RIFF" or b[:3] == b"\xff\xd8\xff" or b[:8] == b"\x89PNG\r\n\x1a\n"


def download_part(chapter_dir, part_idx, url, force=False):
    pdir = os.path.join(chapter_dir, f"part-{part_idx}")
    os.makedirs(pdir, exist_ok=True)
    try:
        urls = page_urls(url)
    except Exception as e:
        return {"part": part_idx, "url": url, "error": f"page fetch: {e}", "pages": 0}
    if not urls:
        return {"part": part_idx, "url": url, "pages": 0, "note": "no images (maybe absent)"}
    manifest = []
    for i, iu in enumerate(urls, 1):
        ext = re.search(r"\.(jpg|jpeg|png|webp)(?:\?|$)", iu, re.I).group(1).lower()
        ext = "jpg" if ext == "jpeg" else ext
        fn = os.path.join(pdir, f"{i:03d}.{ext}")
        ok = os.path.isfile(fn) and os.path.getsize(fn) > 200
        if ok and not force:
            b = open(fn, "rb").read(8)
            ok = magic_ok(b)
        if not ok:
            try:
                st, data = http_get(iu, referer=url)
                if len(data) < 100 or not magic_ok(data):
                    manifest.append({"file": f"{i:03d}.{ext}", "url": iu, "error": f"bad {len(data)}b"})
                    continue
                tmp = fn + ".tmp"
                open(tmp, "wb").write(data); os.replace(tmp, fn)
            except Exception as e:
                manifest.append({"file": f"{i:03d}.{ext}", "url": iu, "error": str(e)})
                continue
        h = hashlib.sha256(open(fn, "rb").read()).hexdigest()
        manifest.append({"file": f"{i:03d}.{ext}", "url": iu, "bytes": os.path.getsize(fn), "sha256": h})
    good = [m for m in manifest if "sha256" in m]
    return {"part": part_idx, "url": url, "pages": len(urls), "saved": len(good),
            "failed": len(manifest) - len(good), "manifest": manifest}


def chapter_dir(n):
    return os.path.join(ORIG, f"chapter-{n:03d}")


def do_chapter(n, force=False):
    cdir = chapter_dir(n)
    os.makedirs(cdir, exist_ok=True)
    k = n + 1
    p1 = download_part(cdir, 1, f"{BASE}/0_{k}.html", force)
    p2 = download_part(cdir, 2, f"{BASE}/0_{k}_2.html", force)
    man = {"chapter": n, "slug": SLUG, "source_files": [f"0_{k}.html", f"0_{k}_2.html"],
           "parts": [p1, p2], "part1_pages": p1.get("saved", 0), "part2_pages": p2.get("saved", 0),
           "total_pages": p1.get("saved", 0) + p2.get("saved", 0),
           "complete": p1.get("saved", 0) > 0}
    json.dump(man, open(os.path.join(cdir, "manifest.json"), "w"), ensure_ascii=False, indent=1)
    print(f"ch{n}: part1={p1.get('saved',0)}/{p1.get('pages',0)} part2={p2.get('saved',0)}/{p2.get('pages',0)} "
          f"total={man['total_pages']}", flush=True)
    return man


def present_list():
    p = os.path.join(ROOT, "translate-all", "DISCOVERED_CHAPTERS.json")
    if os.path.isfile(p):
        return json.load(open(p))["present"]
    return None


def parse(sel):
    pres = present_list()
    if sel == "all" and pres:
        return [n for n in pres if n >= 69]
    out = set()
    for part in sel.split(","):
        if "-" in part:
            a, b = part.split("-", 1); out.update(range(int(a), int(b) + 1))
        elif part:
            out.add(int(part))
    if pres:
        out = [n for n in sorted(out) if n in pres]
    return sorted(out)


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--chapters", required=True)
    ap.add_argument("--force", action="store_true")
    a = ap.parse_args()
    nums = parse(a.chapters)
    print(f"downloading {len(nums)} chapters: {nums[0] if nums else '-'}..{nums[-1] if nums else '-'}", flush=True)
    for n in nums:
        try:
            do_chapter(n, a.force)
        except Exception as e:
            print(f"ch{n}: ERROR {e}", flush=True)
