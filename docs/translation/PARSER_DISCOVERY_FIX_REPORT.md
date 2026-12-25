# Parser discovery fix report — twmanga

Branch `release/v1.6.1-quality-closure`. Date 2026-12-23. Nothing pushed.

## Problem
`tmanga parse --slug … --chapters all|latest:N` failed: `parser::discover` scrapes
`a[href*='/comic/chapter/']` from the manga page, but the live site is **AMP**: the
server-rendered HTML contains only the latest chapter link (`0_372.html`); the chapter
list is hydrated by a JS `amp-list` + `.pager`. So DOM discovery is not viable as written.

## Discovery fix (reliable, source-of-truth)
Added `scripts/dev-env/discover_twmanga.py` — verifies every chapter directly:
- chapter `N` is file `0_{N+1}.html` (confirmed: `0_70`→第69話, `0_71`→第70話, `0_72`→第71話);
- fetch only first 4 KB via HTTP `Range`, read `<title>…第N話…</title>`;
- a chapter is "present" **only if HTTP 200 AND the title matches 第N話**; otherwise "missing".
- No fabricated entries; 404s are recorded as gaps.

### Result (range 1–380)
- **present = 268**, contiguous main block **1–271** with **3 gaps: 200, 201, 233**;
- **272–380 = 404** (missing). The manga page's `0_372.html` link is stale — the latest
  *available* chapter is **271**.
- Full data: `translate-all/DISCOVERED_CHAPTERS.json` (per-number http, title, status, gaps).

This corrects the earlier "~371 chapters" estimate to **268 real chapters (1–271, gaps 200/201/233)**.

## Additional parser defect found and fixed: single-URL cache collision
`tmanga parse --url …` treated every direct URL as chapter index **0**, so the URL cache
`<profile>/cache/chapter_0.json` was reused across different chapters → chapters 72–75 were
downloaded as **byte-identical copies of 71** (verified: page `020.webp` SHA256 equal for
71 and the buggy 72; page `001.webp` is a shared banner, which masked it at first).
- **Fix:** run each chapter with an isolated `--profile .twmanga-profile/Глава_${N}` so the
  cache key is not shared. After the fix, chapter 72 page `020.webp` SHA256 differs from 71
  (`74bfb0c8…` vs `308cabff…`) — real content. The batch orchestrator uses this.
- This is a genuine bug in the existing parser's single-URL path; a proper Rust fix would key
  the cache by the actual chapter number parsed from the URL (or disable cache for `--url`).

## Verification (no fabrication)
- Discovery: live scan of 380 URLs, title-validated; gaps listed.
- Cache fix: byte-hash comparison of the same page across chapters (differ after fix).
- `DISCOVERED_CHAPTERS.json` is the authoritative list used by `CHAPTER_INDEX.json`.

## Still open
- Rust `discover` selector not patched (scan script is the working path); patching the Rust
  DOM selector for AMP/`amp-list` remains a follow-up.
- Tiny blank pages (≤ ~0.5 KB, e.g. 800×50) are dropped by the parser's min-size filter; the
  orchestrator does not yet auto-restore them (only ch71 was manually completed).

## CRITICAL second finding: chapters are 2 parts (1/2 + 2/2)
Every chapter title carries `(1/2)` / `(2/2)`, and the source has two files per chapter:
`0_{N+1}.html` (part 1) **and** `0_{N+1}_2.html` (part 2). Examples (live):
- `0_70` = 第69話(1/2) ~50 imgs, `0_70_2` = 第69話(2/2) ~41 imgs;
- `0_72` = 第71話(1/2) ~50 imgs, `0_72_2` = 第71話(2/2) ~43 imgs.

`tmanga parse --url` fetches **only part 1**, so a "chapter" from `--url` is ~half the chapter.
Consequences:
- Chapters 72–75 produced in the pilot are **part 1/2 only → incomplete** (marked as such;
  not counted as ready).
- Chapter **71 was redone with both parts** into one sequence (47+41 = 88 pages) — the correct
  approach; the pipeline rendered 88 pages, 33 bubbles (4 cross-page), 33/33 translated.
- Chapter 69 originals downloaded from `0_70.html` are likewise **part 1 only (48 pages)**;
  part 2 (`0_70_2.html`, ~41 pages) is still needed for a full ch69 original set.

**Fix for the orchestrator:** per chapter fetch BOTH `0_{N+1}.html` and `0_{N+1}_2.html`,
then concatenate in order (part1 pages, then part2 pages re-numbered after the offset), and
only then run the pipeline. `scripts/dev-env/batch_translate.sh` must be extended to do this
(currently `--url` single-part). This is the top follow-up before any bulk run.
