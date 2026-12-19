# Pipeline (`tmanga`)

Внутренний selective pipeline: один и тот же `Pipeline::run` используется
CLI `tmanga` и Tauri-командами `pipeline_run` / `pipeline_validate` /
`pipeline_stages`. Стадии — тонкие обёртки над существующими модулями
(`stitcher`, `ocr`, `cleaner`, `render`, `exporter`).

## GUI

«Файл → Запустить pipeline…» выбирает `.toml` и вызывает Tauri-команду
`pipeline_run` — тот же `Pipeline::run`, что и CLI. Команды
`pipeline_validate` / `pipeline_stages` доступны фронтенду через `api.ts`.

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

[steps]
stitch    = { direction = "vertical" }
detect    = { mode = "manual", boxes = "boxes/ch12.json" }
ocr       = { lang = "ja", parallel = true }
translate = { provider = "none", target = "ru" }
mask      = { mode = "magic_wand", page = 0, seed = [120, 80], tolerance = 32, contiguous = true }
inpaint   = { method = "telea", radius = 3 }
typeset   = { font = "Noto Sans JP", auto_fit = true, font_size = 24 }
export    = { format = "png", out = "out/ch12", quality = 90, scale = 1.0 }
```

- Порядок ключей в `[steps]` не задаёт порядок выполнения: стадии всегда идут
  `stitch → detect → ocr → translate → mask → inpaint → typeset → export`.
- Все структуры — `#[serde(deny_unknown_fields)]`: опечатка в ключе — ошибка
  конфига (код `2`).
- `pages` раскрывается через `glob` и сортируется естественно (`1, 2, 10`).

## Стадии

| Стадия | Что делает | Ограничения |
| --- | --- | --- |
| `stitch` | декодирует страницы, выравнивает по ширине, склеивает вертикально | только `vertical` |
| `detect` | читает ручные боксы из JSON (`[{page,x,y,w,h}]`) | ML-детекция не подключена |
| `ocr` | page OCR (`recognize_page_multi`) или OCR по блокам; `parallel` — по страницам | Tesseract CLI |
| `translate` | `provider = "none"` — no-op | остальные провайдеры требуют GUI/ключей |
| `mask` | `magic_wand` → `cleaner::Mask` | antialias — K-01b |
| `inpaint` | `cleaner::inpaint_patch` по маске (или по `detect`-блокам) | `radius` пока справочный |
| `typeset` | рисует текст блоков через `render::render_items` | простой стиль, без ruby/RTL |
| `export` | `exporter::export_pages`: png/jpg/cbz/psd | диапазоны страниц пока не в TOML |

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
- `typeset` — базовый текст; ruby/RTL/переносы — K-03/K-04.
- `mask` — бинарная маска без antialias (K-01b).
- `export` — без `page_start/page_end` в TOML.
