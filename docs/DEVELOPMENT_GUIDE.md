# Development Guide

## Сборка

```bash
npm ci
npm test
npm run build
cd src-tauri
export PATH="$HOME/.cargo/bin:$PATH"
CARGO_TARGET_DIR=/tmp/target cargo fmt --check
CARGO_TARGET_DIR=/tmp/target cargo test --locked
CARGO_TARGET_DIR=/tmp/target cargo build --release --locked --example chapter69_pipeline
```

`tauri::generate_context!()` требует `dist/`; создайте `dist/index.html` в чистой
песочнице.

## Структура

- `src-tauri/src/{page_analysis,vision,dialogue,translation,glossary,qa}.rs` — новые
  слои; не дублировать их логику в UI.
- `src-tauri/src/pipeline/{config,stage,runner}.rs` — стадии; `StitchStage`
  применяет smart crop.
- `src-tauri/examples/chapter69_pipeline.rs` — полный headless E2E.
- `proba/` — regression dataset; `proba/report/manifest.json` — проверенные
  облачка главы 70.

## Правила

- Не менять оригиналы; писать только в `out`.
- Новый OCR/переводчик/модель — через существующий trait/конфиг.
- Промпты и quality checks — в `translation.rs`, не в UI.
- Для нового типа региона обновить `RegionKind`, `is_translatable`, `qa`.
- Для ML-модели документировать источник/лицензию/размер/CPU/память в
  `OCR_AND_VISION.md`; не добавлять большие бинарники в git.
- Перед push: fmt, tests, secret scan, diff.

## Тесты

`cargo test --locked --lib page_analysis:: vision:: dialogue:: glossary:: translation:: qa::`.
E2E: `CH69_CHAPTER=... CH69_OUT=... CH69_STAGE=all GEMINI_API_KEY=... \
cargo run --release --locked --example chapter69_pipeline`.
# Development guide

## Layout

- `src-tauri/src/ocr.rs` — Tesseract, TSV parsing, region merging.
- `src-tauri/src/chapter.rs` — `ChapterMap`, page kinds, coordinate mapping.
- `src-tauri/src/manga.rs` — classification, reading order, cross-page linking,
  QA flags.
- `src-tauri/src/smart_crop.rs` — border detection and crop proposals.
- `src-tauri/src/textfit.rs` — polygon-aware text fitting.
- `src-tauri/src/visualqa.rs` — page diff, damage, glyphs, containment.
- `src-tauri/src/cleaner.rs` — `erase_text_region`, inpainting, magic wand.
- `src-tauri/src/render.rs` — fonts, glyph validation, wrapping, item rendering.
- `src-tauri/examples/chapter69_pipeline.rs` — headless chapter run.

## Adding an OCR engine

1. Keep the `OcrRegion` contract (`id`, `page_index`, `x/y/w/h`, `text`,
   `confidence`, `language`, `order`).
2. Return page-local boxes; the pipeline adds the page offset.
3. Put pure preprocessing/postprocessing in testable functions.
4. Add an ignored end-to-end test guarded by an env var and a model path.
5. Never make a paid API mandatory; keep Tesseract as fallback.

## Adding a bubble polygon source

Return a closed polygon in page-local coordinates; feed it to
`textfit::fit_text` and `visualqa::text_inside_polygon`. Fall back to the current
magic-wand/ellipse if unavailable.

## Tests

```bash
cd src-tauri
CARGO_TARGET_DIR=/tmp/target cargo test --lib --locked
CARGO_TARGET_DIR=/tmp/target cargo test --lib --locked chapter::
CARGO_TARGET_DIR=/tmp/target cargo test --lib --locked smart_crop::
CARGO_TARGET_DIR=/tmp/target cargo test --lib --locked textfit::
CARGO_TARGET_DIR=/tmp/target cargo test --lib --locked visualqa::
```

## Rules

- Do not change original page images.
- Do not silently drop a bubble; flag it.
- Do not claim universal quality from one chapter or from green tests.
- Keep curated manifest results separate from automatic results.
- Do not push/merge without owner approval.
