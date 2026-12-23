# Visual QA

`src-tauri/src/visualqa.rs` + the pipeline report.

## Checks

- **Page diff** (`compare_pages`): changed fraction, mean absolute difference,
  diff bbox between the original page and the rendered page.
- **Cleaning damage** (`cleaning_damage`): changed pixels outside every allowed
  text box (bubble box + 32 px). Cross-page bubbles are included through their
  intersection with the page.
- **Glyph coverage** (`missing_glyphs`): characters the chosen font cannot draw.
- **Containment** (`text_inside_polygon`): every edge sample of the text block
  lies inside the bubble polygon.
- Pipeline extras: missing translations, QA flags, text-fit misses.

## Results

- Chapter 70 curated: **85 pages, 0 damage flags, max 0.0015**; text fit 23/23;
  0 missing glyphs.
- Automatic run: see `report_auto`; source-level misses are listed separately.

## Known blind spots

1. **Outline erosion** (page 62): the change is inside the bubble's allowed box,
   so the changed-pixel metric does not flag it. A contour-difference check is
   needed.
2. **Semantic errors**: QA does not judge translation meaning; it is geometric
   and source-relative.
3. **OCR source corruption**: QA compares the translation to the recognised
   text; if OCR is wrong, QA can be clean (automatic chapter-70 run: 0 flags,
   4 missed bubbles).
4. Allowed boxes are generous (+32 px); small cleaning errors near a bubble edge
   can hide inside them.

## Separation of metrics

Report clearly separates:

- curated manifest result (23/23, human-checked),
- automatic result (27 found, 4 misses, 6 noise),
- rendering/lettering result (fit, glyphs, damage).

`N/N translated` is not completeness of detection.
