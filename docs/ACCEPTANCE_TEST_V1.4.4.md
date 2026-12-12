# Приёмка v1.4.3

Дата: 2026-12-12. База: `3b7f35c` (v1.4.2). Ветка
`feature/v1.4.2-functional-quality`.

## Автоматические проверки

| Проверка | Результат |
| --- | --- |
| `npm test` | 310 PASS (42 файла) |
| `npx tsc --noEmit` | PASS |
| `npm run build` | PASS |
| `npm audit --audit-level=high` | 0 |
| `cargo fmt --check` | PASS |
| `cargo clippy --locked --all-targets` | 0 warnings |
| `cargo test --locked` | 206 PASS, 26 ignored |
| `verify_release.py --config-only` | 15/15 |

## Реальные проверки

- OCR: bubble/credits/title/vertical JP/vertical CN/inverted — PASS.
- `real_chapter_ocr`: 82 стр., 0 ошибок, 102 с.
- `real_chapter_export_all_formats`: jpg-parts, jpg-long, png, zip, cbz,
  folder; 82 стр., RSS ≤ 198 МБ.
- `real_project_save_and_open`: 800×41240, save 24 с / open 12,6 с.
- Offline MT: zh→ru pivot, абзацы, 584-символьный текст — PASS.

## GUI (Xvfb 1600×1000)

- Запуск главы 69 (82 стр.) — PASS.
- OCR титула + «Вставить на страницу» + Escape → «Сохранено» — PASS.
- Commit текста → «Не сохранено»; Ctrl+Z → «Сохранено» — PASS.
- Офлайн-перевод без ключа — PASS.
- Split View — PASS.
- Инструмент фигуры остаётся активным после создания — PASS.

Скриншоты: `docs/acceptance-v1.4.3/`.

## Не проверено

- Windows GUI/NSIS (BLOCKED).
- Строгий network namespace (unshare запрещён в песочнице).
- IME-ввод CJK через автоматизацию.

## Артефакты

- DEB 4 468 696 Б (`7b94d3d9…`), AppImage 97 200 632 Б (`abda9532…`),
  `SHA256SUMS.txt` проверен.
- DEB и AppImage запущены под Xvfb с главой 69 (82 стр.), версия `v1.4.3`.
