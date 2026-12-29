---
name: manga-translation
description: Rules for the Manga Translation Studio scanlation pipeline — what text to translate, reading order, cross-page replies, Chinese-to-Russian quality, glossary, QA, cleaning and typesetting. Use when working on OCR, translation, bubble detection, inpainting or chapter acceptance in this repository.
---

# Manga translation skill

Use this skill for any work on the scanlation pipeline (OCR → understanding →
translation → cleaning → typesetting) in this repository. It records rules and
known failures so they survive across agent sessions.

## Ground truth

- Registry: `docs/MASTER_TRANSLATION_ISSUE_REGISTRY.md` (add `TR-###` rows; never
  delete history).
- Rules: `docs/MANGA_TRANSLATION_QUALITY_GUIDELINES.md`.
- Architecture: `docs/TRANSLATION_PIPELINE_ARCHITECTURE.md`.
- Acceptance: `docs/TRANSLATION_ACCEPTANCE_CRITERIA.md`.
- Research: `docs/MANGA_OCR_RESEARCH.md`.
- Chapter 70 regression set: `proba/original/`, outputs `proba/final/`,
  diagnostics `proba/report/`. Never modify originals.

## What to translate

- Translate SPEECH, THOUGHT, NARRATION, MESSAGE, SIGN when it carries plot value.
- Do not translate WATERMARK, LOGO, site names, scanlation credits, DECORATION;
  SFX only by explicit choice.
- Never decide from characters alone: use geometry, bubble-like shape, page
  position and neighbours. A low-confidence bubble-like region goes to a second
  pass, not the bin.

## Reading order and cross-page

- zh/ko: top-to-bottom, left-to-right; ja: right-to-left; panels (when available)
  order bubbles before page order.
- A bubble cut by a page boundary is one logical reply: OCR a strip across the
  cut and translate once. Do not translate the halves independently.

## Translation

- Natural literary Russian, not word-for-word; keep emotion and register.
- Keep names/terms consistent (glossary + transliteration).
- Do not invent text for damaged OCR; translate the readable part and flag it.
- QA flags: `untranslated_cjk`, `truncated`, `fragment`, `too_short`,
  `ocr_noise`, `idiom_miss`. Retry once, then report. Never rewrite in a loop.

## Typesetting and cleaning

- Balsamiq Sans (bundled, full Cyrillic) + DejaVu glyph fallback.
- Word-safe wrapping; no mid-word breaks; text inside the bubble, off the tail.
- Cleaning: dark neutral glyph mask only; flat bubbles repaint the dilated glyph
  mask; textured areas small diffusion; never fill a loose rectangle over art.

## Known limits (do not regress)

- Tesseract misses small/stylised glyphs and multi-part/cross-page bubbles.
- Boundary OCR + linking is partial (pages 19/22/45–46/57).
- ML OCR (PaddleOCR v5 zh/ko, then manga-ocr ja) is the next step; A.1 detector
  lives on `release/ml-ort`, not `main`.
- `N/N translated` means detected regions, not all bubbles. Report missed ones.

## Verification

- `cargo test --lib --locked manga::` for classification/order/linking/QA.
- Full run: see `docs/TRANSLATION_ACCEPTANCE_CRITERIA.md`.
- Verify glyph coverage, PDF/PNG consistency, control pages 12/19/22/23/29/35/
  45/46/54/57/74, and `report.json` quality counters.
- Do not claim VERIFIED without a real render or a passing test.


## Universal engine modules (2026-12-22)

- `chapter.rs`: build `ChapterMap` first; keep original page coordinates;
  `chapter_to_page` / `page_to_chapter` / `split_rect_across_pages`.
- `smart_crop.rs`: propose crops only; never remove protected boxes; reject
  low-confidence/aggressive crops. Do not apply before a preview.
- `textfit.rs`: fit text into the real polygon via the largest inscribed
  rectangle; word-safe wrapping; reduce size/spacing; `fits=false` instead of
  overflow or truncation.
- `visualqa.rs`: page diff and cleaning damage outside text boxes; glyph
  coverage; polygon containment. Cross-page bubbles count on both pages.
- Curated manifest and automatic run are different metrics; never quote the
  curated 23/23 as automatic quality.
- Known: page 62 outline erosion is not caught by the changed-pixel metric; QA
  cannot see a corrupt OCR source.
