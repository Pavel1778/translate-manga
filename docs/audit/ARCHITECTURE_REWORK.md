# Architecture rework (2026-12-22)

## Goal

Move the localization engine out of `examples/` into the path the application
actually runs, and make every number it reports describe the pixels that end up
in the output.

The product path is `Pipeline::run` (`src-tauri/src/pipeline`): it is what
«Файл → Запустить pipeline…» (`pipeline_run`) and the `tmanga` CLI execute. The
stages below are therefore reachable from the UI without new screens.

## Data flow after the rework

```
stitch   pages + page_analysis (crop, blank, exact duplicate, similar, kind)
detect   manual boxes | vision::detect_bubbles  -> TextBlock[]
         reading order per page (vision::reading_order, jpn = RTL)
ocr      parallel OCR of non-duplicate pages; duplicates reuse canonical text
         vision::classify -> kind; only clearly non-dialogue regions are dropped
translate dialogue::build_units -> ai::translate_batch (glossary, context)
         optional independent review pass; glossary.apply_locked
         writes dialogue_units.json + translations.json
mask     magic_wand
inpaint  telea / ns
typeset  erase original strokes per block, fit font, skip unreadable text
qa       ChapterQa -> qa.json (honest cleaning/lettering/translation scores)
export   png/jpg/cbz/psd/webp/pdf
```

## Changes

### `src-tauri/src/qa.rs`

- New `CleaningStats { attempted, succeeded, incomplete, rejected, rolled_back }`.
- `ChapterQa::from_parts` takes `CleaningStats` instead of a bare rejected count.
- `cleaning = succeeded / attempted` (1.0 only when nothing needed cleaning, and
  the basis says so). A rolled-back region can never count as cleaned.
- `lettering = rendered / translated`; skipped regions are reported as
  `lettering_skipped`, never as overflow.
- `rendered` is counted explicitly; problems list rollbacks and unlettered
  translations.

### `src-tauri/src/page_analysis.rs`

- `RectF` (validity, intersection) and `PageTransform`
  (`from_analysis`, `with_target_width`, `to_source`, `to_output`) — crop and
  resize now have an explicit, tested coordinate mapping.
- `duplicate_of` is assigned only for **byte-identical** pages; perceptual
  near-duplicates get `similar_to` and are reported but never reused, because
  a small text change would otherwise leak the canonical page's dialogue.

### `src-tauri/src/pipeline/*`

- `detect`: `mode = "auto"` runs `vision::detect_bubbles` per page; both modes
  are ordered by `vision::reading_order` for the configured language.
- `ocr`: skips duplicate pages and copies the canonical blocks; `classify_blocks`
  records `vision::RegionKind`; empty OCR and clearly non-dialogue regions are
  counted separately. Uncertain regions are kept for review.
- `translate`: real provider support (`ollama`, `openai`, `openrouter`,
  `anthropic`, `gemini`) with `model`, `base_url`, `api_key_env`, `context`,
  `review`. Blocks are grouped into `DialogueUnit`s, the glossary is loaded from
  `glossary.json`, instructions come from `translation::build_instructions`,
  locked entries are applied, and the optional review pass rewrites the draft.
  Writes `dialogue_units.json` and `translations.json`.
- `typeset`: `clean = true` (default) erases the original strokes inside each
  block before drawing; `auto_fit` uses `render::fit_font_size`; a block whose
  fitted size falls below 10 px is not drawn and is reported.
- `qa` (new stage): writes `qa.json` from the page analysis, blocks and cleaning
  stats, including missing-glyph counting via the real font.
- `runner`: loads `glossary.json` and the OCR language into the job context.

### `examples/chapter69_pipeline.rs`

Updated to the new `ChapterQa::from_parts` contract; rolled-back bubbles are no
longer reported as cleaned.

## Deliberate non-changes

- No new OCR engine was added: Tesseract remains the only real engine. A router
  without installed models would be a fake feature.
- No ChapterMap structure was invented; `PageTransform` covers the coordinate
  requirement for crop/resize.
- The editor UI was not redesigned; the pipeline options are reachable through
  the existing job TOML.
