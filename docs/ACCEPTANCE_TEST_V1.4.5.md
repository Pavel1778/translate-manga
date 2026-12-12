# Приёмка v1.4.5

Дата: 2026-12-12. База: v1.4.4 (`fe39751`). Ветка `feature/v1.4.5-full-audit`.

## Автоматические проверки

| Проверка | Результат |
| --- | --- |
| `npm test` | 317 PASS (43 файла) |
| `npx tsc --noEmit` | PASS |
| `npm run build` | PASS |
| `npm audit --audit-level=high` | 0 |
| `cargo fmt --check` | PASS |
| `cargo clippy --locked --all-targets` | 0 warnings |
| `cargo test --locked` | 221 PASS, 30 ignored |
| `verify_release.py --config-only` | 15/15 |

## Реальные проверки

- Экспорт 6 форматов (jpg-parts/jpg-long/png/zip/cbz/folder), 82 стр. — PASS
  (159,7 с).
- Save/open 800×41240 — PASS (24,8 / 12,4 с).
- Offline cancel: реальный перевод остановлен за 8,47 с.
- Offline MT: glossary, длинный диалог, абзацы, 584+ симв. — PASS.
- Вертикальный OCR JP/CN — PASS.
- `page_ops_bench` 20/50/100: импорт 207/568/912 мс, export PNG
  342/853/1713 мс, RSS 198/455/793 МБ.

## GUI (Xvfb 1600×1000)

- Запуск главы 69 (82 стр.).
- OCR титула, две OCR-рамки.
- Перемещение рамки + Ctrl+Z — PASS.
- Save проекта с 2 OCR-регионами и 82 page_infos; reopen показал регионы.
- GUI-экспорт в пустую папку: 12 JPEG + ZIP; JPEG-сигнатуры, размеры и ZIP
  проверены Python.
- Повторный экспорт в непустую папку отклоняется.
- Split View / фигуры — без изменений.

Скриншоты: `docs/acceptance-v1.4.5/`.

## Не проверено

- Windows GUI/NSIS — BLOCKED.
- IME — BLOCKED.
- Multi-region batch/cancel в GUI — PARTIAL.
- Dirty после open — OPEN/NOT_TESTED.
- Updater signing — BLOCKED.

## Артефакты

- DEB 4 482 380 Б (`2bc8582b…`), AppImage 97 208 824 Б (`d30167fd…`).
- `SHA256SUMS.txt` проверен; DEB и AppImage запущены под Xvfb (v1.4.5,
  82 стр.).
