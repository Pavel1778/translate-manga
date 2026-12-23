# Final acceptance report

Date: 2026-12-23. Branch `integration/universal-engine-rc`. No push, no merge,
no PR.

## Three levels of readiness

- **Engine verified** — algorithms compile and pass unit/integration tests:
  **398 passed, 0 failed, 38 ignored**; frontend **466 passed** in 63 files;
  `tsc --noEmit` and `cargo fmt --check` pass.
- **Application verified** — partial. The app has `analyze_chapter` and the
  “Файл → Анализ главы…” dialog (page kinds, chapter-map validity, crop
  proposals, explicit “not applied / protection unknown”). The OCR→translation→
  lettering workflow is still the headless pipeline, not a full UI.
- **Chapter verified** — chapter 70: 85 pages, 23 dialogue units, PDF 85 pages,
  visual review of control pages 11/12/21/45/62, no outline damage, no leftover
  CJK, text inside bubbles.

## Acceptance criteria

| Area | Criterion | Result |
|---|---|---|
| Build | Rust and frontend build | **PASS** |
| Tests | Rust lib + frontend | **398 / 466 PASS** |
| Git | published main is an ancestor of the branch | **PASS** (fast-forward) |
| Git | named branch `feat/smart-localization` exists | **NOT FOUND** |
| OCR | every found region has a status | **PASS** |
| OCR | recall measured on ground truth | **NOT DONE** (no exhaustive annotation) |
| OCR | multi-engine router | **NOT DONE** (Tesseract only) |
| Translation | all found replies translated | **PASS** (23/23) |
| Translation | natural Russian, consistent glossary | **PASS after edit**; machine output alone has ≥5 semantic errors |
| Translation | independent human review | **NOT DONE** (agent edit, marked) |
| Image | no text outside bubbles | **PASS** (0 ink pixels outside) |
| Image | no outline/artwork damage | **PASS** (border ink restored; page 62 checked; 3 regression tests) |
| Image | no leftover source text | **PASS on reviewed pages**; metric cannot prove all pages |
| Chapter | PDF opens, page count matches | **PASS** (85 pages, 6.2 MB) |
| Chapter | every page visually checked | **PARTIAL** (control pages; not all 85) |
| Chapter | blind chapter | **NOT DONE** (chapters 69/70 were tuned on) |
| Smart crop | reversible coordinate transform | **DONE as a library** (`CropTransform`, round-trip tests); auto-apply still off |
| UI | full workflow in the app | **NOT DONE** (analysis dialog only) |

## Artifacts

- Full chapter: `/workspace/project/chapter70_final` — `pages/` (85 PNG),
  `chapter.pdf`, `chapter_long.png`, `manifest.json`, `ocr.json`,
  `dialogue_units.json`, `translations.json`, `translations_edited.json`,
  `glossary.json`, `qa.json`, `report.json`, `visual_qa.json`,
  `text_layout.json`, `chapter_map.json`, `crop_proposals.json`, `items.json`,
  `visual/`, `TRANSLATION_REPORT.md`.
- Git-tracked subset: `proba/chapter70_final/` (PDF, JSON, report, one visual
  comparison).

## Verdict

**READY for chapter 70 acceptance; NOT READY as a production-universal engine.**

- The chapter-level result is real: translated, edited, cleaned, lettered,
  checked, exported to PDF.
- The WindowViewer auto-fit no longer overwrites a user zoom (interaction guard) and its test asserts the pane invariant.
- The system still needs OCR 2.0, recall measurement, a full application
  workflow and a blind chapter before it can be called a universal engine.
- Nothing was pushed or merged; the integration into published `main` is a
  fast-forward once the branch is approved.
