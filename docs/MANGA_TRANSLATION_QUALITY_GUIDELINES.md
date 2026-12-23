# Manga translation quality guidelines

Rules for the scanlation pipeline (OCR → understanding → translation → cleaning
→ typesetting). These are heuristics, not a trained model.

## 1. What to translate

Translate:

- `SPEECH` — dialogue in a bubble with a tail.
- `THOUGHT` — internal monologue (often ellipsis/soft shape).
- `NARRATION` — caption boxes carrying plot information.
- `MESSAGE` — notes, letters, on-screen messages with plot value.
- `SIGN` — signs that carry meaning for the scene.

Do not translate:

- `WATERMARK`, `LOGO`, site names, scanlation credits.
- `DECORATION` and background lettering with no plot value.
- `SFX` by default (keep the original art); translating SFX is an explicit choice.

Never decide from characters alone. Use geometry (aspect, position, page edge),
bubble-like shape, distance to artwork, and neighbours. A low-confidence region
that looks like a bubble must go to a second pass, not be dropped silently.

## 2. Reading order

- Chinese/Korean manhua: top-to-bottom, left-to-right; webtoon strips are
  vertical.
- Japanese manga: top-to-bottom, right-to-left.
- Panels (when detected) order bubbles before page-level ordering.
- A reply split by a page boundary is one logical reply: OCR a strip across the
  cut and translate it once.

## 3. Translation

- Natural literary Russian, not word-for-word.
- Keep names/terms consistent via the glossary; transliterate names.
- Preserve emotion, irony, register; short replies stay short.
- Do not invent text when OCR is damaged; translate only the readable part and
  mark the region.
- Do not add information that is not in the source.
- Do not drop meaning to make the text fit; fit the layout instead.

## 4. Translation QA

Flag and retry once:

- `untranslated_cjk` — target still has CJK.
- `truncated` — target ends with `...`, source does not.
- `fragment` — starts lowercase or ends on a preposition/conjunction.
- `too_short` — long source, fewer than two target words.
- `ocr_noise` — target contains `|`/`\`.
- `idiom_miss` — known idiom not handled (`嫁给我` → «замуж»).

A flag is reported with page/id/source/target. Retry only once; never rewrite
meaning silently in a loop.

## 5. Typesetting

- Balsamiq Sans (bundled, full Cyrillic) + DejaVu glyph fallback.
- Word-safe wrapping; no mid-word breaks.
- 11–64 px, comfortable line spacing, padding, centred.
- Text must stay inside the bubble and off the tail/characters.
- Never shrink below readable size to fit; shorten the wording first.

## 6. Cleaning

- Only near-neutral dark glyph pixels are text (luma < 170, chroma < 25).
- Flat white bubbles: repaint the dilated glyph mask with the local background.
- Textured areas: small diffusion inpaint over the glyph mask only.
- Never fill a loose rectangle over artwork.

## 7. Honesty

- `N/M translated` means N of M detected regions, not N of all bubbles.
- Report missed/uncertain regions with page and reason.
- Do not mark a feature verified without a real page render or a passing test.
