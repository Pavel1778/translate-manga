# Context and translation

## Providers

Ollama, OpenAI-compatible, OpenRouter, Anthropic, Gemini. No mandatory paid API;
Ollama is a first-class local path.

## Context

- Each batch carries the page and the neighbouring reply texts.
- A chapter-level glossary is merged from built-ins and `proba/report/glossary.json`.
- Logical replies (cross-page merged) are translated once, not per fragment.

## Rules

- Natural literary Russian, no calque.
- Keep names/terms consistent; transliterate names.
- Do not invent text for damaged OCR; translate the readable part and flag it.
- Do not drop meaning to fit the bubble; fit the layout instead.

## QA

`manga::qa_flags`: `untranslated_cjk`, `truncated`, `fragment`, `too_short`,
`ocr_noise`, `idiom_miss`. One retry for broken automatic replies; curated
manifest translations are never rewritten.

**Known blind spot:** QA compares the translation to the recognised source, so it
cannot detect a corrupt OCR source. The automatic chapter-70 run had 0 QA flags
while missing 4 real bubbles — source-level problems must be caught by the OCR
completeness checks and the manifest/review step, not by text QA alone.

## Planned

- Chapter-level character/scene context and speaker attribution.
- A separate literary-review pass (naturalness/grammar) with a bounded retry.
- Glossary auto-population with human confirmation.

Status: context+glossary+QA **PARTIAL/VERIFIED** on chapter 70 curated;
character/scene model **OPEN**.
