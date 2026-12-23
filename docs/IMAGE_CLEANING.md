# Image cleaning

## Current

`cleaner::erase_text_region` (remote line):

- builds a stroke mask (brightness + local "light around" check);
- fills with the local background;
- expands over connected dark components to remove thick strokes;
- rejects dark/noisy boxes (mean luma <120 or mask >50% over complex art) and
  records them for manual review.

`cleaner::clean_text_region` (local line, not used in the integrated pipeline)
is an alternative: near-neutral dark mask, flat-bubble repaint, diffusion for
textured areas.

## Verification

- Chapter 70: 23/23 curated boxes cleaned.
- Visual QA compares the rendered page with the original and counts changed
  pixels outside text boxes: **0 pages above 1%**, max 0.15%.
- Page 62: two small **outline gaps** remain (cleaning touched the bubble arc).
  This is a real defect; the visual QA metric does not catch it because the
  change is inside the bubble's allowed box.

## Open

- Outline protection: keep a thin band around the bubble contour out of the
  cleaning mask.
- Compare Telea / Navier-Stokes / ML inpainting on a fixture set.
- Detect cleaning damage by comparing the contour, not only changed-pixel
  fraction (the page-62 blind spot).
- Original/Cleaned preview in the app.
