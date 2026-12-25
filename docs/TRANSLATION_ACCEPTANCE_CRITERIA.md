# Translation acceptance criteria

Chapter 70 (`proba/original/Глава_70`, 85 pages) is the regression set. Original
images are never modified; outputs go to `proba/final/` and `proba/report/`.

## Must-have (blocking)

1. No `.notdef`/box glyphs on any rendered page. Verified automatically: every
   character in `items.json` is covered by Balsamiq Sans or DejaVu; plus a visual
   sample. `docs/MASTER_TRANSLATION_ISSUE_REGISTRY.md` TR-001.
2. PDF and PNG are consistent (same renderer, 85 PDF pages, long PNG 800×41041).
3. Dialogue bubbles are translated; credits/watermarks/logos/SFX are not.
4. Cleaning does not paint white rectangles over art or leave a grey ghost in a
   flat bubble (control pages 12, 20, 23, 35, 74).
5. Text stays inside the bubble, no mid-word breaks, readable size.
6. Known control pages pass visual review: 11, 12, 19, 20, 22, 23, 29, 35, 36,
   44, 45, 46, 54, 57, 74.

## Should-have

7. Cross-page bubbles are one logical reply (pages 22, 45–46, 12 top).
8. Reading order follows the language (zh/ko LTR, ja RTL).
9. Translation context uses neighbouring replies; glossary keeps names.
10. QA flags are written per reply (`untranslated_cjk`, `truncated`, `fragment`,
    `too_short`, `ocr_noise`, `idiom_miss`) with a `needsReview` list.

## Metrics

From `proba/report/report.json`:

- `quality.untranslated_cjk` → 0 (except intentional names).
- `quality.truncated` → 0.
- `quality.fragment` → 0 (genuine source cuts may remain and must be listed).
- `quality.too_short` → 0.
- `quality.ocr_noise` → 0.
- `ocr.classification` shows the kinds actually seen.
- `crossPage.merged` / `crossPage.boundaryRegions` show cross-page handling.
- `quality.needsReview` lists every flagged reply with page/id/source/target.

`N/N translated` is **not** acceptance: it only means every detected region got a
translation.

## Verification commands

```bash
# unit tests for classification/order/cross-page/QA
cd src-tauri && CARGO_TARGET_DIR=/tmp/target cargo test --lib --locked manga::

# full lib suite
cd src-tauri && CARGO_TARGET_DIR=/tmp/target cargo test --lib --locked

# chapter run (models are not bundled; API key from the environment)
cd src-tauri && CARGO_TARGET_DIR=/tmp/target \
  CH69_CHAPTER=../proba/original/Глава_70 CH69_OUT=/tmp/ch70 \
  CH69_STAGE=all CH69_KIND=gemini \
  CH69_BASE=https://generativelanguage.googleapis.com \
  CH69_MODEL=gemini-3.5-flash-lite CH69_FONT="Balsamiq Sans" \
  CH69_LANG=chi_sim CH69_API_KEY="..." \
  cargo run --quiet --example chapter69_pipeline
```

## Honest limits

- Tesseract cannot read some small/stylised glyphs and multi-part or cross-page
  bubbles; boundary OCR and linking are partial.
- Automatic "residual CJK" OCR is noisy (it reads Cyrillic as CJK); remnants are
  confirmed visually.
- SFX are intentionally not translated.
- ML OCR (PaddleOCR/manga-ocr) is not in `main`; A.1 is on `release/ml-ort`.
