# AI / OCR workflow report

Date: 2026-12-13 · Stage 3 · version 1.4.9

## 1. Manga Profiles → AI request (C1 / AUDIT-09)

A profile is a saved bundle of OCR language, target language, `contextLevel`,
AI instructions, glossary and text style. Applying a profile writes those into
the editor settings; the translation request is built from exactly those settings:

- `applyMangaProfile` sets `targetLanguage`, `ocrToolLang`, `contextLevel`,
  `aiInstructions`, `glossary`, `textStyle`, `activeProfileId`.
- `translateRegions` reads `targetLanguageRef`, `contextLevelRef`,
  `aiInstructionsRef`, `glossaryRef` and calls `ai_translate_batch`.
- Backend `ai::translation_messages` embeds target, glossary, context and
  instructions into the system/user prompt.

So the selected profile really reaches the model — not just the UI.

### Tests

- `mangaProfiles.test.ts`: capture trims/copies a profile including
  `contextLevel`, `aiInstructions`, `glossary`, `targetLanguage`; context levels
  map to neighbour radius; storage round-trip; corrupt storage is ignored.
- `ai.rs::tests::translation_prompt_carries_instructions_glossary_and_context`
  and `empty_instructions_are_omitted_from_the_prompt` assert the prompt
  contains the instructions, glossary and context (and omits empty ones).

## 2. Verified AI workflow (Stage 2 regression, still valid)

Real Gemini `gemini-3.1-flash-lite` through the OCR panel: OCR two regions →
edit source → add regions → translate → insert text → Undo/Redo → save → reopen
(File→Open and `.zpproj` startup path) → translations and region links persist;
keyring survives restart; provider 404 surfaced with previous translation kept;
recovery after fixing the model; target language switch ru→en→ru. Details in
`docs/FUNCTIONAL_ACCEPTANCE_REPORT.md` (Stage 2 addendum).

## 3. Document-scoped AI/OCR state

With multi-document, the OCR regions, translations, glossary, AI instructions,
target language, context level, vector history and dirty state are part of the
per-`docId` snapshot (`EditorSnapshot`). Editing one document does not change
another's translation or OCR state (GUI-verified in
`MULTI_DOCUMENT_IMPLEMENTATION_REPORT.md`).

The original OCR text and the translation remain separate arrays
(`ocrRegions[].text` vs `translations[].target`); translation never overwrites
the recognised source.

## 4. Provider audit (C2)

| Provider | Status |
| --- | --- |
| Gemini | VERIFIED end-to-end (GUI + `real_gemini_translation`) |
| OpenRouter | configured; upstream 402 (no credits) — cannot verify a paid answer here |
| Anthropic | configured endpoint; not exercised (no key) |
| Ollama / OpenAI-compatible | local endpoint path present; not exercised without a running server |
| LibreTranslate (MT) | public endpoint without key explains the offline path |

Secret handling unchanged: keys live in the OS keyring (`ai_key_set`/`status`),
never in localStorage, snapshots, logs or the project. A redaction test covers
prompt/error text.

## 5. Limitations

- AUDIT-09 remains PARTIAL: empty source text, network timeout (distinct from
  404), the translation cancel button and Manga Profile selection were not each
  re-driven through the GUI this stage; the plumbing is covered by unit tests.
- In-flight AI responses are committed to the active editor; a per-request
  `docId` cancellation token is future work (MD-L01 scope).
