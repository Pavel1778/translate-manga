# Отчёт о разработке v1.3.2

## 1. Git

- Рабочая ветка: `feature/v1.3.2-development`, создана от тега `v1.3.1`
  (`6374310`).
- `main` / `origin/main`: `41d99c1`, не изменялся.
- `v1.3.0` → `919b33f`, `v1.3.1` → `6374310`, теги не переписывались.
- Коммит аудита `a0f8079` в этой копии отсутствует; zip-bomb fix реализован
  заново.
- Push, merge в `main`, тег `v1.3.2` и GitHub Release не выполнялись.

## 2. Импорт ZIP/CBZ

### Backend

Новый модуль `src-tauri/src/archive.rs`:

- `is_supported_archive()` — `.zip`/`.cbz` без учёта регистра.
- `extract_images()` — читает только изображения поддерживаемых форматов.
- `import_archive()` — распаковка в приватный `TempDir`, затем существующий
  `stitcher::stitch_folder(..., recursive = true)`.
- `TempDir` удаляет каталог через `Drop` и на успехе, и на любой ошибке.

Безопасность:

| Проверка | Поведение |
| --- | --- |
| Абсолютный путь (`/tmp/...`) | ошибка |
| `../` и `a/../../b` | ошибка |
| Windows `..\` и `C:\...` | ошибка |
| Символическая ссылка | ошибка |
| Дубликат имени (без учёта регистра) | ошибка |
| Служебные файлы (`__MACOSX`, `.DS_Store`, `Thumbs.db`) | пропуск |
| Неподдерживаемое расширение | пропуск |
| Заявленный размер записи > 64 МБ | ошибка |
| Фактически прочитано > 64 МБ | ошибка |
| Суммарно > 512 МБ | ошибка |
| Записей > 4096 | ошибка |
| Страниц > 1000 | ошибка |
| Архив > 512 МБ | ошибка |

Запись выполняется через `create_new(true)`, поэтому существующие файлы не
перезаписываются. После склейки `page_infos[].path` переписывается в
`<архив>::<путь-в-архиве>`, чтобы сохранённый проект не ссылался на удалённый
temp-каталог.

Новая Tauri-команда `open_archive` зарегистрирована в `invoke_handler`.

### Frontend

- `src/lib/api.ts`: `openArchive()`.
- `src/App.tsx`: `openArchive()` с диалогом файлов, проверкой расширения и
  общим путём `openChapterAt(path, recursive, archive)`.
- Меню «Файл → Импорт ZIP/CBZ…» и кнопка на стартовом экране.
- Горячая клавиша `Ctrl+Shift+I` (добавлена в `lib/shortcuts.ts`).
- Аргумент командной строки с `.zip`/`.cbz` теперь тоже открывается как архив.
- Обновлены подсказки стартового экрана и версия в `MenuBar` (v1.3.2).

### Тесты ZIP/CBZ

В `src-tauri/src/tests.rs` добавлено 16 тестов:

- `archive_import_sorts_pages_naturally_and_skips_noise`
- `archive_import_accepts_cbz_and_uppercase_extension`
- `archive_import_reports_no_images`
- `archive_import_rejects_corrupt_and_empty_archives`
- `archive_import_skips_corrupt_images`
- `archive_rejects_traversal_and_absolute_paths`
- `archive_rejects_duplicate_names`
- `archive_rejects_oversized_entry`
- `archive_rejects_total_size_limit`
- `archive_rejects_entry_count_limit`
- `archive_rejects_page_count_limit`
- `archive_imports_nested_directories`
- `archive_repeat_import_works`
- `archive_temp_dir_is_removed_on_drop`
- `archive_rejects_symlink_entries`
- `archive_rejects_windows_reserved_names_and_streams`

## 3. Zip-bomb в offline_mt.rs

Добавлены лимиты:

- архив модели ≤ 1 ГБ;
- запись ≤ 512 МБ (заявленный и фактический размер);
- суммарно ≤ 1 ГБ;
- записей ≤ 4096;
- симлинки и небезопасные пути отклоняются.

Тест: `offline_mt::tests::oversized_archive_entry_is_rejected`.

## 4. Горячие клавиши

`Ctrl+Shift+D` → Split View, `Ctrl+D` → Duplicate; `Ctrl+Shift+G` → Ungroup,
`Ctrl+G` → Group. Добавлены regression-тесты:

- разделение Shift/без Shift;
- физические коды клавиш на русской раскладке;
- `Ctrl+Shift+I` не перехватывает `Ctrl+I`;
- один keydown возвращает ровно одну команду.

## 5. OCR и pivot-перевод

- Вертикальный CJK OCR: код не переписывался. Нет набора реальных изображений
  и подтверждённого улучшения; статус PARTIAL / NOT TESTED.
- Pivot-перевод: архитектура не менялась. Существующие тесты пустого текста,
  same-language passthrough и понятной ошибки отсутствующей модели сохранены.
  Реальный `offline_mt_real_translates_zh_to_ru_via_english` остаётся ignored,
  так как модели не установлены. Статус PARTIAL.

## 6. Clippy

До: 24 уникальных warning. После безопасных правок: 6 warning, все —
`clippy::too_many_arguments` в существующих API (`cleaner::inpaint_rect`,
`pages::blit_region`, `pages::split_page_line`, `render::draw_text_run`,
`lib::inpaint_rect`, `lib::ai_translate_selection`). Они оставлены осознанно:
разбиение сигнатур затронуло бы публичные команды и не относится к v1.3.2.

Исправлено: `len_zero`, `manual_pattern_char_comparison`, `let_and_return`,
`unnecessary_cast`, `manual_is_multiple_of`, `new_without_default`,
`unnecessary_sort_by`, `manual_div_ceil`, `ptr_arg`, `chunks_exact_to_as_chunks`,
`field_reassign_with_default`, `type_complexity`.

## 7. Windows и release pipeline

- Windows CI уже запускается на `windows-latest` и собирает frontend/Rust;
  реальная Windows VM недоступна → GUI BLOCKED.
- Release workflow получил `workflow_dispatch.linux_only`.
- При Linux-only сборке Windows job пропускается, EXE не требуется, а DEB и
  AppImage проверяются как обычно.
- `scripts/verify_release.py --linux-only` не требует EXE, но сохраняет
  проверки DEB/AppImage/checksums/секретов.
- `latest.json` обязателен только при настроенных updater-секретах; без них
  выпускается предупреждение, а не фиктивная подпись.

## 8. Изменённые файлы

- `src-tauri/src/archive.rs` (новый)
- `src-tauri/src/lib.rs`
- `src-tauri/src/offline_mt.rs`
- `src-tauri/src/tests.rs`
- `src-tauri/src/cleaner.rs`, `pages.rs`, `psd.rs`, `render.rs`, `state.rs`,
  `exporter.rs` (clippy)
- `src/lib/api.ts`
- `src/lib/shortcuts.ts`
- `src/lib/shortcuts.test.ts`
- `src/App.tsx`
- `src/components/editor/MenuBar.tsx`
- `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`,
  `src-tauri/Cargo.lock`, `src-tauri/tauri.conf.json`
- `.github/workflows/release.yml`
- `scripts/verify_release.py`
- `README.md`, `docs/IMPORT.md`, `docs/USER_GUIDE.md`
- `docs/V1.3.2_PLAN.md`, `docs/DEVELOPMENT_REPORT_V1.3.2.md`,
  `docs/ACCEPTANCE_TEST_V1.3.2.md`, `docs/RELEASE_READINESS_V1.3.2.md`,
  `docs/KNOWN_ISSUES_AND_FIXES.md`
- `docs/acceptance-v1.3.2/*.jpg` (GUI evidence)
