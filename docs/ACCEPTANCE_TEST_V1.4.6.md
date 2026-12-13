# Приёмка v1.4.6

Дата: 2026-12-12. База: v1.4.5 (`519a685`) + `3e0f8cb`.

## Автоматические проверки

| Проверка | Результат |
| --- | --- |
| `npm test` | 322 PASS (44 файла) |
| `npx tsc --noEmit` | PASS |
| `npm run build` | PASS |
| `npm audit --audit-level=high` | 0 |
| `cargo fmt --check` | PASS |
| `cargo clippy --locked --all-targets` | 0 warnings |
| `cargo test --locked` | 224 PASS, 31 ignored |
| `verify_release.py --config-only` | 15/15 |

## Реальные проверки

- OCR CER benchmark: title auto 0.393, bubble 0.167, credits 0.000.
- Вертикальный OCR JP/CN — PASS.
- Offline MT: 7 PASS (pivot, абзацы, glossary, длинный диалог, cancel).
- Export 6 форматов, 82 стр. — PASS (159,6 с).
- Save/open 800×41240 — PASS (24,8 / 12,6 с).
- page_ops_bench 20/50/100: импорт 165/342/696 мс, export PNG
  338/843/1743 мс, RSS 202/458/793 МБ.

## GUI

Использованы доказательства v1.4.5 (запуск, OCR, 2 рамки, move+Undo,
Undo/Redo, GUI export 20 JPEG+ZIP, Unicode). В v1.4.6 визуальных изменений
нет; выполнена проверка запуска DEB/AppImage v1.4.6.

Скриншоты: `docs/acceptance-v1.4.5/`, `docs/acceptance-v1.4.6/`.

## Не проверено

Windows GUI/NSIS, IME, batch multi-region GUI, dirty-after-open, updater
signing, cargo-audit.
