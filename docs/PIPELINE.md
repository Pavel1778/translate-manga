# Pipeline (`tmanga`)

Внутренний selective pipeline: один и тот же `Pipeline::run` используется
CLI `tmanga` и Tauri-командами `pipeline_run` / `pipeline_validate` /
`pipeline_stages`. Стадии — тонкие обёртки над существующими модулями
(`stitcher`, `ocr`, `cleaner`, `render`, `exporter`).

## GUI

«Файл → Запустить pipeline…» выбирает `.toml` и вызывает Tauri-команду
`pipeline_run` — тот же `Pipeline::run`, что и CLI. Команды
`pipeline_validate` / `pipeline_stages` доступны фронтенду через `api.ts`.
Меню покрыто `tsc`/`build`, но клик в headless GUI не прогонялся: сами команды
проверены CLI-тестами.

## Команды

```bash
tmanga run job.toml [--json] [--jobs N] [--dry-run]
tmanga validate job.toml
tmanga stages
```

- `--json` — `PipelineReport` в stdout, человекочитаемый лог в stderr.
- `--dry-run` — валидация и список стадий, без выполнения и без выходных файлов.
- `--jobs N` — размер глобального пула `rayon` (параллелизм по страницам внутри
  стадий; главы в одном job не параллелятся).
- Коды возврата: `0` успех, `1` ошибка выполнения стадии, `2` ошибка конфига.

## Формат job

```toml
id = "chapter-12"
pages = "in/*.png"          # glob или папка, относительно job-файла
range = [10, 20]            # необязательно: страницы 10..20 (1-based, включительно)

[steps]
stitch    = { direction = "vertical" }
detect    = { mode = "auto", language = "jpn" }
ocr       = { lang = "jpn", parallel = true, reuse_duplicates = true }
translate = { provider = "ollama", model = "qwen2.5", target = "ru", context = "сцена в школе", review = true }
mask      = { mode = "magic_wand", page = 0, seed = [120, 80], tolerance = 32, contiguous = true }
inpaint   = { method = "telea", radius = 3 }
typeset   = { font = "Noto Sans JP", auto_fit = true, font_size = 24, clean = true }
qa        = { out = "qa.json" }
export    = { format = "png", out = "out/ch12", quality = 90, scale = 1.0 }
```

- Порядок ключей в `[steps]` не задаёт порядок выполнения: стадии всегда идут
  `stitch → detect → ocr → translate → mask → inpaint → typeset → qa → export`.
- Все структуры — `#[serde(deny_unknown_fields)]`: опечатка в ключе — ошибка
  конфига (код `2`).
- `pages` раскрывается через `glob` (или читается из папки) и сортируется
  естественно: `page2.png` идёт раньше `page10.png`; при одинаковых именах — по
  полному пути. Порядок детерминирован, поэтому `range` всегда выбирает одни и те
  же страницы.
- `range` применяется уже к отсортированному списку: `range = [10, 20]` — это
  страницы 10–20 главы, независимо от имён файлов. Нумерация выходных файлов
  начинается с `001` от начала окна. `0`, `start > end` и `end` за пределами
  списка — ошибка конфига (код `2`), а не молчаливое усечение.

## Стадии

| Стадия | Что делает | Ограничения |
| --- | --- | --- |
| `stitch` | декодирует страницы, выравнивает по ширине, склеивает вертикально | только `vertical` |
| `detect` | `mode = "auto"` — `vision::detect_bubbles` по страницам; `mode = "manual"` — боксы из JSON (`[{page,x,y,w,h}]`); оба режима сортируются `vision::reading_order` (`jpn` — справа налево) | эвристика, не ML |
| `ocr` | page OCR (`recognize_page_multi`) или OCR по блокам; `parallel` — `par_iter`; `reuse_duplicates` копирует текст точных дубликатов с канонической страницы; `vision::classify` отбрасывает только явные watermark/logo/SFX/decoration | Tesseract CLI; пустой OCR считается отдельно и не скрывается |
| `translate` | `dialogue::build_units` → `ai::translate_batch` с глоссарием (`glossary.json` рядом с job), контекстом и инструкциями `translation::build_instructions`; `review = true` — независимый проход; пишет `dialogue_units.json` и `translations.json` | ключ из `api_key_env` или `OPENAI/OPENROUTER/ANTHROPIC/GEMINI_API_KEY`; `provider = "none"` — no-op |
| `mask` | `magic_wand` → `cleaner::Mask` | antialias — K-01b |
| `inpaint` | `cleaner::inpaint_patch` по маске (или по `detect`-блокам) | `radius` пока справочный |
| `typeset` | `clean = true` стирает оригинальные штрихи в блоке (`cleaner::erase_text_region`), `auto_fit` подбирает кегль `render::fit_font_size`; блок с кеглем < 10 px не рисуется и попадает в отчёт | простой стиль, без ruby/RTL |
| `qa` | `qa::ChapterQa` → `qa.json`: `cleaning` = очищено/попыток, `lettering` = отрисовано/переведено, отдельно `lettering_skipped`, `rolled_back`, `missing_glyphs` | требует `ocr` в DAG |
| `export` | `exporter::export_pages`: png/jpg/cbz/psd/webp/pdf | срез главы — top-level `range`; `page_start`/`page_end` внутри `export` пока нет |

## Форматы экспорта

- `png`, `jpg` — постраничные файлы; `cbz`/`zip` — архив (`Stored`, страницы
  уже сжаты).
