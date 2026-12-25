# QA — Глава 71 (полная, обе части, авто)

- Страниц: 88; PDF: 88; реплик: 33; переведено: 33.
- text fit: 23/33, misses: 10; missing glyphs: 0; untranslatedCjk: 0.
- очистка: 29/33; visual QA damage: 0, erased ink: 0.
- OCR: raw 119, kept None, rejected 78.

## Очередь ручной проверки (не вписавшиеся реплики)

| id | page | reason | size |
|---|---|---|---|
| bub-5 | 15 | too_tall | 12.0 |
| bub-17 | 46 | word_too_wide | 12.0 |
| bub-20 | 50 | word_too_wide | 12.0 |
| bub-21 | 50 | too_tall | 12.0 |
| bub-23 | 60 | too_tall | 12.0 |
| bub-24 | 61 | too_tall | 12.0 |
| bub-28 | 66 | word_too_wide | 12.0 |
| bub-30 | 71 | too_tall | 12.0 |
| bub-34 | 81 | word_too_wide | 12.0 |
| bub-35 | 83 | word_too_wide | 12.0 |

## Известные дефекты авто-режима
- Тёмные/спики-облачка: очистка не заливает безопасно → остаётся китайский текст (напр. стр. 45).
- Часть реплик не вписана (таблица выше) — рендер честно пропустил (fits=false), не overflow.
- Возможны пропущенные мелкие реплики (OCR rejected regions).

Статус: **needs_manual_review** (содержимое полное по страницам; качество авто).

## CJK-Zero pass applied (partial)
Run: `scripts/dev-env/cjk_zero_apply.py --chapters 70,71` (ch70 reverted to preserve reference).
- ch71 final-PNG re-OCR: **before = 331 CJK chars → after = 127** (84 fragments erased,
  189 skipped as textured/unsafe-to-fill). PDF regenerated from edited pages (88).
- **Not zero.** Reasons: (a) tesseract cannot see white-on-dark glyphs (e.g. page 45 dark/spiky
  bubble → undetectable, so neither audit nor erase captures it); (b) textured backgrounds are
  skipped to avoid art damage. These remain as named exceptions for the engine-level CJK-Zero
  pass (detector + stroke-mask inpaint + RU placement), not silently claimed clean.
