# CJK Zero Pass — design (evidence-based)

Branch `release/v1.6.1-quality-closure`. Nothing pushed.

## Why this pass is required (proof)
`untranslatedCjk=0` in `report.json` counts pipeline **items**, not pixels. Re-OCR of the FINAL
rendered pages (`scripts/dev-env/cjk_zero_scan.py`) shows real residual Chinese:
- chapter **71**: first 60 rendered pages → **15 pages with CJK, 239 CJK chars**.
- Cause: **dark / textured / spiky bubbles** (and some rejected OCR regions) are intentionally
  NOT repainted by the cleaner (it refuses to risk damaging art), so the original Chinese stays.

So the collection is **not** Chinese-free yet. This pass closes it.

## Tool: audit (done)
`scripts/dev-env/cjk_zero_scan.py` — Tesseract `chi_sim` TSV over each `pages/*.png`; writes
`translate-all/CJK_AUDIT.json` per chapter: `{pages, cjk_pages, cjk_chars, fragments:[page ->
[{left,top,w,h,conf,text}]]}`. This is the authoritative "is there Chinese left" check.

## Pass algorithm (per dirty chapter)
For each page with residual CJK fragments:
1. **Locate bubbles**: map each CJK fragment box to the chapter's translated bubble
   (`translations.json` + `ocr.json`/`items.json` by IoU/containment). The translation text for
   that bubble already exists (e.g. ch71 33/33 translated).
2. **Classify background**: sample the bubble fill around the fragment (mean luma inside box
   border). `light` (white bubble) vs `dark` (black/spiky) vs `textured`.
3. **Safe erase (stroke-limited, not rectangular)**:
   - build a *glyph mask* = pixels in the box that differ strongly from the local bubble fill
     (white strokes on dark, dark strokes on light);
   - repaint only those stroke pixels with the sampled local fill color (median of non-stroke
     neighbours), dilated by 1 px, **inside the box only**; never fill the whole rectangle
     (protects art and bubble outline).
   - for `textured`: fall back to small-radius content-aware fill; if the fill would change more
     than a small fraction of non-stroke pixels → skip (exception).
4. **Render Russian** in that box (color = contrast against fill: white text on dark bubble, black
   on light), using `textfit` with the existing verified layout; if it cannot fit → shrink within
   limits, else mark exception.
5. **Re-verify**: re-OCR the page; require `cjk_chars == 0` for that page (or only allow chars that
   are legitimate leftover SFX explicitly whitelisted).
6. **Record**: `CJK_AUDIT.json` updated; page/chapter status `cjk_clean` or `cjk_exception`
   (exception list = fragments that could not be safely removed, with page+box+reason).
   Exceptions are never faked to pass.

## Status model additions
`ready` requires, in addition to current checks: `cjk_chars == 0` on all final pages and no
exceptions. Otherwise `needs_manual_review` / `cjk_exception`.

## Order of work (owner)
1. Let the main batch finish translating all available chapters (queue running, checkpointed).
2. Run `cjk_zero_scan.py` over all chapters → list of dirty chapters/fragments.
3. Run the CJK-Zero pass (algorithm above) on dirty chapters; re-audit to zero (or explicit
   exception list).
4. Re-export PDFs for changed chapters; regenerate `SHA256SUMS`, `CHAPTER_INDEX`, reports.

## Engine work still needed (honest)
Steps 3–4 (stroke-limited repaint for dark/textured bubbles + contrast-aware RU placement) require
a new engine routine (color-aware inpaint + placement). Not implemented in this pass; the audit,
coordinates and translations needed are in place.

## Engine attempt result (implemented, measured) — safety first
`scripts/dev-env/cjk_engine.py` (dark white-on-dark erase + contrast RU) implemented, mapped by
OCR box (fixed 1-based page). First naive run **damaged** a page (filled art, RU offset) — I
**reverted ch71 from `pages_pre_engine`** and hardened the engine:
- background-uniformity guard: `ring std > 40` → SKIP (never paint over art);
- mask fraction ≤ 0.30; draw on the crop (offset bug fixed).
Re-run on ch71: the 3 dark, on-page translated bubbles have box bg **std 86 / 98 / 108** →
**all safely skipped**, 0 processed, **0 damaged pages**. Conclusion: the rectangular OCR boxes
over spiky/dark bubbles include artwork, so safe auto-inpaint is not possible with them. A correct
dark-bubble pass needs a **bubble polygon/mask** (pipeline `place`/polygon or a text detector),
then stroke-mask inpaint + contrast RU. That is the concrete remaining engine task; it is not
faked and no artwork was left damaged.
