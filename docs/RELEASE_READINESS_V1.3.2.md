# Готовность к релизу v1.3.2

## Вердикт на момент подготовки

**READY — NOT PUBLISHED** (Linux-only, без production updater signing).
Публикация выполняется отдельным этапом; после неё статус меняется на
`RELEASED — WITH LIMITATIONS`.

## Что готово и проверено

| Направление | Статус | Доказательство |
| --- | --- | --- |
| Интеграция в `main` | PASS | merge `fd9d77f`, конфликтов нет |
| ZIP/CBZ backend | PASS | `archive.rs`, 18 архивных тестов |
| ZIP/CBZ UI | PASS | меню, стартовый экран, `Ctrl+Shift+I`, аргумент CLI |
| ZIP/CBZ security | PASS | traversal, absolute, Windows, symlinks, duplicates, reserved, limits |
| Zip-bomb `.argosmodel` | PASS | `oversized_archive_entry_is_rejected`, staging cleanup |
| Hotkeys D/G/I | PASS | `shortcuts.test.ts`, AltGr guard |
| Активная страница при прокрутке | PASS | `pageViewport.test.ts`, GUI End/Home |
| Frontend tests | PASS | 287 |
| Rust tests | PASS | 177 + 11 ignored |
| Реальные ignored | PASS | OCR 82 стр., OCR 5 языков, экспорт 6 форматов, save/open, pivot zh→ru |
| TypeScript/build | PASS | `tsc`, `vite build` |
| fmt/clippy | PASS с оговоркой | 6 `too_many_arguments` |
| npm audit | PASS | 0 vulnerabilities |
| Linux DEB | PASS | собран, `dpkg -i`, запущен, ZIP-импорт |
| Linux AppImage | PASS | собран, запущен, ZIP-импорт |
| SHA256SUMS | PASS | `sha256sum -c` |
| GUI ZIP-импорт | PASS | Xvfb, 3 страницы, скриншоты |
| GUI page navigation | PASS | End 3/3, Home 1/3 |
| GUI Split View | PASS | `Ctrl+Shift+D` |
| GUI export | PARTIAL | диалог открывается, экспорт не завершён |

## Ограничения

| Направление | Статус | Причина |
| --- | --- | --- |
| Windows Rust build/tests | PASS | CI `windows-latest`: 176 PASS, 11 ignored |
| Windows GUI/NSIS | BLOCKED | нет Windows VM |
| AI LLM-провайдеры | NOT TESTED | нет ключа в приложении |
| Вертикальный CJK | PARTIAL | общий OCR проверен, отдельного замера нет |
| Pivot quality | PARTIAL | pipeline проверен, качество на длинных текстах не измерено |
| Updater signing | PARTIAL | нет production-секретов |
| Полный GUI-регресс | PARTIAL | OCR/Crop/Undo/текст/сохранение не автоматизированы |

## Release Gate

| Условие | Статус |
| --- | --- |
| Все изменения в `main` | PASS |
| Уникальные коммиты сохранены | PASS |
| P0/P1 отсутствуют | PASS |
| Основные тесты | PASS |
| TypeScript / build | PASS |
| Rust tests / fmt | PASS |
| ZIP/CBZ security | PASS |
| Запуск собранного приложения | PASS (DEB и AppImage) |
| Импорт архива | PASS |
| Основные пользовательские сценарии | PARTIAL (см. GUI) |
| SHA256SUMS | PASS |
| Секреты не найдены | PASS |
| Документация соответствует | PASS |
| Рабочее дерево чистое | проверяется перед push |

## Артефакты

- `releases/1.3.2/zato-pereveli-studio_1.3.2_amd64.deb`
- `releases/1.3.2/zato-pereveli-studio_1.3.2_amd64.AppImage` (92,7 МБ)
- `releases/1.3.2/SHA256SUMS.txt`
- AppImage намеренно исключён из git правилом `releases/*/*.AppImage`; файл
  публикуется как release asset.

## Условия для полного `RELEASED — VERIFIED`

1. Проверить Windows NSIS на реальной Windows VM.
2. Прогнать AI LLM-провайдеров с реальным ключом.
3. Измерить вертикальный CJK и качество pivot на длинных текстах.
4. Настроить production updater-секреты и проверить `latest.json`.
5. Автоматизировать полный GUI-регресс.
