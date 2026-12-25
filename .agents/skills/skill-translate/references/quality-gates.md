# Quality gates & acceptance

## Statuses (source vs translation are separate)
- source: `accepted` | `review` | `blocked`
- translation: `candidate` | `accepted` | `review` | `rejected` | `missing`

Rules:
- `candidate` never becomes `accepted` automatically; acceptance is an explicit act.
- `blocked` and (strict mode) `review` are NOT exported; they stay inspectable.
- A failed/blocked translation must preserve original + candidate + reason + provider/model.
- Never let a frontend or legacy export path bypass the policy.

## QA codes (translation)
`untranslated_cjk` (CJK left in RU), `truncated` (cut sentence), `fragment` (starts/ends mid-thought),
`too_short`, `ocr_noise` (garbage source), `idiom_miss`, plus length/duplicate heuristics that
consider page + neighbours, not a single global threshold.

## Metrics to read in `report.json`
- `textFit`: `checked`, `fits`, `misses`, `missingGlyphs`, `skipped`. Target `fits==checked`,
  `missingGlyphs==0`.
- `translation`: `bubbles`, `translated`, `errors`. `translated < bubbles` is honest OCR ceiling.
- `visualQa`: `pages`, `damagePages`, `erasedInk` (dark pixels turning light OUTSIDE lettering),
  `maxOutsideOfChanged`. Target `damagePages==0`, `erasedInk==0`.
- `cleaning`: `applied`, `bubbles`, `protectedInk` (bubble outlines restored).

## Acceptance checklist (do all)
1. Counts: translated/bubbles, fits/checked, missingGlyphs, untranslatedCjk.
2. Visual: open a text page, a dark/art page, and any page listed as previously buggy.
3. Restored/untranslated bubbles: list page + box + reason (OCR partial, watermark, non-dialogue).
4. PDF page count == PNG count == source pages; order preserved.
5. Originals unchanged; curated vs automatic clearly labelled.
6. Do not fix a failing metric by editing the threshold or skipping the test.
