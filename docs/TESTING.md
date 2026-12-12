# Testing

Окружение hardening-проверок:

- Debian GNU/Linux 13 (trixie), x86-64;
- Node.js 24.22.2, npm 12.2.2;
- Rust 1.100.1 (stable), rustfmt;
- WebKitGTK 4.1, GTK 3, librsvg, libayatana-appindicator.

## Обязательные команды

```bash
npm ci
npm run build
npm audit --audit-level=high

cd src-tauri
cargo fmt --check
cargo check --locked
cargo test --lib --locked
cd ..

python3 scripts/verify_release.py
```

## Результаты

| Проверка | Статус | Примечание |
| --- | --- | --- |
| `npm ci` | PASS | lockfile v3 |
| `npm run build` | PASS | tsc + vite 6.4.6 |
| `npm audit --audit-level=high` | PASS | 0 vulnerabilities |
| `cargo fmt --check` | PASS | после применения `cargo fmt` |
| `cargo check --locked` | PASS | updater/process plugins компилируются |
| `cargo test --lib --locked` | PASS | 55 тестов |
| `python3 scripts/verify_release.py` | PASS | 29 PASS, 0 FAIL, 1 BLOCKED (`.sig`) |
| AppImage build | PASS | ELF, 91,7 МиБ |
| AppImage headless startup | PASS | окно создано; полный GUI не проверялся |
| Windows runtime | NOT TESTED | нет Windows-раннера |
| GUI-сценарии Linux | NOT TESTED | нет графической сессии |
| Staging update | BLOCKED | нет staging-ключа и xvfb/xdotool |
| Реальные облачные AI API | NOT TESTED | нет ключей; проверены mock-серверы |
| Реальная папка манги | NOT TESTED | проверены синтетические JPG/PNG/WebP |
| Архив старого парсера | BLOCKED | архив отсутствует в репозитории |

## Rust unit tests

Базовые тесты:

- натуральная сортировка;
- склейка по самой частой ширине;
- умные разрезы по пробелам;
- inpainting;
- round-trip проекта;
- рендер текста и фигур;
- экспорт JPEG + ZIP;
- обрезка верха/низа и удаление полосы.

Добавлены в рамках hardening:

- `crop_rejects_overflow_and_full_removal` — переполнение `u32` и удаление всей ленты;
- `remove_band_clamps_out_of_range` — обрезка за пределами изображения;
- `corrupted_manifest_is_rejected` — повреждённый `project.json`;
- `newer_project_version_is_rejected` — проект более новой версии;
- `missing_original_falls_back_to_clean` — отсутствие `original.jpg`;
- `saving_twice_replaces_images_without_leftover_temp_files` — повторное сохранение
  и отсутствие временных файлов;
- `undo_redo_restores_raster_pixels` — undo/redo растровых правок;
- `new_action_clears_redo_stack` — очистка redo после нового действия;
- `corrupted_image_in_folder_is_reported` — повреждённое изображение в папке главы;
- `zip_archive_contains_every_exported_page` — число файлов и JPEG-сигнатуры в ZIP;
- `large_strip_export_preserves_total_height` — лента 640×10 000 без потери строк.

### Импорт

- смешанные форматы и естественный порядок;
- WebP с расширением `.jpg`;
- повреждённая страница не ломает главу;
- HTML с расширением `.jpg`;
- пустая папка;
- кириллический путь с пробелами;
- рекурсивный импорт;
- неизвестное расширение с PNG-сигнатурой;
- определение WebP-контейнера;
- глава из 30 страниц без потери страниц.

### ИИ

- round-trip настроек без полей ключей;
- отклонение дубликатов, неверных URL, неизвестного провайдера и ролей;
- безопасный статус отсутствующего ключа;
- OpenAI: модели, Authorization, tool calls, 401;
- Ollama: модели без ключа, tool calls;
- Anthropic: модели, заголовки, system prompt, запрет агента;
- Gemini: модели, `models/`, `x-goog-api-key`, generateContent;
- перевод изображения через OpenAI-совместимый API;
- неизвестный тип провайдера и пустая модель.

Mock-серверы поднимаются на `127.0.0.1` и проверяют реальные HTTP-запросы,
заголовки и разбор ответов. Платные запросы не выполнялись.

## Что покрыто

- обработка повреждённых файлов проекта и изображений;
- отсутствие потери пользовательских данных при повторном сохранении;
- undo/redo и очистка redo-стека;
- экспорт и целостность ZIP;
- большие изображения (10 000 px);
- переполнения при обрезке;
- безопасность записи проекта (атомарные временные файлы).

## Что не покрыто автоматическими тестами

- реальный GUI-редактор (Konva, мышь, клавиатура);
- установка и запуск DEB/AppImage на рабочем столе;
- установка/удаление Windows NSIS;
- реальное скачивание и установка обновления;
- работа с Ollama/OpenAI API (нужны внешние сервисы).

Эти сценарии перечислены как NOT TESTED и не считаются пройденными.

## CI

`.github/workflows/ci.yml`:

- frontend build + `npm audit --audit-level=high`;
- Rust fmt/check/test на `ubuntu-24.04` и `windows-latest`;
- проверка JSON, Python-скриптов, shell-скриптов и версий.

CI не публикует артефакты и не создаёт релизы.

## v1.4.3 — OCR benchmark и офлайн-модели

```bash
# OCR benchmark на реальных кропах (нужны tesseract + chi_sim/chi_tra)
python3 scripts/ocr_benchmark.py --dir docs/acceptance-v1.4.3/ocr-benchmark

# Реальный OCR главы
ZPS_OCR_CHAPTER=/tmp/mts-data/ch69/Глава_69 \
  CARGO_TARGET_DIR=/tmp/target cargo test --locked -- --ignored --nocapture real_chapter

# Офлайн-перевод: положите zh_en, en_ru, ja_en в $ZPS_MT_MODELS/mt-models
ZPS_MT_MODELS=/tmp/mt-models \
  CARGO_TARGET_DIR=/tmp/target cargo test --locked -- --ignored --nocapture offline_mt_real

# Стресс 20/50/100 страниц (release)
ZPS_BENCH_CHAPTER=/tmp/stress/100 \
  CARGO_TARGET_DIR=/tmp/target cargo run --release --locked --example page_ops_bench
```

`chi_auto` требует пакет `tesseract-ocr-chi-tra`; без него приложение
работает на `chi_sim`. Для вертикального традиционного — `chi_tra_vert`.
