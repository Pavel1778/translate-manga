# Приёмочные проверки v1.3.2

Дата: 2026-12-11. Целевая ветка: `main` после интеграции
`feature/v1.3.2-development` (merge `fd9d77f`) и последующих исправлений.

## Сводка

| Проверка | Результат |
| --- | --- |
| Frontend unit/integration | **287 PASS**, 39 файлов |
| Rust unit tests | **177 PASS**, 11 ignored |
| Реальные ignored-тесты | **5 PASS**: мультиязычный OCR, OCR 82 страниц, экспорт 6 форматов, сохранение/открытие проекта, offline pivot zh→ru |
| TypeScript `tsc --noEmit` | PASS |
| Frontend production build | PASS |
| `cargo fmt --check` | PASS |
| `cargo clippy --all-targets` | 6 warnings (`too_many_arguments`), было 24 |
| `npm audit --audit-level=high` | 0 vulnerabilities |
| `verify_release.py --config-only` | 15 PASS, 0 FAIL |
| ZIP/CBZ security tests | PASS |
| GUI: импорт ZIP | PASS |
| GUI: навигация Home/End | PASS (статус 1/3 → 3/3) |
| GUI: Split View | PASS |
| GUI: диалог экспорта | PARTIAL (открывается, экспорт не завершён) |
| GUI: OCR/Crop/Undo/текст | PARTIAL (backend проверен, интерактив не автоматизирован) |
| Вертикальный CJK | PARTIAL |
| AI LLM-провайдеры | NOT TESTED (нет ключа в приложении) |
| Windows Rust build/tests (CI) | PASS: 176 PASS, 11 ignored на `windows-latest` |
| Windows GUI / NSIS | BLOCKED (нет Windows VM) |
| Updater signing | PARTIAL (нет production-секретов) |
| Linux DEB | PASS (сборка/установка/запуск) |
| Linux AppImage | PASS (сборка/запуск) |
| SHA256SUMS | PASS (`sha256sum -c`, включая скачанные из GitHub Release) |
| GitHub Release | PASS: https://github.com/Pavel1778/translate-manga/releases/tag/v1.3.2 |

## Команды и результаты

```text
npm test
  Test Files  39 passed (39)
  Tests       287 passed (287)

npx tsc --noEmit
  exit 0

npm run build
  vite built dist, exit 0

npm audit --audit-level=high
  found 0 vulnerabilities

cargo fmt --check
  exit 0

cargo test --locked
  test result: ok. 177 passed; 0 failed; 11 ignored

cargo clippy --locked --all-targets
  6 warnings, все clippy::too_many_arguments

python3 scripts/verify_release.py --config-only
  PASS: 15  FAIL: 0  BLOCKED: 0
```

## Реальные ignored-тесты

| Тест | Результат | Фактические данные |
| --- | --- | --- |
| `ocr_region_real_reads_multilingual_text` | PASS | 5 языков: chi_sim, eng, jpn, kor, rus; все ожидаемые строки найдены |
| `real_chapter_ocr` | PASS | 82 стр., лента 800×41240, 394 региона, 0 ошибок, 0 регионов вне границ, 52,2 с |
| `real_chapter_export_all_formats` | PASS | 82 стр.; jpg-parts, jpg-long, png, zip, cbz, folder; 163 с |
| `real_project_save_and_open` | PASS | 82 стр., 800×41240; save 24,2 с, open 12,4 с, items=1 |
| `offline_mt_real_translates_zh_to_ru_via_english` | PASS | zh→en: `Hello.`; zh→ru: `Добрый день, это комический разговор.` |

Не запускались: `real_ai_translation_batches` (нет Groq-ключа),
benchmark-тесты (ручной запуск). Это зафиксировано, а не выдано за PASS.

## ZIP/CBZ

