# Integration report: universal engine and the local main line

Date: 2026-12-22/23. Branch: `integration/universal-engine-rc` (from `1784fce`).
No push, no merge, no PR.

## 1. Actual Git state (after `git fetch`)

| Ref | Commit | Note |
|---|---|---|
| `origin/main` | `1807246` | published main; refreshed by `git fetch` |
| `main` (local) | `0e59397` | local-only commit on top of the *old* `d09aca1`; 1 ahead / 4 behind `1807246` |
| `integration/universal-engine` | `1784fce` | 3 ahead / 0 behind `1807246` |
| `integration/translation-quality` | `6d4d0c0` | one-parent commit (squashed integration), not a merge |
| `release/ml-ort` | `d9ac3eb` | third line: feature-gated ONNX detector + routing skeleton |
| `feat/smart-localization` / `c9d69ba` | **absent** | not in refs, objects, bundles or the second clone |

The earlier observation of “39 conflicts with origin/main” was measured while the
local `origin/main` tracking ref still pointed at `d09aca1` (stale). After the
fetch, `1807246` is an ancestor of `1784fce`, so integration into the published
main is a **fast-forward with no conflicts**.

The 39 conflicts remain real, but only against the **local** `main` commit
`0e59397`, whose code was already squashed into `6d4d0c0`.

## 2. Content comparison

| Area | `main` 0e59397 | `universal-engine` |
|---|---|---|
| code/docs diff vs `d09aca1` | 11 files, +1320/−33 | 39 files, +6533/−956 |
| `src-tauri/src/manga.rs` | added | **byte-identical** (already integrated) |
| pipeline | classification, reading order, `LogicalReply`, QA retry, watermark filters | rewrite: bubble union OCR, re-OCR, manifest, chapter map, smart crop, one layout, visual QA |
| docs | 7 files | 22 files (same 7 plus 15 new) |
| acceptance artifacts | 19 regions, no visual QA | 23 curated bubbles, chapter map, visual QA |

Merge test against local `main` (in `/tmp/recon`, no commit): 39 conflicts —
1 pipeline file, 7 docs/skill, 31 `proba/` artifacts. Resolving in favour of the
universal engine produced a tree that compiles and passes 391 lib tests, but
silently drops `main`'s pipeline features.

## 3. Features restored on `integration/universal-engine-rc`

- **Reading order**: `manga::sort_reading_order` is applied to the final bubbles
  (ja right-to-left, zh/ko left-to-right). Previously the order was only
  `y/x` and `ChapterMap.reading_direction` was stored but unused.
- **Dialogue units**: `manga::DialogueUnit` (ids, page span, rect, text,
  translation, kind, confidence, QA flags, status) is the shared dialogue model
  and is written to `dialogue_units.json`.
- **QA retry**: `needs_retry` over `manga::qa_flags` re-translates automatic
  replies once with a stricter instruction; curated manifest replies are never
  rewritten.
- **OCR noise / watermark**: the watermark list now covers simplified and
  traditional credits (`編輯`, `腳本`, `責任編輯`, `編劇`, `主編`, …) and CJK
  lines that are mostly Latin or a few glyphs on artwork are dropped. Short
  CJK-only replies are kept.
- **Local translation path**: `CH69_KIND=offline` translates through the
  installed Argos/CTranslate2 models (zh→en→ru), so a chapter can be translated
  without API quota.
- **Documentation**: `docs/OCR.md` section restored, `clean_text_region` fixed
  to `erase_text_region`, restored features recorded in
  `docs/TRANSLATION_PIPELINE_ARCHITECTURE.md`.

## 4. Application integration

- New module `src-tauri/src/analysis.rs` and Tauri command `analyze_chapter`
  return page kinds, chapter-map validity and smart-crop proposals (no OCR, no
  crop applied).
- Frontend: `analyzeChapter` in `src/lib/api.ts`, `ChapterAnalysisDialog`, menu
  item “Файл → Анализ главы…”. The dialog states that proposals are not applied
  and that protected areas are unknown before OCR.
- Unit tests: `analysis::tests::analyse_reports_pages_and_never_claims_protection`
  and `ChapterAnalysisDialog.test.tsx` (2 cases).
- WindowViewer: an interaction guard stops a late snapshot's auto-fit from
  overwriting a user zoom; the test now asserts `left.zoom == right.zoom`.

## 5. What is still not integrated

- OCR Router 2.0 (PaddleOCR / Manga-OCR). Only Tesseract is verified; the
  `release/ml-ort` branch has an ONNX detector and a routing skeleton, not
  working recognisers.
- Smart-crop application with coordinate remapping. Proposals are preview-only.
- Text-fit / visual QA are exposed in the headless pipeline, not as separate app
  commands; `analyze_chapter` covers chapter map + crop proposals only.
- Panel detection and panel reading order.

## 6. Merge recommendation

1. Treat published `1807246` as the base; `1784fce`-based work fast-forwards.
2. Do not merge local `main` (`0e59397`): its unique code is already in
   `6d4d0c0`; its pipeline differences are superseded. Archive the ref, do not
   delete it.
3. Land `integration/universal-engine-rc` as one reviewed change **after** the
   restored features and the regenerated artifacts are accepted.
4. Integrate `release/ml-ort` later, behind an OCR Router interface.

## 7. Parallel branch `feat/manga-studio-production-engine` (found on origin)

