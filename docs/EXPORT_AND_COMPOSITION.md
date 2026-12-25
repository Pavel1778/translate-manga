# Экспорт и композиция

## Форматы

`exporter::export_pages`: PNG, JPG, WebP (lossless), CBZ/ZIP, PSD (растровые
слои), PDF (`pdf::export_pdf_pages`). `export_chapter_v2` — длинная лента.
PDF: одна страница манги = одна PDF-страница, JPEG `/DCTDecode`, `MediaBox`
≤14400 units (выше — split, шире — scale).

## Порядок и типы страниц

- Natural sort в stitcher/pipeline; `range` — 1-based окно.
- `page_analysis` определяет Cover/Title/Credits/Blank/Content. Cover/Title/
  Credits/Blank не обрезаются; Blank можно не OCR-ить.
- Оригинальные страницы сохраняются; экспорт пишет только в `out`.
- PNG/PDF/long PNG используют один renderer (`clean` + items).

## Настройки

`ExportOptions`: format, max_height, quality, scale, zip, page_start/page_end,
mobile_width, text_boost, page_wise. Для PDF quality — JPEG-качество.

## QA экспорта

`pdfinfo`/`pdfimages` проверяют число страниц и `/DCTDecode`; PNG-размеры
сравниваются с page_infos. `qa::ChapterQa::composition` учитывает blank,
duplicates и order notes.

## Ограничения

- PDF не lossless (JPEG внутри), без текстового слоя/метаданных.
- PSD-импорт не поддерживается.
- Cover/credits определяются эвристикой, не по OCR-заголовку.