| Сценарий | Статус | Доказательство |
| --- | --- | --- |
| Корректный ZIP | PASS | `archive_import_sorts_pages_naturally_and_skips_noise` |
| Корректный CBZ, верхний регистр | PASS | `archive_import_accepts_cbz_and_uppercase_extension` |
| Несколько изображений | PASS | тот же тест |
| Natural sorting `1,2,10` | PASS | natural-тест |
| Смешанный регистр расширений | PASS | `1.PNG` в natural-тесте |
| Unicode-каталоги и имена | PASS | `archive_imports_unicode_directory_and_file_names` |
| Вложенные каталоги | PASS | `archive_imports_nested_directories` |
| Скрытые каталоги/системные файлы | PASS | natural-тест (`.hidden`, `part/.secret`, `__MACOSX`, `.DS_Store`, `Thumbs.db`) |
| Архив без изображений | PASS | `archive_import_reports_no_images` |
| Повреждённый архив | PASS | `archive_import_rejects_corrupt_and_empty_archives` |
| Пустой архив | PASS | тот же тест |
| Повреждённое изображение | PASS | `archive_import_skips_corrupt_images` |
| Traversal `../` | PASS | `archive_rejects_traversal_and_absolute_paths` |
| Абсолютный путь | PASS | тот же тест |
| Windows traversal / диск | PASS | тот же тест |
| Зарезервированные имена / ADS | PASS | `archive_rejects_windows_reserved_names_and_streams` |
| Символические ссылки | PASS | `archive_rejects_symlink_entries` |
| Слишком большая запись | PASS | `archive_rejects_oversized_entry` |
| Суммарный лимит | PASS | `archive_rejects_total_size_limit` |
| Лимит количества файлов | PASS | `archive_rejects_entry_count_limit` |
| Лимит страниц | PASS | `archive_rejects_page_count_limit` |
| Дубликаты имён | PASS | `archive_rejects_duplicate_names` |
| Повторный импорт | PASS | `archive_repeat_import_works` |
| Удаление temp на успехе/ошибке | PASS | `archive_temp_dir_is_removed_on_drop` |
| Приватность temp-каталога | PASS | `archive_temp_dir_is_private` (0700) |
| Zip-bomb модели | PASS | `oversized_archive_entry_is_rejected`, staging удалён |

## GUI (Xvfb)

Окружение: `Xvfb :98 -screen 0 1600x1000x24`, debug-сборка 1.3.2,
`ZPS_DATA_DIR=/tmp/mts-final2`, аргумент `/tmp/gui-chapter.zip`
(3 реальные страницы из `Глава_69.zip`).

| Сценарий | Статус | Доказательство |
| --- | --- | --- |
| Первый запуск и ZIP из аргумента | PASS | `final-zip-page1.jpg`, статус 1/3 |
| Навигация End | PASS | `final-page3-active.jpg`, статус 3/3 · 800×508 |
| Навигация Home | PASS | возврат на 1/3 |
| Split View `Ctrl+Shift+D` | PASS | `final-split-view.jpg` |
| Диалог экспорта `Ctrl+E` | PARTIAL | `final-export-dialog.jpg`, файловый chooser открылся |
| Импорт ZIP/CBZ из меню | PASS | меню и кнопка стартового экрана, unit/TS |
| OCR в GUI | PARTIAL | backend OCR проверен на 82 стр.; интерактивный выбор области не автоматизирован |
| Текст/фигуры/Crop/Undo | PARTIAL | покрыты unit-тестами и прежними GUI-проверками; в этой сессии не автоматизированы |
| Сохранение/повторное открытие | PARTIAL | backend `real_project_save_and_open` PASS; GUI-диалог сохранения не автоматизирован |

Скриншоты: `docs/acceptance-v1.3.2/final-*.jpg`, а также более ранние
`zip-import-*.jpg`, `deb-zip-import.jpg`, `appimage-zip-import.jpg`.

## Артефакты Linux

| Артефакт | Проверка |
| --- | --- |
| `releases/1.3.2/zato-pereveli-studio_1.3.2_amd64.deb` | `dpkg -i`, запуск, ZIP-импорт |
| `releases/1.3.2/zato-pereveli-studio_1.3.2_amd64.AppImage` | ELF, запуск, ZIP-импорт |
| `releases/1.3.2/SHA256SUMS.txt` | `sha256sum -c` — оба файла OK |

SHA256 будет пересчитан после финальной пересборки на `main`; значения
публикуются в GitHub Release.

## Ограничения

- AI LLM-провайдеры не проверялись с реальными ключами; offline pivot проверен.
- Вертикальный CJK: реальный OCR главы прошёл, но отдельного измерения
  вертикальной раскладки нет — PARTIAL.
- Windows GUI/NSIS: нет Windows VM; CI-компиляция проверяется отдельно, GUI —
  BLOCKED.
- Updater: production-секреты отсутствуют, релиз Linux-only и без updater-feed.
- Полный интерактивный GUI-регресс (OCR, Crop, Undo, текст, сохранение, экспорт)
  не автоматизирован; backend-эквиваленты проверены.

---

## Пост-релизная перепроверка 2026-12-11

Состояние `main` = `d617429`, тег `v1.3.2` не перезаписан. Базовые проверки
восстановленного кода совпали: frontend 287 PASS, Rust 177 PASS/11 ignored,
ZIP-импорт и навигация в GUI. Новые проверки и вертикальный OCR — в
[ACCEPTANCE_TEST_V1.4.0.md](ACCEPTANCE_TEST_V1.4.0.md).
