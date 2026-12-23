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
