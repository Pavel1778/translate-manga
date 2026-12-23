# Manual ground truth (chapter 70)

Three independent annotations are required. They are **not** interchangeable:

| Task | Ground truth | Produces |
| --- | --- | --- |
| Bubble detection | hand-drawn bubble boxes/contours | bubble precision / recall / F1 |
| Text detection | hand-drawn text boxes (not OCR) | text precision / recall / F1 |
| Recognition | hand transcript | CER / WER |

## Status

`validation_report.json` → **`ok`**: 22 pages, 17 text regions, 0 errors.

Source: `proba/report/manifest.json` (23 bubbles whose text was verified by hand
during the curated run), imported by `scripts/dev-env/import_manifest_gt.py`.
Every imported page is marked `annotation_scope: "text_only"` and every bubble
`bubble_bbox_confirmed: false`, because the manifest annotates **text boxes**,
not bubble contours. This is ground truth for text detection and recognition,
**not** for bubble detection.

6 boxes could not be mapped onto the source pages and are excluded; they are
listed with their coordinates in `needs_correction.json`. The 10 manual
templates (pages 3, 10, 11, 12, 13, 20, 21, 22, 36, 40) remain for hand
annotation of bubble contours.

## Selected pages (not the first ten)

`selection.json` records the reason for each page. The choice covers different
conditions, derived from the detection density of the baseline run:

| Page | Why |
| --- | --- |
| 11, 20, 12, 13 | dense multi-bubble pages (10–14 detections) |
| 21, 36 | medium density, mixed layout |
| 10, 22 | a single large bubble |
| 3, 40 | zero detections — art pages that must stay empty |

Pages with vertical text and SFX are **not** in this sample yet; add them
manually if needed.

## How to annotate

1. Open the source page (`proba/original/Глава_70/NNN.webp`) in any viewer.
2. For each balloon: `bubbles[].bbox = [x, y, w, h]` in **source image pixels**.
3. For each text block inside it: `text_regions[].id`, own `bbox`, `language`,
   and either `transcript` or `"unreadable": true`.
4. One balloon may hold several text regions (separate ids).
5. Keep `reading_direction` `rtl` for this chapter unless the page differs.
6. Run the validator:

```bash
python3 scripts/dev-env/validate_ground_truth.py proba/validation/ground_truth
```

Exit code 1 means errors; the report lists them with page/region ids.

## Validator checks

- required fields and types, `bbox` = `[x,y,w,h]` with positive area;
- box inside the image, text box inside its bubble (±4 px);
- unique ids across the page (bubble and text ids share one namespace);
- `language` in `zh|ja|ko|en|unknown`; `kind` in the known set;
- transcript or `unreadable: true` (never both silently);
- warning when two text regions of one bubble overlap (IoU > 0.3);
- report status: `invalid` / `pending` (no bubbles yet) / `ok`.

## Rules

- Never copy OCR boxes into this directory: the metric would measure the OCR
  against itself.
- Unreadable text is a valid annotation (`unreadable: true`), not a gap.
- An empty page is a valid annotation only for art pages; mark it in `notes`.
- Any change to the sample must be recorded in `selection.json`.
