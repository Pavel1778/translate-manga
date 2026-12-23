# Quality Assurance

## Автоматические проверки

`qa::ChapterQa` считает отдельно:
- detection — средняя confidence регионов (эвристика, не ground truth);
- translation — translated + отсутствие CJK/обрывов/фрагментов;
- cleaning — доля принятых очисток;
- lettering — переполнения и missing glyphs;
- composition — blank/duplicates/order notes.

Проблемы не сворачиваются в одну «оценку качества»: каждая имеет basis.
Blocking: missing glyphs, CJK, truncated, fragment, order notes.

## Диагностика

Для каждого региона сохраняются `qa/<id>_{original,detection,mask,cleaned,final}.png`.
`detection` — красный bbox, `mask` — красная маска текста, `cleaned` — слой до
lettering, `final` — итоговая страница.

## Регрессия

- Глава 70 — исторический dataset (`proba/`), 23 проверенных облачка, 85 PNG,
  PDF, long PNG.
- Глава 69 — независимый прогон без манифеста (`proba/independent/Глава_69`),
  результаты и `qa.json`.
- Модульные тесты: page_analysis (кроп/blank/duplicate/deskew), vision,
  dialogue, glossary, translation, qa.

## Критерии приёмки

Не считать главу готовой, если:
- есть missing glyphs / CJK / обрыв;
- порядок страниц нарушен;
- кроп удалил полосу с рисунком;
- cleaning rejected без ручной проверки;
- текст выходит за облачко;
- PDF/PNG расходятся.

## Ограничения

- Нет пиксельного ground truth для детекции/перевода.
- Оценки диагностические, не сертификация.
- Визуальная проверка обязательна для изменённых страниц.
