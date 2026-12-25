# Koharu 0.125.0 — разбор и что перенять

- **Источник:** `https://github.com/koharu-rs/koharu`
- **Тег:** `0.125.0`, commit `3b83dab22345d70d4b403b771dd952760c301e32`
- **Лицензия:** MIT OR Apache-2.0 (код можно заимствовать с attribution)
- **Стек:** Rust + Tauri, GPU-рантаймы (CUDA/ROCm/Metal/Vulkan), локальные
  GGUF/ONNX-модели, CEF/GPU-canvas, PDF/PSD/CBZ.
- **Масштаб:** ~7 100 звёзд, 20+ workspace-крейтов.

## Что есть у Koharu

По README 0.125.0 и исходникам:

- Проекты из PNG/JPEG/WebP/AVIF/JPEG XL, архивов и **PDF**; длинные вебтуны
  режутся на страницы; ICC-профили конвертируются в sRGB.
- Галерея встроенных манга-сайтов (у нас нет и не планируется).
- **Selective pipeline**: detection / OCR / translation / inpainting отдельно,
  на страницу или проект (`koharu-pipeline/src/stages`).
- Детекция панелей, баблов, текста и SFX; OCR JP/CN/KR/EN; локальные GGUF и
  облачные LLM; генеративный inpainting (LaMa/FLUX/Qwen-Image и др.).
- GPU-canvas с Photoshop-инструментами: **Marquee, Lasso, Magic Wand, Block,
  Color Picker, Draw, Eraser, Remove, Clone Stamp, Pan, Rotate**, давление пера.
- Типографика: авто-подгонка, font fallback, вертикальный CJK, ruby, RTL,
  переносы; rich-text и сохранённые стили.
- Экспорт: PNG, JPEG, WebP, AVIF, JPEG XL, CBZ, PDF, слоистый PSD.
- Reader (книга по две страницы), proofreading, MCP-сервер/агентный workflow.

## Что реально стоит перенять (по приоритету)

### 1. Инструменты выделения (M, высокий UX-эффект)
- **Magic Wand** (`koharu-canvas/src/settings.rs`): выделение пикселей по цвету
  с допуском. У нас есть `fill_flood` (заливка), но нет выделения по цвету.
- **Lasso/Marquee** у нас уже есть (`Tool::lasso`, `rect`, `ellipse-select`).
- **Clone Stamp** у нас уже есть (`stamp`); **Color Picker** — `pipette`.
- **Rotate View** (поворот только вида, не страницы) — полезно для
  горизонтальных страниц; у нас нет.
- **Pen pressure** — нет; требует планшетного ввода в Konva/WebView, отдельная
  задача.

### 2. Типографика (M, высокий эффект качества)
Koharu `koharu-renderer/src/text`:
- `fit.rs` — многоступенчатая подгонка: целые слова → уменьшение → переносы →
  half-size + inset → best-fit; никогда не рвёт слово без дефиса.
- `breaks.rs`/`lines.rs` — переносы и балансировка строк.
- `ruby.rs`, `emphasis.rs`, `shape.rs` — ruby, акценты, текст по фигуре.
- `fonts` — font fallback.
У нас есть автоподгонка (`lib/textMetrics.ts` + `render.rs`), вертикальный
текст и пресеты, но нет ruby, RTL, переносов по словарю и текста по фигуре.

### 3. Selective pipeline + headless (M/L)
`koharu-pipeline` делит этапы на `detect`, `recognize`, `translate`,
`inpaint`. У нас OCR/перевод/экспорт уже разделены командами, но нет
единого «запустить только этап на странице/проекте» и headless-очереди.
Это даст:
- бенчмарки по этапам без GUI;
- batch-обработку глав;
- основу для CI-прогонов.

### 4. Форматы (S/M)
Koharu экспортирует WebP/AVIF/JXL/PDF и импортирует PDF. У нас PNG/JPEG/CBZ/PSD.
Дешёвые шаги:
- **PDF-экспорт** (страницы как изображения в PDF) — S/M, одна новая
  зависимость.
- **WebP-экспорт** — S, `image`/`webp` уже почти есть.
- **PDF-импорт** — M, нужен растеризатор (hayro/pdfium), тяжелее.
- **PSD-импорт** — L, отдельный парсер; у нас только экспорт.

### 5. Проект и превью (S/M)
Koharu `.khr` хранит вложенные изображения/превью. У нас `.zpproj` — папка с
`project.json`, `clean.png`, `original.jpg`. Можно добавить превью-файл и
версию формата, но текущий формат уже переносим и атомарен.

### 6. Метрики качества (S)
Koharu использует критерии/бенчмарки; TOWA — «пиксельная порча 23.15% → 1.50%»
и «−60% времени». Нам стоит добавить метрику качества inpainting (PSNR/SSIM
на синтетических масках) и OCR CER к существующим бенчмаркам.

## Что не копировать

- **GPU/ML-стек** (torch/llama/diffusion, CEF/GPU canvas, модели на десятки
  гигабайт): у нас позиционирование «быстро на CPU, без обязательного GPU».
  ML-этапы — только опционально и с CPU-fallback.
- **CEF/GPU-canvas**: наша архитектура Konva/WebView; перенос потребует
  переписать фронтенд.
- **Встроенную галерею манга-сайтов** — юридически и продуктово не наша зона.
- **Модели и веса** — лицензии моделей отдельные; проверять перед добавлением.

## Backlog внедрения (черновик)

| ID | Практика | Куда | Эффект | Сложность | Статус |
| --- | --- | --- | --- | --- | --- |
| K-01 | Magic Wand (выделение по цвету) | `CanvasStage`, новый backend-командный mask | UX очистки | M | done (antialias — K-01b) |
| K-02 | Rotate View | `CanvasStage`/viewport | удобство | S | new |
| K-03 | Переносы/балансировка строк | `render.rs`, `textMetrics.ts` | качество текста | M | done для горизонтали (кинсоку как в Konva); балансировка строк — нет |
| K-04 | Ruby/emphasis/font fallback | `render.rs` | CJK-качество | M | new |
| K-05 | Selective pipeline + headless | новый `pipeline.rs`/CLI | batch/CI | M | done |
| K-06 | PDF-экспорт | `exporter.rs`, UI | формат | S/M | done (`pdf.rs`, DCTDecode, лимит 14400) |
| K-07 | WebP-экспорт | `exporter.rs`, UI | формат | S | done (lossless) |
| K-08 | Превью проекта/версия `.zpproj` | `project.rs` | UX/совместимость | S | new |
| K-09 | Метрика качества inpainting | бенчмарк | качество | S | new |
| K-10 | PDF-импорт | `archive.rs`/`stitcher.rs` | формат | M | new |

## Наши дифференциаторы

- Нативный Rust/Tauri без Python/PyTorch и без обязательного GPU.
- Полный ручной редактор: слои, история, страницы, Split View, multi-document.
- Атомарные записи, отмена экспорта, офлайн-OCR/MT, PSD-экспорт.
- Детерминированные CPU-оптимизации (raw-буферы, span-склейка, параллельный
  экспорт, только неизвестные пиксели в inpaint).
