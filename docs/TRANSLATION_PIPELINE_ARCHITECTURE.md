# Translation pipeline architecture

Status: describes the headless chapter pipeline at `main` = `d09aca1` + the
translation-quality work. The app's Tauri commands use the same library modules.

## Stages

1. **Import / stitch** — `stitcher::stitch_folder` builds one vertical strip;
   `page_infos` keeps `(page_index, y, width, height)`.
2. **Page structure** — per-page crops; no panel model yet.
3. **Bubble/text detection** — default: Tesseract page segmentation; optional:
   A.1 RT-DETR detector on `release/ml-ort` (`text_bubble`/`text_free`/`bubble`).
4. **OCR** — Tesseract (or the optional ML engine); line boxes from
   `recognize_region` tighten each region.
5. **Classification** — `manga::classify` → `TextKind` + confidence + `translate`.
6. **Region linking** — `manga::link_cross_page` joins regions split by a page
   cut; a boundary-strip OCR pass reads bubbles that neither page can read alone.
7. **Logical replies** — one reply = one `LogicalReply` (ids, union box,
   page_start/page_end) converted back to an `OcrRegion` for the rest of the
   pipeline.
8. **Translation** — `ai::translate_batch` with neighbour replies as context,
   glossary, and strict instructions; JSON payloads unwrapped.
9. **QA** — `manga::qa_flags`; one retry for broken replies; flags and
   `needsReview` written to `report.json`.
10. **Cleaning** — `cleaner::erase_text_region` (stroke-only mask in a light
    bubble, local background fill; dark/noisy regions are rejected for review).
11. **Typesetting** — `render.rs` (Balsamiq Sans + DejaVu fallback, word-safe
    fit, padding, centring).
12. **Export** — page-wise PNG/JPEG/CBZ/mobile + long strip; PDF assembled from
    the same rendered pages.

## Data model

- `OcrRegion` — physical OCR box + text + confidence + page index.
- `LogicalReply` — one or more physical regions, union bbox, page span.
- `TextClass` — kind, `is_text`, `is_bubble`, OCR confidence, `translate`,
  reason.
- `QaFlag` — id, flags, source, target (in the report).

The boundary between stages is data, not control flow: OCR/translation/cleaning/
rendering stay decoupled, so an engine can be swapped without touching the
others.

## Module map

| Concern | Module |
|---|---|
| OCR | `src-tauri/src/ocr.rs` |
| Classification, reading order, cross-page linking, QA flags | `src-tauri/src/manga.rs` |
| Translation providers / batch / glossary | `src-tauri/src/ai.rs` |
| Cleaning/inpainting | `src-tauri/src/cleaner.rs` |
| Typesetting | `src-tauri/src/render.rs` |
| Export | `src-tauri/src/exporter.rs`, `pdf.rs`, `psd.rs` |
| Headless chapter run | `src-tauri/examples/chapter69_pipeline.rs` |

## Implemented vs planned

Implemented on `main`:

- heuristics classification + reading order + cross-page linking + QA flags
  (unit-tested in `manga.rs`);
- bubble union OCR across page cuts, re-OCR of weak bubbles and the curated
  manifest in the headless pipeline; classification + QA flags;
- Balsamiq Sans + glyph fallback, artwork-safe cleaning, word-safe fitting.

Planned (not claimed as done):

- ML OCR (PaddleOCR v5 for zh/ko, then manga-ocr for ja) — A.1 detector is on
  `release/ml-ort`;
- panel detection and panel-aware reading order;
- whole-chapter translation memory and a dedicated editorial QA pass;
- pixel-level overflow assertions and a full visual-regression suite.

## Failure policy

- Never silently drop a bubble; low-confidence bubble-like regions go to a
  second pass or `needsReview`.
- Never invent text for damaged OCR; translate the readable part and flag it.
- Never rewrite a translation in a loop to make a metric green.


## Universal engine extension (2026-12-22)

New stages and modules added on `integration/universal-engine`:

- `chapter.rs` — `ChapterMap`, page kinds, strip↔page coordinates.
- `smart_crop.rs` — border detection and protected-content crop proposals
  (proposal-only; not applied).
- `textfit.rs` — polygon-aware text fitting with a safe inscribed rectangle and
  containment verification.
- `visualqa.rs` — page diff, cleaning damage outside text boxes, glyph coverage,
  polygon containment.

Pipeline order is now: import → page stats → **chapter map** → per-page/bubble
OCR → validation/refinement → cross-page union/re-OCR → classification →
**smart-crop proposals** → translation (context + glossary) → **text-fit
verification** → QA flags → cleaning → lettering → export → **visual QA**.

The curated manifest and the automatic run stay separate metrics.

Restored after the integration audit (branch `integration/universal-engine-rc`):

- `manga::sort_reading_order` is applied to the final bubbles (ja → right-to-left,
  zh/ko → left-to-right), so reading order is no longer an accident of OCR order;
- the QA retry pass (`needs_retry` over `manga::qa_flags`) re-translates only
  automatic replies, never curated manifest entries, and at most once;
- `DialogueUnit` is the shared dialogue model written to `dialogue_units.json`
  (ids, page span, rect, text, translation, kind, QA flags, status);
- the OCR noise filter keeps the watermark list (simplified + traditional) and
  drops CJK lines that are mostly Latin or a few glyphs on artwork.
