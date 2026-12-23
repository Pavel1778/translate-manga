# Final system audit

Date: 2026-12-23. Branch: `integration/universal-engine-rc` (local, not pushed).

## Readiness levels

| Level | State | Evidence |
|---|---|---|
| **Engine verified** | mostly | 392 lib tests, geometry/text-fit/QA units, curated chapter 70 run |
| **Application verified** | partial | `analyze_chapter` command + “Анализ главы…” dialog (chapter map, crop proposals); the OCR/translation/lettering pipeline still runs headless |
| **Chapter verified** | chapter 70 | 85 pages rendered, PDF 85 pages, page-by-page visual review of control pages; automatic OCR ceiling documented |

## Architecture (as implemented)

- **Chapter**: `chapter.rs` builds `ChapterMap` before OCR, validates overlaps/gaps/
  overflow, and is used for cross-page placement (`split_rect_across_pages`).
- **Dialogue**: `manga.rs` classifies text, sorts reading order (ja RTL, zh/ko
  LTR), links cross-page replies and emits QA flags. `DialogueUnit` is the shared
  unit written to `dialogue_units.json`; the pipeline also re-ranks bubbles with
  `sort_reading_order`.
- **OCR**: Tesseract only, parallel pages + block passes + re-OCR; text passes
  through `clean_text`/`is_noise_line` (watermarks simplified + traditional).
- **Translation**: provider batch (`ai::translate_batch`) or local Argos
  (`CH69_KIND=offline`, zh→en→ru); one QA retry per automatic reply; optional
  traceable post-edit file (`CH69_TRANSLATIONS_EDIT`).
- **Cleaning**: `erase_text_region` inside the OCR box; `cleaner::protect_border_ink`
  restores border-connected long/large dark components (bubble outline, artwork),
  with three regression fixtures.
- **Lettering**: one layout (`textfit::fit_text_with` + `render::layout_text`),
  lines passed verbatim to the renderer, post-render glyph ink checked against
  the polygon.
- **QA**: `DamageReport`, `erased_ink` outside lettering, contour preservation
  API, page diff, glyph coverage; reports per page.

## Verified

- Chapter 70 curated OCR + offline MT + post-edit: 23/23 translated, 23/23 fit,
  0 missing glyphs, 0 ink outside the polygon, 0 erased ink outside lettering,
  0 damage flags, PDF 85 pages.
- Border-ink protection keeps the page-62 bubble outline intact (visually
  checked); the previous “0 damage” claim was false because the outline was
  erased inside the OCR box.
- `analyze_chapter` returns a valid chapter map and proposals on a synthetic
  two-page chapter.

## Partial / open

- OCR recall is unmeasured; no exhaustive ground truth. The manifest is a
  partial annotation (23 bubbles), not detection recall.
- No PaddleOCR/Manga-OCR; no OCR router.
- Smart crop is preview-only; applying it does not remap objects yet.
- Panel detection and panel reading order are absent.
- The app exposes chapter map + crop proposals, not the full OCR→lettering
  workflow; `pipeline_run` remains the TOML path.
- No blind chapter: chapters 69/70 were used for tuning.
- Smart-crop has a reversible `CropTransform` with round-trip tests, but the
  app does not apply crops yet.
- WindowViewer: auto-fit no longer overwrites a user zoom; the test asserts the
  mirrored-pane invariant instead of a pre-click value.

## Known duplication / debt

- `is_cjk` exists in `manga`, `render`, `textfit` and the pipeline (×2).
- Two `Rect` types (`smart_crop` u32, `textfit` f32) and two page models
  (`PageInfo`, `PageNode`).
- `contour_preservation` is library API but not used by the pipeline.
- `manga::LogicalReply` is used by tests and `DialogueUnit::from_reply`, but the
  pipeline builds units from its own `Bubble`; unifying them is still open.
- `render::fit_font_size` and `layout_text` coexist; the pipeline uses
  `layout_text`/`textfit`, other callers still use `fit_font_size`.

## Data safety

- Originals are never overwritten: outputs go to a separate directory.
- The pipeline writes `chapter_map.json`, `crop_proposals.json`, `ocr.json`,
  `text_layout.json`, `dialogue_units.json`, `translations.json`, `items.json`,
  `visual_qa.json`, `report.json`, `pages/`, `pdf/`.
- No push, merge or PR was performed.