- `webp` — **только lossless** (`WebPEncoder::new_lossless`); lossy потребует
  libwebp и отдельного решения по бандлу.
- `pdf` — один файл `<job>.pdf`: одна PDF-страница на страницу манги. Страница
  рендерится и **один раз кодируется в JPEG** (`quality`, 30–100), поток
  встраивается как `/DCTDecode` без повторного перекодирования — поэтому PDF из
  PNG-страниц не lossless. Метаданных, шифрования и текста в PDF нет.
  `MediaBox` ограничен 14400 units: страницы выше режутся на несколько
  PDF-страниц, страницы шире 14400 px масштабируются до лимита.
- `psd` — растровые слои, текст не редактируется в Photoshop.

## OCR и параллелизм

- В pipeline `ocr = { parallel = true }` уже включает `par_iter` внутри стадии:
  по страницам, когда блоков нет, и по блокам, когда их дал `detect`. Порядок
  результатов сохраняется (`collect` в `Vec`, затем сборка), `JobCtx` не
  оборачивается в `Mutex`, трейт `Stage` остаётся `run(&self, ctx: &mut JobCtx)`.
- `--jobs N` задаёт размер глобального пула `rayon`; главы в одном job не
  параллелятся, только страницы/блоки внутри стадии.
- GUI-путь «распознать главу» (`ocr_chapter` в `lib.rs`) идёт через тот же
  `ocr::run_chapter_ocr`: окна по `min(threads, 8)` страниц, кроп под
  блокировкой документа только на окно, распознавание — `par_iter`, результаты
  и `ocr-progress` в порядке страниц. Отмена проверяется на границе окна.
- Tesseract запускается с `OMP_THREAD_LIMIT=1` и `OMP_NUM_THREADS=1`: его
  OpenMP-воркеры крутят spin-wait, и при страничном параллелизме дефолтная
  сборка даёт до 20× замедления (4 одновременных процесса на фикстуре 900×240:
  11,3 с против 0,20 с с лимитом).

## DAG-валидация

- `typeset` требует `ocr` и `translate`.
- `inpaint` требует `mask` или `detect`.
- `export` требует `stitch`.
- Любая стадия кроме `stitch` требует `stitch`.
- Пустой `[steps]`, неизвестная стадия или неизвестный ключ — ошибка конфига.

## Magic Wand

`cleaner::magic_wand(image, &MagicWand { seed, tolerance, contiguous })`
возвращает `Mask` (тот же тип используют кисти/штамп). Критерий —
`max(|dr|,|dg|,|db|) <= tolerance`. `contiguous = true` — 4-связная область,
`false` — все подходящие пиксели. Seed вне изображения — `Err`.

## Пример

```bash
mkdir -p /tmp/job/in
# положите 001.png, 002.png ...
cat > /tmp/job/job.toml <<'EOF'
id = "demo"
pages = "in/*.png"
[steps]
stitch = {}
mask = { mode = "magic_wand", page = 0, seed = [10, 10], tolerance = 24 }
inpaint = { method = "telea" }
export = { format = "png", out = "out" }
EOF
tmanga validate /tmp/job/job.toml
tmanga run /tmp/job/job.toml --json
```

## Производительность

`examples/magic_wand_bench.rs` на ленте 800×24000 (19,2 MP, release):

| Режим | Время |
| --- | ---: |
| `contiguous = false` | 30,9 мс |
| `contiguous = true` (scanline) | 171,7 мс |

`examples/pipeline_bench.rs` печатает `StageReport` по каждой стадии; для
быстрого замера: `ZPS_PIPELINE_JOB=job.toml cargo run --release --example pipeline_bench`.

## Ограничения

- `translate` в CLI — только `none` (или `passthrough`); реальные провайдеры
  используют настройки GUI и keyring.
- `detect` — только ручные боксы; ML-детекция — отдельная задача.
- `typeset` — базовый текст; переносы/кинсоку общие с Konva (K-03 закрыт для горизонтали),
  ruby/RTL — K-04.
- `mask` — бинарная маска без antialias (K-01b).
- `export` — срез главой задаётся top-level `range`; `page_start`/`page_end`
  внутри `[steps.export]` нет.
- `webp` — только lossless; `pdf` — JPEG внутри и лимит 14400 units на сторону.

## Smart page processing (2026-12-22)

```toml
[steps]
stitch = { direction = "vertical", crop = "smart", crop_margin = 4, deskew = false }
```

- `crop`: `original`, `auto`, `smart`, `manual`.
- `crop_margin`: безопасный отступ вокруг контента.
- `deskew`: оценка/поворот ±3° (SMART).
- `StitchStage` пишет в отчёт `smart crop: N cropped, M blank, ...` и сохраняет
  `PageAnalysis` в `JobCtx::page_analysis`.
- Кроп не применяется к Cover/Title/Credits/Blank и не удаляет полосу с
  foreground.
- Детали: `SMART_PAGE_PROCESSING.md`.

## Дополнительные данные E2E

Полный headless пример (`examples/chapter69_pipeline.rs`) сохраняет:
`ocr.json`, `units.json`, `translations.json`, `glossary.json`, `qa.json`,
`qa/<id>_{original,detection,mask,cleaned,final}.png`, `report.json`.
Vision/диалоги/QA описаны в `OCR_AND_VISION.md`, `TRANSLATION_ENGINE.md`,
`QUALITY_ASSURANCE.md`.
