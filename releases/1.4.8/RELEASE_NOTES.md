# Зато Перевели Studio 1.4.8

OCR-качество сложных вертикальных и обводочных CJK-надписей.
Теги 1.4.7 и старше не перезаписываются.

## Что нового

- **`抬头` распознаётся правильно.** CER снижен с **0.500** до **0.000**
  (conf 23.7). Причина была не в пороге confidence, а в выборе кандидатов:
  - `chi_sim_vert` на оригинале читал `7\n抬头`, где `7` имел confidence 0;
  - 2× upscale придумывал `襄记 / 把六` и выигрывал по score;
  - горизонтальные модели читали `格 | 头 ，` / `始 說`.
- **Фильтр шумовых слов:** zero-confidence однобуквенные **не-CJK** токены
  удаляются при сборке TSV. Реальный одиночный CJK-глиф (`国`) сохраняется.
- **Геометрия подписи:** узкие высокие колонки (≤120×320) читаются только
  вертикальной моделью и только по original/contrast; агрессивная бинаризация
  и upscale больше не изобретают лишние глифы. Горизонтальный проход остаётся
  fallback, если вертикальная модель не установлена.
- **Расширенный benchmark:** 11 случаев — традиционный/упрощённый китайский,
  вертикальный CN/JP, обводочная надпись, горизонтальные CN/JP/KR/RU/EN,
  смешанные credits.
- **Регрессии сохранены:** title 0.393, bubble 0.167, credits 0.000,
  vertical JP/CN 0.000, Korean 0.000; OCR-рамки, Undo/Redo, dirty-state,
  batch OCR и экспорт не изменялись.

## Проверено

- Frontend **322** PASS; Rust **225** PASS + 32 ignored; Clippy 0; fmt PASS;
  `npm audit` 0; `cargo audit` 0 vulnerabilities; config 15/15.
- Реальные OCR: title/bubble/credits, vertical JP/CN, outlined caption,
  page OCR; 82-страничная глава.
- Save/open, экспорт 6 форматов, offline MT — регрессии v1.4.7.
- GUI: ZIP-импорт, OCR, экспорт, IME (Linux) — регрессии v1.4.7.
- NSIS build/install-smoke — CI workflow v1.4.7; GUI Windows остаётся BLOCKED.

## Ограничения

- Windows GUI — BLOCKED (нет desktop/VM); Windows/macOS IME — NOT TESTED.
- Updater не подписан — BLOCKED.
- Pivot-перевод буквальный.
- Unmaintained/yanked Rust crates — ACCEPTED.
- Другие декоративные шрифты (не `抬头`) по-прежнему model-limited.

Полный отчёт: `docs/DEVELOPMENT_REPORT_V1.4.8.md`.
