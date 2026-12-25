# Зато Перевели Studio 1.4.7

OCR-качество, реальная IME-композиция и безопасность зависимостей.
Теги 1.4.5 и старше не перезаписываются.

## Что нового

- **OCR scoring:** пунктуация больше не считается распознанным содержимым.
  `格 | 头 ，` больше не обгоняет более чистое короткое чтение.
- **Вертикальный скрипт:** `chi_auto` больше не переписывает читаемую
  упрощённую вертикаль (`中国文字`) в традиционную (`中國文字`) только из-за
  более высокого confidence. Benchmark: CER 0.250 → **0.000**.
- **Реальная IME-композиция:** проверены IBus Pinyin (**你好**), Hangul
  (**한글**) и Mozc (**日本語**) в inline-редакторе под Xvfb; Escape отменяет
  preedit, Ctrl+Enter коммитит блок, Ctrl+Z отменяет.
- **Безопасность:** `zip 2.6.1` → **9.9.0**, `serde_json` → **1.0.157**.
  `cargo audit`: **0 vulnerabilities** (остались unmaintained/yanked warnings
  без patched-релизов).
- **Windows:** workflow сборки NSIS + silent install/uninstall smoke
  **PASS** на `windows-latest` (NSIS 4 745 278 байт, артефакт CI).
- **Перевод:** реальные 8 ignored-тестов PASS, включая backend-cancel.
  Pivot остаётся буквальным; direct-моделей `zh→ru`/`ja→ru` у Argos нет.

## Проверено

- Frontend **322** тест PASS; Rust **225** PASS + 32 ignored; Clippy 0;
  fmt PASS; `npm audit` 0; `cargo audit` 0 vulnerabilities; config 15/15.
- Реальный OCR: 82 страницы, title/bubble/credits/vertical, export 6 форматов,
  save/open 800×41240.
- Реальный offline MT: zh→ru, ja→ru, абзацы, длинный диалог, глоссарий, cancel.
- GUI: ZIP-импорт, OCR, Undo/Redo, экспорт 20 JPEG+ZIP, IME Pinyin/Hangul/Mozc.

## Ограничения

- Обводочная подпись `抬头` по-прежнему OPEN.
- Windows GUI не проверен (нет Windows desktop/VM) — BLOCKED; NSIS
  build/install-smoke — CI PASS.
- IME проверена на Linux/Xvfb; Windows/macOS IME NOT_TESTED.
- Pivot-перевод буквальный.
- Updater не подписан — BLOCKED.
- Корейский/китайский требуют CJK-шрифт.

Полный отчёт: `docs/DEVELOPMENT_REPORT_V1.4.7.md`.
