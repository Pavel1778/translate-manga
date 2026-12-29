# translate-manga — код и корпус переводов

Ветка **`translate-all`** — рабочая: приложение (исходники в корне) и полный корпус
переводов маньхуа «少帥每天都在吃醋» (變月文化). Ветка **`main`** синхронизирована
с ней (PR #21) и содержит тот же код и корпус; отдельной «чистой кодовой» ветки
сейчас нет.

## Структура

```
proba/source/Глава_N/            оригинальные страницы (WebP/JPEG, порядок главы)
proba/translated/Глава_N/        Глава_N.pdf + report.json, translations.json,
                                 qa.json, ocr.json, chapter_map.json
proba/translated/TRANSLATION_BATCH_*.md, summary*.tsv
proba/chapter70_final/           курируемая приёмка главы 70 (эталон)
translate-pdf/                   сводные тома: Главы_071-080.pdf … + volumes.json
exp-ppocr/                       экспериментальный Python-пайплайн (PP-OCR, cleaning, QA)
manifest.json                    машинная сводка по главам
src-tauri/, src/, docs/, ...     приложение
```

## Покрытие

- **Исходники: 305 глав** — 69, 70 и 71–373.
- **Переводы: 303 главы** — весь диапазон 71–373, по PDF на главу.
- Глав **233, 272, 273** нет на twmanga/baozimh; они скачаны с зеркал
  (baozimh `0_234.html` → гл. 233; mh160 главы 274/275 → гл. 272/273) и
  переведены.
- Главы 69/70: исходники; курируемый прогон главы 70 — `proba/chapter70_final/`.

## Качество перевода

- `llm` — 71–126, 151–200, 233, 272, 273: Groq `qwen/qwen3.8-27b`,
  `openai/gpt-oss-120b`, `openai/gpt-oss-20b`.
- `draft` — 127–150: офлайн Argos `zh→en→ru` (CTranslate2).
- `corpus` — 201–373: черновик отдельного прогона (offline OCR + перевод).
- Ограничения: Tesseract путает мелкие/стилизованные иероглифы, часть реплик
  обрезана границей пузыря, пузыри на границе страниц ставятся на большую часть,
  водяные знаки удаляются не всегда.

## Обновление корпуса

```bash
# перевод одной главы (пример)
CH69_CHAPTER=proba/source/Глава_233 CH69_OUT=/tmp/out/Глава_233 \
CH69_STAGE=all CH69_LANG=chi_sim \
CH69_KIND=openai CH69_BASE=https://api.groq.com/openai/v1 \
CH69_MODEL=openai/gpt-oss-120b CH69_API_KEY=$FROM_API_KEY \
CH69_BATCH=100 CH69_FONT="Balsamiq Sans" \
cargo run --example chapter69_pipeline --manifest-path src-tauri/Cargo.toml
```

PDF+JSON складываются в `proba/translated/Глава_N/`; `manifest.json`
пересобирается скриптом из фактических файлов. Полные PNG-страницы и длинные
полосы в git не кладутся (см. `AGENTS.md`).

## Тома (сводные PDF)

`scripts/merge_chapters_pdf.py` склеивает постраничные PDF глав в тома по
10 глав (31 том, 303 главы, 23 027 страниц) в каталог `translate-pdf/`.
Слияние — клонирование страниц: каждая страница остаётся исходным JPEG
(`/DCTDecode`), перекодирования нет. В каждом томе закладка на главу.

```bash
pip install pypdf
python3 scripts/merge_chapters_pdf.py --dry-run   # раскладка томов
python3 scripts/merge_chapters_pdf.py             # собрать в translate-pdf/
python3 scripts/merge_chapters_pdf.py --verify    # страницы/размер/sha256 по volumes.json
```

Тома лежат в `translate-pdf/` рядом с `volumes.json` (диапазоны глав, страницы,
размер, sha256). Том ограничен 96 МиБ (`--max-bytes`) — ниже лимита GitHub
100 МБ, максимальный собранный том 67 МБ.
