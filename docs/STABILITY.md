# Стабильность: паники, crash-лог, soak

Снимок на 2026-12-19 (1.5.2-unreleased). Цель прохода — чтобы пользовательские
пути не паниковали, а любая внутренняя ошибка оставляла локальный отчёт.

## Политика

- В пользовательских путях (файлы, пути, координаты, OCR-регионы, архивы)
  ошибки возвращаются как `Result`/`String`; паника запрещена.
- Внутренние инварианты (размеры буферов, индексы) тоже переведены в ошибки,
  где функция уже возвращает `Result`; оставшиеся `expect` — только там, где
  продолжение невозможно (запуск приложения).
- Release-профиль использует `panic = "abort"`, поэтому `catch_unwind` на
  границах команд невозможен. Вместо него: отсутствие паник в пользовательских
  путях + panic-hook, который пишет отчёт до `abort`.
- `spawn_blocking` в Tauri-командах уже превращает панику в `JoinError`
  (команда возвращает ошибку, процесс живёт).

## Аудит `unwrap`/`expect`/`panic!`

Метод: grep по `src-tauri/src` с исключением inline-модулей `#[cfg(test)]`.
До прохода — 7 сайтов вне тестов:

| Файл | Сайт | Класс | Что сделано |
|---|---|---|---|
| `pages.rs` | `RgbImage::from_raw(...).expect("strip buffer...")` в `build_strip` | инвариант | `build_strip` → `Result`, ошибка «размеры буфера не совпали» |
| `pages.rs` | `from_raw(...).expect("cropped strip...")` | инвариант | `ok_or_else` → ошибка |
| `pages.rs` | `from_raw(...).expect("band-deleted strip...")` | инвариант | `ok_or_else` → ошибка |
| `pages.rs` | `*sorted.last().unwrap()` в `merge_pages` | инвариант | `match` с ошибкой (пустой список) |
| `stitcher.rs` | `from_raw(...).expect("stitched strip...")` | инвариант | `ok_or_else` → ошибка |
| `ocr.rs` | `nth(chosen).expect("chosen read")` | инвариант | `Option` без `expect` |
| `lib.rs` | `.expect("Ошибка запуска приложения")` | запуск | оставлен: приложение не может стартовать |

Итог: **0 паник в пользовательских путях**, 1 `expect` на старте (осознанно).
Все конвертированные сайты возвращают понятную ошибку вместо падения процесса.

## Crash-лог

`src-tauri/src/crash.rs`, hook ставится в `run()` до инициализации сервисов.

- Каталог: `ZPS_DATA_DIR/logs` (тесты/портативные сборки) или
  `<data_dir>/zato-pereveli-studio/logs`.
- Файл: `crash-YYYYMMDD-HHMMSS-mmm-<pid>.log`.
- Содержимое: версия, ОС/архитектура, поток, файл:строка, сообщение,
  backtrace (`Backtrace::force_capture`), последние 50 действий.
- Ротация: хранится 10 последних отчётов, старые удаляются.
- Действия в кольцевом буфере: `open_chapter`, `open_archive`, `open_project`,
  `save_project`, `export: <format> -> <dir>`, `ocr_chapter: <lang>`, `undo`,
  `redo`. Буфер не растёт (50 записей).
- Ничего не отправляется по сети: отчёт остаётся локально, пользователь сам
  решает, приложить ли его к issue.

## Soak

`real_soak_edit_export_cycles` (`ZPS_SOAK=1`): 10 циклов
«inpaint → crop_page → export PNG по страницам → save/load проекта» на ленте
640×2880 (6 страниц).

Результат в контейнере (Linux, debug):

```
cycle 0: 64 460 kB
cycle 1: 74 288 kB   (baseline)
cycle 2: 74 472 kB
cycle 3: 74 472 kB
cycle 4: 74 472 kB
cycle 5: 74 476 kB
cycle 6: 74 476 kB
cycle 7: 82 468 kB
cycle 8: 82 468 kB
cycle 9: 82 468 kB
```

RSS выходит на плато (рост ~8 МБ между плато — аллокатор), линейного роста нет.
Тест падает, если за 10 циклов RSS вырастает больше чем на 200 МБ.

## Битые входы (fuzz-подобные тесты)

Покрыто существующими тестами:

- `archive_import_rejects_corrupt_and_empty_archives` — «not a zip»;
- `corrupt_page_is_skipped_without_losing_chapter` — битая страница в папке;
- `html_with_jpg_extension_is_reported` — HTML с расширением `.jpg`;
- `corrupted_image_in_folder_is_reported` — битое изображение;
- `corrupted_manifest_is_rejected`, `corrupted_project_returns_error_instead_of_panicking`,
  `project_inspect_and_backup_detect_corruption` — битые проекты;
- `corrupt_page...` и `webp_with_jpg_extension...` — неверные расширения.

Все возвращают ошибку/предупреждение, не панику.

## Остаточные риски

- `panic = "abort"`: паника в любом потоке завершает процесс; hook успевает
  записать отчёт, но пользовательские данные в памяти теряются (автосейв
  остаётся на диске).
- Аллокатор может удерживать освобождённую память: soak показывает плато, но
  на других сценариях (multi-document) нужен отдельный замер.
- Crash-лог не заменяет `catch_unwind`: если понадобится продолжать работу
  после паники, нужно убрать `panic = "abort"` и обернуть команды — отдельное
  решение с замером размера/скорости бинарника.
