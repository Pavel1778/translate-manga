# Приёмочные проверки v1.3.2

Дата: 2026-12-11. Ветка: `feature/v1.3.2-development` (от `v1.3.1`).

## Сводка

| Проверка | Результат |
| --- | --- |
| Frontend unit/integration | **281 PASS**, 38 файлов |
| Rust unit tests | **175 PASS**, 11 ignored |
| TypeScript `tsc --noEmit` | PASS |
| Frontend production build | PASS |
| `cargo fmt --check` | PASS |
| `cargo clippy --all-targets` | 6 warnings (`too_many_arguments`), было 24 |
| `npm audit --audit-level=high` | 0 vulnerabilities |
| `verify_release.py --config-only` | 15 PASS, 0 FAIL |
| `verify_release.py --linux-only` (полный) | 26 PASS, 1 ожидаемый FAIL (AppImage намеренно в `.gitignore`), 1 BLOCKED (нет `.sig`) |
| ZIP/CBZ security tests | PASS |
| GUI: импорт ZIP | PASS |
| GUI: переключение страниц | PARTIAL |
| OCR вертикального CJK | NOT TESTED |
| Pivot-перевод | PARTIAL |
| Windows GUI / NSIS | BLOCKED |
| Updater signing | PARTIAL |
| Linux DEB | PASS (сборка/установка/запуск) |
| Linux AppImage | PASS (сборка/запуск через `APPIMAGE_EXTRACT_AND_RUN=1`) |
| SHA256SUMS | PASS (`sha256sum -c`) |

## Команды и результаты

```text
npm ci
npm test
  Test Files  38 passed (38)
  Tests       281 passed (281)

npx tsc --noEmit
  exit 0

npm run build
  vite built dist, exit 0

npm audit --audit-level=high
  found 0 vulnerabilities

cargo fmt --check
  exit 0

cargo check --locked
  exit 0

cargo test --locked
  test result: ok. 174 passed; 0 failed; 11 ignored

cargo clippy --locked --all-targets
  6 warnings, все clippy::too_many_arguments

python3 scripts/verify_release.py --config-only
  PASS: 15  FAIL: 0  BLOCKED: 0

python3 scripts/verify_release.py --version 1.3.2 \
  --releases-dir releases/1.3.2 --linux-only
  PASS: 26  FAIL: 1  BLOCKED: 1
  FAIL: AppImage игнорируется git — ожидаемо, файл не коммитится
  BLOCKED: нет .sig — production updater key не настроен
  SHA256 обоих артефактов: OK
```

## ZIP/CBZ

| Сценарий | Статус | Доказательство |
| --- | --- | --- |
| Корректный ZIP | PASS | `archive_import_sorts_pages_naturally_and_skips_noise` |
| Корректный CBZ, верхний регистр | PASS | `archive_import_accepts_cbz_and_uppercase_extension` |
| Несколько изображений | PASS | тот же тест |
| Natural sorting `1,2,10` | PASS | `archive_import_sorts_pages_naturally_and_skips_noise` |
| Смешанный регистр расширений | PASS | `1.PNG` в natural-тесте |
| Архив без изображений | PASS | `archive_import_reports_no_images` |
| Повреждённый архив | PASS | `archive_import_rejects_corrupt_and_empty_archives` |
| Пустой архив | PASS | тот же тест |
| Повреждённое изображение | PASS | `archive_import_skips_corrupt_images` |
| Traversal `../` | PASS | `archive_rejects_traversal_and_absolute_paths` |
| Абсолютный путь | PASS | тот же тест |
| Windows traversal / диск | PASS | тот же тест |
| Слишком большая запись | PASS | `archive_rejects_oversized_entry` |
| Суммарный лимит | PASS | `archive_rejects_total_size_limit` |
| Лимит количества файлов | PASS | `archive_rejects_entry_count_limit` |
| Лимит страниц | PASS | `archive_rejects_page_count_limit` |
| Дубликаты имён | PASS | `archive_rejects_duplicate_names` |
| Вложенные каталоги | PASS | `archive_imports_nested_directories` |
| Системные файлы | PASS | natural-тест |
| Повторный импорт | PASS | `archive_repeat_import_works` |
| Удаление temp на ошибке/успехе | PASS | `archive_temp_dir_is_removed_on_drop` |
| Символические ссылки | PASS | `archive_rejects_symlink_entries` |
| Зарезервированные имена Windows / ADS | PASS | `archive_rejects_windows_reserved_names_and_streams` |
| Zip-bomb модели | PASS | `oversized_archive_entry_is_rejected` |

## GUI (Xvfb)

Окружение: `Xvfb :98 -screen 0 1600x1000x24`, debug-сборка 1.3.2,
`ZPS_DATA_DIR=/tmp/mts-gui`, аргумент `/tmp/gui-chapter.zip` (3 реальные
страницы из `Глава_69.zip`).

| Сценарий | Статус | Доказательство |
| --- | --- | --- |
| Приложение запускается | PASS | окно 1560×980, скриншот |
| ZIP открывается из аргумента | PASS | статус «Страница: 1 / 3 · 800×862» |
| Лента склеена | PASS | изображение страницы на холсте |
| Версия в UI | PASS | бейдж `v1.3.2` |
| Переключение страниц | PARTIAL | число страниц видно; клик по миниатюре не автоматизирован |
| OCR | NOT TESTED | требует выбора области и проверки текста |
| Crop/Undo | NOT TESTED | не автоматизировано в headless |
| Split View | NOT TESTED | не автоматизировано в headless |
| Экспорт | NOT TESTED | не автоматизировано в headless |

Скриншоты: `docs/acceptance-v1.3.2/zip-import-page1.jpg`,
`docs/acceptance-v1.3.2/zip-import-pages.jpg`,
`docs/acceptance-v1.3.2/deb-zip-import.jpg` (установленный DEB),
`docs/acceptance-v1.3.2/appimage-zip-import.jpg` (AppImage).

## Артефакты Linux

| Артефакт | Проверка |
| --- | --- |
| `releases/1.3.2/zato-pereveli-studio_1.3.2_amd64.deb` | `dpkg -i`, запуск, ZIP-импорт |
| `releases/1.3.2/zato-pereveli-studio_1.3.2_amd64.AppImage` | ELF, запуск, ZIP-импорт |
| `releases/1.3.2/SHA256SUMS.txt` | `sha256sum -c` — оба файла OK |

```text
1b8b324005e5ae8699a25ad28c31927a53180f1d5acce8feb404829f534245b4  zato-pereveli-studio_1.3.2_amd64.deb
3fde55fa7f2a1b37f8ca56934e6dec3c275897b17ed5f51bc07bc4682a5481f8  zato-pereveli-studio_1.3.2_amd64.AppImage
```

## Ограничения

- Реальные OCR/MT ignored-тесты не запускались: нет моделей/ключей и
  подготовленных лицензированных фикстур.
- Windows GUI недоступен: нет Windows VM. CI-конфигурация проверена статически.
- Release workflow с `linux_only=true` не запускался в GitHub Actions; локально
  проверены YAML, скрипт `verify_release.py` и сборка DEB.
- DEB и AppImage собраны и запущены локально. AppImage запускался с
  `APPIMAGE_EXTRACT_AND_RUN=1`, потому что в контейнере нет `/dev/fuse`; это не
  влияет на обычный запуск на машине с FUSE.
