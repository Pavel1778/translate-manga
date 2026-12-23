# Known limitations (2026-12-22)

## Confirmed defects that remain

1. **Single OCR engine.** Tesseract 5.5 is still the only engine. PaddleOCR,
   Manga-OCR and the ONNX detector (PR #15) are not integrated. The `ml` feature
   also requires the `ort` crate from the network, so the branch cannot be
   checked offline.
2. **OCR recall is measured and low at page level.** On the synthetic
   ground-truth page: page-level precision 0.600 / recall 0.375 / CER 0.757,
   while block-level CER is 0.010. Page segmentation, not recognition, is the
   bottleneck. A bubble-level fallback was added, but one fixture bubble still
   returns empty text (reported honestly).
3. **Bubble detection is heuristic.** `vision::detect_bubbles` can miss a bubble
   (the same fixture page 1) or return a box that excludes the text.
4. **Smart crop has no UI preview.** `analyze_pages` / `apply_smart_crops` exist
   as commands and are used by the `stitch` stage, but no screen shows the
   proposed crop, its confidence and the accept/reject action.
5. **Duplicate detection is exact-only.** Near-duplicate pages (rescans, JPEG
   re-encodes) are reported as `similar_to` and processed independently. That is
   safe but costs OCR/translation time.
6. **No ChapterMap structure.** Coordinate handling for crop/resize is covered by
   `PageTransform`; panels, cross-page regions and per-page coordinate spaces
   are still not modelled as a single chapter object.
7. **WindowViewer zoom synchronization.** The flaky test now asserts the real
   invariant (`left == right` after the click) and the component keeps a user
   zoom made before a late snapshot (`interacted` ref). 20/20 isolated runs
   passed. Manual GUI checks (resize, split view, page switching) were not
   performed.
8. **Chapter 69 QA artifacts are not reproducible.** The committed
   `ocr.json`/`report.json` were produced from cached diagnostics; the numbers
   105/44/61 in `docs/LOCALIZATION_TRANSFORMATION_REPORT.md` cannot be rebuilt
   from the commit.
9. **Chapter 70 was re-run for OCR only.** Detection + OCR + QA + export ran on
   the real 85 pages, but translation is blocked: the Gemini free-tier daily
   quota is exhausted (429) and no local LLM is installed. Chapter 69 has no
   source pages in the repository at all.
10. **Detection boxes are imprecise, measured.** Against the 23 annotated
    chapter-70 bubbles: recall 0.739 at IoU 0.3, 0.217 at 0.5, **0.000 at
    0.75**; CER on the 5 matched bubbles 0.171. Detection precision is NOT
    MEASURED (no exhaustive annotation). Recognition on correct boxes is good
    (synthetic block CER 0.010), so box geometry is the bottleneck.
11. **OCR fragments are retained, not classified.** 216 regions on chapter 70
    have <2 CJK glyphs and mean confidence 30.9; they are kept in
    `ocr_fragments.json` and counted in `qa.json`, but the rule is still a
    coarse length test, not a classifier.
12. **Detection over-generates.** On chapter 70 the CPU detector returned 315
    boxes for 23 verified bubbles in the curated manifest; after the <2-CJK
    filter 78 regions remain on 52 pages. 94.9% of the kept regions contain two
    or more CJK glyphs, but that is a filter share, **not** precision: detection
    precision/recall on the chapter is NOT MEASURED (the manifest is a subset,
    not an exhaustive annotation).

## Model / provider limitations

- Real translation was exercised against a local mock Ollama server. The
  `openai`, `openrouter`, `anthropic` and `gemini` request paths are unchanged
  and covered by the existing `ai` tests, but no live call was made here.
- `review = true` doubles the number of model calls.
- The translation cache is not persisted between runs; identical texts are
  deduplicated inside one batch by `ai::translate_batch`.

## Test-data limitations

- No ground truth for OCR: precision/recall and CER/WER are **NOT MEASURED**.
- The end-to-end fixture is synthetic (two-word English bubbles), so it validates
  wiring, not manga quality.
- `docs/audit/TEST_RESULTS.md` records only the commands that were executed.

## Unverified

- GUI click-through of the pipeline dialog (the command path itself is tested).
- Release-build performance and memory for the new stages.
- `release/ml-ort` runtime: the branch merges cleanly (one `pub mod` conflict in
  `lib.rs`) but ONNX inference was never run.
