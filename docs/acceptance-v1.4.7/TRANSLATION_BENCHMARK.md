# Translation benchmark — v1.4.7

## Available free offline models

Argos index (2026-12): relevant pairs are `zh→en` 1.9, `ja→en` 1.1 and
`en→ru` 1.9. There is **no direct** `zh→ru`, `ja→ru`, `ko→ru`, `zh→ja` or
`ja→zh` package. Russian output for Chinese/Japanese therefore requires the
English pivot.

## Real test results

`ZPS_MT_MODELS=/tmp/mt-models cargo test --locked -- --ignored --nocapture offline_mt_real`

**8 passed, 0 failed** (174 s), including:

- zh→en: `Hello.`; zh→ru: `Добрый день, это комический разговор.`
- ja→ru: `Здравствуй, мир. Это комический разговор.`
- Paragraphs: `Здравствуйте, весь мир.\n\nЭто комический разговор.`
- Long dialogue (5 paragraphs, order and breaks kept):
  `Здравствуйте, я Форести. … Учитель сказал не приближаться к этому холму. …
  Беги, не оглядывайся!`
- Glossary: name and term protected.
- Cancellation: `offline_mt_real_cancel_stops_long_translation` passes; the
  backend stops between chunks, not just the UI.

## Quality assessment

- Meaning and order are preserved on the tested dialogues; no dropped
  paragraphs or duplicated text.
- Phrasing is **literal**: pivot through English loses idiom, gender/address
  nuance and manga-specific tone. It is not presented as literary translation.
- Names without a glossary may be translated as words.

## Alternatives

- Direct OPUS-MT/Marian models would need CTranslate2 conversion, several
  hundred MB per pair and a separate download/integrity pipeline; not integrated
  in this release.
- Paid/online providers remain optional and are never required.

**Status: functional VERIFIED; literary quality PARTIAL/OPEN.**
