#!/usr/bin/env python3
"""Discovery for twmanga.com AMP chapters (see docs/translation/PARSER_DISCOVERY_FIX_REPORT.md).

The site is AMP with a JS `amp-list`/pager; the Rust parser's DOM selector does not match
the live SSR HTML (only the latest chapter link is server-rendered). This scan discovers
chapters reliably: chapter N is file 0_{N+1}.html; fetch first ~4 KB (HTTP Range) and read
the <title>…第N話…</title>. A chapter is "present" only if HTTP 200 AND the title matches.

Usage: discover_twmanga.py [slug] [maxK] [out.json]
"""
import json
import re
import sys
import time
import urllib.error
import urllib.request

UA = "Mozilla/5.0 (X11; Linux x86_64) Chrome/120"
DEFAULT_SLUG = "shaoshuaimeitianduzaichicu-bianyuewenhua"

# file index k  =>  chapter number (0_70.html => 第69話)
_TITLE_RE = re.compile(r"<title>\s*第\s*(\d+)\s*[話话]\s*(.*?)</title>")


def number_for_file(k: int) -> int:
    """Chapter number served by file 0_{k}.html (verified k=70->69, 71->70, 72->71)."""
    return k - 1


def parse_chapter_title(html: str):
    """Return (chapter_number, subtitle) if the page is a chapter, else None."""
    m = _TITLE_RE.search(html or "")
    if not m:
        return None
    return int(m.group(1)), m.group(2).strip()


def chapter_url(slug: str, k: int) -> str:
    return f"https://www.twmanga.com/comic/chapter/{slug}/0_{k}.html"


def fetch_head(url: str, timeout: int = 20):
    req = urllib.request.Request(url, headers={"User-Agent": UA, "Range": "bytes=0-4096"})
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:
            return r.status, r.read(4096).decode("utf-8", "replace")
    except urllib.error.HTTPError as e:
        return e.code, ""
    except Exception as e:  # network
        return -1, f"ERR:{e}"


def discover(slug: str, max_k: int):
    chapters, gaps = [], []
    for k in range(2, max_k + 2):          # 0_2.html .. 0_{maxK+1}.html
        n = number_for_file(k)
        code, html = fetch_head(chapter_url(slug, k))
        parsed = parse_chapter_title(html)
        present = code == 200 and parsed is not None and parsed[0] == n
        title = (f"第{parsed[0]}話 {parsed[1]}" if parsed else "")
        rec = {"number": n, "file": f"0_{k}.html", "url": chapter_url(slug, k),
               "http": code, "title": title, "status": "present" if present else "missing"}
        chapters.append(rec)
        if not present:
            gaps.append({"number": n, "http": code, "title": title})
        print(f"{n:4d} {code} {'OK ' if present else 'MISS'} {title[:40]}", flush=True)
        time.sleep(0.15)
    present = [c["number"] for c in chapters if c["status"] == "present"]
    return {"slug": slug, "scanned_range": [1, max_k], "present_count": len(present),
            "present": present, "gaps": gaps, "chapters": chapters}


def main(argv):
    slug = argv[1] if len(argv) > 1 else DEFAULT_SLUG
    max_k = int(argv[2]) if len(argv) > 2 else 380
    out = argv[3] if len(argv) > 3 else "translate-all/DISCOVERED_CHAPTERS.json"
    doc = discover(slug, max_k)
    json.dump(doc, open(out, "w"), ensure_ascii=False, indent=2)
    print(f"\nDONE present={doc['present_count']} gaps={len(doc['gaps'])} -> {out}")


if __name__ == "__main__":
    main(sys.argv)
