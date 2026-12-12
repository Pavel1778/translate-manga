# Приёмка v1.4.4

Дата: 2026-12-12. База: опубликованный `v1.4.3` (`d920394`), merge `762ae87`.
Ветка `feature/v1.4.2-functional-quality`.

## Автоматические проверки

| Проверка | Результат |
| --- | --- |
| `npm test` | 316 PASS (43 файла) |
| `npx tsc --noEmit` | PASS |
| `npm run build` | PASS |
| `npm audit --audit-level=high` | 0 |
| `cargo fmt --check` | PASS |
| `cargo clippy --locked --all-targets` | 0 warnings |
| `cargo test --locked` | 211 PASS, 29 ignored |
| `verify_release.py --config-only` | 15/15 |

## Реальные проверки

- Вертикальный OCR: `ocr_region_reads_vertical_japanese`,
  `ocr_region_reads_vertical_chinese`, `page_ocr_detects_vertical_japanese`,
  `page_ocr_reads_explicit_vertical_language` — PASS.
- Реальные страницы: бабл 010, credits 003, титул 001 — PASS.
- `real_chapter_ocr`: 82 стр., 0 ошибок, 102 с.
- Offline MT: glossary (имена сохранены), длинный диалог (5 абзацев),
  абзацы, zh→ru pivot, 584-символьный текст — PASS.

## GUI (Xvfb 1600×1000)

- Запуск главы 69 (82 стр.) — PASS.
- OCR титула + inline-редактор + Escape → «Сохранено» — PASS.
- Commit текста → «Не сохранено»; Ctrl+Z → «Сохранено» — PASS.
- Офлайн-перевод без ключа — PASS.
- Split View — PASS.
- Инструмент фигуры остаётся активным — PASS.
- Select «Переводчика» показывает полный текст — PASS.

Скриншоты: `docs/acceptance-v1.4.4/`.

## Не проверено

- Windows GUI/NSIS (BLOCKED).
- Строгий network namespace (unshare запрещён).
- IME-ввод CJK через автоматизацию.
- Batch multi-region в 1.4.4 отдельно (унаследован из v1.4.3).

## Артефакты

- DEB 4 476 292 Б (`fde00e80…`), AppImage 97 212 920 Б (`439437e9…`),
  `SHA256SUMS.txt` проверен.
- DEB и AppImage запущены под Xvfb с главой 69 (82 стр.), версия `v1.4.4`.

## Публикация

- GitHub Release v1.4.4: DEB, AppImage, SHA256SUMS, KNOWN_LIMITATIONS.
- Скачанные ассеты проверены `sha256sum -c` → OK.
- CI `main` run `49020087829` — success.

## Финальные реальные проверки

- OCR 82 стр.: 188 регионов, 0 ошибок, 44,9 с.
- Экспорт 6 форматов (jpg-parts/jpg-long/png/zip/cbz/folder), 82 стр. — PASS.
- Save/open 800×41240: 24,2 с / 12,6 с — PASS.
