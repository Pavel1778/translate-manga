# Translation guidelines and production checklist

## Principles

1. Translate the **DialogueUnit**, not the raw OCR line. A unit may span lines
   and pages and must keep the order of the source.
2. Never invent content. If the OCR is unreadable, the unit stays untranslated
   and is flagged, never filled with a plausible guess.
3. Keep one voice per character: address form (ты/вы), register, verbal habits.
4. Terminology is fixed by the glossary; locked entries are never changed by the
   model (`Glossary::apply_locked`).
5. Natural Russian over literal syntax: no calques, no clerical style, no
   "является" where "—" works.
6. No explanations, no alternative variants, no quotes around the answer.
7. Names are transliterated consistently; the glossary is the only source of
   truth for them.

## States a unit can be in

`not_translated` → `machine_translated` → `reviewed` → `edited` → `accepted`
(plus `blocked`, `rejected`).

Rules:

- `machine_translated` is never reported as a finished translation.
- A manual edit must survive a re-run: the pipeline writes machine output to
  `translations.json`, edits belong to `translations_edited.json` and are
  applied on top, never overwritten.
- A locally generated draft is labelled `local_draft` until reviewed.

## 429 / provider failure

- Save progress per unit; keep already translated units.
- Record the blocking reason and the provider/model in the report.
- No infinite retry: bounded attempts with backoff, then stop and report
  `BLOCKED`.
- Never mix translations from different providers in one chapter without
  recording which unit came from where.

## Quality pass before export

For **each** unit:

- [ ] source text preserved unchanged in the report
- [ ] translation non-empty, no CJK left
- [ ] names/addresses match the glossary
- [ ] length fits the bubble, or the unit is flagged
- [ ] no duplicated or merged-by-mistake dialogue
- [ ] reading order matches the source

For the **chapter**:

- [ ] every page visually inspected (original vs result)
- [ ] no original text left under the translation
- [ ] no text outside the balloon
- [ ] contours intact
- [ ] all skipped/fragment regions listed explicitly
- [ ] PDF opens, page count matches, order correct

## Export levels (never mixed)

| Level | Contents | May be published? |
| --- | --- | --- |
| `ocr_preview` | detected boxes + OCR text | no |
| `untranslated_preview` | cleaned pages, no lettering | no |
| `machine_draft` | machine translations, unreviewed | no |
| `reviewed` | machine + human review | internal |
| `final` | all units accepted, QA clean | yes |

## Definition of done for a chapter

A chapter is `PRODUCTION READY` only when: every detected unit has a translation
or an explicit blocker, all pages are visually checked, QA has no blocking
flags, and the PDF/PNG export was opened and verified. Otherwise the status is
`PARTIAL` or `BLOCKED`, and the report says so.
