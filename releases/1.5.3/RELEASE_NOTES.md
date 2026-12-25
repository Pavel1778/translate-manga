# Зато Перевели Studio 1.5.3

Дата: 2026-12-20. Платформа: Linux (DEB, AppImage).
**Windows NSIS опубликован (собран CI `windows-latest`), но runtime на реальной
Windows НЕ проверялся** — при проблемах создайте issue. macOS не проверялся.

Патч-релиз к 1.5.2: исправлено сохранение высоких глав (data-loss) и добавлена
полная проверка roundtrip на 78,7 MP.

## Исправлено

- **Сохранение высоких глав (data-loss):** `save_project` кодировал `original`
  как JPEG, а JPEG не принимает сторону больше 65 535 px. Главу 800×98 400
  (82 страницы) нельзя было сохранить как проект вообще. Теперь такой слой
  пишется lossless как `original.png`, `load_project` читает PNG и JPEG, а при
  смене формата старый файл удаляется. Тест: 70 000 px и обратное переключение
  (`saves_tall_projects_as_png_and_loads_them`).

## Проверка

- **Полный roundtrip 78,7 MP пройден** (`real_tall_project_roundtrip`,
  `src-tauri/src/tests.rs`): save → close (drop) → open → render → export PNG.
  - save 291–305 мс, open из проекта 389–390 мс, render 2 мс, export PNG
    82 файла 162–226 мс, peak RSS 513 МБ.
  - Проверяется: выбран `original.png` (нет устаревшего `original.jpg`), оба
    слоя совпадают, `page_infos` сохранены, тайлы/миниатюра не пустые, 82 PNG
    с корректной сигнатурой.
- Rust 327 (326 lib + 1 CLI), 38 ignored; clippy 0; fmt PASS.
- Frontend 449; `tsc` и `build` PASS.

## Артефакты

- `zato-pereveli-studio_1.5.3_amd64.deb` (~12,6 МБ)
- `zato-pereveli-studio_1.5.3_amd64.AppImage` (~98,0 МБ; публикуется ассетом,
  в git не кладётся из-за лимита 100 МБ)
- `SHA256SUMS.txt`

## Известные ограничения

См. `KNOWN_LIMITATIONS.md`. Память (peak RSS, undo без PNG-decode, пул
буферов, `mimalloc`, лимит проекта 250→600 МП) — следующий проход, 1.5.4.
