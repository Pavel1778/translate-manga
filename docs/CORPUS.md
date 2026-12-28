# Корпус глав: каноническая раскладка (2026-12-28)

Эта страница — единственный актуальный инвентарь корпусных данных.
Она заменяет корпусный README ветки `translate-all` (туда входили счётчики
уже удалённых дублей `source/`/`translate/`) и отчёты-пилоты пакетов
71–75/151–200 как источник «что где лежит» (сами отчёты сохранены как история).

## Раскладка

```
proba/source/Глава_N/<NNN>.webp          исходные страницы (канон, 2 части слиты, <450px полосы отфильтрованы)
proba/translated/Глава_N/                переводы 71-200: PDF + report/translations/ocr/chapter_map/source_chapter.json
proba/original/Глава_70/, proba/final/   эталонная курируемая глава 70 (+ PDF/длинный PNG в final)
proba/report/, proba/validation/         отчёты эталонной главы 70
exp-ppocr/Глава_N/                       архив эксперимента PP-OCR (главы 1-12, 69-75): original/pages/JSON
workspace/                               выходы python-пайплайна и аудиты (jobs/audits/exp)
```

Удалённые 2026-12-28 дубли (не возвращать, запрещены в `.gitignore`):
`source/` (183 гл. — подмножество `proba/source`, кроме 69–70),
`translate/` (32 гл. draft 69–100 — заменены `proba/translated`),
`originals/` (96 манифестов без страниц), корневой `skill-translate/`
(дубль `.agents/skills/skill-translate/`).

## Покрытие

| Диапазон | Исходники | Переводы | Примечание |
|---|---|---|---|
| 1–12 | exp-ppocr | нет (эксперимент) | страницы только в архиве эксперимента |
| 13–19 | нет | нет | не скачивались |
| 20–68 | **нет нигде** | нет | закачать парсером (`tmanga parse`) при доступной сети |
| 69 | proba/source (добавлена 2026-12-28 из exp-ppocr originals) + `Глава_69.zip` | авто, needs_manual_review (exp-ppocr) | эталон — не курируемый манифест |
| 70 | proba/source (добавлена 2026-12-28 из proba/original) | курируемый эталон 23/23 (proba/final, artifacts/delivery/chapter70) | единственный принятый эталон качества |
| 71–200 | proba/source | **да, 130 глав** (proba/translated) | верифицировано 2026-12-28 |
| 201–250 | proba/source (49/50) | **да, 49 глав** (пилот, manual draft) | нет гл. 233 — отсутствует на сайте (404); верифицировано 2026-12-28, 0 ошибок |
| 251–373 | proba/source | нет | нет гл. 272, 273 — отсутствуют на сайте |

Источник: twmanga.com, «少帥每天都在吃醋» (slug
`shaoshuaimeitianduzaichicu-bianyuewenhua`). Номер главы ≠ индекс URL —
номер берётся из `<title>` («第N話»), см. AGENTS.md (2026-12-25).

## Качество переводов 71–200

Верификация `scripts/verify_translations.py` (2026-12-28,
[отчёт](translation/VERIFICATION_71_200.md)): 9662 страницы, 4198/4199 реплик
переведено, вписалось в боксы 78,4%. По диапазонам моделей:
71–88 Groq qwen3.8-27b; 89–126 Groq gpt-oss (120b/20b); 127–150 офлайн Argos
zh→en→ru (черновик, в старых report.json ошибочно помечен gemini);
151–200 Groq gpt-oss-120b/20b. Известные дефекты: гл. 122 bub-31 (битый OCR),
78 missing glyphs (36 глав), untranslated CJK (гл. 78/119/126).

## Как проверить и как продолжать

```bash
python3 scripts/verify_translations.py --chapters 71-200 --md /tmp/v.md
python3 scripts/verify_translations.py --chapters 201-250   # 49 глав, 0 ошибок
```

Пакет 201–250: пилот готов целиком, кроме отсутствующей 233
(`docs/translation/TRANSLATION_BATCH_201_250_PILOT.md`,
`scripts/dev-env/pilot_translate.py`). Для сравнения/перевода следующих глав — Rust-драйвер
`chapter69_pipeline` — см. `.agents/skills/skill-translate/references/pipeline-cli.md`
(нужны cargo, tesseract и ключ провайдера; в offline-песочнице без сети и
ключей пакет не переводится — только OCR-пилот + ручной перевод + рендер,
честно помеченный draft).

## Правовая оговорка

Исходные страницы — собственность правообладателей, включены для личной
работы над переводом; по требованию правообладателя каталоги будут удалены.
