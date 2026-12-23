# Acceptance: universal engine pass

Date: 2026-12-22. Branch: `integration/universal-engine` (base
`integration/translation-quality` / `6d4d0c0`). No push, no merge.

## What was added

- `chapter.rs` — ChapterMap, page kinds, strip↔page coordinates (4 tests).
- `smart_crop.rs` — border detection, protected boxes, modes, proposals (6 tests).
- `textfit.rs` — polygon-aware fit, inscribed safe rectangle, containment (6 tests).
- `visualqa.rs` — page diff, cleaning damage, glyph coverage, containment (5 tests).
- Pipeline stages: chapter map, smart-crop proposals, text-fit verification,
  visual QA; `chapter_map.json`, `crop_proposals.json`, `visual_qa.json`.
- 13 architecture/process documents and updated registry/skill.

## Tests

`cargo test --lib --locked`: **378 passed, 0 failed, 38 ignored**. The 38 ignored
are external-resource tests (OCR fixtures, offline MT models, PDF/poppler, PSD,
real chapter/AI/soak/benchmarks); none are new logic disabled to get green.

## Chapter 70 — curated manifest (human-checked)

- 23/23 bubbles translated, 0 QA flags.
- **Text fit: 23/23 inside the bubble polygon**, 0 missing glyphs.
- **Visual QA: 85 pages, 0 damage flags, max 0.0015**.
- ChapterMap: 85 pages (57 Comic, 25 Illustration, 3 Credits).
- Smart crop: 12 proposals, 73 rejected, **not applied**.
- Output: 85 PNG, 85-page PDF, long PNG 800×41041; pages byte-identical to the
  previous curated render (engine stages do not change pixels here).

## Chapter 70 — automatic (no manifest)

- 27 bubbles, 27/27 translated, 2 cross-page, 3 re-OCR, cleaned 23/27.
- **Missed 4 manifest bubbles:** pages 29, 52, 58, 62.
- **6 noise boxes:** pages 8, 10, 17, 46, 51, 75.
- **Text fit: 22/27** (5 misses: pages 8, 21, 28, 54, 75 — long words/too tall).
- QA flags: **0** — false negatives on a corrupt OCR source.
- Visual QA: 85 pages, 0 damage flags, max 0.0028.

This is the honest automatic baseline: it is not equivalent to the curated result.

## Chapter 69 — automatic (second regression set)

- 82 pages, 34 bubbles, 34/34 translated, 2 cross-page, 1 re-OCR, cleaned 29/34.
- ChapterMap: 82 pages (73 Comic, 7 Illustration, 2 Credits).
- Smart crop: 8 proposals, 74 rejected (proposal only).
- **Text fit: 26/34** (8 misses, all `word_too_wide` at 11 px).
- QA flags: 1 `fragment`, 1 `truncated`; no untranslated CJK.
- Visual QA: 82 pages, 0 damage flags, max 0.0040.
- Evidence: `proba/report/chapter69_auto_report.json`,
  `chapter69_auto_visual_qa.json`, `chapter69_auto_chapter_map.json`.

Chapter 69 is a second chapter but was used in earlier baselines, so it is a
regression set, **not a blind test**.

## Verified / partial / open

- VERIFIED: chapter assembly coordinates; smart-crop safety on unit fixtures;
  polygon text fit on chapter 70 curated (23/23); visual QA on 85 pages;
  chapter-70 curated output; chapter-69 automatic run completed.
- PARTIAL: smart crop is proposal-only; text fit uses a magic-wand contour with
  ellipse fallback and renders into a rectangle; automatic OCR recall; visual QA
  does not catch page-62 outline erosion or corrupt OCR sources.
- OPEN: real panel detection/panel reading order; ML OCR (PaddleOCR/manga-ocr);
  crop application with coordinate remapping; full 85-page human review;
  independent blind chapter (no such chapter was available in the repo).

## Known defects kept honest

- **Page 62:** two small bubble-outline gaps after cleaning; not caught by the
  changed-pixel metric (change inside the allowed box).
- Automatic runs miss real bubbles and include noise; QA flags stay empty.
- Text-fit failures are reported (`fits=false`) instead of overflowing; the
  renderer is not polygon-clipped.

## Verdict

The architecture now separates chapter context, per-page OCR, logical replies,
polygon-aware lettering and visual QA, and it is reproducible. It is **not** a
finished universal engine: the automatic path still depends on ML OCR for
recall, and crop application/panel detection/outline protection remain open.
Merge to `main` is not requested; nothing was pushed.

