# Universal translation engine — architecture and status

Status: 2026-12-22, branch `integration/universal-engine` (base
`integration/translation-quality` / `6d4d0c0`). Not pushed.

## The model

The engine treats a chapter as **one logical space** but never OCRs one giant
bitmap:

1. **Chapter Assembly** builds `ChapterMap` (page order, kinds, strip offsets)
   and keeps every original page's coordinates.
2. **Local analysis** runs per page / per bubble region: OCR, classification,
   cross-page union for cut bubbles, panel/bubble geometry.
3. **Logical replies** are translated with chapter context, then projected back
   onto the original pages.
4. **Lettering** fits text inside the real bubble outline, and **Visual QA**
   checks the rendered pages against the originals.

This is variant **В** from the specification: restore page/fragment integrity
first, then build the chapter-level context, then translate — but OCR remains
local.

## Implemented on this branch

| Module | What it does | Status |
|---|---|---|
| `chapter.rs` | `ChapterMap`, page kinds, strip↔page coordinate round-trip, cross-page rect split | Implemented, unit-tested |
| `smart_crop.rs` | uniform border detection, protected boxes, modes, confidence, proposal/reject | Implemented, unit-tested; **proposals only** in the pipeline (no destructive crop) |
| `textfit.rs` | polygon (incl. concave mask contour) text fit, exact containment, inscribed safe rect, word-safe wrap, size/spacing adaptation, `fits` reason; `fit_text_with` takes the renderer line height | Implemented, unit-tested |
| `visualqa.rs` | page diff, `DamageReport` (changed / outside / outside-of-changed / page area), erased ink outside lettering, glyph coverage, polygon containment, rendered glyph ink | Implemented, unit-tested |
| `manga.rs` | text classification, reading order, cross-page reply model, QA flags | Implemented, unit-tested |
| Remote pipeline | bubble-first OCR, image validation, cross-page union, re-OCR, manifest, `erase_text_region`, Balsamiq Sans | Kept as the base |

## Pipeline stages now

Import → page stats → chapter map → per-page/bubble OCR (parallel) → refinement
→ cross-page union/re-OCR → classification → **chapter map report** →
**smart-crop proposals** → translation (context + glossary) → **polygon text-fit
verification** → QA flags → cleaning → lettering → export → **visual QA**.

## Verified on chapter 70 (curated manifest)

- 23/23 bubbles translated, 0 QA flags.
- **Text fit: 23/23 inside the bubble polygon**, 0 missing glyphs.
- **Visual QA: 85 pages, 0 damage flags, max 0.0015** changed pixels outside
  text boxes.
- `chapter_map.json`: 85 pages; kinds 57 Comic, 25 Illustration, 3 Credits.
- `crop_proposals.json`: 12 pages with a safe crop proposal, 73 rejected.

## Automatic run (no manifest)

- Chapter 70: 27 bubbles, 27/27 translated; **missed 4** manifest bubbles
  (29/52/58/62), **6 noise** boxes (8/10/17/46/51/75); text fit 22/27; QA flags 0
  (false negatives on corrupt OCR); visual QA 0 damage.
- Chapter 69: 82 pages, 34 bubbles, 34/34; text fit 26/34; QA 1 fragment,
  1 truncated; visual QA 0 damage.

These are tracked separately from the curated result. The automatic path is
**not** claimed universal.

## Open / not tested

- Real panel detection (ML) is not integrated; page/panel types are heuristic.
- Bubble polygons come from the light-interior mask; concave/very complex
  bubbles may fall back to an ellipse.
- Smart crop is proposal-only; applying it to the chapter strip is not wired.
- Full 85-page human review is not re-done here.
- Independent non-chapter-70 validation is partial (chapter 69 is a second
  regression set, but it was used in earlier baselines).
- ML OCR (PaddleOCR v5 zh/ko, then manga-ocr ja) remains the next step for the
  automatic path.
