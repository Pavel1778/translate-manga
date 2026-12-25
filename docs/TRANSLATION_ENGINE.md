# Translation Engine

## Провайдеры

`ProviderConfig` + `ai::translate_batch`: Ollama, OpenAI, OpenRouter, Anthropic,
Gemini, OpenAI-compatible. Ключ — настройки/keyring/`CH69_API_KEY` /
`GEMINI_API_KEY` / `OPENROUTER_API_KEY`. `CH69_MODEL` — основная модель,
`CH69_FALLBACK_MODEL` — резервная. Есть `offline_mt` (CTranslate2) и no-op
`translate = none` в CLI; платный API не обязателен.

## Логические реплики

`dialogue::build_units`:
- сортировка по странице/строке (RTL для японского);
- склейка продолжения предложения и пузыря, разрезанного границей страницы;
- speaker — только если имя есть в глоссарии; не выдумывается.

Перевод запрашивается для unit, не для каждого OCR-бокса. Если unit объединил
несколько боксов, текст ставится в один (самый большой), чтобы не дублировать.

## Промпт

`translation::build_instructions(kind, speaker, glossary)`:
- литературный русский, без кальки и обрыва;
- сохранять смысл/эмоцию/характер;
- без иероглифов, имена — кириллицей;
- без пояснений/кавычек/вариантов;
- тип текста и глоссарий в контексте.

## Независимая проверка

`translation::review_instructions` + `review_context` (исходник, черновик, сцена,
глоссарий) — отдельный проход, другой промпт. Возвращает только исправленную
реплику. Если проверка даёт blocking-issues, остаётся черновик.

## Quality issues

`Empty, UntranslatedCjk, Truncated, Fragment, TooShort, TooLong, RepeatedWord,
SameAsSource, MixedPoliteness, ReviewerNote, OnlyPunctuation`.
Blocking: empty, CJK, truncated, fragment, too_short, same_as_source,
only_punctuation, reviewer_note. После двух попыток и review проблемный unit
помечается `quality-error`.

## Глоссарий

`glossary::Glossary` — JSON (`source`, `target`, `kind`, `locked`, `chapter`).
- закреплённую запись нельзя заменить молча;
- `conflicts()` показывает источник с разными переводами;
- `prompt_pairs` отправляет только релевантные записи;
- `apply_locked` убирает CJK-остатки имён.

## Ограничения

- Character context — по именам/обращениям/глоссарию, без распознавания лиц.
- Авто-извлечение глоссария не реализовано.
- Качество локальной модели зависит от установленной CTranslate2-модели.