## Revision after the external audit (2026-12-22)

The audit of `1eae26d` confirmed the architecture and found real gaps between
diagnostics and processing. This revision closes the four blocking ones.

### 1. Visual QA metric

`cleaning_damage` no longer returns a single ratio. It returns
`DamageReport { pagePixels, changedPixels, changedOutside, outsideOfChanged,
pageAreaFraction }`, so "outside of changed" and "outside of page area" can no
longer be confused.

The page-62 failure (outline eaten *inside* the allowed box) is invisible to any
area metric, so `visualqa::erased_ink` now counts originally dark pixels that
became light **outside the lettering boxes**. That is the check the pipeline
flags on; `erasedInkInsideLettering` is reported separately as the expected
removal of the source text. The pipeline pads the boxes by the cleaner's own
4 px (+1 for antialiasing) and by the page-seam overlap, otherwise legitimate
cleaning of a bubble that starts on the next page looks like damage.

`contour_preservation` (polygon edge sampling) stays as a library API with
tests, but the pipeline does not use it: a magic-wand interior can be smaller
than the bubble, and then the *original lettering* sits outside the polygon and
every sample looks like a lost outline (page 12: 44/44 false losses).

### 2. TextFit drives the renderer

- `textfit::fit_text_with` takes the line height from the caller;
  `render::layout_text` returns size, line height, lines and block box using the
  renderer's own wrap rules.
- `render::draw_text_item` honours a `lines` array verbatim and does not
  re-wrap. The pipeline passes `FitResult.lines`, `.size` and `.rect` straight
  into the item, so the checked layout is the drawn layout.
- After building each item the pipeline renders its layer and checks every glyph
  pixel against the bubble polygon (`visualqa::glyph_ink_inside`):
  **23/23 items, 0 ink pixels outside the polygon**.
- `text_layout.json` records size, lines, rect and polygon for each bubble.
- `fits = false` still draws the minimum-size layout (so the reader sees the
  text) and is reported in `layout.overflow`; it is not claimed as verified.

### 3. Polygon geometry

`rect_inside_polygon` is now exact: corners inside **and** no polygon edge
enters the rectangle's open interior (Liang–Barsky clip). Checking only proper
edge crossings missed notches whose whole boundary lies inside the rectangle.
`inscribed_rect` validates every candidate with that test instead of shrinking a
sampled result. `Polygon::validate` rejects self-intersecting, degenerate and
non-finite outlines, and `bubble_polygon` falls back to the ellipse when the
magic-wand contour fails validation.

### 4. ChapterMap

The map is built right after import (before OCR), validated
(`overlaps`, `gaps`, `strip_y + height` overflow, zero sizes), and used for
cross-page placement: both the automatic merge and the curated manifest split
the union with `split_rect_across_pages` and give the text to the page with the
largest part. Translation context is still built from the current batch; using
the whole chapter sequence is open.

### 5. Report semantics

`textFit` now has `total`, `checked`, `fits`, `misses`, `skipped`,
`missingFont`, so a bubble without a usable font is counted instead of silently
shrinking the denominator.

### Verification

- `cargo test --lib --locked`: **391 passed, 0 failed, 38 ignored** (+13 new).
- `cargo fmt --check`: PASS. Clippy: only the pre-existing warnings.
- Chapter 70 curated manifest, full run: 23/23 fit, 23/23 drawn, 0 missing
  glyphs, **0 ink outside**, visual QA 85 pages, **0 damage flags**,
  `maxOutsideOfChanged 0.0000`, `maxPageAreaFraction 0.0000`, `erasedInk 0`.
- Output vs previous curated render: 63/85 pages byte-identical (the pages
  without text); the 22 text pages changed because the block is now the fitted
  rectangle. Page 62 no longer overflows the bubble.
- New tests: concave spike, self-intersecting/degenerate polygons, strip gaps
  and overflow, crop bounds, damage inside an allowed box, evaluated-vs-drawn
  lines, glyph ink outside, erased ink.

### Still open (unchanged by this revision)

- Renderer draws into the verified rectangle, not clipped to an arbitrary
  polygon; protection is verification, not clipping.
- OCR recall QA (precision/recall against independent annotation) absent.
- Panel detection / reading order absent; smart crop is proposal-only and its
  confidence is a heuristic, not calibrated.
- No blind chapter: chapter 69 is a regression set, not a blind test.
