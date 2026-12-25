# Panel and bubble detection

## Bubbles (implemented)

- Remote pipeline detects bubble-like regions from OCR boxes validated against
  the page (light, uniform interior with dark strokes).
- The engine adds a **real interior polygon**: for each bubble box it finds a
  light seed near the centre, runs a contiguous magic-wand fill, and builds a
  polygon from per-row mask spans. Tiny/letter-hole masks fall back to an
  inscribed ellipse (area/width/height checks).
- The polygon feeds `textfit` (safe rectangle + containment) and `visualqa`
  (text inside outline).

## Panels (not implemented)

- No verified local panel model is integrated. Page/panel structure is heuristic
  (`chapter.rs` page kinds) and reading order is page-level.
- Candidate models are listed in `docs/MANGA_OCR_RESEARCH.md`; a model and its
  licence must be verified before integration.
- Consequence: panel-aware reading order and panel-aware crop protection are
  **OPEN**.

## Bubble detection with ML (branch only)

- `release/ml-ort` has the A.1 RT-DETR detector (`bubble`, `text_bubble`,
  `text_free`, 11 MB int8) behind `--features ml`. It is not merged into `main`.
- Planned: use `text_bubble` as OCR seeds and `bubble` as the clean/interior
  mask; then the polygon engine can consume a real contour instead of the
  magic-wand approximation.

## Verified

Chapter 70: 23/23 curated bubbles have a polygon; text fit 23/23 inside; 0
missing glyphs. Automatic run: 27 bubbles, with misses/noise (see OCR doc).
