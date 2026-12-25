# Зато Перевели Studio 1.5.2

Дата: 2026-12-20. Платформа: Linux (DEB, AppImage). Windows/macOS GUI не
проверялись; Windows проверяется только CI-сборкой.

## Новое

- **Selective pipeline (K-05):** TOML-джобы, DAG-валидация, стадии
  `stitch/detect/ocr/translate/mask/inpaint/typeset/export`; CLI `tmanga`
  (`run`/`validate`/`stages`, `--json`, `--dry-run`, `--jobs`) и GUI
  «Файл → Запустить pipeline…» используют один `Pipeline::run`.
- **Magic Wand (K-01):** `cleaner::magic_wand` (tolerance, contiguous/global).
- **Парсер глав twmanga:** Rust-порт Python/Playwright — селектор глав
  (`70-80,latest:5`), auto-discovery, умный сбор изображений, кэш URL,
  параллельное скачивание с resume/ретраями/лимитами, split/merge. CLI
  `tmanga parse` и GUI «Файл → Скачать главу…» с прогрессом и отменой.
  Chromium не бандлится — используется установленный Chrome/Chromium.
- **WebP lossless (K-07)** и **PDF (K-06):** PDF — одна страница на страницу
  манги, JPEG внутри (`/DCTDecode`), лимит `MediaBox` 14400 units.
- **`range = [start, end]`** в job: окно страниц после естественной сортировки.
- **Параллельный OCR главы:** окна `min(threads, 8)`, `OMP_THREAD_LIMIT=1` для
  Tesseract (без него параллельные процессы были до 20× медленнее).
- **Типографика:** переносы и кинсоку как в Konva `wrap="word"`, CJK и длинные
  слова режутся посимвольно; авто-подгонка считает те же переносы.

## Исправлено

- **P0, лимит проекта:** `save_project` не проверял лимит загрузки (250 МП) и
  мог создать неоткрываемый проект. Теперь проверка выполняется до записи.
- Windows-тест порядка страниц сравнивал разделитель пути (поймано CI).
- Tesseract OpenMP spin-wait: одиночный вызов 0,49 → 0,125 с.

## Проверка

- Rust 326 (325 lib + 1 CLI), 37 ignored; clippy 0; fmt PASS.
- Frontend 449; `tsc` и `build` PASS.
- CI 4/4, включая `windows-latest`.
- Реальные прогоны: OCR главы 32,5 → 12,4 с на 4 vCPU (регионы совпадают);
  PDF проверен `pdfinfo`/`pdfimages`/`pdftoppm`; парсер — локальный HTTP-сайт и
  локальный Chromium (dry-run, скачивание, split 5000→4000+1000, merge,
  resume); soak 10 циклов (RSS 74→82 МБ); лимит проекта — фикстуры
  `header-250m*.png`.

## Известные ограничения

См. `KNOWN_LIMITATIONS.md`. Главное:

- **twmanga-селекторы не сверены с живым DOM** (нет доступа к сайту). Парсер
  проверен на локальном сайте и локальном Chromium; при первом запуске на
  реальном сайте возможна правка селекторов. Вход/капча требуют видимого
  браузера.
- GUI-клик по диалогу парсера и по pipeline-меню в headless не прогонялся:
  есть компонентные тесты, `tsc`/`build` и CLI/E2E.
- Отмена парсера не прерывает уже начатую навигацию Chromium (таймаут 60 с).
- Глава больше 250 МП импортируется, но не сохраняется как проект — понятная
  ошибка, разделите главу.
- PDF — только растровый, JPEG внутри; WebP — только lossless.