After a later `git fetch`, the branch the first audit called
`feat/smart-localization` is present on origin:

| Ref | Commit | Content |
|---|---|---|
| `origin/feat/manga-studio-production-engine` | `6eb2ea3` | `c9d69ba` (smart crop/vision/dialogue/QA), `141d4fa` (pipeline stages, honest QA), `6eb2ea3` (measured OCR ground truth, block fallback, detect artifact) |
| merge-base with this RC | `1807246` | both branches start from published main |
| distance | ours 6 ahead, theirs 3 ahead | parallel, not ancestors |

### File overlap

72 files changed here, 187 there, only **8 overlap**:
`AGENTS.md`, `docs/DEVELOPMENT_GUIDE.md`, `docs/MASTER_ISSUE_REGISTRY.md`,
`docs/USER_GUIDE.md`, `src-tauri/examples/chapter69_pipeline.rs`,
`src-tauri/src/cleaner.rs`, `src-tauri/src/lib.rs`, `src/lib/api.ts`.

A dry `git merge-tree` against the RC reports **6 conflicted files**:
`AGENTS.md`, `docs/DEVELOPMENT_GUIDE.md` (add/add), `docs/USER_GUIDE.md`,
`src-tauri/examples/chapter69_pipeline.rs`, `src-tauri/src/lib.rs`,
`src/lib/api.ts`. `cleaner.rs` auto-merges. Everything else (their
`page_analysis.rs`, `vision.rs`, `dialogue.rs`, `translation.rs`, `qa.rs`,
`glossary.rs`, pipeline stages, ground-truth example; our `chapter.rs`,
`smart_crop.rs`, `textfit.rs`, `visualqa.rs`, `analysis.rs`, chapter artifacts)
is complementary.

### Their measured OCR baseline (important)

`proba/metrics/ocr_ground_truth.json` on a synthetic, known page:

- page-level precision **0.600**, recall **0.375**, CER **0.757**;
- block-level CER **0.010** with 8/8 blocks.

Conclusion recorded there: page segmentation, not glyph recognition, is the
bottleneck. That is the baseline any PaddleOCR/Manga-OCR work must beat.

Their `KNOWN_LIMITATIONS.md` independently confirms: Tesseract only, heuristic
bubble detection, smart crop without UI, no ChapterMap, flaky WindowViewer
unexplained, chapter 69/70 not re-run. This RC covers ChapterMap, the chapter 70
run, the WindowViewer cause and outline protection; their branch covers pipeline
stages, vision/dialogue/translation modules and the ground-truth harness.

### Recommended manual integration (not automatic)

1. Keep this RC as the base for chapter model, lettering, cleaning protection and
   chapter 70 artifacts.
2. Port their `page_analysis`, `vision`, `dialogue`, `translation`, `qa`,
   `glossary`, pipeline stages and `ocr_ground_truth` example.
3. Resolve the 6 conflict files deliberately:
   - `lib.rs`/`api.ts`: union of commands (theirs adds pipeline/localization
     commands, ours adds `analyze_chapter`);
   - `chapter69_pipeline.rs`: decide one pipeline driver, keep both reports;
   - `cleaner.rs`: verify the auto-merge keeps `protect_border_ink`;
   - docs: merge, do not overwrite.
4. Re-run both test suites and the ground-truth example; re-run chapter 70 with
   the merged driver.
5. Never merge automatically: the two drivers encode different design decisions
   (their stage DAG vs our headless chapter driver).

## 8. Deliberate merge result (branch `integration/universal-engine-merged`)

The two lines were merged by hand (not automatically) on 2026-12-23:

- base: `integration/universal-engine-rc`; merged:
  `origin/feat/manga-studio-production-engine` (`6eb2ea3`);
- resolution: our headless chapter driver stays the acceptance path; their
  `page_analysis`, `vision`, `dialogue`, `translation`, `qa`, `glossary`,
  pipeline `qa` stage + extended config and `ocr_ground_truth` example are
  added; `lib.rs`/`api.ts` expose the union of commands; `cleaner.rs`
  auto-merged and keeps `protect_border_ink`;
- docs merged by hand; the API key in their `USER_GUIDE.md` was redacted.

Verification on the merged tree:

| Check | Result |
|---|---|
| `cargo check --locked --all-targets` | PASS |
| `cargo test --locked --lib` | **443 passed, 0 failed, 38 ignored** |
| `cargo fmt --check` | PASS |
| `npx tsc --noEmit` | PASS |
| `npx vitest run` | **466 passed / 63 files** |

Published snapshot (clean history, no secret):
`integration/universal-engine-merged-publish` at `8ad87f8`. The local merge
branch keeps the full history but must not be pushed: its ancestors still
contain the old GCP key.

### Chapter 70 after the merge

The merged tree was re-run on chapter 70 with the curated manifest (same input as
the RC acceptance):

- 23/23 replies, text fit 23/23, 0 missing glyphs, 0 ink outside, 0 erased ink,
  0 damage flags, `protectedInk` 20 687 px — identical to the pre-merge run;
- with identical translations, 75/85 pages are byte-identical to the RC run; the
  10 differing pages (21, 29, 45, 46, 52, 53, 62, 72, 73, 74) are cleaning
  variations introduced by the merged `cleaner.rs`, with the same QA metrics;
  page 62 was checked visually and the outline is intact.
