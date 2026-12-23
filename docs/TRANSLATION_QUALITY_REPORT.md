# Translation quality report

Date: 2026-12-23. Chapter 70, 23 dialogue units.

## Method

1. Curated OCR text (23 human-checked boxes).
2. Local machine translation: Argos/CTranslate2 zh→en→ru (`CH69_KIND=offline`).
3. Post-edit of every unit by the agent; machine output kept in
   `translations.json`, edited text in `translations_edited.json`, status
   `edited` in `dialogue_units.json`.
4. Glossary: built-in names (`Ян На`, `семья Лин`, `А Чэн`, `Му Эр`,
   `третья мисс`) plus `glossary.json`.

## Coverage and consistency

- 23/23 units translated; no empty unit, no CJK left in the output.
- 6 units span a page seam; they are one logical unit with a page range.
- Names are consistent across pages (`А Чэн`, `Му Эр`, `семья Лин`,
  `третья мисс`, `вторая мисс`).
- Register is conversational; no bookish constructions.

## Machine output vs edited output

| Source | Machine | Edited |
|---|---|---|
| 你要是不说还好，现在反而有点疼了。 | Если ты не скажешь так, будет немного больно. | Раньше не болело, а теперь вот разболелось. |
| 怎么办，已经过了门禁时间。 | Он уже прошел комендантский час. | Что делать? Мы уже пропустили комендантский час. |
| 快点，再不回去被人发现了，你肯定要挨 | Да ладно, тебя накажут, если тебя не найдут. | Быстрее, если не вернёмся и нас заметят, тебе точно влетит. |
| 好了，现在下去吧。 | Ладно, продолжай. | Всё, теперь спускайся. |
| 二小姐，得罪了。 | Мисс, простите. | Вторая мисс, простите за дерзость. |

The machine pass alone produced at least five semantic errors (wrong subject,
wrong conditional, invented detail). This is why the offline path is not
presented as publication-ready without editing.

## QA

- `manga::qa_flags`: 0 flags after editing (no `untranslated_cjk`, `truncated`,
  `fragment`, `too_short`, `ocr_noise`, `idiom_miss`).
- The QA retry pass exists and runs for automatic replies only; curated
  manifest text is never rewritten by it.
- No independent human reviewer was available; the edit is by the agent and is
  marked as such. This is **not** an independent translation acceptance.

## Limitations

- Source is a regression chapter used during tuning.
- OCR text is curated, so translation quality is measured on clean text, not on
  the automatic OCR ceiling.
- A better direct zh→ru model (or a provider with quota) would likely reduce
  the number of edits; the free API tiers were exhausted (Gemini 429, OpenRouter
  free pool 429).
