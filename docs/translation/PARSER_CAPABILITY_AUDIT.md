# Parser capability audit — twmanga

Branch `release/v1.6.1-quality-closure`, HEAD `a66c39c`. Date 2026-12-23. Live checks
performed from this sandbox (network available).

## 1. Where the parser is
- Library: `src-tauri/src/parser/` — `mod.rs`, `spec.rs`, `sites.rs`, `site_config.rs`,
  `collect.rs`, `download.rs`, `cache.rs`, `postprocess.rs`, `browser.rs`.
- CLI: `src-tauri/src/bin/tmanga.rs` (subcommand `parse`).
- GUI: «Файл → Скачать главу…» → Tauri commands `parser_download` / `parser_cancel`,
  progress event `parser-progress`.
- Engine: `chromiumoxide` (CDP) for page/discovery, `reqwest` for images, `image` for
  post-processing.

## 2. How to run it
```bash
# direct chapter URL (images are in the page; no site JS needed for collection):
tmanga parse --url "https://www.twmanga.com/comic/chapter/shaoshuaimeitianduzaichicu-bianyuewenhua/0_72.html" \
  --out <dir> --headless
# by slug + selector (needs chapter-list discovery):
tmanga parse --slug shaoshuaimeitianduzaichicu-bianyuewenhua --chapters 71-73 --out <dir> --headless
# dry-run:
tmanga parse --slug <slug> --chapters latest:5 --out /tmp/x --dry-run
```
Flags: `--slug`/`--url`, `--chapters` (`70-80`, `latest:5`, `all`, …), `--out`,
`--profile`, `--headed`/`--headless`, `--workers` (6), `--dry-run`, `--json`,
`--split-tall`, `--max-height`, `--merge-full`. Chromium from `/usr/bin/chromium`
or `$CHROME`; profile persisted for cookies/login.

## 3. Sources
- **twmanga.com** only (single-site parser). Live mirrors: `cn.twmanga.com`,
  `tw.twmanga.com`; image CDN: `s1.bzcdn.net`, `s2.bzcdn.net` under
  `/scomic/<slug>/0/<file>-<suffix>/<n>.jpg` (served as `image/webp`).
- Manga identity (verified live): title `少帥每天都在吃醋 — 變月文化 — 包子漫畫`,
  slug `shaoshuaimeitianduzaichicu-bianyuewenhua`. This is the work of chapters 69/70.

## 4. How it gets the chapter list
- `parser::discover` opens the manga page and scrapes `a[href*='/comic/chapter/']`,
  grouping `0_<n>.html` + `0_<n>_2.html` parts and sorting by number.
- **Live finding:** the manga page is a server-rendered Nuxt app that, in static HTML,
  exposes only the **latest** chapter link (`0_372.html`). The full list is JS-rendered,
  so discovery needs the headless browser. Static `curl` sees 1 link; the parser's
  browser pass is required to enumerate.
- **Numbering (verified against live titles):** file `0_{N+1}.html` = chapter N.
  `0_70.html` → 第69話, `0_71.html` → 第70話, `0_72.html` → 第71話. Chapter `N` maps to
  `0_{N+1}.html`; range selector builds URLs directly, so a chapter downloads even if
  absent from the rendered list.

## 5. How it downloads pages
- `collect_part`: prefers DOM `img/amp-img` with natural size, else scroll-to-stabilize,
  else regex over `src/data-src/data-original/data-lazy-src` (AMP fallback).
- `download`: `reqwest` with browser cookies + same-origin `Referer`, up to 6 workers,
  3 retries (`1.5s × attempt`), 200 MB/image cap, atomic `NNN.ext` + rename, resume by
  existing non-zero files. Names are index-based (`001.jpg`) → no `../` traversal.
- `postprocess`: optional `split_tall` (height cap) and `merge_full`.
- `cache`: `chapter_N.json` in `<profile>/cache` → re-runs skip discovery.

## 6. Constraints discovered (live, this sandbox)
1. **Chapter list is JS-rendered**; SSR exposes only the latest chapter. Bulk discovery
   needs the headless browser, not plain HTTP.
2. **Scale:** ~372 chapter files (latest `0_372.html`). A full collection is hundreds of
   chapters / many thousands of pages — acquisition is feasible, but translation cost/time
   (OCR + provider calls per bubble) is large and must be budgeted.
3. **Selector drift risk:** repo docs state DOM selectors were never validated live. Live
   image extraction works via `data-src` regex; discovery selectors need a live browser pass.
4. **Login/captcha:** some chapters may require a session; the parser forbids bypassing
   auth/DRM, and headless cannot solve captcha. This sandbox reached pages anonymously.
5. **Heavy build:** the crate includes offline-MT `ct2rs`/`sentencepiece` (needs `cmake`,
   C++); full builds are memory-heavy and the sandbox restarted during heavy compiles.
   Reinstall apt deps after restarts; `CARGO_TARGET_DIR=/tmp/target`.
6. **Numbering offset** (`N → 0_{N+1}.html`) callers must apply.

## 7. Plan for the full collection
- Acquisition: `tmanga parse --slug <slug> --chapters <range>` (resume-safe), originals to
  `translate-all/Глава_XX/original/`; verify MIME (jpeg/webp), size, page order; per-chapter
  `manifest.json` with SHA256.
- Index: `translate-all/CHAPTER_INDEX.json` with real per-chapter status.
- Translation: existing `chapter69_pipeline` per chapter (OCR `chi_sim` → translate → clean
  → typeset → QA → export PNG/PDF) into `translate-all/Глава_XX/`.
- Safety: originals separate from rendered `pages/`; never overwrite chapter 69/70 results;
  no push/merge/release without owner approval; no secrets printed.
- Scoping: downloading/translating ~372 chapters is a large costly batch. This pass proves
  the real end-to-end path on **new** chapters fetched from the live source and records the
  full index; completing all chapters is a bounded batch to schedule with the owner
  (cost/time), not fabricated here.
