# Independent run: chapter 69 (no manifest)

This directory is the independent test evidence for the automatic localization
pipeline. It was produced from `Глава_69.zip` without a manual manifest:
no manual coordinates, no pre-written translations, no per-page exceptions.

## Contents

- `Глава_69/001.png … 082.png` — final pages.
- `Глава_69.pdf` — 82-page PDF.
- `Глава_69_длинный.png` — long strip 800×40015.
- `report/report.json` — full pipeline report.
- `report/ocr.json` — detected bubbles.
- `report/units.json` — logical dialogue units.
- `report/translations.json` — cached translations.
- `report/glossary.json` — persistent glossary.
- `report/qa.json` — per-region scores and issues.
- `report/qa/<id>_{original,detection,mask,cleaned,final}.png` — diagnostics.

## Reproduce

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cd src-tauri
CH69_CHAPTER=/tmp/ch69_src/Глава_69 \
CH69_OUT=/tmp/ch69_run \
CH69_STAGE=all \
CH69_CROP=smart \
GEMINI_API_KEY=... \
CARGO_TARGET_DIR=/tmp/target \
cargo run --locked --example chapter69_pipeline
```

The final pass in this directory reused the automatic OCR/translation cache
after the Gemini free-tier daily quota was exhausted; the cache was produced by
the same pipeline, not by hand. See `docs/LOCALIZATION_TRANSFORMATION_REPORT.md`.

## What is intentionally left untranslated

16 bubbles are restored to their original pixels because Tesseract read only a
part of the bubble and cleaning would have left the remaining line under the
translation or damaged the bubble outline. They are listed in `qa.json` as
regions without a translation. This is the honest OCR ceiling, not a silent
success.
