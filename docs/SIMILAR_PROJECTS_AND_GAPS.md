# Похожие проекты и разрывы

- **Дата:** 2026-12-18
- **База:** `main` после v1.5.0
- **Цель:** сравнить «Зато Перевели Studio» с открытыми и коммерческими
  инструментами перевода манги/комиксов и зафиксировать, что стоит добавить.

## Короткий вывод

Наш проект сильнее в **нативном десктопе, ручном редакторе и офлайне**:
Tauri/Rust без Python/PyTorch, полноценные слои, история, страничные операции,
Split View, несколько документов, PSD-экспорт, CBZ/ZIP, локальный OCR и
офлайн-перевод. Конкуренты сильнее в **автоматическом пайплайне**: детекция
баблов, manga-специфичный OCR, deep-learning inpainting и автотипографика.

## Сравнение

| Проект | Стек | Детекция текста | OCR | Inpaint | Типографика | Ручной редактор | Batch/headless |
| --- | --- | --- | --- | --- | --- | --- | --- |
| **Koharu 0.125.0** | Rust + Tauri + GPU-рантаймы | ML (панели/баблы/текст/SFX) | manga-OCR/PaddleOCR-VL/Hayai | LaMa/FLUX/Qwen-Image | авто-фит, ruby, RTL, vertical | GPU-canvas, Photoshop-инструменты | selective pipeline + MCP |
| **Зато Перевели Studio** | Tauri v2, Rust, React, Konva | вручную (Crop/OCR-рамка) | Tesseract CLI, CJK/vert | алгоритмический (Telea/NS/patch) | ручная, пресеты, вертикальный текст | да: слои, история, страницы, PSD | нет CLI-очереди |
| [BallonsTranslator](https://github.com/dmMaze/BallonsTranslator) | Python, Qt, PyTorch | deep-модели (CTD/YSG/Koharu) | manga-ocr, mit*, PaddleOCR-VL, OneOCR | LaMa/AOT/PatchMatch | автооценка оригинала, rich-text, эффекты | да | headless-режим |
| [manga-image-translator](https://github.com/zyddnys/manga-image-translator) | Python, PyTorch | DBNet/CRAFT/CTD | mit48px/CTC, KR/EN | LaMa/AOT | авто-рендер, вертикальный текст | базовый ручной UI | CLI + web demo |
| [ImageTrans](https://www.basiccat.org/imagetrans/) | расширение/десктоп | несколько методов | OCR-сервисы | очистка фона | ручная/полуавто | да | пакетная обработка |
| [Manga Translator](https://github.com/cameronkinsella/manga-translator) | Python | простая | OCR + перевод | нет/простая | простая | минимальный | да |

Источники: README BallonsTranslator (features: авто-детекция, OCR, удаление
текста, типы, глоссарии, LLM-контекст/история/vision, headless), README
manga-image-translator (detector/OCR/inpainter/upscaler/translator config),
описания ImageTrans и Manga Translator. Отдельный разбор Koharu 0.125.0
(лицензия MIT/Apache-2.0, инструменты, типографика, pipeline) —
`docs/KOHARU_0_125_0_REVIEW.md`.

## Где мы отстаём

1. **Нет автоматической детекции баблов/панелей.** Пользователь сам рисует
   Crop/OCR-рамку. У BallonsTranslator и manga-image-translator есть
   comic-text-detector/CTD/YSG и авто-обход страницы.
2. **OCR слабее на стилизованном CJK.** Tesseract + вертикальные модели хороши
   для чистого текста, но manga-ocr/PaddleOCR-VL/48px-модели лучше читают
   декоративные глифы, вертикальные колонки и шумные баблы. Цвет/шрифт текста
   не извлекаются.
3. **Inpaint алгоритмический, не deep-learning.** Telea/NS/patch не
   восстанавливают сложные текстуры; LaMa/AOT дают заметно лучшее качество.
4. **Нет автотипографики по баблу.** У нас ручные стили/пресеты и вертикальный
   текст, но нет оценки формы бабла, автоподбора кегля/межстрочного/переносов и
   font matching.
5. **Нет batch/headless CLI.** Нельзя поставить очередь глав и обработать без
   GUI; у конкурентов это есть.
6. **Нет translation memory и истории страниц.** Есть глоссарий, профили,
   `contextLevel` и инструкции, но нет полной памяти проекта/саммари страниц,
   как у BallonsTranslator.
7. **Нет PSD-импорта и JSX-экспорта.** PSD только экспорт; текст в PSD
   растровый.
8. **Нет плагинов/облака/совместной работы.** Всё локально, один пользователь.
9. **Платформы.** Windows/macOS GUI не проверялись в песочнице; updater
   signing не настроен.
10. **Производительность на крайних главах.** Undo/redo упирается в PNG-decode
    (~213 мс на 19 MP), JPEG-срезы — в энкодер `image` (~2,1 с на 6 срезов),
    OCR главы последовательный, peak RSS на 78 MP — ~1,6 ГБ.

### Обновление 2026-12-19

Список выше — снимок на 2026-12-18. Закрыто после него:

- п. 5 «Нет batch/headless CLI» — selective pipeline + `tmanga`
  (`docs/PIPELINE.md`), `range` для очереди страниц, GUI и CLI делят
  `Pipeline::run`;
- п. 8 «Параллельный OCR главы» — `ocr::run_chapter_ocr` (окна страниц,
  `OMP_THREAD_LIMIT=1` для Tesseract), 32,5 с → 12,4 с на 24 фикстурах;
- п. 4 частично — горизонтальные переносы и кинсоку совпадают с Konva
  (`render::wrap_with_measure`); автоподбор по форме бабла и font matching
  по-прежнему не сделаны;
- п. 10 частично — OCR главы больше не последовательный, undo/peak RSS и
  JPEG-энкодер без изменений.
- Форматы: WebP lossless и PDF (DCTDecode, лимит 14400 units) добавлены —
  закрывает K-06/K-07 из обзора Koharu.

## Что рекомендуем добавить (по приоритету)

1. **Опциональный manga-OCR backend** (manga-ocr/PaddleOCR-VL/ONNX) с
   сохранением текущего Tesseract как fallback. Это даст наибольший прирост
   качества на реальных главах.
2. **Опциональная детекция баблов** (comic-text-detector/ONNX) с ручной
   правкой рамок; не заменять ручной режим, а предлагать «распознать всё».
3. **Deep-learning inpainting** (LaMa) как опциональный модуль; оставить
   быстрый алгоритмический режим для слабых машин.
4. **Автотипографика по баблу**: подбор кегля/переносов, вертикальные колонки,
   извлечение цвета/обводки, font matching.
5. **Headless CLI и очередь глав**: `zps --headless --input dir --output dir`
   с профилем манги; переиспользовать существующие команды Rust.
6. **Translation memory**: история переводов по страницам, саммари проекта,
   vision-контекст для LLM.
7. **PSD-импорт/JSX-экспорт** и слой текста, редактируемый в Photoshop.
8. **Параллельный OCR главы** с ограниченным пулом Tesseract-процессов и
   прогрессом; отмена должна убивать текущий процесс.
9. **Более быстрый undo**: raw+zstd снимки с миграцией истории или инкрементные
   патчи вместо полных PNG.
10. **CI GUI** на Windows/macOS и подпись updater.

## Что у нас уже лучше

- Нет Python/PyTorch-стека: один нативный бинарник, быстрый старт, офлайн.
- Полный ручной редактор: слои, фигуры, текст, история, страничные операции,
  Split View, несколько документов, workspace.
- PSD-экспорт, CBZ/ZIP, PNG/JPEG/JPEG-long/mobile, диапазоны страниц.
- Локальный OCR и офлайн-перевод (Argos/CT2), AI-провайдеры, глоссарий,
  профили манги.
- Детерминированные замеры и тесты на Rust (260 тестов).

### Обновление 2026-12-30 (v1.6.4)

- Из практик Koharu/BallonsTranslator внедрён принцип «не оставлять контент за
  границей операции»: `trim` удаляет/обрезает блоки вне контентного bbox,
  `split_page` обрезает блок по половине, в которой находится его центр.
- Повторно пройдены real-тесты: OCR fixtures (parallel == sequential), CJK-wrap,
  autofit, PDF/poppler, parser browser — PASS.
- Остальной backlog не изменился: manga-OCR/PaddleOCR, ML-inpaint, rotate view,
  ruby/emphasis, PDF-импорт, translation memory. Они остаются опциональными:
  проект сознательно держит CPU-only базу без Python/PyTorch.
