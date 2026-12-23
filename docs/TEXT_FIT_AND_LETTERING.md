# Text fit and lettering

`src-tauri/src/textfit.rs`.

## Goal

No translated character outside the real bubble interior. The engine works on a
polygon, not a rectangle.

## Algorithm

1. Build the bubble polygon (magic-wand interior contour in the pipeline, or an
   inscribed ellipse fallback).
2. Find the largest axis-aligned safe rectangle inside the polygon:
   grid over row bands, intersect the horizontal spans of every sampled row.
3. Subtract padding; wrap by words (Latin words stay whole, CJK per character).
4. Try font sizes from max to min; a word wider than the safe area rejects the
   size instead of breaking the word.
5. Check total height; produce the text block rectangle; verify every edge sample
   is inside the polygon.
6. Report `fits=false` with `reason` (`word_too_wide`, `too_tall`,
   `block_outside_polygon`, `min_size`) instead of truncating.

## Adaptation order (as implemented)

word-safe wrapping → safe rectangle → line spacing from the style → font size
down to `min_size`. Shorter wording is a translation-side option, not a silent
font shrink.

## Rendering

- Balsamiq Sans (bundled, full Cyrillic) with DejaVu fallback; glyph coverage is
  validated per string.
- Real font metrics are used both by the renderer and by `textfit` verification.

## Verified

Chapter 70 curated: **23/23 bubbles fit inside the polygon**, 0 missing glyphs.
Unit tests: rectangle, ellipse, narrow bubble, long word (`word_too_wide`), CJK
wrap, inscribed rect containment.

## Open

- The renderer still writes into a rectangle; polygon clipping at draw time is
  not implemented, only polygon-aware *choice* of the safe box.
- Vertical bubbles and completely arbitrary concave outlines need more test data.
- Page 62 outline erosion is a cleaning issue, not a fit issue.
