# Архитектура проекта

Manga Translation Studio — Tauri v2 (Rust backend + React 19/TypeScript frontend).
UI вызывает Tauri-команды; те же модули использует headless pipeline `tmanga` и
пример `examples/chapter69_pipeline.rs`.

## Слои

| Слой | Модули | Ответственность |
| --- | --- | --- |
| Импорт | `stitcher`, `parser`, `archive` | декодирование, склейка, `page_infos` |
| Страницы | `page_analysis` | smart crop, blank/duplicate/split, deskew, page kind |
| Vision | `vision` | тип региона, reading order |
| OCR | `ocr` | Tesseract CLI, multi-pass, TSV, фильтрация |
| Диалог | `dialogue` | логические реплики, межстраничная склейка, speaker |
| Перевод | `ai`, `translation`, `glossary`, `offline_mt` | провайдеры, промпты, review, глоссарий |
| Очистка | `cleaner` | маска текста, локальная заливка, inpainting, Magic Wand |
| Lettering | `render` | переносы/кинсоку, метрики, авто-кегль |
| Экспорт | `exporter`, `pdf`, `psd`, `archive` | PNG/JPG/WebP/PDF/CBZ/PSD |
| QA | `qa` | счётчики, отдельные оценки, overlay-диагностика |
| Pipeline | `pipeline` | TOML job, DAG, стадии, CLI |
| UI | `src/components/editor/*` | редактор, панели, Split View |

## Поток данных

```
folder/zip → stitcher → page_analysis → crop → stitched RGB
          → ocr → vision → dialogue units → glossary/translation/review
          → cleaner → render items → exporter/pdf → QA
```

Координаты холста и объектов — глобальные по склеенной ленте. `PageInfo` хранит
`y/height/width`; OCR-регионы и блоки пересчитываются в глобальные координаты.

## Инварианты

- Оригинальные изображения не изменяются: crop/clean пишут только в выходной
  каталог или `Document.clean`.
- `page_analysis` не обрезает полосу, если в ней есть foreground (проверка
  каждой удаляемой полосы).
- Перевод выполняется по `DialogueUnit`, а не по физическому боксу.
- Закреплённую запись глоссария нельзя заменить молча.
- PDF и PNG используют один renderer (`render::render_items`).

## Хранение

- Проект: `*.zpproj` (original.png/clean.png/items/meta).
- Recovery: `session.json` + `autosave.zpproj` в `ZPS_DATA_DIR`.
- Пайплайн: `<out>/report.json`, `ocr.json`, `translations.json`, `units.json`,
  `glossary.json`, `qa.json`, `qa/*.png`.
- Глава 70 — regression dataset в `proba/`.

## Связанные документы

`PIPELINE.md`, `SMART_PAGE_PROCESSING.md`, `OCR_AND_VISION.md`,
`TRANSLATION_ENGINE.md`, `IMAGE_CLEANING_AND_LETTERING.md`,
`EXPORT_AND_COMPOSITION.md`, `QUALITY_ASSURANCE.md`, `DEVELOPMENT_GUIDE.md`.
