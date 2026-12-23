# translate-all — коллекция глав (RU)

Переводы манги **少帥每天都在吃醋 — 變月文化 — 包子漫畫** (slug `shaoshuaimeitianduzaichicu-bianyuewenhua`,
источник **twmanga.com**), полученные существующим парсером проекта и переведённые его pipeline.

## Статус по главам

| Глава | Страниц | Оригиналы | Перевод | QA | Статус |
|---|---|---|---|---|---|
| 69 (第69話) | 82 | нет в репозитории | авто 24/28 | частично | черновик (предел OCR) |
| 70 (第70話) | 85 | `Глава_70/original/` | курируемый 23/23 | pass (0 damage) | **готово** |
| 71 (第71話) | 50 | `Глава_71/original/` (реальный парсер) | авто 16/16 | draft | черновик, нужен ревью |

Полный машинный индекс — `CHAPTER_INDEX.json` (371 запись: реальные данные для 69–71,
остальные помечены `available_not_fetched`). Глоссарий — `GLOSSARY.md`. Контрольные
суммы — `SHA256SUMS.txt`.

## Структура главы
```
Глава_XX/
  original/            # исходные страницы (для 71 — с manifest.json и SHA256)
  pages/               # переведённые страницы PNG
  Глава_XX.pdf         # PDF (страница = страница)
  Глава_XX_длинный.png # длинная лента
  ocr.json translations.json report.json visual_qa.json dialogue_units.json
  README.md [QA_REPORT.md] [glossary.md]
```

## Источник и охват
- В источнике ~**371 глава** (последняя — `0_372.html`; нумерация `chapter N → 0_{N+1}.html`).
- Получено и переведено в этом проходе: **69, 70, 71**. Остальные доступны, но **не скачаны**
  (объём и стоимость перевода; discovery-селектор парсера на живом сайте не срабатывает —
  качать по прямым URL, см. `docs/translation/PARSER_CAPABILITY_AUDIT.md`).
- Глава 71 реально получена парсером: `tmanga parse --url .../0_72.html`.

## Честно о качестве
- **Глава 70** — приёмочное качество (курируемый манифест, visual QA 0 damage).
- **Главы 69 и 71** — автоматический режим: светлые облачка переведены, тёмные/текстурированные
  оставлены в оригинале, часть реплик не вписана/не распознана. Это предел OCR/очистки, а не
  «тихий успех»; подробности в `Глава_69/README.md` и `Глава_71/QA_REPORT.md`.

## Как добрать остальные главы
```bash
# каждая глава по прямому URL (resume-safe), затем перевод тем же pipeline:
tmanga parse --url "https://www.twmanga.com/comic/chapter/shaoshuaimeitianduzaichicu-bianyuewenhua/0_73.html" \
  --out translate-all/Глава_72/original --headless
CH69_CHAPTER=translate-all/Глава_72/original CH69_OUT=translate-all/Глава_72 \
CH69_LANG=chi_sim CH69_KIND=gemini CH69_MODEL=gemini-flash-lite-latest CH69_API_KEY="AQ.Ab8RN6IP5cJHQSEgoO0Wq1emFhchGjTthc0A58Jjjrk6IcONOg" \
CH69_STAGE=all cargo run --example chapter69_pipeline
```
Для качества уровня главы 70 — собрать курируемый манифест (см. skill `skill-translate`).
