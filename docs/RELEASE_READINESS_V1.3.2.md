# Готовность к релизу v1.3.2

## Вердикт

**READY WITH LIMITATIONS.**

Основная задача P1 (импорт ZIP/CBZ) реализована, покрыта тестами и проверена
в реальном GUI. Linux DEB собран, установлен и запущен; ZIP-импорт в
установленной сборке работает. Отдельные направления честно заблокированы или
не проверены: Windows GUI, реальные OCR/MT-сценарии, вертикальный CJK,
качество pivot-перевода и production-подпись updater.

## Что готово

| Направление | Статус | Доказательство |
| --- | --- | --- |
| ZIP/CBZ backend | PASS | `archive.rs`, 16 тестов |
| ZIP/CBZ UI | PASS | меню, стартовый экран, `Ctrl+Shift+I` |
| ZIP/CBZ security | PASS | traversal, absolute, Windows paths, symlinks, duplicates, limits |
| Zip-bomb `.argosmodel` | PASS | `oversized_archive_entry_is_rejected` |
| Hotkeys D/G | PASS | `shortcuts.test.ts` |
| Frontend tests | PASS | 281 |
| Rust tests | PASS | 175 + 11 ignored |
| TypeScript/build | PASS | `tsc`, `vite build` |
| fmt/clippy | PASS с оговоркой | 6 `too_many_arguments` |
| npm audit | PASS | 0 vulnerabilities |
| Linux DEB | PASS | собран, `dpkg -i`, запущен, ZIP-импорт |
| Linux AppImage | PASS | собран (92,7 МБ), запущен, ZIP-импорт |
| SHA256SUMS | PASS | `sha256sum -c` — оба артефакта OK |
| GUI ZIP-импорт | PASS | Xvfb, 3 страницы, скриншоты |

## Что не готово / ограничено

| Направление | Статус | Причина |
| --- | --- | --- |
| Windows GUI/NSIS | BLOCKED | нет Windows VM |
| Вертикальный CJK OCR | PARTIAL / NOT TESTED | нет фикстур и измеренного улучшения |
| Pivot-перевод | PARTIAL | нет установленных моделей и сравнения качества |
| Updater signing | PARTIAL | нет production-секретов |
| Linux-only release workflow | FIXED_NOT_VERIFIED | CI не запускался |
| AppImage | PASS локально | запуск через `APPIMAGE_EXTRACT_AND_RUN=1` |
| Полный GUI-регресс | PARTIAL | OCR/Crop/Split/Export не автоматизированы |

## Артефакты

- `releases/1.3.2/zato-pereveli-studio_1.3.2_amd64.deb`
- `releases/1.3.2/zato-pereveli-studio_1.3.2_amd64.AppImage` (92,7 МБ)
- `releases/1.3.2/SHA256SUMS.txt`
- AppImage намеренно исключён из git правилом `releases/*/*.AppImage`; файл
  остаётся локальным release-ассетом. Полный `verify_release.py` поэтому даёт
  один ожидаемый FAIL по `.gitignore`, SHA256 при этом совпадает.

## Условия для перехода в READY FOR RELEASE CANDIDATE

1. Прогнать `real_chapter_ocr`, `real_chapter_export_all_formats`,
   `real_project_save_and_open` и `offline_mt_real_translates_zh_to_ru_via_english`
   на машине с моделями/фикстурами.
2. Проверить Windows NSIS на реальной Windows VM.
3. Настроить updater-секреты и проверить подписанный `latest.json`.
4. Прогнать `workflow_dispatch` с `linux_only=true` в GitHub Actions.
5. Провести интерактивный GUI-регресс переключения страниц, OCR, Crop/Undo,
   Split View и экспорта.
